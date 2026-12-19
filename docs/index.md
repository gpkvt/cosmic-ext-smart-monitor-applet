# COSMIC SmartEnergy Monitor

COSMIC SmartEnergy Monitor is an independent, native [COSMIC](https://system76.com/cosmic) panel applet for monitoring compatible FRITZ!Box Smart Home meters, switches, temperature sensors and thermostats, plus Tasmota and TP-Link Kasa devices, controlling supported devices, and viewing optional Philips Hue, Blink, Netatmo and weather data.

[Install the applet](installation.md) · [Configure integrations](integrations.md) · [Source code and releases](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet)

## Highlights

- **Live power at a glance.** Independent input and output readings (W), device readings and daily energy (Wh) from native meter counters where available, with local estimates otherwise. Input power is *not* subtracted from output power.
- **One device list.** Search, reorder, hide, expand and sort connected devices; switch compatible FRITZ!Box, Tasmota and Hue lights.
- **Energy summaries and alerts.** Current power and sensor readings, retained daily energy totals, and temperature alerts.
- **More than power.** Temperature from supported devices; Hue light level and motion; Netatmo humidity, CO₂, pressure, noise, rain and wind where supplied. Optional CO₂ threshold notifications for Netatmo modules.
- **COSMIC-native behavior.** Click-to-open panel popup, configurable panel metrics, scrollable details, saved disclosure states and accessible tooltips.
- **Optional outdoor weather.** OpenWeatherMap conditions, outdoor air pollution (1–5 AQI and PM2.5/PM10, NO₂, O₃ concentrations where available), and forecasts in a weather section; optional internet upload/download statistics.
- **Independent connections.** An unavailable integration does not have to interrupt the others. Missing or offline sensor values are not presented as fresh measurements.

> **Know the difference:** FRITZ!Box and compatible Tasmota meters supply electricity measurements. Hue lights and Netatmo weather stations **do not** measure watts or contribute to energy totals. Solar/input summaries appear when at least one meter is designated as an input.

## Documentation

Start with [installation](installation.md) and [first launch](first-launch.md), then configure the [integrations](integrations.md) you need. See [energy and groups](energy.md) for daily graphs, [Prometheus](prometheus.md) and [headless mode](headless.md) for unattended monitoring, or [troubleshooting](troubleshooting.md) for help.

## License and trademarks

Licensed under the [MIT License](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/LICENSE). COSMIC SmartEnergy Monitor is a community project **not affiliated with, sponsored, approved or endorsed by FRITZ! GmbH, Philips Hue, Netatmo or their manufacturers**. FRITZ!, FRITZ!Box, Philips Hue, Netatmo and related names are trademarks of their respective owners and are used solely to identify compatibility.
