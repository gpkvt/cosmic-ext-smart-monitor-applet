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

<figure class="app-screenshot app-screenshot--crop app-screenshot--daily-energy" markdown>

[![Daily energy history, solar production heatmap and energy flow graphs](assets/screenshots/daily-energy-history.png)](assets/screenshots/daily-energy-history.png)

<figcaption>Actual daily energy view: 365-day solar production heatmap, stacked energy-flow bars, solar input, home use, grid import and energy ratios.</figcaption>
</figure>

## A configurable panel and dashboard

- Choose which readings appear in the panel, including power, temperature and humidity.
- Select individual sensors or show indoor and outdoor averages.
- Organize popup sections, devices and graphs; hide sections you do not need and keep preferred ordering across restarts.
- Create per-device graphs for available measurements. Choose line, bar, area, gauge or single-value views, compare compatible series, and open detailed charts with hover values and statistics.
- Review up to 72 hours of recent sensor history. Missing observations remain gaps rather than being presented as zero.

<figure class="app-screenshot" markdown>

[![Expanded graph with its time series, statistics and graph settings](assets/screenshots/graph-details.png)](assets/screenshots/graph-details.png)

<figcaption>Detailed graph view with the time series, per-series statistics, measurement selection and visualization settings.</figcaption>
</figure>

[Panel, popup and notifications](usage.md) · [Energy and graph details](energy.md)

## Devices, rooms and smart-home controls

- Bring supported devices into one device list and organize them into named rooms or groups.
- Compare room power totals and environmental averages, and inspect each group's devices.
- Switch compatible FRITZ!Box, Tasmota, Kasa/Tapo and Hue devices.
- Control matching Hue room scenes and switch room lights together.
- Discover supported local devices automatically where the integration allows it.

Device control depends on the device, firmware and integration. Hue support covers lights and compatible sensors; it does not provide Hue dimming, scenes beyond the supported room-scene action, or full room/group management.

[Supported integrations and setup](integrations.md) · [Device compatibility](compatibility.md)

<figure class="app-screenshot app-screenshot--crop app-screenshot--devices" markdown>

[![Device graph and measured power comparison](assets/screenshots/device-monitoring.png)](assets/screenshots/device-monitoring.png)

<figcaption>Actual device dashboard with temperature history, measured power comparison, per-device readings and room assignments.</figcaption>
</figure>

## Internet and router monitoring

The FRITZ!Box integration also exposes router and WAN information when available, including download and upload rates, access type, link status, router model and FRITZ!OS version. Bandwidth gauges and history graphs make network activity visible alongside energy and smart-home measurements.

<figure class="app-screenshot app-screenshot--crop app-screenshot--internet" markdown>

[![Internet bandwidth and FRITZ!Box WAN details](assets/screenshots/internet-bandwidth.png)](assets/screenshots/internet-bandwidth.png)

<figcaption>Router details, live download and upload rates, and historical bandwidth graphs.</figcaption>
</figure>

## Settings and connection management

Settings are grouped by interface, display, data sources, layout and support. Connection settings provide separate enable switches and expandable configuration for each integration, including generic HTTP(S) JSON, Home Assistant, MQTT, Prometheus and headless client mode.

<figure class="app-screenshot app-screenshot--crop app-screenshot--settings" markdown>

[![Application settings overview](assets/screenshots/settings-overview.png)](assets/screenshots/settings-overview.png)

<figcaption>Settings navigation keeps interface, refresh, notifications, integrations, layout and diagnostics organized.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--connections" markdown>

[![Connection settings with integration switches](assets/screenshots/connection-settings.png)](assets/screenshots/connection-settings.png)

<figcaption>Enable only the integrations in use and open an individual connection to configure it.</figcaption>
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
| MQTT | Live power and environmental readings from numeric or JSON messages on configured broker topics |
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
