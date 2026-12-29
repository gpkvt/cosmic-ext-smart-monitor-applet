---
hide:
  - navigation
  - toc
---

# Smart home Daq yIrar

Wa' integration yIlo' pagh law' yIcombine. Reading je control hardware, firmware, provider API depend. QIt integrationmey desktop je optional headless mode Daq Qap.

| Integration | Available capability | Connection |
| --- | --- | --- |
| FRITZ!Box Smart Home | power meter, switch, temperature sensor, thermostat | local network |
| Tasmota | power reading je switching | local network |
| TP-Link Kasa | plug, switch, bulb, power-strip outlet; supported metering | local network, optional backend |
| Philips Hue | compatible light, environmental/motion sensor | local bridge |
| Netatmo | Weather Station je module reading | cloud |
| Blink | last camera/doorbell temperature, battery, motion configuration | experimental cloud |
| Home Assistant | mapped power/environment sensor entity; unit conversion | Home Assistant REST API |
| MQTT | configured topic power/environment; QoS 1, TLS | MQTT/TLS broker |
| Generic HTTP(S) JSON | multiple endpoint; JSON Pointer: power, temperature, humidity, CO₂, pressure, noise, illuminance | HTTP(S) JSON |
| OpenWeatherMap | current weather, forecast, outdoor air pollution | Internet API |

## Custom je automation sources

**Home Assistant:** sensor entity yIwIv, state yImap. Long-lived access token je server URL yIconfigure. Headless mode je Qap.

**MQTT:** broker topic yIsubscribe; sensor value yImap. Broker, optional credential, topic mapping yIconfigure. TLS poQchugh mqtts:// yIlo'. Headless je Prometheus Daq De' yIla'.

**Generic HTTP(S) JSON:** ESP32 je DIY devicevaD. Endpoint law' yIchel; each independently enable. JSON response field JSON Pointer path lo' yImap. Desktop je headless same monitoring pipeline yIlo'.

## QapmeH poQbogh

Graphical applet COSMIC Desktop poQ. New release amd64 Debian package Ubuntu 24.04 Daq build. Other systemvaD Rust/Cargo, GNU Make, libcosmic native development dependency yIlo'. Optional headless mode COSMIC poQbe'.

## Important limits

Every device electricity measurement nobbe'. Hue je Netatmo power meter 'oHbe'. Home Assistant/MQTT data configured entity/topic je publisher data depend. Generic JSON device reachable HTTP(S) endpoint valid JSON nobnIS; mapping response structure match nIS. Blink video/camera control applet Daq Hutlh; unofficial API choHlaH. Some integration credential pagh optional setup tool poQ.

[Integration setup](integrations.tlh.md){ .md-button }
[Installation requirements](installation.tlh.md){ .md-button }
