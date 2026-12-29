---
hide:
  - navigation
  - toc
---

# Energy je smart-home monitor Hoch

COSMIC SmartEnergy Monitor electricity meter, environmental sensor, smart-home device, weather De' je COSMIC panel applet Daq qem. Desktop dashboard pagh graphical session Hutlh headless monitor yIlo'.

## Energy, solar je grid flow

- Live power (W), accumulated energy (Wh) yIjuv.
- Consumption je solar generation pIm; meter available chugh grid import/export, self-consumption, energy independence yIestimate.
- Solar-to-home je grid power flow yIlegh.
- Qav Soch calendar jaj summary, sortable table, interactive graph Daq yIcompare.
- Solar production 365 jaj heatmap Daq yIlegh.
- Nested meter reading yIattribute; double counting yIjun.

[Energy calculation, graph, solar heatmap](energy.tlh.md)

<figure class="app-screenshot app-screenshot--crop app-screenshot--daily-energy" markdown>

[![Daily energy history, solar production heatmap, je energy-flow graph](assets/screenshots/daily-energy-history.png)](assets/screenshots/daily-energy-history.png)

<figcaption>Daily Energy: 365-jaj solar heatmap, energy-flow bar, solar input, juH consumption, grid import, je energy ratio.</figcaption>
</figure>

<figure class="app-screenshot" markdown>

[![Graph detail: time series, statistics, measurement selection, je display settings](assets/screenshots/graph-details.png)](assets/screenshots/graph-details.png)

<figcaption>Graph detail: time series, measurement Hoch statistics, measurement selection, je graph configuration.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--devices" markdown>

[![Device monitoring: temperature history, measured power comparison, je room assignment](assets/screenshots/device-monitoring.png)](assets/screenshots/device-monitoring.png)

<figcaption>Device dashboard: temperature history, measured power comparison, individual reading, je room assignment.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--internet" markdown>

[![Internet bandwidth je FRITZ!Box WAN information](assets/screenshots/internet-bandwidth.png)](assets/screenshots/internet-bandwidth.png)

<figcaption>Router detail, current download/upload rate, je historical bandwidth graph.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--settings" markdown>

[![Application settings overview](assets/screenshots/settings-overview.png)](assets/screenshots/settings-overview.png)

<figcaption>Settings navigation: interface, refresh, notification, integration, layout, je diagnostics.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--connections" markdown>

[![Connection settings with integration switches](assets/screenshots/connection-settings.png)](assets/screenshots/connection-settings.png)

<figcaption>Integration yIenable; connection pIm yIconfigure.</figcaption>
</figure>

## Configurable panel je dashboard

- Panel Daq power, temperature, humidity yIwIv.
- Individual sensor pagh indoor/outdoor average yIwIv.
- Popup section, device, graph yIorder; unwanted section yIhide; preference restart pIq retain.
- Device measurement graph: line, bar, area, gauge, single value. Compatible series yIcompare; hover value je statistic yIlegh.
- Qav 72 hours sensor history. Missing observation gap 'oH, zero 'oHbe'.

[Panel, popup, notifications](usage.tlh.md) · [Energy je graphs](energy.tlh.md)

## Devices, rooms je smart-home controls

- Supported device list yIghom; named room/group yIchenmoH.
- Room power total je environmental average yIcompare.
- Compatible FRITZ!Box, Tasmota, Kasa/Tapo, Hue device yIswitch.
- Hue room scene yIlo'; room lightmey yIcontrol.
- Supported local device automatically discover.

Device control hardware, firmware, integration depend. Hue light je compatible sensor supported; dimming, unsupported scene, full room/group management Qapbe'.

[Integration setup](integrations.tlh.md) · [Device compatibility](compatibility.tlh.md)

## Internet je router monitoring

FRITZ!Box WAN data: download/upload rate, access type, link status, router model, FRITZ!OS version. Bandwidth gauge je history graph network activity yIshow.

## Settings je connection

Settings interface, display, data source, layout, support Daq qechmey pIm. Each integration enable switch, expandable configuration; HTTP(S) JSON, Home Assistant, MQTT, Prometheus, headless client mode yIconfigure.

## Sensors, weather je alerts

- Indoor/outdoor temperature je humidity yIghom.
- Netatmo CO₂, noise, pressure, rainfall yIlegh.
- Current weather, forecast, outdoor air pollution yIlegh.
- Supported sensor outdoor temperature source yIwIv.
- Temperature/CO₂ threshold alert; supported Netatmo low-battery alert.
- Popup daily briefing yIcopy.

[Weather je sensors](weather.tlh.md) · [Panel je notifications](usage.tlh.md)

## Integrations

| Integration | Qap |
| --- | --- |
| FRITZ!Box Smart Home | device status, power/energy, temperature, switching, router/WAN |
| Tasmota | power/energy, switching, local discovery |
| TP-Link Kasa / Tapo | discovery, power, daily energy, switching |
| Philips Hue | light, temperature, illuminance, motion |
| Netatmo Weather Station | weather module, environmental sensor, battery |
| Blink *(experimental)* | last camera/doorbell temperature, battery, motion configuration; no video/control |
| Generic HTTP(S) JSON | multiple read-only endpoint, JSON Pointer mapping |
| Home Assistant | read-only REST sensor entity mapping |
| MQTT | live numeric power/environment topic |
| OpenWeatherMap / Open-Meteo | current weather, air pollution, forecast |

[Integration limitations](integrations.tlh.md) · [Supported devices](compatibility.tlh.md)

## Headless monitoring je Prometheus

- COSMIC Desktop, panel, graphical session Hutlh monitor yIrun.
- Terminal setup wizard yIlo'.
- Optional user systemd service yIinstall.
- Cached reading Prometheus /metrics endpoint Daq yIexport.
- Desktop je headless same integration/configuration yIlo'.
- Desktop applet law' wa' headless instance read-only client mode Daq yIconnect; duplicate polling yIjun.

Exporter cached measurement neH yIread; scrape device request chu' Qapbe'. Default disabled, localhost bind.

[Headless setup](headless.tlh.md) · [Prometheus exporter](prometheus.tlh.md)

## Refresh, reliability je measurement

- Integration refresh interval pIm yIconfigure.
- Unavailable device retry; missing reading zero 'oHbe'.
- Native counter prefer; estimated/incomplete value yIngu'.
- Cached measurement panel, popup, notification, exporter yIreuse.
- Optional headless operation desktop applet installation pIm.

[Refresh intervals](refresh.tlh.md) · [Privacy je security](security.tlh.md)
