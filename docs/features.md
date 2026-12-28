---
hide:
  - navigation
  - toc
---

# Everything in one energy and smart-home monitor

COSMIC SmartEnergy Monitor brings electricity meters, environmental sensors, smart-home devices and weather information into one configurable COSMIC panel applet. Use it as a desktop dashboard or run its monitoring and metrics exporter without a graphical session.

## Energy, solar and grid flow

- Monitor live power (W) and accumulated energy (Wh) from supported meters.
- Separate consumption and solar generation, with estimated grid import, export, self-consumption and energy independence where the available meters allow it.
- Follow the live solar-to-home and grid power flow.
- Compare the last seven calendar days in summaries, sortable tables and interactive graphs.
- Explore up to 365 days of solar production in the daily heatmap.
- Attribute readings across nested meters to avoid double counting.

[Energy calculations, graphs and solar heatmap](energy.md)

<figure class="concept-preview" markdown>

[![Illustrative power graph](assets/concepts/graphs.svg)](assets/concepts/graphs.svg)

<figcaption>Concept preview · example graph with fictional readings.</figcaption>
</figure>

## A configurable panel and dashboard

- Choose which readings appear in the panel, including power, temperature and humidity.
- Select individual sensors or show indoor and outdoor averages.
- Organize popup sections, devices and graphs; hide sections you do not need and keep preferred ordering across restarts.
- Create per-device graphs for available measurements. Choose line, bar, area, gauge or single-value views, compare compatible series, and open detailed charts with hover values and statistics.
- Review up to 72 hours of recent sensor history. Missing observations remain gaps rather than being presented as zero.

[Panel, popup and notifications](usage.md) · [Energy and graph details](energy.md)

## Devices, rooms and smart-home controls

- Bring supported devices into one device list and organize them into named rooms or groups.
- Compare room power totals and environmental averages, and inspect each group's devices.
- Switch compatible FRITZ!Box, Tasmota, Kasa/Tapo and Hue devices.
- Control matching Hue room scenes and switch room lights together.
- Discover supported local devices automatically where the integration allows it.

Device control depends on the device, firmware and integration. Hue support covers lights and compatible sensors; it does not provide Hue dimming, scenes beyond the supported room-scene action, or full room/group management.

[Supported integrations and setup](integrations.md) · [Device compatibility](compatibility.md)

<figure class="concept-preview" markdown>

[![Illustrative room and device controls](assets/concepts/devices.svg)](assets/concepts/devices.svg)

<figcaption>Concept preview · example room and device layout, not an actual screenshot.</figcaption>
</figure>

## Sensors, weather and alerts

- Combine indoor and outdoor temperature and humidity readings from supported devices.
- View Netatmo sensor readings including CO₂, noise, pressure and rainfall where available.
- Show current weather, forecasts and location-based outdoor air pollution.
- Choose a supported sensor as the outdoor temperature source.
- Receive configurable temperature and CO₂ threshold alerts, plus low-battery alerts for supported Netatmo modules.
- Copy a concise daily briefing from the popup.

[Weather and sensor details](weather.md) · [Panel and notifications](usage.md)

## Integrations

Connect the devices and services you already use. Each integration can be configured independently; the available readings and controls depend on its API and hardware.

| Integration | Main capabilities |
| --- | --- |
| FRITZ!Box Smart Home | Device status, power and energy meters, temperature, compatible switching, router and WAN information |
| Tasmota | Power and energy meters, supported switching, local discovery |
| TP-Link Kasa / compatible Tapo | Local discovery, power and native daily energy history where supported, switching |
| Philips Hue | Light switching, compatible temperature, illuminance and motion sensors |
| Netatmo Weather Station | Weather-module readings, including environmental sensors and battery status |
| Blink *(experimental)* | Last-reported camera/doorbell temperature, battery and motion-detection configuration; no video or camera control |
| Generic HTTP(S) JSON | Multiple read-only endpoints with configurable JSON Pointer mappings |
| Home Assistant | Read-only mapped sensor entities through the REST API |
| MQTT | Live numeric power and environmental readings from configured broker topics |
| OpenWeatherMap / Open-Meteo | Current conditions, air pollution and weather forecasts |

[Integration setup and limitations](integrations.md) · [Supported devices](compatibility.md)

## Headless monitoring and Prometheus

- Run the same monitor without COSMIC Desktop, a panel, or a graphical session.
- Configure connections through an interactive terminal setup wizard.
- Optionally install a user-level systemd service for unattended operation.
- Export cached readings through a Prometheus `/metrics` endpoint for external dashboards and monitoring.
- Use the same integrations and saved configuration in desktop and headless modes.
- Connect multiple desktop applets to one headless instance in read-only client mode, sharing its cached measurements instead of polling the same devices repeatedly.

The exporter reads cached measurements; a scrape does not trigger fresh device requests. It is disabled by default and binds to localhost unless explicitly configured otherwise.

[Headless setup](headless.md) · [Prometheus exporter](prometheus.md)

## Refresh, reliability and measurement quality

- Configure refresh intervals independently for supported integrations.
- Retry unavailable devices and report inactive integrations without treating missing measurements as zero.
- Prefer native device counters where available; identify estimated values and incomplete totals.
- Reuse cached measurements across the panel, popup, notifications and exporter.
- Keep optional headless operation separate from the desktop applet installation.

[Refresh intervals](refresh.md) · [Privacy and security](security.md)

[Check supported devices](compatibility.md){ .md-button }
[Read the user handbook](index.md){ .md-button }
