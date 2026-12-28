---
hide:
  - navigation
  - toc
---

<div class="home-hero" markdown>

<span class="eyebrow">COSMIC DESKTOP · OPEN SOURCE · BUILT IN RUST</span>

# Make your energy visible.

Monitor power, solar generation and your smart home from one elegant desktop applet. Bring local devices, cloud services and custom sensors together — with optional headless monitoring when the desktop is not around.

[Get started](installation.md){ .md-button .md-button--primary }
[Explore the features](features.md){ .md-button }

<div class="hero-meta" markdown>

**Native COSMIC experience** · **Local-first integrations** · **Desktop or headless**

</div>
</div>

<figure class="app-screenshot hero-preview app-screenshot--crop app-screenshot--dashboard" markdown>

[![COSMIC SmartEnergy Monitor showing weather, live energy flow and dashboard graphs](assets/screenshots/dashboard-overview.png)](assets/screenshots/dashboard-overview.png)

<figcaption>Live application dashboard combining weather, environmental readings, current energy flow and configurable graphs.</figcaption>
</figure>

<div class="product-facts" markdown>

- **10** integration families
- **72 h** recent sensor history
- **365 days** of solar totals
- **2 modes** desktop and headless

</div>

## Your smart home, in one view

<div class="feature-grid" markdown>

<div class="feature-panel" markdown>

### ⚡ Energy at a glance

Track live power and accumulated energy. Compare solar generation with household consumption, follow estimated grid flows and find the devices that use the most energy.

</div>
<div class="feature-panel" markdown>

### 📈 Trends that make sense

Explore configurable graphs, seven-day energy comparisons and a year of solar production. Interactive details help turn readings into useful insights.

</div>
<div class="feature-panel" markdown>

### 🌡️ A healthier indoor picture

Bring temperature, humidity, CO₂, pressure, noise and illuminance readings together. Compare rooms and set optional threshold notifications.

</div>
</div>

## Connect the devices you already own

From local smart plugs to cloud services and DIY sensors, choose the integrations that fit your home. Each connection can be enabled independently.

<div class="integration-grid" markdown>

<div class="integration-card" markdown>

<span class="integration-tag">LOCAL DEVICES</span>

### FRITZ!Box · Tasmota · Kasa

Power and energy metering, device discovery and supported switching — with local network communication.

</div>
<div class="integration-card" markdown>

<span class="integration-tag">SMART HOME</span>

### Philips Hue · Netatmo · Blink

Light control and environmental sensors, weather-station readings, plus experimental read-only Blink sensor data.

</div>
<div class="integration-card integration-card-new" markdown>

<span class="integration-tag">NEW · FLEXIBLE SOURCES</span>

### Home Assistant · MQTT

Map Home Assistant sensor entities or subscribe to MQTT topics. Both integrations work in desktop and headless setups.

</div>
<div class="integration-card integration-card-new" markdown>

<span class="integration-tag">NEW · DIY FRIENDLY</span>

### Multiple HTTP(S) JSON devices

Connect any number of JSON endpoints — including ESP32 sensors. Map power and environmental values with simple JSON Pointer paths.

</div>
<div class="integration-card" markdown>

<span class="integration-tag">ONLINE DATA</span>

### OpenWeatherMap

Add current conditions, forecasts and outdoor air-quality readings to your local measurements.

</div>
</div>

[Compare integrations and compatibility](compatibility.md){ .md-button }

## More than a desktop widget

<div class="product-story" markdown>

### Make the panel yours

Choose which readings stay visible in the COSMIC panel. Open the popup for device lists, room groups, sortable measurements and configurable graphs.

### Keep monitoring without a desktop

Run the optional headless monitor on a server or home hub. Home Assistant, MQTT and generic HTTP(S) sources share the same monitoring path, with cached readings available to the Prometheus exporter.

### Understand what the numbers mean

Measured values, estimates and unavailable readings remain distinct. Energy totals avoid double counting where device relationships are configured, and unsupported measurements are not invented.

</div>

<figure class="app-screenshot app-screenshot--crop app-screenshot--devices" markdown>

[![COSMIC SmartEnergy Monitor device and room overview](assets/screenshots/device-monitoring.png)](assets/screenshots/device-monitoring.png)

<figcaption>Actual device monitoring view with measured power, temperature history, device comparisons and room devices.</figcaption>
</figure>

## Open source. Made for COSMIC.

COSMIC SmartEnergy Monitor is a free community project, written in Rust for COSMIC Desktop.

[Install COSMIC SmartEnergy Monitor](installation.md){ .md-button .md-button--primary }
[View releases on GitHub](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/releases){ .md-button }
[Read the handbook](features.md){ .md-button }

---

Licensed under the [MIT License](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/LICENSE). This independent community project is not affiliated with or endorsed by the manufacturers of supported devices. Product and brand names are used only to identify compatibility.
