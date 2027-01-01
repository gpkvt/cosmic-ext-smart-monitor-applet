# Supported integrations

| Integration | What it provides | Connection |
| --- | --- | --- |
| **FRITZ!Box Smart Home** | Device state, power/energy and temperature where supported; switching for compatible devices | Local FRITZ!Box API |
| **Tasmota** | Power readings, native daily energy history and supported switching; mDNS discovery and targeted LAN scanning | Local HTTP |
| **TP-Link Kasa / Tapo** | Power and native daily energy history where supported; local discovery and switching | Local network via python-kasa |
| **Philips Hue Bridge** | Light switching; motion detection switching; compatible sensor temperature, illuminance and motion | Local CLIP v2 API |
| **Blink** | Last-reported camera/doorbell temperature, battery and motion-detection configuration where available; no video or switching | Unofficial Blink cloud HTTPS API, OAuth/2FA |
| **Netatmo Weather Stations** | Read-only station/module readings and sensor readings; no power data | Netatmo cloud HTTPS API, OAuth `read_station` |
| **Generic HTTP(S) JSON** | User-mapped power and environmental measurements from any number of JSON endpoints | Configured HTTP(S) GET endpoints |
| **OpenWeatherMap** | Conditions, outdoor pollutant concentrations and 1–5 air pollution index, plus forecast | Internet API key |
| **Home Assistant** | Any number of read-only devices with power and environmental sensor entities, mapped by entity ID | Home Assistant REST API, long-lived access token |
| **MQTT** | Any number of devices with live power and environmental measurements from numeric or JSON MQTT messages | MQTT broker URL; optional username/password; exact topic per measurement |

Actual measurements depend on each device and its firmware/API. Hue scenes, dimming, rooms and groups are not implemented. The Netatmo integration is limited to Weather Stations and their supported modules, not thermostats, cameras or other Netatmo product families.


## Blink cameras and doorbells (experimental)

Blink uses an unofficial cloud API which can change without notice. The applet reads the cloud's cached inventory (not live camera sensors). Supported cameras and doorbells appear in Devices and can be assigned to groups and indoor/outdoor locations. Reported temperatures are available for the panel and temperature alerts; availability and freshness depend on the camera's own reporting schedule. Missing readings are omitted. Motion detection indicates whether detection is configured, not whether motion is occurring. There is no live video, snapshot download, arming/disarming or camera switching.

Run the optional one-time OAuth/2FA helper from the source checkout as the same user who runs the applet or headless service:

```bash
python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/blink-login
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/pip install 'blinkpy>=0.25.0,<0.26'
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/python packaging/blink-login.py
```

Enter your Blink email, password and verification code in the terminal. The helper does not save the password or verification code. It saves only the renewable session in the owner-only file `~/.config/cosmic_smartenergy_monitor.blink.json`. Python and BlinkPy are not used by the running applet. Keep the session file private.

Then enable **Settings → Connection → Blink → Enable Blink** (or enable Blink in the headless setup wizard). The default refresh is 15 minutes; the minimum automatic interval is five minutes. The applet only requests the inventory when needed by its visible UI, temperature alerts or exporter and does not request images or wake cameras explicitly. If a cloud or authentication error persists, rerun the helper, then choose **Connect / Refresh Blink**. Blink may reject third-party authentication; there is no supported workaround in the applet. Disabling Blink stops polling without deleting the session. To remove the locally stored credentials, disable Blink, stop any headless monitor and delete the session file; revoke the session in your Blink account if appropriate.

## TP-Link Kasa (optional)

Kasa plugs, switches, bulbs and individual power-strip outlets are discovered and controlled over the local network using the optional [python-kasa](https://python-kasa.readthedocs.io/) backend. Compatible Tapo devices may also be discovered. Capabilities depend on hardware and firmware; non-metering devices never contribute zero-watt placeholder readings to energy totals.

Install the backend for the same user running the applet or headless service (Python 3.11 or newer):

```sh
python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/kasa-venv
~/.local/share/cosmic-smartenergy-monitor/kasa-venv/bin/pip install 'python-kasa==0.13.0'
```

In **Settings → Connection**, enable Kasa. Select **Settings → Devices → Discover** and choose the devices to monitor. For headless operation, enable Kasa in the usual headless configuration command. The integration uses unauthenticated local access; account credentials are neither required nor stored. Devices whose firmware requires authenticated local access may not be compatible. Run discovery again if device IP addresses change.

Kasa uses the existing device refresh interval and energy ledger. On the first successful poll, and once per day thereafter, supported meters are queried for their native daily energy history for the last seven days; manual refresh forces another backfill. Today's accumulated energy is refreshed with each reading. Failed history requests are retried periodically without querying history on every poll. The Prometheus source label is `kasa`. Individual outlets are used instead of the power strip's aggregate to avoid double counting. No additional Rust dependencies or cloud polling are required.

## Generic HTTP(S) JSON devices

The generic read-only HTTP integration can poll multiple sensors or meters that expose JSON, including ESP32-based devices. Under **Settings → Connection → Generic HTTP(S) JSON device**, choose **Add HTTP device** for each endpoint you want to monitor.

For every device, configure its own enabled state, name, HTTP(S) endpoint URL and JSON Pointer path (RFC 6901) for each measurement it provides. For example, if the response is `{"sensor":{"watts":42.5,"temp":21.8,"rh":48}}`, use `/sensor/watts`, `/sensor/temp` and `/sensor/rh` for power, temperature and humidity. Leave unsupported fields empty. Use **Test JSON mapping** within each device section to fetch that endpoint and preview its mapped values. Each configured device appears separately in the normal Devices list and can be selected independently.

Supported mappings are power in W, temperature in °C, relative humidity in %, CO₂ in ppm, pressure in hPa, noise in dB and illuminance in lx. Mapped power values participate in normal live power and energy calculations; environmental values appear with the other sensor readings. All devices use the normal refresh interval and the shared monitoring path, including headless operation and Prometheus.

Requests are GET-only, use normal TLS certificate validation, time out after 10 seconds and reject responses larger than 256 KiB. Authentication headers and write operations are not supported. Prefer trusted local networks and read-only endpoints. Existing single-device configuration is migrated automatically to one device when the new device list is first saved.


## Home Assistant

The Home Assistant integration reads configured entities through the read-only `GET /api/states` REST endpoint. Create a long-lived access token in your Home Assistant user profile, then configure the instance URL, token and entity IDs under **Settings → Connection → Home Assistant**. Only the entity IDs you enter are mapped; other Home Assistant states are ignored.

Choose **Add Home Assistant device** for each device you want to monitor, then map optional entities for power, temperature, humidity, CO₂, pressure, noise and illuminance. Use **Fetch Home Assistant entities** to pick them from a list. The integration uses each entity's `unit_of_measurement` attribute and converts supported values to the applet's units (including kW to W, °F to °C, Pa to hPa and K to °C). Unavailable, unknown, non-numeric or unsupported-unit states are omitted. Mapped power sensors contribute to normal live power and energy calculations; environmental readings appear with other device sensors. Each device appears separately in the device list, so you can assign it to a group, mark it as an input device or link it to a parent meter. A mapping from a version before 1.15 becomes the first device and keeps its history.

Home Assistant is read-only: the applet does not call service or control endpoints. It fetches the state list once per normal device refresh, regardless of the number of devices, with a 10-second timeout and 4 MiB response limit. TLS certificates are verified normally and redirects are disabled so the bearer token is not forwarded. Prefer HTTPS when crossing an untrusted network. The long-lived token is stored in the owner-only settings file.

For a headless installation, configure it with `cosmic-smartenergy-monitor --headless --setup`; the wizard prompts for the URL, token and entity IDs without echoing the token. The same saved configuration is used by `cosmic-smartenergy-monitor --headless`, so no desktop session is required. Enable the Prometheus exporter as part of the headless setup to publish the cached Home Assistant readings.

## MQTT

The MQTT integration maintains a persistent, read-only subscription to a broker. Configure it under **Settings → Connection → MQTT sensor integration** or through the terminal-only headless setup. Use `mqtt://broker:1883` for plain TCP or `mqtts://broker:8883` for TLS with broker certificate validation. Broker credentials are stored in the owner-only settings file; prefer `mqtts://` whenever credentials or measurements cross an untrusted network. Plain `mqtt://` does not encrypt credentials or payloads.

Choose **Add MQTT device** for each device you want to monitor and give it a name. Enter an exact topic for each measurement you want to use: power (W), temperature (°C), humidity (%), CO₂ (ppm), pressure (hPa), noise (dB) and illuminance (lx). Values must be numeric and in the indicated unit. Leave unused topic fields empty. Wildcard topic filters are not supported.

For JSON messages, append `#` and a JSON Pointer (RFC 6901) to the topic. Several measurements can use the same topic:

| Source | Example |
| --- | --- |
| Plain number | `home/power` |
| Zigbee2MQTT | `zigbee2mqtt/plug#/power` |
| Tasmota telemetry | `tele/plug/SENSOR#/ENERGY/Power` |

A JSON message without the mapped field keeps the previous value until it becomes stale.

The client requests QoS 1 subscriptions and acknowledges delivered messages. Retained MQTT messages are recommended so the latest value is delivered immediately after subscription.

Each device appears separately in the device list. The single device from a version before 1.15 is kept together with its history. Incoming messages update the cached readings immediately; values older than five minutes are treated as unavailable. The persistent connection reconnects automatically and uses the same cached device, energy and Prometheus paths as the desktop applet. The headless process also publishes incoming MQTT updates to Prometheus without waiting for the next polling interval.

For headless use, run `cosmic-smartenergy-monitor --headless --setup` and enable MQTT when prompted. Enter the broker URL, optional credentials and topic mappings. Start the service with `cosmic-smartenergy-monitor --headless`; no graphical session is required.

