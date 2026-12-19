---
hide:
  - navigation
  - toc
---

# COSMIC SmartEnergy Monitor

<div class="hero" markdown>

<span class="eyebrow">OPEN SOURCE · NATIVE COSMIC APPLET</span>

## Your smart home. At a glance.

Monitor energy, solar production and environmental readings, and control supported smart home devices — directly from your COSMIC desktop.

[Get started](installation.md){ .md-button .md-button--primary }
[View on GitHub](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet){ .md-button }

</div>

## Everything in one place

<div class="grid cards" markdown>

-   **Live energy**

    ---

    Track input and output power, daily energy and solar production. Native meter counters are preferred; estimates are identified.

    [Explore energy monitoring](energy.md)

-   **Smart home control**

    ---

    Search, sort and organize devices. Control compatible switches and lights, and organize readings by room or group.

    [Explore integrations](integrations.md)

-   **Graphs and history**

    ---

    Explore configurable graphs, historical energy totals and sensor readings in the popup.

    [Explore the applet](usage.md)

-   **Weather and environment**

    ---

    See temperature, humidity, air quality, forecasts and supported environmental sensors.

    [Explore weather and sensors](weather.md)

-   **Unattended monitoring**

    ---

    Export cached measurements to Prometheus or run without the graphical applet.

    [Explore headless mode](headless.md) · [Prometheus](prometheus.md)

-   **Native desktop experience**

    ---

    Configurable panel metrics, saved disclosure states, independent integrations and accessible controls.

    [Configure your applet](first-launch.md)

</div>

## Connect your devices

<div class="integration-list" markdown>

- FRITZ!Box Smart Home
- Tasmota
- TP-Link Kasa
- Philips Hue
- Blink
- Netatmo
- OpenWeatherMap

</div>

[Integration setup guide](integrations.md)

> **Measurement accuracy:** Hue lights and Netatmo weather stations do not measure watts or contribute to energy totals. Input and output power are independent; unavailable readings are not presented as fresh measurements.

## Get started

Build from source on [COSMIC Desktop](https://system76.com/cosmic). Follow the [installation guide](installation.md) for prerequisites.

```bash
git clone https://github.com/gpkvt/cosmic-ext-smart-monitor-applet.git
cd cosmic-ext-smart-monitor-applet
make install
```

[First launch](first-launch.md) · [Troubleshooting](troubleshooting.md) · [Privacy and security](security.md)

## License and trademarks

Licensed under the [MIT License](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/LICENSE). COSMIC SmartEnergy Monitor is a community project **not affiliated with, sponsored, approved or endorsed by FRITZ! GmbH, Philips Hue, Netatmo or their manufacturers**. FRITZ!, FRITZ!Box, Philips Hue, Netatmo and related names are trademarks of their respective owners and are used solely to identify compatibility.
