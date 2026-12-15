# Refresh intervals

Configure automatic polling in **Settings → Automatic refresh**.

Settings sliders snap to marked presets. Hover over a slider and use the arrow keys for fine adjustment: left/down decreases, right/up increases. Refresh intervals retain their full configurable ranges. The following intervals are defaults for new installations.

| Integration / readings | Default | Configurable range |
|---|---:|---:|
| FRITZ! Smart Home: power, energy history, temperature, switch and thermostat readings | 60 s | 10 s–30 min |
| Tasmota: power, energy counters and switch state | 60 s | 10 s–30 min |
| FRITZ! WAN bandwidth and link status | 60 s | 10 s–30 min |
| FRITZ! router model, firmware and sampled uptime | 60 min | 5 min–24 h |
| Hue: light state, temperature, illuminance, motion and connectivity | 60 s | 10 s–30 min |
| Blink: last-reported camera/doorbell inventory | 15 min | 5 min–24 h |
| Netatmo: temperature, humidity, CO₂, noise, pressure, rain and wind | 5 min | 5 min–24 h |
| OpenWeatherMap: current weather | 10 min | 5 min–24 h |
| Open-Meteo: 7/14-day forecast (expanded popup) | 60 min | 5 min–24 h |

FRITZ! and Tasmota currently share one polling cycle. Hue, Blink, router metadata, Netatmo, current weather and forecast have separate interval settings. Router metadata is refreshed on the next local device cycle after its cache expires. Uptime is a sampled value, not a continuously updated estimate. Forecast is a graphical feature, not a headless polling task.

| Derived values / retry | Trigger |
|---|---|
| Groups, indoor/outdoor averages, solar/grid power | Cached measurement updates and relevant settings changes |
| Daily energy summaries | Local interval, when required by the visible popup |
| Prometheus | Cached snapshots, no API requests on scrape |
| Inactive FRITZ!/Tasmota devices | Local cycle capped at 60 s while devices are missing |
| Hue / Blink / Netatmo failures | Their configured interval |
| Current weather failure | 60 s retry scheduling, subject to API refresh gate |
| Manual device/current weather refresh | Bypasses normal polling interval |
| Forecast | On demand and periodically while expanded |
