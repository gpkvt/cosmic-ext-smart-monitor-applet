# COSMIC SmartEnergy Monitor

COSMIC SmartEnergy Monitor is an independent, native [COSMIC](https://system76.com/cosmic) panel applet for monitoring compatible FRITZ!Box Smart Home meters, switches, temperature sensors and thermostats, plus Tasmota power meters, controlling supported devices, and viewing optional Philips Hue, Netatmo and weather data.

## Highlights

- **Live power at a glance.** Independent input and output readings (W), device readings and daily energy (Wh) from native meter counters where available, with local estimates otherwise. Input power is *not* subtracted from output power.
- **One device list.** Search, reorder, hide, expand and sort connected devices; switch compatible FRITZ!Box, Tasmota and Hue lights.
- **Energy summaries and alerts.** Current power and sensor readings, retained daily energy totals, and temperature alerts.
- **More than power.** Temperature from supported devices; Hue light level and motion; Netatmo humidity, CO₂, pressure, noise, rain and wind where supplied. Optional CO₂ threshold notifications for Netatmo modules.
- **COSMIC-native behavior.** Click-to-open panel popup, configurable panel metrics, scrollable details, saved disclosure states and accessible tooltips.
- **Optional outdoor weather.** OpenWeatherMap conditions, outdoor air pollution (1–5 AQI and PM2.5/PM10, NO₂, O₃ concentrations where available), and forecasts in a lightweight, image-free weather section; optional internet upload/download statistics.
- **Independent connections.** An unavailable integration does not have to interrupt the others. Missing or offline sensor values are not presented as fresh measurements.

> **Know the difference:** FRITZ!Box and compatible Tasmota meters supply electricity measurements. Hue lights and Netatmo weather stations **do not** measure watts or contribute to energy totals. Solar/input summaries appear when at least one meter is designated as an input.

## Supported integrations

| Integration | What it provides | Connection |
| --- | --- | --- |
| **FRITZ!Box Smart Home** | Device state, power/energy and temperature where supported; switching for compatible devices | Local FRITZ!Box API |
| **Tasmota** | Power readings and supported switching; mDNS discovery and targeted LAN scanning | Local HTTP |
| **Philips Hue Bridge** | Light switching; motion detection switching; compatible sensor temperature, illuminance and motion | Local CLIP v2 API |
| **Netatmo Weather Stations** | Read-only station/module readings and sensor readings; no power data | Netatmo cloud HTTPS API, OAuth `read_station` |
| **OpenWeatherMap** | Conditions, outdoor pollutant concentrations and 1–5 air pollution index, plus forecast | Internet API key |

Actual measurements depend on each device and its firmware/API. Hue scenes, dimming, rooms and groups are not implemented. The Netatmo integration is limited to Weather Stations and their supported modules, not thermostats, cameras or other Netatmo product families.

## Install

**Requirements:** COSMIC Desktop with applet support for the graphical applet. Headless monitoring does not require COSMIC. Configure the integrations you use; FRITZ!Box access is required only for FRITZ!Box monitoring.

### Build from source

[GitHub Releases](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/releases) publish source releases only.

Requires Rust/Cargo (Rust 2024 edition), GNU Make and standard install utilities. Install the native development dependencies required by libcosmic before building.

```bash
git clone https://github.com/gpkvt/cosmic-ext-smart-monitor-applet.git
cd cosmic-ext-smart-monitor-applet
make install
```

`make install` fast-forwards your current branch, builds a release binary, installs the executable in `/usr/local/bin` and the desktop entry and icon under `/usr/share` using `sudo`, then reloads only the running SmartEnergy Monitor applet as your normal user, leaving the COSMIC panel and dock running. Run `make install` without sudo; only installation of shared files requires elevated privileges. To install without pulling remote changes, use `make install UPDATE=0`. To compile without installing, use `make build`.

**After installing:** open **COSMIC Settings → Desktop → Panel → Configure panel applets** (labels depend on COSMIC version), then add **COSMIC SmartEnergy Monitor**. Reopen COSMIC Settings or log out and back in if it is not listed immediately.

## First launch

1. Open the applet's **Settings → Connection** and enter your FRITZ!Box URL and authorized Smart Home account credentials.
2. Choose **Load devices**, select visible devices in **Settings → Devices**, and designate any solar/production meter as an **Input device**.
3. Customize panel readings, popup sections, refresh rates and temperature notifications.
4. Optionally pair a local Hue Bridge, discover Tasmota devices, connect Netatmo or enable OpenWeatherMap. Each integration can be configured separately.

The panel menu opens on **click**, not hover, and closes when clicked outside or toggled from the panel entry. No separate close button is required.

**Daily summary:** The copy icon in the toolbar copies a short daily briefing. A checkmark confirms successful clipboard verification; a warning indicates failure. On Wayland, the optional `wl-clipboard` package provides a fallback if the native clipboard cannot be updated. The applet does not change compositor clipboard permissions.

**Prometheus exporter:** Under **Settings → Connection → Prometheus exporter**, enable **Enable /metrics endpoint** and choose a **Bind address (IP:port)**. The default is `127.0.0.1:9817` (local only; exporter disabled by default). To allow a Prometheus server on your LAN or in Docker to connect, explicitly bind a specific local-interface address such as `192.168.1.10:9817` or all IPv4 interfaces with `0.0.0.0:9817`. IPv6 literals are supported in bracketed notation, for example `[::1]:9817`. Changes apply without restarting the applet; the old listener is closed before rebinding, and invalid addresses never create an exposed listener. Prometheus text exposition includes FRITZ!Box/Tasmota device watts, temperatures, switches, separate input/output totals, selected and inactive device status; Hue lights/sensors; Netatmo weather modules/CO₂ and alert thresholds; OpenWeatherMap conditions; WAN bandwidth/capacity; router uptime and integration availability. Missing measurements are omitted, not converted to 0. Each scrape reads a cached snapshot and **does not send any router, Hue, weather or Netatmo requests**. Labels include local device names and identifiers. The HTTP endpoint has **no authentication or TLS**; on non-loopback addresses, only allow trusted clients using your firewall. Example same-host Prometheus scrape config:

```yaml
scrape_configs:
  - job_name: cosmic_smartenergy_monitor
    static_configs:
      - targets: ['127.0.0.1:9817']
```

When Prometheus runs in Docker or on another machine, `127.0.0.1` refers to that service, not the desktop applet. For remote scraping, bind to the applet machine's trusted LAN IP (or `0.0.0.0`), then set the scrape target to that machine's **actual reachable IP and selected port**, not `0.0.0.0`. Limit inbound access to your Prometheus host through a firewall or authenticated proxy; never make this unauthenticated endpoint internet-facing. Prometheus stores historical samples itself; this endpoint exports only the latest applet readings, not locally saved history. The bind address is stored as `PROMETHEUS_BIND_ADDRESS` in `~/.config/cosmic_smartenergy_monitor.cfg`.

**Outdoor air pollution:** The Weather section also shows outdoor air quality data from OpenWeatherMap where the configured weather location supports it: AQI on OpenWeatherMap's 1–5 scale, plus PM2.5, PM10, NO₂ and O₃ in µg/m³. These are location-based air pollution estimates, **not** measurements from Netatmo's hardware and **not** CO₂ concentrations in ppm. Netatmo's app obtains its outdoor AQI from a separate third-party provider; that data is not available through the station's `read_station` sensor API. If the air pollution service is unavailable, regular weather continues to work.

**Optional Netatmo weather details:** Under **Settings → Weather**, enable **Show additional Netatmo weather readings** to add CO₂-based air quality (Good / Moderate / Elevated / Very high, with measured ppm), sound level (dB), and rainfall (mm) to the Weather details, each labeled with its Netatmo module. It is off by default; only visible, reachable modules contribute, and humidity, wind and pressure are not duplicated from OpenWeatherMap.

**Notifications:** Use **Settings → Notifications** to mute all desktop alerts. Temperature and CO₂ alerts trigger on threshold crossings, with a 15-minute cooldown per device and alert type.

**CO₂ notifications:** In **Settings → Devices**, a Netatmo module with CO₂ measurements exposes a toggle and an adjustable high threshold (600–5,000 ppm; default 1,200 ppm). Alerts are disabled by default, notify only when a valid reading rises from safe to above the limit, and re-arm after returning to the safe range. Missing or stale readings do not notify. Threshold changes reset the alarm baseline.

**Device relationships:** Under **Settings → Device relationships**, assign an upstream power meter to each child meter. The child's gross measurement is subtracted from the parent's attributed consumption; nested meters are handled without double counting. Only meters with the same input/output role can be linked. Raw measurements and history are preserved. Daily totals use the current relationships; previously recorded grid-flow and range data are only reused for matching relationships. Prometheus retains raw device power and exposes `fritz_monitor_device_attributed_power_watts` separately.

**Outdoor temperature source:** In **Settings → Devices**, enable **Outdoor temperature source** on a Netatmo outdoor module (NAModule1) or a supported FRITZ!Box temperature device. Only one source can be active. The selected live value replaces the OpenWeatherMap temperature in the Weather heading. If the source becomes unavailable, the OpenWeatherMap reading is used instead.

**Panel humidity:** Under **Settings → Panel**, enable **Humidity** to show both indoor and outdoor readings. Readings come from visible, reachable humidity sensors according to their saved indoor/outdoor location. Temperature and Humidity each have their own **Average sensor readings** option. With averaging disabled, choose a single sensor; with averaging enabled, one average of all eligible sensors is shown. Enable **Exclude outdoor devices** to show separate indoor and outdoor sensor averages for either metric. Both metrics use the same single-row or two-row layout. Weather remains available in the popup. Missing readings are hidden.

**Groups / Rooms:** Create named groups in Settings → Groups / Rooms and assign devices. The popup shows summed available power and average environmental measurements. Expand a group to view its members. A `~` marks a potentially incomplete power total. Groups do not change the global energy calculations.

## Refresh intervals

Configure automatic polling in **Settings → Automatic refresh**.

Settings sliders snap to marked presets. Hover over a slider and use the arrow keys for fine adjustment: left/down decreases, right/up increases. Refresh intervals retain their full configurable ranges. The following intervals are defaults for new installations.

| Integration / readings | Default | Configurable range |
|---|---:|---:|
| FRITZ! Smart Home: power, energy history, temperature, switch and thermostat readings | 60 s | 10 s–30 min |
| Tasmota: power, energy counters and switch state | 60 s | 10 s–30 min |
| FRITZ! WAN bandwidth and link status | 60 s | 10 s–30 min |
| FRITZ! router model, firmware and sampled uptime | 60 min | 5 min–24 h |
| Hue: light state, temperature, illuminance, motion and connectivity | 60 s | 10 s–30 min |
| Netatmo: temperature, humidity, CO₂, noise, pressure, rain and wind | 5 min | 5 min–24 h |
| OpenWeatherMap: current weather | 10 min | 5 min–24 h |
| Open-Meteo: 7/14-day forecast (expanded popup) | 60 min | 5 min–24 h |

FRITZ! and Tasmota currently share one polling cycle. Hue, router metadata, Netatmo, current weather and forecast have separate interval settings. Router metadata is refreshed on the next local device cycle after its cache expires. Uptime is a sampled value, not a continuously updated estimate. Forecast is a graphical feature, not a headless polling task.

| Derived values / retry | Trigger |
|---|---|
| Groups, indoor/outdoor averages, solar/grid power | Cached measurement updates and relevant settings changes |
| Daily energy summaries | Local interval, when required by the visible popup |
| Prometheus | Cached snapshots, no API requests on scrape |
| Inactive FRITZ!/Tasmota devices | Local cycle capped at 60 s while devices are missing |
| Hue / Netatmo failures | Their configured interval |
| Current weather failure | 60 s retry scheduling, subject to API refresh gate |
| Manual device/current weather refresh | Bypasses normal polling interval |
| Forecast | On demand and periodically while expanded |

## Headless mode (no COSMIC desktop required)

Run the installed binary without a panel, Wayland session or graphical display. Headless mode polls the saved FRITZ!Box/Tasmota devices, connected Hue Bridge, Netatmo stations and optional OpenWeatherMap data independently, and serves their latest available measurements through the same Prometheus exporter. It does not launch COSMIC.

Run the **interactive terminal setup wizard** first (no desktop required):

```bash
cosmic-smartenergy-monitor --headless --setup
```

The wizard guides you through optional FRITZ!Box and Tasmota connections (including device discovery and selection), Hue Bridge pairing (press its physical link button), Netatmo, weather, refresh interval, and the Prometheus listening address. Sensitive credentials are entered without terminal echo, blank answers retain saved values, and **nothing is written until you confirm Save**. It refuses non-interactive input to avoid accidental configuration changes. The alternative command `cosmic-smartenergy-monitor --setup-headless` starts the same wizard.

The wizard stores the configuration alongside regular applet preferences at `~/.config/cosmic_smartenergy_monitor.cfg`, so you may also configure devices using the COSMIC applet if you prefer. After setup, start the headless exporter:

```bash
cosmic-smartenergy-monitor --headless --listen 127.0.0.1:9817
curl -fsS http://127.0.0.1:9817/metrics
```

Alternatively, `cosmic-smartenergy-monitor --headless` uses the exporter enabled by the wizard or in **Settings → Connection**, together with its saved bind address. The `--listen IP:PORT` option enables the exporter for that run without changing saved settings. With no options, the executable starts the normal COSMIC applet as before. Use `--help` to see all switches.

For unattended startup on a systemd-based desktop, explicitly install the **optional user service** with `make install HEADLESS=1`. A normal `make install` does not install a new headless service. Headless commands use the same executable and do not require a service. Then:

```bash
systemctl --user daemon-reload
systemctl --user enable --now cosmic-smartenergy-monitor-headless.service
systemctl --user status cosmic-smartenergy-monitor-headless.service
```

The service is **not installed or enabled by default**. Existing installed services are preserved on updates. Avoid running the panel exporter and the headless exporter on the same IP/port. To stop it, run `systemctl --user disable --now cosmic-smartenergy-monitor-headless.service`. To uninstall only the headless service, run `make uninstall-headless`; this keeps the applet, shared executable and saved data intact. Headless monitoring requires a running user service session; `loginctl enable-linger "$USER"` is optional if you need it to continue after logout.

**Security:** The exporter has no authentication or TLS. The default `127.0.0.1` binding is local only. Bind to a LAN interface only if access is restricted. Netatmo OAuth refresh tokens may be updated in the saved configuration during headless operation. The process needs normal user access to its settings and network; root is not required. Headless mode exports current readings, not the interactive panel UI or its notifications.

## Privacy and security

**Local by default for power monitoring.** FRITZ!Box, Tasmota and Hue operate on the local network. Netatmo and OpenWeatherMap require external requests only when their respective integrations are enabled.

- Settings and secrets are kept in the user's configuration (`~/.config/cosmic_smartenergy_monitor.cfg`); daily energy aggregates (1–30 days) are stored in `~/.local/share/cosmic-smartenergy-monitor/daily-energy.json`. Raw power and sensor time series are not retained.
- FRITZ!Box HTTPS validates certificates by default. **Allow invalid TLS certificates (FRITZ!Box only)** appears beside the trusted CA certificate field in **Settings → Connection**. It affects only the FRITZ!Box client; prefer adding a trusted CA to disabling verification.
- **Hue TLS caveat:** The Hue-specific HTTPS client does not currently validate the Bridge's certificate chain or hostname, and some older bridges may use HTTP for pairing. Pair only on a trusted LAN.
- Netatmo requires a developer client ID, client secret and refresh token with `read_station` permission. Refresh tokens may rotate automatically. Treat credentials as private.
- Never paste configuration files, tokens, router passwords or unredacted diagnostics into a public issue.

Read [SECURITY.md](SECURITY.md) for security boundaries, reporting guidance and current upstream dependency advisories.

## Troubleshooting

| Symptom | First check |
| --- | --- |
| Applet missing from panel settings | Confirm the desktop entry is in `/usr/share/applications`; reopen COSMIC Settings or relog |
| Applet disappears after loading | Reinstall **both** the binary and desktop entry; an old `X-CosmicHoverPopup` entry can cause unexpected synthetic hover clicks |
| FRITZ!Box connection error | Check URL, authorized Smart Home account, certificate hostname and configured CA |
| Missing wattage or temperature | Check whether the physical device exposes that measurement; missing is not zero |
| Hue bridge not found | Rescan via mDNS or enter its private IP; press the bridge link button during pairing |
| Netatmo readings missing | Verify Internet connectivity and OAuth `read_station` scope |
| Weather unavailable | Check OpenWeatherMap API key and location; core power monitoring remains independent |

Journal diagnostics are disabled by default. For troubleshooting, use the diagnostics report in settings or start the executable with `--debug` (also supported with `--headless`). Stop the existing instance before starting a debug instance. To inspect its journal output:

```bash
journalctl -b -t cosmic-smartenergy-monitor -p debug -n 120 --no-pager
pgrep -af 'cosmic-smartenergy-monitor|cosmic-panel'
```

An outdated local desktop entry can override a newer system installation. Reinstall the current desktop entry together with the binary.

For updates and help, see [release notes](CHANGELOG.md) and [report an issue](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/issues). Include relevant versions and redacted diagnostics when reporting a problem.

## License and trademarks

Licensed under the [MIT License](LICENSE). COSMIC SmartEnergy Monitor is a community project **not affiliated with, sponsored, approved or endorsed by FRITZ! GmbH, Philips Hue, Netatmo or their manufacturers**. FRITZ!, FRITZ!Box, Philips Hue, Netatmo and related names are trademarks of their respective owners and are used solely to identify compatibility.
