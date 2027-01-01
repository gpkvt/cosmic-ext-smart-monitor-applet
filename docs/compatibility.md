---
hide:
  - navigation
  - toc
---

# Works with your smart home

Use one integration or combine several. Available readings and controls depend on hardware, firmware and provider APIs. The integrations below are supported in both desktop and optional headless monitoring unless noted otherwise.

| Integration | Available capabilities | Connection |
| --- | --- | --- |
| FRITZ!Box Smart Home | Compatible power meters, switches, temperature sensors and thermostats | Local network |
| Tasmota | Compatible power readings and switching | Local network |
| TP-Link Kasa | Compatible plugs, switches, bulbs and power-strip outlets; metering where supported | Local network, optional backend |
| Philips Hue | Compatible lights and environmental or motion sensors | Local bridge |
| Netatmo | Weather Station and supported module readings | Cloud |
| Blink | Last-reported camera or doorbell temperature, battery and motion configuration where available | Experimental cloud integration |
| Home Assistant | Multiple devices with mapped sensor entities for power and environmental measurements; unit conversion is supported | Home Assistant REST API |
| MQTT | Multiple devices with power and environmental readings from numeric or JSON messages; QoS 1 subscriptions and TLS are supported | MQTT or MQTT over TLS broker |
| Generic HTTP(S) JSON | Multiple independent endpoints; JSON Pointer mapping for power, temperature, humidity, CO₂, pressure, noise and illuminance | HTTP or HTTPS JSON endpoint |
| OpenWeatherMap | Current conditions, forecasts and outdoor air pollution | Internet API |

## Custom and automation-friendly sources

**Home Assistant** lets you select sensor entities and map their states into the monitor. Use a long-lived access token and the Home Assistant server URL. The same integration is available in headless mode.

**MQTT** subscribes to configured broker topics and maps incoming sensor values to measurements. Configure the broker, optional credentials and topic mappings; use `mqtts://` when the broker requires TLS. MQTT data is also available to the headless monitor and Prometheus exporter.

**Generic HTTP(S) JSON** is designed for DIY devices such as ESP32-based sensors and small custom services. Add as many endpoints as needed, enable each independently, and map fields in each JSON response using JSON Pointer paths. Supported mappings include power, temperature, humidity, CO₂, pressure, noise and illuminance. These sources use the same desktop and headless monitoring pipeline.

## What you need

The graphical applet requires COSMIC Desktop. New releases provide an amd64 Debian package built on Ubuntu 24.04. Other systems can build from source using Rust and Cargo, GNU Make and libcosmic's native development dependencies. The optional headless mode does not require COSMIC.

## Important limits

Not every device supplies electricity measurements. Hue and Netatmo are not power meters. Home Assistant and MQTT measurements depend on the entities and topics you configure and on the data published by those sources. Generic JSON devices must expose a reachable HTTP(S) endpoint returning valid JSON; mappings must match the response structure. Blink does not provide video or camera control in the applet; its unofficial API can change. Some integrations require credentials or optional setup tools.

[Integration setup](integrations.md){ .md-button }
[Installation requirements](installation.md){ .md-button }
