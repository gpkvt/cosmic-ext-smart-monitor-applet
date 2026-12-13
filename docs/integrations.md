# Supported integrations

| Integration | What it provides | Connection |
| --- | --- | --- |
| **FRITZ!Box Smart Home** | Device state, power/energy and temperature where supported; switching for compatible devices | Local FRITZ!Box API |
| **Tasmota** | Power readings and supported switching; mDNS discovery and targeted LAN scanning | Local HTTP |
| **Philips Hue Bridge** | Light switching; motion detection switching; compatible sensor temperature, illuminance and motion | Local CLIP v2 API |
| **Netatmo Weather Stations** | Read-only station/module readings and sensor readings; no power data | Netatmo cloud HTTPS API, OAuth `read_station` |
| **OpenWeatherMap** | Conditions, outdoor pollutant concentrations and 1–5 air pollution index, plus forecast | Internet API key |

Actual measurements depend on each device and its firmware/API. Hue scenes, dimming, rooms and groups are not implemented. The Netatmo integration is limited to Weather Stations and their supported modules, not thermostats, cameras or other Netatmo product families.
