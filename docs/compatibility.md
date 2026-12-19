---
hide:
  - navigation
  - toc
---

# Works with your smart home

Use one integration or combine several. Available readings and controls depend on hardware, firmware and provider APIs.

| Integration | Available capabilities | Connection |
| --- | --- | --- |
| FRITZ!Box Smart Home | Compatible power meters, switches, temperature sensors and thermostats | Local network |
| Tasmota | Compatible power readings and switching | Local network |
| TP-Link Kasa | Compatible plugs, switches, bulbs and power-strip outlets; metering where supported | Local network, optional backend |
| Philips Hue | Compatible lights and environmental or motion sensors | Local bridge |
| Netatmo | Weather Station and supported module readings | Cloud |
| Blink | Last-reported camera or doorbell temperature, battery and motion configuration where available | Experimental cloud integration |
| OpenWeatherMap | Current conditions, forecasts and outdoor air pollution | Internet API |

## What you need

The graphical applet requires COSMIC Desktop. New releases provide an amd64 Debian package built on Ubuntu 24.04. Other systems can build from source using Rust and Cargo, GNU Make and libcosmic's native development dependencies. The optional headless mode does not require COSMIC.

## Important limits

Not every device supplies electricity measurements. Hue and Netatmo are not power meters. Blink does not provide video or camera control in the applet; its unofficial API can change. Some integrations require credentials or optional setup tools.

[Integration setup](integrations.md){ .md-button }
[Installation requirements](installation.md){ .md-button }
