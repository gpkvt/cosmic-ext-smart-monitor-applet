# Refresh intervals

Settings → Automatic refresh Daq automatic polling yIconfigure.

Slider marked preset Daq snap. Fine adjustment: hover slider, arrow key yIlo'; left/down decrease, right/up increase. Full configurable range retain. New installation defaults:

| Integration / readings | Default | Range |
|---|---:|---:|
| FRITZ! Smart Home: power, energy history, temperature, switch, thermostat | 60 s | 10 s–30 min |
| Tasmota: power, energy counters, switch | 60 s | 10 s–30 min |
| FRITZ! WAN bandwidth/link | 60 s | 10 s–30 min |
| FRITZ! router model, firmware, sampled uptime | 60 min | 5 min–24 h |
| Hue: light, temperature, illuminance, motion, connection | 60 s | 10 s–30 min |
| Blink: last camera/doorbell inventory | 15 min | 5 min–24 h |
| Netatmo: temperature, humidity, CO₂, noise, pressure, rain, wind | 5 min | 5 min–24 h |
| OpenWeatherMap: current weather | 10 min | 5 min–24 h |
| Open-Meteo: 7/14-day forecast (expanded popup) | 60 min | 5 min–24 h |

FRITZ! je Tasmota wa' polling cycle lo'. Hue, Blink, router metadata, Netatmo, current weather, forecast pIm interval setting ghaj. Router metadata cache expire pIq next local device cycle Daq refresh. Uptime sampled value 'oH; continuous estimate 'oHbe'. Forecast graphical feature 'oH; headless polling task 'oHbe'.

| Derived values / retry | Trigger |
|---|---|
| Groups, indoor/outdoor averages, solar/grid power | cached measurement update, relevant setting change |
| Daily energy summaries | local interval, visible popup poQchugh |
| Prometheus | cached snapshot; scrape API request Hutlh |
| Inactive FRITZ!/Tasmota devices | missingtaHvIS local cycle max 60 s |
| Hue/Blink/Netatmo failures | configured interval |
| Current weather failure | 60 s retry schedule; API refresh gate respect |
| Manual device/current weather refresh | normal interval bypass |
| Forecast | on demand; expandedtaHvIS periodic |
