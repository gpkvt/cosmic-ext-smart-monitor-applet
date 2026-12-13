# Weather and sensors

## Outdoor air pollution

The Weather section also shows outdoor air quality data from OpenWeatherMap where the configured weather location supports it: AQI on OpenWeatherMap's 1–5 scale, plus PM2.5, PM10, NO₂ and O₃ in µg/m³. These are location-based air pollution estimates, **not** measurements from Netatmo's hardware and **not** CO₂ concentrations in ppm. Netatmo's app obtains its outdoor AQI from a separate third-party provider; that data is not available through the station's `read_station` sensor API. If the air pollution service is unavailable, regular weather continues to work.

## Additional Netatmo readings

Under **Settings → Weather**, enable **Show additional Netatmo weather readings** to add CO₂-based air quality (Good / Moderate / Elevated / Very high, with measured ppm), sound level (dB), and rainfall (mm) to the Weather details, each labeled with its Netatmo module. It is off by default; only visible, reachable modules contribute, and humidity, wind and pressure are not duplicated from OpenWeatherMap.

## Outdoor temperature source

In **Settings → Devices**, enable **Outdoor temperature source** on a Netatmo outdoor module (NAModule1) or a supported FRITZ!Box temperature device. Only one source can be active. The selected live value replaces the OpenWeatherMap temperature in the Weather heading. If the source becomes unavailable, the OpenWeatherMap reading is used instead.
