"""Local-only optional python-kasa adapter. No credentials in argv or cache."""
import asyncio
import datetime
import ipaddress
import json
import logging
import math
import os
import socket
from pathlib import Path
import sys
import tempfile

logging.disable(logging.CRITICAL)
CACHE = Path.home() / ".config/cosmic_smartenergy_monitor.kasa.json"
LIMIT = 128
MAX_CACHE = 2 * 1024 * 1024


def number(value):
    return value if type(value) in (float, int) and math.isfinite(value) and value >= 0 else None


def value(obj, key):
    try:
        return getattr(obj, key)
    except Exception:
        return None


def local_host(host):
    try:
        ip = ipaddress.ip_address(host)
        return ip.version == 4 and ip.is_private and not (ip.is_loopback or ip.is_unspecified or ip.is_multicast)
    except ValueError:
        return False



def local_networks():
    """Return active local IPv4 networks, limiting wide LANs to the device's /24."""
    networks = set()
    try:
        import fcntl
        import struct
    except ImportError:
        return []

    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        for _, name in socket.if_nameindex():
            # Skip virtual/container interfaces; Kasa devices live on the
            # directly connected LANs, not isolated software bridge networks.
            if name.startswith(("docker", "br-", "veth", "virbr", "podman", "tailscale", "tun", "tap", "wg")):
                continue
            request = struct.pack("256s", name.encode()[:15])
            try:
                flags = struct.unpack("H", fcntl.ioctl(sock.fileno(), 0x8913, request)[16:18])[0]
                if not flags & 1 or flags & 8:
                    continue
                address = socket.inet_ntoa(fcntl.ioctl(sock.fileno(), 0x8915, request)[20:24])
                netmask = socket.inet_ntoa(fcntl.ioctl(sock.fileno(), 0x891B, request)[20:24])
                interface = ipaddress.IPv4Interface(f"{address}/{netmask}")
                if interface.ip.is_loopback or interface.ip.is_link_local or interface.network.prefixlen >= 31:
                    continue
                network = interface.network
                if network.prefixlen < 24:
                    network = ipaddress.IPv4Network(f"{interface.ip}/24", strict=False)
                if network.num_addresses <= 4096:
                    networks.add(network)
            except (OSError, ValueError):
                continue
    finally:
        sock.close()
    return sorted(networks, key=lambda network: (int(network.network_address), network.prefixlen))


def broadcast_targets():
    """Return directed IPv4 broadcasts for active local interfaces."""
    targets = {"255.255.255.255"}
    for network in local_networks():
        targets.add(str(network.broadcast_address))
    return sorted(targets)


def local_scan_hosts():
    """Hosts to probe for legacy Kasa devices that ignore broadcast discovery."""
    return sorted({
        str(host)
        for network in local_networks()
        for host in network.hosts()
        if local_host(host)
    })

def identity(parent, device):
    raw = str(parent.device_id) if device is parent else f"{parent.device_id}/{device.device_id}"
    return "KASA" + raw.encode().hex().upper()


def endpoints(device):
    # Avoid counting a strip and its individual outlets simultaneously.
    return device.children if getattr(device.device_type, "value", "") == "strip" else [device]


def state(device):
    result = value(device.features.get("state"), "value")
    return result if isinstance(result, bool) else None


async def reading(parent, device, fetch_history):
    from kasa import Module
    on = state(device)
    energy = device.modules.get(Module.Energy)
    if on is None and energy is None:
        return None
    daily = {}
    clock = value(device, "time") or value(parent, "time")
    if not isinstance(clock, datetime.datetime):
        clock = datetime.datetime.now().astimezone()
    today = clock.date()
    history_loaded = False
    if energy is not None:
        if fetch_history:
            dates = [today - datetime.timedelta(days=i) for i in range(7)]
            history_loaded = True
            for year, month in {(d.year, d.month) for d in dates}:
                try:
                    values = await asyncio.wait_for(
                        energy.get_daily_stats(year=year, month=month, kwh=True), 5
                    )
                    for d in dates:
                        if (d.year, d.month) == (year, month):
                            kwh = number(values.get(d.day))
                            if kwh is not None:
                                daily[d.isoformat()] = kwh * 1000
                except Exception:
                    history_loaded = False
        today_kwh = number(value(energy, "consumption_today"))
        if today_kwh is not None:
            daily[today.isoformat()] = today_kwh * 1000
    return {"id": identity(parent, device), "name": device.alias or device.model or "TP-Link",
            "power_w": number(value(energy, "current_consumption")), "power_meter": energy is not None,
            "state": on, "daily_wh": daily, "_history_loaded": history_loaded}


def load_cache():
    try:
        with CACHE.open("rb") as file:
            data = file.read(MAX_CACHE + 1)
        if len(data) > MAX_CACHE:
            return {}
        result = json.loads(data)
        return result if isinstance(result, dict) else {}
    except (OSError, ValueError):
        return {}


def save_cache(cache):
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    data = json.dumps(cache, separators=(",", ":")).encode()
    if len(data) > MAX_CACHE:
        raise ValueError("Cache limit exceeded")
    # Discovery/polling frequently returns the same inventory and credentials-free
    # device configs. Do not rewrite the persistent cache unless it changed.
    try:
        if CACHE.read_bytes() == data:
            return
    except OSError:
        pass
    fd, path = tempfile.mkstemp(prefix=".kasa-", dir=CACHE.parent)
    try:
        with os.fdopen(fd, "wb") as file:
            file.write(data)
        os.replace(path, CACHE)
    finally:
        if os.path.exists(path):
            os.unlink(path)


async def close(device):
    try:
        await device.disconnect()
    except Exception:
        pass


async def main(request):
    from kasa import Device, DeviceConfig, Discover
    mode = request["mode"]
    semaphore = asyncio.Semaphore(16)
    cache = load_cache()
    if mode == "discover":
        targets = broadcast_targets()

        async def scan(target):
            return await Discover.discover(
                target=target, discovery_timeout=4, timeout=4,
            )

        scans = await asyncio.gather(*(scan(target) for target in targets), return_exceptions=True)
        devices = {}
        errors = {}
        for target, result in zip(targets, scans):
            if isinstance(result, BaseException):
                errors[target] = f"Discovery failed ({type(result).__name__})"
                continue
            devices.update(result)

        # Legacy IoT plugs such as HS110 ignore broadcast discovery. Probe
        # each host on the active local subnet with unicast discovery.
        probe_semaphore = asyncio.Semaphore(48)

        async def probe_host(host):
            async with probe_semaphore:
                try:
                    device = await asyncio.wait_for(
                        Discover.discover_single(
                            host, discovery_timeout=2, timeout=2,
                        ),
                        4,
                    )
                    return device
                except Exception:
                    return None

        legacy_devices = await asyncio.gather(*(probe_host(host) for host in local_scan_hosts()))
        for device in legacy_devices:
            if device is None:
                continue
            if device.host in devices:
                await close(device)
            else:
                devices[device.host] = device

        async def inspect(device):
            async with semaphore:
                try:
                    if not local_host(device.host):
                        return None, (device.host, "Ignored a non-private address")
                    await asyncio.wait_for(device.update(), 8)
                    rows = []
                    for child in endpoints(device):
                        row = await reading(device, child, False)
                        if row is not None:
                            rows.append(row)
                    if not rows:
                        return None, (device.host, "Device has no supported switch or energy features")
                    config = device.config.to_dict_control_credentials(exclude_credentials=True, credentials_hash="")
                    return (
                        (identity(device, device), {"config": config, "ids": [r["id"] for r in rows]}, rows),
                        None,
                    )
                except Exception as exc:
                    return None, (device.host, f"Device query failed ({type(exc).__name__}); check local network access and device compatibility")
                finally:
                    await close(device)

        # First inspect devices answering the current broadcast scan.
        found = list(devices.values())[:LIMIT]
        inspected = await asyncio.gather(*(inspect(device) for device in found))
        rows = []
        discovered = set()
        for item, error in inspected:
            if error is not None:
                errors[error[0]] = error[1]
            if item is not None:
                key, entry, readings = item
                cache[key] = entry
                discovered.add(key)
                rows.extend(readings)
        for device in list(devices.values())[LIMIT:]:
            await close(device)

        # Also reconnect devices from the persistent cache. Older devices and
        # devices that do not answer broadcast discovery remain discoverable
        # as long as their last known address is still reachable.
        async def reconnect(key, entry):
            device = None
            try:
                raw = entry["config"]
                if not local_host(raw["host"]):
                    raise ValueError("Invalid local address")
                config = DeviceConfig.from_dict(raw)
                device = await asyncio.wait_for(Device.connect(config=config), 8)
                return await inspect(device)
            except Exception as exc:
                if device is not None:
                    await close(device)
                return None, (key, f"Previously known device could not reconnect ({type(exc).__name__})")

        cached = [
            (key, entry) for key, entry in list(cache.items())[:LIMIT]
            if key not in discovered and isinstance(entry, dict) and isinstance(entry.get("config"), dict)
        ]
        recovered = await asyncio.gather(*(reconnect(key, entry) for key, entry in cached))
        for item, error in recovered:
            if error is not None:
                errors[error[0]] = error[1]
            if item is not None:
                key, entry, readings = item
                if key not in discovered:
                    cache[key] = entry
                    discovered.add(key)
                    rows.extend(readings)

        if not rows and not devices:
            direct_errors = [
                f"{host}: {errors[host]}" for host in hosts if host in errors
            ]
            direct_detail = (
                " Configured IP connection results: " + "; ".join(direct_errors) + "."
                if direct_errors else ""
            )
            errors["discovery"] = (
                "No usable Kasa devices found."
                + direct_detail
                + f" Broadcast targets: {', '.join(targets)}. Check local network access and device compatibility."
            )
        if rows:
            save_cache(cache)
        return {"rows": rows, "errors": errors}

    wanted = set(request["ids"])
    errors = {key: "Device absent from Kasa discovery cache; discover devices again" for key in wanted}
    rows = []

    history_cache_changed = False
    today = datetime.datetime.now().astimezone().date().isoformat()
    now = int(datetime.datetime.now().timestamp())

    async def poll(entry):
        nonlocal history_cache_changed
        async with semaphore:
            ids = wanted.intersection(entry.get("ids", []))
            if not ids:
                return
            device = None
            try:
                raw = entry["config"]
                if not local_host(raw["host"]):
                    raise ValueError("Invalid local address")
                config = DeviceConfig.from_dict(raw)
                device = await asyncio.wait_for(Device.connect(config=config), 8)
                history_dates = entry.setdefault("history_dates", {})
                history_attempts = entry.setdefault("history_attempts", {})
                for child in endpoints(device):
                    key = identity(device, child)
                    if key not in ids:
                        continue
                    if mode == "set":
                        switch = child.features.get("state")
                        if switch is None:
                            errors[key] = "Device has no supported power switch"
                            continue
                        await asyncio.wait_for(switch.set_value(request["on"]), 8)
                        await asyncio.wait_for(device.update(), 8)
                        if state(child) != request["on"]:
                            errors[key] = "Device did not confirm the requested switch state"
                            continue
                    attempt = history_attempts.get(key, {})
                    history_due = request.get("backfill", False) or (
                        history_dates.get(key) != today
                        and (
                            attempt.get("date") != today
                            or now - int(attempt.get("at", 0)) >= 6 * 60 * 60
                        )
                    )
                    if history_due:
                        history_attempts[key] = {"date": today, "at": now}
                        history_cache_changed = True
                    row = await reading(device, child, history_due)
                    if row is not None:
                        if row.pop("_history_loaded", False):
                            history_dates[key] = today
                            history_cache_changed = True
                        rows.append(row)
                        errors.pop(key, None)
            except Exception:
                for key in ids:
                    if key in errors:
                        errors[key] = "Kasa device unavailable; check network or rediscover"
            finally:
                if device is not None:
                    await close(device)

    await asyncio.gather(*(poll(entry) for entry in list(cache.values())[:LIMIT] if isinstance(entry, dict)))
    if history_cache_changed:
        try:
            save_cache(cache)
        except Exception:
            pass
    return {"rows": rows, "errors": errors}


try:
    response = asyncio.run(main(json.load(sys.stdin)))
    print(json.dumps(response, allow_nan=False, separators=(",", ":")))
except ImportError:
    print('{"failure":"Install the optional python-kasa backend before enabling Kasa"}')
except Exception:
    print('{"failure":"Kasa operation failed; check the backend and local network"}')
