use reqwest::Client;

use std::time::Duration;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeatherData {
    pub icon_code: String,
    pub description: String,
    pub temperature_c: f64,
    pub feels_like_c: f64,
    pub humidity_percent: u8,
    pub pressure_hpa: u32,
    pub wind_speed_mps: f64,
    pub wind_direction_degrees: Option<u16>,
    pub cloudiness_percent: u8,
    pub visibility_m: u32,
    pub sunrise_unix: i64,
    pub sunset_unix: i64,
    pub location_name: String,
    /// Outdoor pollution from OpenWeatherMap, not a Netatmo/CO₂ sensor.
    pub air_pollution: Option<AirPollutionData>,
}

/// Ambient air pollutants supplied by OpenWeatherMap's Air Pollution API.
/// AQI is the provider's 1–5 scale; concentrations are in µg/m³, never ppm.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AirPollutionData {
    pub aqi: u8,
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
    pub no2: Option<f64>,
    pub o3: Option<f64>,
}

impl AirPollutionData {
    pub fn quality_label(&self) -> &'static str {
        match self.aqi {
            1 => "Good",
            2 => "Fair",
            3 => "Moderate",
            4 => "Poor",
            5 => "Very poor",
            _ => "Unavailable",
        }
    }
}

fn air_pollution_component(value: &serde_json::Value, key: &str) -> Option<f64> {
    value[key].as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

/// Ignore old or malformed pollution samples instead of displaying stale
/// pollution beside a fresh weather reading.
fn parse_air_pollution(payload: &serde_json::Value, now_unix: i64) -> Option<AirPollutionData> {
    let reading = payload["list"].as_array()?.first()?;
    let timestamp = reading["dt"].as_i64()?;
    if timestamp > now_unix.saturating_add(600) || now_unix.saturating_sub(timestamp) > 3 * 60 * 60
    {
        return None;
    }
    let aqi = reading["main"]["aqi"].as_u64()?;
    if !(1..=5).contains(&aqi) {
        return None;
    }
    let components = &reading["components"];
    let result = AirPollutionData {
        aqi: aqi as u8,
        pm2_5: air_pollution_component(components, "pm2_5"),
        pm10: air_pollution_component(components, "pm10"),
        no2: air_pollution_component(components, "no2"),
        o3: air_pollution_component(components, "o3"),
    };
    // The index alone is still a valid measurement when pollutants are absent.
    Some(result)
}

/// Pollution and the weather conditions are independent: missing entitlement,
/// network failures or invalid responses must not make weather unavailable.
async fn fetch_air_pollution(
    client: &Client,
    api_key: &str,
    latitude: f64,
    longitude: f64,
) -> Option<AirPollutionData> {
    if !latitude.is_finite()
        || !longitude.is_finite()
        || !(-90.0..=90.0).contains(&latitude)
        || !(-180.0..=180.0).contains(&longitude)
    {
        return None;
    }
    let response = client
        .get("https://api.openweathermap.org/data/2.5/air_pollution")
        .query(&[
            ("lat", latitude.to_string()),
            ("lon", longitude.to_string()),
            ("appid", api_key.to_string()),
        ])
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let payload: serde_json::Value = response.json().await.ok()?;
    parse_air_pollution(&payload, chrono::Utc::now().timestamp())
}

impl WeatherData {
    pub fn icon_name(&self) -> &'static str {
        match self.icon_code.as_str() {
            "01n" => "weather-clear-night-symbolic",
            "02n" => "weather-few-clouds-night-symbolic",
            "01d" => "weather-clear-symbolic",
            "02d" => "weather-few-clouds-symbolic",
            "03d" | "03n" | "04d" | "04n" => "weather-overcast-symbolic",
            "09d" | "09n" | "10d" | "10n" => "weather-showers-symbolic",
            "11d" | "11n" => "weather-storm-symbolic",
            "13d" | "13n" => "weather-snow-symbolic",
            "50d" | "50n" => "weather-fog-symbolic",
            _ => "weather-clear-symbolic",
        }
    }
}

/// Convert a meteorological wind bearing into an eight-point compass label.
/// Labels use the east abbreviation "O" (Oost/Ost).
pub fn wind_direction_compass(degrees: Option<u16>) -> Option<&'static str> {
    const DIRECTIONS: [&str; 8] = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];
    degrees.map(|bearing| {
        let sector = match bearing % 360 {
            0..=22 | 338..=359 => 0,
            23..=67 => 1,
            68..=112 => 2,
            113..=157 => 3,
            158..=202 => 4,
            203..=247 => 5,
            248..=292 => 6,
            _ => 7,
        };
        DIRECTIONS[sector]
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherForecast {
    pub days: Vec<WeatherForecastDay>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherForecastDay {
    pub date: String,
    pub weather_code: u8,
    pub description: String,
    pub min_temperature_c: f64,
    pub max_temperature_c: f64,
    pub precipitation_probability_percent: Option<u8>,
    pub wind_speed_kmh: Option<f64>,
    /// Daily liquid precipitation in millimeters, when supplied by Open-Meteo.
    pub rain_mm: Option<f64>,
    /// Daily snowfall depth in centimeters, when supplied by Open-Meteo.
    pub snowfall_cm: Option<f64>,
}

impl WeatherForecastDay {
    pub fn icon_name(&self) -> &'static str {
        match self.weather_code {
            0 => "weather-clear-symbolic",
            1 | 2 => "weather-few-clouds-symbolic",
            3 => "weather-overcast-symbolic",
            45 | 48 => "weather-fog-symbolic",
            51..=57 | 61..=67 | 80..=82 => "weather-showers-symbolic",
            71..=77 | 85..=86 => "weather-snow-symbolic",
            95 | 96 | 99 => "weather-storm-symbolic",
            _ => "weather-overcast-symbolic",
        }
    }
}

fn weather_code_description(code: u8) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 => "Light drizzle",
        53 => "Drizzle",
        55..=57 => "Dense drizzle",
        61 => "Light rain",
        63 => "Rain",
        65..=67 => "Heavy rain",
        71 => "Light snow",
        73 => "Snow",
        75 | 77 => "Heavy snow",
        80 => "Rain showers",
        81 | 82 => "Heavy showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Variable conditions",
    }
}

fn ensure_successful_response(
    response: reqwest::Response,
    error_context: &str,
) -> Result<reqwest::Response, String> {
    let status = response.status();
    if status.is_success() {
        Ok(response)
    } else {
        Err(format!("{error_context} returned HTTP {status}"))
    }
}

pub async fn fetch_weather_forecast(
    location: String,
    requested_days: u8,
) -> Result<WeatherForecast, String> {
    let _refresh_guard = crate::refresh_gate::FORECAST.enter_cloud(Duration::from_secs(10), false).await;
    let location = location.trim();
    if location.is_empty() {
        return Err("Weather location is empty".into());
    }
    let forecast_days: u8 = if requested_days == 14 { 14 } else { 7 };
    let client = Client::builder()
        .user_agent("COSMIC-SmartEnergy-Monitor/0.2.6")
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| format!("Forecast client error: {error}"))?;

    let (latitude, longitude) = if let Some(coordinates) = parse_coordinates(location) {
        coordinates
    } else {
        let response = client
            .get("https://geocoding-api.open-meteo.com/v1/search")
            .query(&[
                ("name", location),
                ("count", "1"),
                ("language", "en"),
                ("format", "json"),
            ])
            .send()
            .await
            .map_err(|error| format!("Location lookup failed: {error}"))?;
        let response = ensure_successful_response(response, "Location lookup")?;
        let payload: serde_json::Value = response
            .json()
            .await
            .map_err(|error| format!("Invalid location response: {error}"))?;
        let result = payload["results"]
            .as_array()
            .and_then(|results| results.first())
            .ok_or_else(|| format!("Could not find weather location '{location}'"))?;
        (
            result["latitude"]
                .as_f64()
                .ok_or("Location has no latitude")?,
            result["longitude"]
                .as_f64()
                .ok_or("Location has no longitude")?,
        )
    };

    let response = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", latitude.to_string()),
            ("longitude", longitude.to_string()),
            (
                "daily",
                "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,wind_speed_10m_max,rain_sum,snowfall_sum".to_string(),
            ),
            ("forecast_days", forecast_days.to_string()),
            ("timezone", "auto".to_string()),
        ])
        .send()
        .await
        .map_err(|error| format!("{forecast_days}-day forecast request failed: {error}"))?;
    let response = ensure_successful_response(response, "Forecast provider")?;
    let payload: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("Invalid forecast response: {error}"))?;
    let daily = &payload["daily"];
    let dates = daily["time"].as_array().ok_or("Forecast has no dates")?;
    let codes = daily["weather_code"]
        .as_array()
        .ok_or("Forecast has no weather codes")?;
    let minimums = daily["temperature_2m_min"]
        .as_array()
        .ok_or("Forecast has no minimum temperatures")?;
    let maximums = daily["temperature_2m_max"]
        .as_array()
        .ok_or("Forecast has no maximum temperatures")?;
    let precipitation = daily["precipitation_probability_max"].as_array();
    let wind = daily["wind_speed_10m_max"].as_array();
    let rain = daily["rain_sum"].as_array();
    let snow = daily["snowfall_sum"].as_array();
    let mut days = Vec::with_capacity(usize::from(forecast_days));
    for index in 0..dates.len().min(usize::from(forecast_days)) {
        let date = dates[index].as_str().ok_or("Invalid forecast date")?;
        let code = codes[index]
            .as_u64()
            .ok_or("Invalid forecast weather code")?
            .min(255) as u8;
        days.push(WeatherForecastDay {
            date: date.to_string(),
            weather_code: code,
            description: weather_code_description(code).to_string(),
            min_temperature_c: minimums[index]
                .as_f64()
                .ok_or("Invalid minimum temperature")?,
            max_temperature_c: maximums[index]
                .as_f64()
                .ok_or("Invalid maximum temperature")?,
            precipitation_probability_percent: precipitation
                .and_then(|values| values.get(index))
                .and_then(serde_json::Value::as_u64)
                .map(|value| value.min(100) as u8),
            wind_speed_kmh: wind
                .and_then(|values| values.get(index))
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite() && *value >= 0.0),
            rain_mm: rain.and_then(|values| values.get(index))
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite() && *value >= 0.0),
            snowfall_cm: snow.and_then(|values| values.get(index))
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite() && *value >= 0.0),
        });
    }
    if days.is_empty() {
        return Err("Forecast provider returned no forecast days".into());
    }
    Ok(WeatherForecast { days })
}

pub async fn fetch_weather(api_key: String, location: String, manual: bool) -> Result<WeatherData, String> {
    let _refresh_guard = crate::refresh_gate::WEATHER.enter_cloud(Duration::from_secs(300), manual).await;
    if api_key.trim().is_empty() {
        return Err("OpenWeatherMap API key is empty".into());
    }
    let location = location.trim();
    if location.is_empty() {
        return Err("Weather location is empty".into());
    }

    let client = Client::builder()
        .user_agent("COSMIC-SmartEnergy-Monitor/3.0 (+https://github.com/gpkvt/cosmic-ext-fritzsmart-monitor-applet)")
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| format!("Weather client error: {error}"))?;
    let mut request = client
        .get("https://api.openweathermap.org/data/2.5/weather")
        .query(&[("appid", api_key.as_str()), ("units", "metric")]);
    if let Some((latitude, longitude)) = parse_coordinates(location) {
        request = request.query(&[
            ("lat", latitude.to_string()),
            ("lon", longitude.to_string()),
        ]);
    } else {
        request = request.query(&[("q", location.to_string())]);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("OpenWeatherMap request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("OpenWeatherMap returned HTTP {status}"));
    }
    let payload: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("Invalid OpenWeatherMap response: {error}"))?;
    let icon_code = payload["weather"][0]["icon"]
        .as_str()
        .ok_or_else(|| "OpenWeatherMap response has no weather icon".to_string())?;
    let description = payload["weather"][0]["description"]
        .as_str()
        .unwrap_or("Current conditions")
        .to_string();
    let main = &payload["main"];
    let temperature_c = main["temp"]
        .as_f64()
        .ok_or_else(|| "OpenWeatherMap response has no temperature".to_string())?;
    let feels_like_c = main["feels_like"].as_f64().unwrap_or(temperature_c);
    let humidity_percent = main["humidity"].as_u64().unwrap_or(0).min(100) as u8;
    let pressure_hpa = main["pressure"].as_u64().unwrap_or(0) as u32;
    let wind_speed_mps = payload["wind"]["speed"].as_f64().unwrap_or(0.0);
    let wind_direction_degrees = payload["wind"]["deg"]
        .as_u64()
        .map(|value| (value % 360) as u16);
    let cloudiness_percent = payload["clouds"]["all"].as_u64().unwrap_or(0).min(100) as u8;
    let visibility_m = payload["visibility"].as_u64().unwrap_or(0) as u32;
    let sunrise_unix = payload["sys"]["sunrise"].as_i64().unwrap_or(0);
    let sunset_unix = payload["sys"]["sunset"].as_i64().unwrap_or(0);
    let location_name = payload["name"].as_str().unwrap_or(location).to_string();
    // Fetch actual outdoor pollutants independently from the conditions;
    // Netatmo's outdoor AQI in its app comes from a third-party provider and
    // is not a measurement exposed by the Weather Station read_station API.
    let coordinates = payload["coord"]["lat"]
        .as_f64()
        .zip(payload["coord"]["lon"].as_f64());
    let fetch_pollution = async {
        let (latitude, longitude) = coordinates?;
        fetch_air_pollution(&client, &api_key, latitude, longitude).await
    };
    let air_pollution = fetch_pollution.await;
    Ok(WeatherData {
        icon_code: icon_code.to_string(),
        description,
        temperature_c,
        feels_like_c,
        humidity_percent,
        pressure_hpa,
        wind_speed_mps,
        wind_direction_degrees,
        cloudiness_percent,
        visibility_m,
        sunrise_unix,
        sunset_unix,
        location_name,
        air_pollution,
    })
}

fn parse_coordinates(location: &str) -> Option<(f64, f64)> {
    let (latitude, longitude) = location.split_once(',')?;
    let latitude = latitude.trim().parse::<f64>().ok()?;
    let longitude = longitude.trim().parse::<f64>().ok()?;
    if !latitude.is_finite()
        || !longitude.is_finite()
        || !(-90.0..=90.0).contains(&latitude)
        || !(-180.0..=180.0).contains(&longitude)
    {
        return None;
    }
    Some((latitude, longitude))
}
