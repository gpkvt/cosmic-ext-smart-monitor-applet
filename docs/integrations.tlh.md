# Supported integrations

| Integration | De' | Connection |
| --- | --- | --- |
| FRITZ!Box Smart Home | device state, supported power/energy/temperature, compatible switching | local FRITZ!Box API |
| Tasmota | power, native daily energy history, switching, mDNS/LAN discovery | local HTTP |
| TP-Link Kasa / Tapo | power, native daily energy history, local discovery/switching | local network via python-kasa |
| Philips Hue Bridge | light, motion switching, sensor temperature/illuminance/motion | local CLIP v2 API |
| Blink | last camera/doorbell temperature, battery, motion configuration; video/switching Hutlh | unofficial Blink cloud HTTPS API, OAuth/2FA |
| Netatmo Weather Stations | read-only station/module sensor; power data Hutlh | Netatmo cloud HTTPS API, OAuth read_station |
| Generic HTTP(S) JSON | mapped power/environment from many JSON endpoint | configured HTTP(S) GET |
| OpenWeatherMap | weather, outdoor pollutant, AQI 1–5, forecast | Internet API key |
| Home Assistant | read-only device law'; mapped power/environment entity | REST API, long-lived token |
| MQTT | device law'; live numeric/JSON power/environment measurement | MQTT broker, optional credential, exact topic |

Actual measurement device firmware/API depend. Hue scene, dimming, rooms/groups implementbe'. Netatmo Weather Station je supported module neH; thermostat, camera, other family Hutlh.

## Blink camera je doorbell (experimental)

Blink unofficial cloud API choHlaH. Applet cloud cached inventory yIread; live camera sensor 'oHbe'. Supported camera/doorbell Devices Daq tu'lu'; group je indoor/outdoor location Daq assignlaH. Reported temperature panel/alert Daq lo'lu'; availability/freshness camera report schedule depend. Missing reading omit. Motion detection configured state ngu', motion event 'oHbe'. Live video, snapshot download, arm/disarm, camera switching Hutlh.

One-time OAuth/2FA helper source checkout Daq same user as applet/headless service yIrun:

python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/blink-login
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/pip install 'blinkpy>=0.25.0,<0.26'
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/python packaging/blink-login.py

Terminal Daq Blink email/password/verification code yIghItlh. Helper password/code savebe'. Renewable session neH owner-only ~/.config/cosmic_smartenergy_monitor.blink.json Daq save. Python/BlinkPy running applet lo'be'. Session file private yIpol.

Settings → Connection → Blink → Enable Blink yIenable (headless wizard je). Default refresh 15 minutes; minimum 5 minutes. Visible UI, temperature alert, exporter poQchugh inventory request; image/wake camera requestbe'. Cloud/auth error persistchugh helper yIrun, Connect / Refresh Blink yIwIv. Blink third-party auth rejectlaH; workaround supported Hutlh. Disable Blink polling stop; session deletebe'. Credentials removemeH Blink disable, headless stop, session file delete; Blink account Daq session revoke je.

## TP-Link Kasa (optional)

Kasa plug, switch, bulb, power-strip outlet local network Daq optional python-kasa backend lo' discovery/control. Compatible Tapo tu'laH. Hardware/firmware capability depend; non-metering device energy total Daq zero placeholder qemQo'.

Same uservaD Python 3.11+ backend:

python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/kasa-venv
~/.local/share/cosmic-smartenergy-monitor/kasa-venv/bin/pip install 'python-kasa==0.13.0'

Settings → Connection Daq Kasa enable. Settings → Devices → Discover yIwIv, device yIwIv. Headless setup Daq Kasa enable. Unauthenticated local access; account credential poQbe', savebe'. Authenticated local access poQbogh firmware incompatible laH. IP choHchugh discovery yIrepeat.

Existing refresh interval je energy ledger yIlo'. First successful poll, then jaj Hoch, supported meter native seven-day energy history query; manual refresh backfill. Today's total each reading update. Failed history request periodically retry, every poll querybe'. Prometheus source label kasa. Individual outlet lo'lu'; power-strip aggregate double count yIjun. Rust dependency/cloud poll chelbe'.

## Generic HTTP(S) JSON devices

Read-only HTTP integration JSON sensor/meter law' pol, ESP32 je. Settings → Connection → Generic HTTP(S) JSON device Daq each endpointvaD Add HTTP device yIwIv.

Each device enabled state, name, HTTP(S) endpoint URL, JSON Pointer path (RFC 6901) measurement each configure. Example response {"sensor":{"watts":42.5,"temp":21.8,"rh":48}}; power path /sensor/watts, temperature /sensor/temp, humidity /sensor/rh. Unsupported field blank. Test JSON mapping endpoint fetch, mapped value preview. Each device Devices list Daq pIm, independently selectlaH.

Supported mapping: power W, temperature °C, humidity %, CO₂ ppm, pressure hPa, noise dB, illuminance lx. Power normal live power/energy calculation Daq chel; environment other sensor Daq. Normal refresh, shared monitoring path, headless je Prometheus yIlo'.

GET-only; TLS certificate validate; 10-second timeout; 256 KiB response limit. Authentication header/write operation supportedbe'. Trusted local network/read-only endpoint prefer. Old single-device config new list wa'DIch saveDI' migrate.

## Home Assistant

Read-only GET /api/states REST endpoint Daq configured entity yIread. Home Assistant user profile Daq long-lived access token yIchenmoH; URL, token, entity ID Settings → Connection → Home Assistant Daq configure. Entered entity ID neH map; other state ignore.

Optional power, temperature, humidity, CO₂, pressure, noise, illuminance entity yImap. unit_of_measurement attribute yIlo'; supported unit convert (kW→W, °F→°C, Pa→hPa, K→°C). Unavailable, unknown, nonnumeric, unsupported-unit state omit. Mapped power normal live power/energy Daq chel; environment other sensor Daq. Each device: **Add Home Assistant device** yIwIv. Each device device list Daq nargh. Version 1.15 pa' mapping: first device moj; history pol.

Read-only: service/control endpoint callbe'. Each normal device refresh /api/states list wa'logh fetch; timeout 10s, response 4 MiB limit. TLS validate; redirect disable, bearer token forwardbe'. Untrusted network HTTPS prefer. Token owner-only settings file Daq save.

Headless: cosmic-smartenergy-monitor --headless --setup; wizard URL/token/entity ID ask, token echo-be'. Same config headless run Daq lo'. Prometheus exporter enablemeH cached Home Assistant reading export.

## MQTT

Persistent read-only broker subscription. Settings → Connection → MQTT sensor integration pagh terminal headless setup Daq configure. Plain TCP mqtt://broker:1883; TLS mqtts://broker:8883 certificate validation. Broker credential owner-only settings file Daq save; untrusted network credential/measurement crosschugh mqtts:// prefer. Plain mqtt:// encryptbe'.

Each measurement exact topic: power (W), temperature (°C), humidity (%), CO₂ (ppm), pressure (hPa), noise (dB), illuminance (lx). Value numeric, indicated unit. Unused topic blank. Wildcard filter supportedbe'. JSON message: topic, `#`, JSON Pointer yIghItlh: `zigbee2mqtt/plug#/power`, `tele/plug/SENSOR#/ENERGY/Power`. Client QoS 1 subscription request, delivered message acknowledge. Retained MQTT message recommend; latest value subscription pIq immediately qem.

Each device: **Add MQTT device** yIwIv. Version 1.15 pa' device, history je pol. Incoming message cached reading immediately update; five minutes pIq value unavailable. Persistent connection reconnect automatically; same cached device/energy/Prometheus path desktop applet rur. Headless incoming update Prometheus Daq publish; next poll waitbe'.

Headless: cosmic-smartenergy-monitor --headless --setup, MQTT enable, broker URL, optional credential, topic mapping yIchel. cosmic-smartenergy-monitor --headless service yIstart; graphical session poQbe'.
