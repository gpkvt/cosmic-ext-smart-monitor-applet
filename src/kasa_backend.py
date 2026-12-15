"""Local-only optional python-kasa adapter. No credentials in argv or cache."""
import asyncio
import datetime
import ipaddress
import json
import logging
import math
import os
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


def identity(parent, device):
    raw = str(parent.device_id) if device is parent else f"{parent.device_id}/{device.device_id}"
    return "KASA" + raw.encode().hex().upper()


def endpoints(device):
    # Avoid counting a strip and its individual outlets simultaneously.
    return device.children if getattr(device.device_type, "value", "") == "strip" else [device]


def state(device):
    result = value(device.features.get("state"), "value")
    return result if isinstance(result, bool) else None


async def reading(parent, device, backfill):
    from kasa import Module
    on = state(device)
    energy = device.modules.get(Module.Energy)
    if on is None and energy is None:
        return None
    daily = {}
    clock = value(device, "time") or value(parent, "time")
    if energy is not None and isinstance(clock, datetime.datetime):
        today = clock.date()
        if backfill:
            dates = [today - datetime.timedelta(days=i) for i in range(7)]
            for year, month in {(d.year, d.month) for d in dates}:
                try:
                    values = await asyncio.wait_for(energy.get_daily_stats(year=year, month=month, kwh=True), 5)
                    for d in dates:
                        if (d.year, d.month) == (year, month):
                            kwh = number(values.get(d.day))
                            if kwh is not None:
                                daily[d.isoformat()] = kwh * 1000
                except Exception:
                    pass
        today_kwh = number(value(energy, "consumption_today"))
        if today_kwh is not None:
            daily[today.isoformat()] = today_kwh * 1000
    return {"id": identity(parent, device), "name": device.alias or device.model or "TP-Link",
            "power_w": number(value(energy, "current_consumption")), "power_meter": energy is not None,
            "state": on, "daily_wh": daily}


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
    from kasa import Credentials, Device, DeviceConfig, Discover
    user, password = request["username"], request["password"]
    credentials = Credentials(user, password) if user and password else None
    mode = request["mode"]
    semaphore = asyncio.Semaphore(16)
    cache = load_cache()
    if mode == "discover":
        devices = await Discover.discover(credentials=credentials, discovery_timeout=4, timeout=4)

        async def inspect(device):
            async with semaphore:
                try:
                    if not local_host(device.host):
                        return None
                    await asyncio.wait_for(device.update(), 8)
                    rows = []
                    for child in endpoints(device):
                        row = await reading(device, child, False)
                        if row is not None:
                            rows.append(row)
                    if not rows:
                        return None
                    config = device.config.to_dict_control_credentials(exclude_credentials=True, credentials_hash="")
                    return identity(device, device), {"config": config, "ids": [r["id"] for r in rows]}, rows
                except Exception:
                    return None
                finally:
                    await close(device)

        result = await asyncio.gather(*(inspect(d) for d in list(devices.values())[:LIMIT]))
        for device in list(devices.values())[LIMIT:]:
            await close(device)
        rows = []
        for item in result:
            if item is not None:
                key, entry, readings = item
                cache[key] = entry
                rows.extend(readings)
        if rows:
            save_cache(cache)
        return {"rows": rows, "errors": {}}

    wanted = set(request["ids"])
    errors = {key: "Device absent from Kasa discovery cache; discover devices again" for key in wanted}
    rows = []

    async def poll(entry):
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
                config.credentials = credentials
                config.credentials_hash = None
                device = await asyncio.wait_for(Device.connect(config=config), 8)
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
                    row = await reading(device, child, request.get("backfill", False))
                    if row is not None:
                        rows.append(row)
                        errors.pop(key, None)
            except Exception:
                for key in ids:
                    if key in errors:
                        errors[key] = "Kasa device unavailable; check network, credentials or rediscover"
            finally:
                if device is not None:
                    await close(device)

    await asyncio.gather(*(poll(entry) for entry in list(cache.values())[:LIMIT] if isinstance(entry, dict)))
    return {"rows": rows, "errors": errors}


try:
    response = asyncio.run(main(json.load(sys.stdin)))
    print(json.dumps(response, allow_nan=False, separators=(",", ":")))
except ImportError:
    print('{"failure":"Install the optional python-kasa backend before enabling Kasa"}')
except Exception:
    print('{"failure":"Kasa operation failed; check the backend, local network and credentials"}')
