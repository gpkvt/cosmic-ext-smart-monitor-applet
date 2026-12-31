use super::super::{AppModel, Message, SliderTarget, format_countdown, format_duration_minutes, dashboard_item_label, is_newer_version, is_current_or_newer_version};
use super::super::widgets::{keyboard_slider, anchored_settings_slider, LOCAL_REFRESH_ANCHORS, CLOUD_REFRESH_ANCHORS, RETENTION_ANCHORS, quick_slider_anchor_labels, surface_card, temperature_alert_controls, hue_settings_card, device_settings_header, settings_section_header, settings_connection_heading, icon_action_button, error_notice, diagnostic_section_heading, diagnostic_status_row, diagnostic_info_row, action_button};
use super::super::environment::{format_temperature, panel_sensor_is_selected, panel_sensor_value};
use super::super::device_list::{device_order_position, hue_device_id, hue_device_is_visible, SettingsDeviceEntry};
use super::super::panel_layout::{panel_order_group_leader, panel_order_move_available, panel_item_label, panel_item_is_enabled};
use super::super::lifecycle::inactive_saved_device_ids;
use crate::device::DeviceId;
use crate::energy::has_input_device;
use cosmic::widget;
use super::scroll::SectionColumn;

impl AppModel {
    fn home_assistant_entity_mapping<'a>(&'a self, label: &'static str, field: &'static str, current: &'a str) -> cosmic::Element<'a, Message> {
        let column = widget::Column::new().spacing(cosmic::theme::spacing().space_xxs)
            .push(widget::text::body(crate::i18n::tr(&self.settings.language, label)));
        if self.home_assistant_entities.is_empty() {
            column.push(widget::text_input("sensor.example", current)
                .on_input(move |value| Message::HomeAssistantEntityChanged(field, value))).into()
        } else {
            let mut options = vec![crate::i18n::tr(&self.settings.language, "Not set").to_owned()];
            options.extend(self.home_assistant_entities.iter()
                .map(|entity| format!("{} ({})", entity.name, entity.entity_id)));
            let selected = self.home_assistant_entities.iter()
                .position(|entity| entity.entity_id == current).map(|index| index + 1).unwrap_or(0);
            let entities = self.home_assistant_entities.clone();
            column.push(widget::dropdown::dropdown(options, Some(selected), move |index| {
                let entity_id = index.checked_sub(1)
                    .and_then(|index| entities.get(index))
                    .map(|entity| entity.entity_id.clone())
                    .unwrap_or_default();
                Message::HomeAssistantEntityChanged(field, entity_id)
            })).into()
        }
    }


    fn temperature_location_button(&self, id: &str) -> cosmic::Element<'static, Message> {
        let outdoor = self.settings.temperature_device_is_outdoor(id);
        let labels = ["Indoor", "Outdoor"].map(|label| crate::i18n::tr(&self.settings.language, label).to_owned()).to_vec();
        let id = crate::fritz::canonical_device_key(id);
        widget::settings::item(
            crate::i18n::tr(&self.settings.language, "Location"),
            widget::dropdown::dropdown(labels, Some(usize::from(outdoor)), move |index| Message::SetTemperatureDeviceOutdoor(id.clone(), index == 1))
                .width(cosmic::iced::Length::Fixed(116.0)),
        ).into()
    }

    pub(super) fn settings_content(&self) -> cosmic::Element<'_, Message> {
        let has_input_device = has_input_device(&self.settings);
        let spacing = cosmic::theme::spacing();
        let mut content = SectionColumn::default();

        if !self.settings.setup_completed {
            const SETUP_STEPS: u8 = 12;
            let step_title = match self.setup_step {
                0 => "Welcome",
                1 => "Connect your FRITZ!Box",
                2 => "Choose your devices",
                3 => "Tasmota devices",
                4 => "Kasa devices",
                5 => "Philips Hue Bridge",
                6 => "Netatmo Weather Stations",
                7 => "Blink (experimental)",
                8 => "Generic HTTP(S) JSON device",
                9 => "Home Assistant",
                10 => "MQTT sensor integration",
                11 => "Optional weather",
                _ => "You're ready to go",
            };
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            content = content
                .push(widget::text::title2(tr(step_title)))
                .push(widget::text::caption(format!(
                    "{} / {}",
                    self.setup_step.min(SETUP_STEPS - 1) + 1,
                    SETUP_STEPS
                )))
                .push(widget::divider::horizontal::default());
            match self.setup_step {
                0 => {
                    content = content
                        .push(widget::text::body(tr("Let's get your power monitor connected.")))
                        .push(widget::text::caption(tr("This setup guides you through every supported device integration. Configure only the sources you use; skip any step and change everything later in Settings.")));
                }
                1 => {
                    content = content
                        .push(widget::settings::item(tr("FRITZ!Box"), widget::toggler(self.settings.fritz_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::FritzEnabledChanged)))
                        .push(widget::text::body(tr("FRITZ!Box address")))
                        .push(widget::text_input(tr("http://fritz.box or https://fritz.box"), &self.settings.url).on_input(Message::UrlChanged))
                        .push(widget::text::body(tr("Username")))
                        .push(widget::text_input(tr("Username"), &self.settings.username).on_input(Message::UsernameChanged))
                        .push(widget::text::body(tr("Password")))
                        .push(widget::secure_input(tr("Password"), &self.settings.password, None, true).on_input(Message::PasswordChanged))
                        .push(widget::text::caption(tr("Use the FRITZ!Box user credentials that have permission to access smart-home devices.")));
                }
                2 => {
                    content = content
                        .push(widget::text::caption(tr("Discover compatible FRITZ! smart-home devices, then select the devices to monitor.")))
                        .push(action_button("view-refresh-symbolic", tr("Discover devices"), Message::DiscoverDevices));
                    if self.devices_loading {
                        content = content.push(widget::text::caption(tr("Searching your FRITZ!Box…")));
                    } else if let Some(error) = &self.error {
                        content = content.push(error_notice(tr("FRITZ!Box connection"), error));
                    }
                    for device in &self.settings.known_devices {
                        let selected = self.settings.ains.iter().any(|ain| {
                            crate::fritz::normalize_ain_for_selection(ain)
                                == crate::fritz::normalize_ain_for_selection(&device.ain)
                        });
                        let ain = device.ain.clone();
                        content = content.push(
                            widget::checkbox(selected)
                                .label(device.name.clone())
                                .on_toggle(move |checked| Message::ToggleDevice(ain.clone(), checked)),
                        );
                    }
                    if self.devices_loaded && self.settings.known_devices.is_empty() {
                        content = content.push(widget::text::caption(tr("No compatible devices were found. You can continue and retry later in Settings → Devices.")));
                    }
                }
                3 => {
                    content = content
                        .push(widget::settings::item(tr("Tasmota devices"), widget::toggler(self.settings.tasmota_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::TasmotaEnabledChanged)))
                        .push(widget::text::caption(tr("Tasmota devices are discovered automatically on the local network. Credentials are shared by all devices and are independent of your FRITZ!Box login.")))
                        .push(widget::text::body(tr("Tasmota username")))
                        .push(widget::text_input(tr("Tasmota username"), &self.settings.tasmota_username).on_input(Message::TasmotaUsernameChanged))
                        .push(widget::text::body(tr("Tasmota password")))
                        .push(widget::secure_input(tr("Tasmota password"), &self.settings.tasmota_password, None, true).on_input(Message::TasmotaPasswordChanged));
                }
                4 => {
                    content = content
                        .push(widget::settings::item(tr("Kasa"), widget::toggler(self.settings.kasa_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::KasaEnabledChanged)))
                        .push(widget::text::caption(tr("Kasa devices are discovered automatically on the local network. Uses local network access; no TP-Link account is required.")));
                }
                5 => {
                    content = content
                        .push(widget::settings::item(tr("Philips Hue Bridge"), widget::toggler(self.settings.hue_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::HueEnabledChanged)))
                        .push(widget::text::caption(tr("Local Hue Bridge (CLIP v2). Hue lights provide on/off state, not measured W or temperature.")))
                        .push(widget::text::body(tr("Bridge IP address")))
                        .push(widget::text_input("192.168.1.2", &self.settings.hue_bridge_ip).on_input(Message::HueBridgeIpChanged))
                        .push(widget::button::text(if self.hue_discovering { tr("Searching for Hue Bridges…") } else { tr("Find Hue Bridge automatically") }).on_press(Message::DiscoverHueBridges));
                    if let Some(note) = &self.hue_discovery_note {
                        content = content.push(widget::text::caption(note.clone()));
                    }
                    for ip in &self.hue_bridges {
                        if ip != &self.settings.hue_bridge_ip {
                            content = content.push(widget::button::text(format!("{} · {ip}", tr("Use Hue Bridge"))).on_press(Message::UseHueBridge(ip.clone())));
                        }
                    }
                    content = content
                        .push(widget::text::body(tr("Hue application key")))
                        .push(widget::secure_input(tr("Hue application key"), &self.settings.hue_application_key, None, true).on_input(Message::HueApplicationKeyChanged))
                        .push(widget::button::text(if self.hue_pairing { tr("Pairing…") } else { tr("Pair Hue Bridge") }).on_press(Message::PairHueBridge));
                }
                6 => {
                    content = content
                        .push(widget::settings::item(tr("Netatmo Weather Stations"), widget::toggler(self.settings.netatmo_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::NetatmoEnabledChanged)))
                        .push(widget::text::caption(tr("Read-only Netatmo cloud API. Create an application and generate a refresh token with read_station scope at dev.netatmo.com. These credentials are saved locally (owner-only); readings are refreshed every five minutes.")))
                        .push(widget::text::body(tr("Netatmo application client ID")))
                        .push(widget::text_input(tr("Client ID"), &self.settings.netatmo_client_id).on_input(Message::NetatmoClientIdChanged))
                        .push(widget::text::body(tr("Netatmo client secret")))
                        .push(widget::secure_input(tr("Client secret"), &self.settings.netatmo_client_secret, None, true).on_input(Message::NetatmoClientSecretChanged))
                        .push(widget::text::body(tr("Netatmo OAuth refresh token (read_station)")))
                        .push(widget::secure_input(tr("Refresh token"), &self.settings.netatmo_refresh_token, None, true).on_input(Message::NetatmoRefreshTokenChanged))
                        .push(widget::button::text(if self.netatmo_loading { tr("Loading Netatmo stations…") } else { tr("Connect / Refresh Netatmo") }).on_press(Message::RefreshNetatmo));
                    if let Some(error) = &self.netatmo_error {
                        content = content.push(error_notice(tr("Netatmo Weather Stations"), error));
                    }
                }
                7 => {
                    content = content
                        .push(widget::settings::item(tr("Enable Blink"), widget::toggler(self.settings.blink_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::BlinkEnabledChanged)))
                        .push(widget::text::caption(tr("Run the Blink login helper once before enabling this cloud integration. See the integrations handbook.")))
                        .push(widget::button::text(if self.blink_loading { tr("Loading Blink devices…") } else { tr("Connect / Refresh Blink") }).on_press(Message::RefreshBlink));
                    if let Some(error) = &self.blink_error {
                        content = content.push(error_notice(tr("Blink connection failed"), error));
                    }
                }
                8 => {
                    content = content
                        .push(widget::settings::item(tr("Enable generic HTTP device"), widget::toggler(self.settings.generic_http_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::GenericHttpSourceEnabledChanged)))
                        .push(widget::text::caption(tr("Configure any number of read-only HTTP(S) JSON sensors. Each device has independent JSON Pointer mappings.")))
                        .push(widget::button::text(tr("Add HTTP device")).on_press(Message::GenericHttpDeviceAdded));
                    for device in &self.settings.generic_http_devices {
                        let id = device.id.clone();
                        content = content
                            .push(widget::text::body(if device.name.trim().is_empty() { tr("HTTP device") } else { device.name.as_str() }))
                            .push(widget::text_input(tr("Device name"), &device.name).on_input({ let id = id.clone(); move |value| Message::GenericHttpDeviceFieldChanged(id.clone(), "name", value) }))
                            .push(widget::text_input("http://esp32.local/data", &device.url).on_input({ let id = id.clone(); move |value| Message::GenericHttpDeviceFieldChanged(id.clone(), "url", value) }))
                            .push(widget::text::caption(tr("Map JSON fields using JSON Pointer paths (RFC 6901), for example /sensor/temperature. Leave unused fields empty.")));
                        for (label, field, value, placeholder) in [
                            (tr("Power (W)"), "power", device.power_path.as_str(), "/power"),
                            (tr("Temperature (°C)"), "temperature", device.temperature_path.as_str(), "/temperature"),
                            (tr("Humidity (%)"), "humidity", device.humidity_path.as_str(), "/humidity"),
                            (tr("CO₂ (ppm)"), "co2", device.co2_path.as_str(), "/co2"),
                            (tr("Pressure (hPa)"), "pressure", device.pressure_path.as_str(), "/pressure"),
                            (tr("Noise (dB)"), "noise", device.noise_path.as_str(), "/noise"),
                            (tr("Illuminance (lx)"), "illuminance", device.illuminance_path.as_str(), "/illuminance"),
                        ] {
                            content = content.push(widget::text::body(label)).push(widget::text_input(placeholder, value).on_input({
                                let id = id.clone();
                                move |value| Message::GenericHttpDeviceFieldChanged(id.clone(), field, value)
                            }));
                        }
                        content = content
                            .push(widget::button::text(tr("Test JSON mapping")).on_press(Message::TestGenericHttpDevice(id.clone())))
                            .push(widget::button::text(tr("Remove device")).on_press(Message::GenericHttpDeviceRemoved(id)));
                    }
                    if let Some(result) = &self.generic_http_test {
                        let detail = match result {
                            Ok(reading) => format!("{} · {}", reading.name, tr("Mapping test succeeded")),
                            Err(error) => format!("{}: {error}", tr("Mapping test failed")),
                        };
                        content = content.push(widget::text::caption(detail));
                    }
                }
                9 => {
                    content = content
                        .push(widget::settings::item(tr("Enable Home Assistant"), widget::toggler(self.settings.home_assistant_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::HomeAssistantEnabledChanged)))
                        .push(widget::text::body(tr("Home Assistant URL")))
                        .push(widget::text_input("http://homeassistant.local:8123", &self.settings.home_assistant_url).on_input(Message::HomeAssistantUrlChanged))
                        .push(widget::text::body(tr("Long-lived access token")))
                        .push(widget::secure_input(tr("Long-lived access token"), &self.settings.home_assistant_token, None, true).on_input(Message::HomeAssistantTokenChanged))
                        .push(widget::button::text(if self.home_assistant_entities_loading { tr("Fetching Home Assistant entities…") } else { tr("Fetch Home Assistant entities") }).on_press(Message::FetchHomeAssistantEntities));
                    for (label, field, current) in [
                        ("Power entity (W / kW)", "power", self.settings.home_assistant_power_entity.as_str()),
                        ("Temperature entity", "temperature", self.settings.home_assistant_temperature_entity.as_str()),
                        ("Humidity entity", "humidity", self.settings.home_assistant_humidity_entity.as_str()),
                        ("CO₂ entity", "co2", self.settings.home_assistant_co2_entity.as_str()),
                        ("Pressure entity", "pressure", self.settings.home_assistant_pressure_entity.as_str()),
                        ("Noise entity", "noise", self.settings.home_assistant_noise_entity.as_str()),
                        ("Illuminance entity", "illuminance", self.settings.home_assistant_illuminance_entity.as_str()),
                    ] {
                        content = content.push(self.home_assistant_entity_mapping(label, field, current));
                    }
                    content = content.push(widget::button::text(tr("Test Home Assistant connection")).on_press(Message::TestHomeAssistant));
                    if let Some(Ok(reading)) = &self.home_assistant_test {
                        content = content.push(widget::text::caption(format!("{} · {}", reading.name, tr("Connected"))));
                    } else if let Some(Err(error)) = &self.home_assistant_test {
                        content = content.push(error_notice(tr("Home Assistant"), error));
                    }
                    if let Some(error) = &self.home_assistant_entities_error {
                        content = content.push(error_notice(tr("Home Assistant entity fetch failed"), error));
                    }
                }
                10 => {
                    content = content
                        .push(widget::settings::item(tr("Enable MQTT sensor integration"), widget::toggler(self.settings.mqtt_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::MqttEnabledChanged)))
                        .push(widget::text::body(tr("MQTT broker URL")))
                        .push(widget::text_input("mqtt://broker.local:1883 or mqtts://broker.local:8883", &self.settings.mqtt_broker_url).on_input(Message::MqttBrokerUrlChanged))
                        .push(widget::text::body(tr("MQTT username")))
                        .push(widget::text_input(tr("Optional username"), &self.settings.mqtt_username).on_input(Message::MqttUsernameChanged))
                        .push(widget::text::body(tr("MQTT password")))
                        .push(widget::secure_input(tr("Optional password"), &self.settings.mqtt_password, None, true).on_input(Message::MqttPasswordChanged))
                        .push(widget::text::body(tr("Device name")))
                        .push(widget::text_input(tr("MQTT sensors"), &self.settings.mqtt_name).on_input(Message::MqttNameChanged))
                        .push(widget::text::caption(tr("Enter one exact topic per measurement. Payloads must be numeric and use the units shown. Retained MQTT messages are recommended so values are available immediately after connecting.")));
                    for (label, field, current, placeholder) in [
                        (tr("Power topic (W)"), "power", self.settings.mqtt_power_topic.as_str(), "home/power"),
                        (tr("Temperature topic (°C)"), "temperature", self.settings.mqtt_temperature_topic.as_str(), "home/temperature"),
                        (tr("Humidity topic (%)"), "humidity", self.settings.mqtt_humidity_topic.as_str(), "home/humidity"),
                        (tr("CO₂ topic (ppm)"), "co2", self.settings.mqtt_co2_topic.as_str(), "home/co2"),
                        (tr("Pressure topic (hPa)"), "pressure", self.settings.mqtt_pressure_topic.as_str(), "home/pressure"),
                        (tr("Noise topic (dB)"), "noise", self.settings.mqtt_noise_topic.as_str(), "home/noise"),
                        (tr("Illuminance topic (lx)"), "illuminance", self.settings.mqtt_illuminance_topic.as_str(), "home/illuminance"),
                    ] {
                        content = content.push(widget::text::body(label)).push(widget::text_input(placeholder, current).on_input(move |value| Message::MqttTopicChanged(field, value)));
                    }
                    content = content.push(widget::button::text(tr("Test MQTT connection")).on_press(Message::TestMqttConnection));
                    if let Some(result) = &self.mqtt_test {
                        let detail = match result {
                            Ok(host) => format!("{}: {host}", tr("Connected to MQTT broker")),
                            Err(error) => format!("{}: {error}", tr("MQTT connection test failed")),
                        };
                        content = content.push(widget::text::caption(detail));
                    }
                }
                11 => {
                    content = content
                        .push(widget::settings::item(tr("Show weather"), widget::toggler(self.settings.weather_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::WeatherEnabledChanged)))
                        .push(widget::text::body(tr("OpenWeatherMap API key")))
                        .push(widget::secure_input(tr("API key"), &self.settings.openweathermap_api_key, None, true).on_input(Message::OpenWeatherMapApiKeyChanged))
                        .push(widget::text::body(tr("Location (city or latitude,longitude)")))
                        .push(widget::text_input(tr("e.g. Amsterdam or 52.37,4.90"), &self.settings.weather_location).on_input(Message::WeatherLocationChanged))
                        .push(widget::text::caption(tr("Weather is independent of device monitoring. You can skip this and configure it later.")));
                }
                _ => {
                    content = content
                        .push(widget::text::body(tr("Setup is complete. Your choices are saved automatically.")))
                        .push(widget::text::caption(format!("{} {}", self.settings.ains.len(), tr("devices selected"))))
                        .push(widget::text::caption(format!("{}: {}", tr("Enabled integrations"), [
                            ("FRITZ!Box", self.settings.fritz_enabled),
                            ("Tasmota", self.settings.tasmota_enabled),
                            ("Kasa", self.settings.kasa_enabled),
                            ("Hue", self.settings.hue_enabled),
                            ("Netatmo", self.settings.netatmo_enabled),
                            ("Blink", self.settings.blink_enabled),
                            ("HTTP", self.settings.generic_http_enabled),
                            ("Home Assistant", self.settings.home_assistant_enabled),
                            ("MQTT", self.settings.mqtt_enabled),
                        ].into_iter().filter_map(|(name, enabled)| enabled.then_some(name)).collect::<Vec<_>>().join(", "))));
                }
            }
            content = content.push(widget::divider::horizontal::default());
            let mut actions = widget::Row::new()
                .spacing(spacing.space_xs)
                .align_y(cosmic::iced::Alignment::Center);
            if self.setup_step > 0 {
                actions = actions.push(widget::button::text(tr("Back")).on_press(Message::SetupBack));
            }
            actions = actions.push(widget::Space::new().width(cosmic::iced::Length::Fill));
            if self.setup_step > 0 && self.setup_step < SETUP_STEPS {
                actions = actions.push(widget::button::text(tr("Skip")).on_press(Message::SetupNext));
            }
            if self.setup_step >= SETUP_STEPS {
                actions = actions.push(widget::button::suggested(tr("Finish")).on_press(Message::SetupFinish));
            } else {
                actions = actions.push(widget::button::suggested(tr("Continue")).on_press(Message::SetupNext));
            }
            content = content.push(actions);
        } else if !self.settings.settings_section.is_empty() {
            // The section title and back button are rendered in the sticky
            // header below; keep only the selected section's controls here.
        } else {
            // Settings landing page: group related controls into clear,
            // scannable categories instead of one undifferentiated list.
            for (category, sections) in [
                ("Interface", vec![("Language", "language")]),
                ("Display & updates", vec![("Panel", "panel"), ("Automatic refresh", "refresh"), ("Notifications", "notifications")]),
                ("Data sources", vec![("Connection", "connection"), ("Devices", "device"), ("Device relationships", "relationships"), ("Weather", "weather")]),
                ("Financial", vec![("Energy costs", "energy-costs"), ("Simulated battery", "battery")]),
                ("Layout", vec![("Dashboard layout", "menu-order"), ("Groups / Rooms", "temperatures")]),
                ("Support", vec![("Diagnostics", "diagnostics")]),
            ] {
                let mut category = widget::settings::section()
                    .title(crate::i18n::tr(&self.settings.language, category));
                for (title, section) in sections {
                    category = category.add(settings_section_header(title, section, &self.settings.language));
                }
                content = content.push(category);
            }
        }

        if self.settings.settings_section == "language" {
            let language_options = [
                ("System default", "system"),
                ("English", "en"),
                ("German", "de"),
            ];
            let language_labels: Vec<String> = language_options
                .iter()
                .map(|(label, _)| crate::i18n::tr(&self.settings.language, label).to_string())
                .collect();
            let selected_language = language_options
                .iter()
                .position(|(_, code)| *code == self.settings.language);
            content = content.push(widget::settings::section().add(
                widget::settings::item::builder(crate::i18n::tr(&self.settings.language, "Interface language"))
                    .description(crate::i18n::tr(&self.settings.language, "System follows your desktop language. Available languages: English and German."))
                    .control(widget::dropdown::dropdown(language_labels, selected_language,
                        move |index| Message::LanguageChanged(language_options[index].1.to_string())))
            ));
        }
        if self.settings.settings_section == "energy-costs" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            content = content.push(widget::settings::section().title(tr("Energy costs"))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Electricity price per kWh")))
                    .push(widget::text_input("0.30", &self.settings.energy_price_per_kwh)
                        .on_input(Message::EnergyPricePerKwhChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Currency symbol")))
                    .push(widget::text_input("€", &self.settings.energy_currency)
                        .on_input(Message::EnergyCurrencyChanged)))
                .add(widget::text::caption(tr("Set a flat price per kWh to estimate the cost of imported grid energy. Leave the price empty to disable calculations.")))
                .add(widget::text::caption(tr("Costs use measured grid import only; taxes, fixed fees and export compensation are not included."))));
        }
        if self.settings.settings_section == "battery" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            content = content.push(widget::settings::section().title(tr("Simulated battery"))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Battery capacity (kWh)")))
                    .push(widget::text_input("10", &self.settings.battery_capacity_kwh)
                        .on_input(Message::BatteryCapacityChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Maximum charge level (%)")))
                    .push(widget::text_input("100", self.settings.battery_max_charge_percent.to_string())
                        .on_input(Message::BatteryMaxChargeChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Maximum discharge depth (%)")))
                    .push(widget::text_input("70", self.settings.battery_max_discharge_percent.to_string())
                        .on_input(Message::BatteryMaxDischargeChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Estimated cycle life")))
                    .push(widget::text_input("6000", self.settings.battery_cycle_life.to_string())
                        .on_input(Message::BatteryCycleLifeChanged)))
                .add(widget::text::caption(tr("Leave capacity empty to disable simulation. Surplus charges the battery; it supplies deficits before grid import. A 70% discharge depth keeps a 30% reserve. Charge and discharge efficiency are each assumed to be 95%; health is estimated from throughput and cycle life."))));
        }

        if self.settings.settings_section == "panel" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            content = content.push(widget::settings::section()
                .title(tr("Appearance"))
                .add(widget::settings::item(tr("TEMPERATURE UNIT"),
                    widget::dropdown::dropdown(vec!["°C".to_owned(), "°F".to_owned()],
                        Some(usize::from(self.settings.temperature_unit == "F")),
                        |index| Message::TemperatureUnitChanged(if index == 1 { "F".into() } else { "C".into() }))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(format!("{}: {} pt", tr("Panel text size"), self.settings.panel_text_size)))
                    .push(keyboard_slider(widget::slider(10.0..=24.0, f32::from(self.settings.panel_text_size),
                        |value| Message::PanelTextSizeChanged(value.round() as u8))
                        .step(1.0_f32).breakpoints(&[10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0]), SliderTarget::PanelTextSize)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(format!("{}: {} px", tr("Panel item spacing"), self.settings.panel_item_spacing)))
                    .push(keyboard_slider(widget::slider(0.0..=16.0, f32::from(self.settings.panel_item_spacing),
                        |value| Message::PanelItemSpacingChanged(value.round() as u8))
                        .step(1.0_f32).breakpoints(&[0.0, 3.0, 4.0, 8.0, 12.0, 16.0]), SliderTarget::PanelItemSpacing)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(format!("{}: {}%", tr("Popup transparency"), self.settings.popup_transparency)))
                    .push(widget::slider(0.0..=100.0, f32::from(self.settings.popup_transparency),
                        |value| Message::PopupTransparencyChanged(value.round() as u8)).step(1.0_f32)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(format!("{}: {}", tr("Popup background blur"), if self.settings.popup_blur == 0 { tr("Off") } else { tr("On") })))
                    .push(widget::text::caption(tr("Wayland compositor controls blur strength; this slider only enables or disables the blur request.")))
                    .push(widget::slider(0.0..=10.0, f32::from(self.settings.popup_blur),
                        |value| Message::PopupBlurChanged(value.round() as u8)).step(1.0_f32)))
                .add(widget::settings::item::builder(tr("Multiline panel values"))
                    .description(tr("Stack related readings vertically instead of placing them on one line."))
                    .toggler(self.settings.panel_multiline, Message::PanelMultilineChanged))
                .add(widget::settings::item::builder(tr("Show panel refresh button"))
                    .description(tr("Display a separate refresh button beside the applet in the panel."))
                    .toggler(self.settings.panel_refresh_button, Message::PanelRefreshButtonChanged)));
            content = content
                .push(widget::text::title4(tr("Panel items")))
                .push(widget::text::caption(tr("Choose which readings appear in the panel and arrange their order. Changes are saved automatically.")));
            let visible_panel_order: Vec<_> = self
                .settings
                .panel_order
                .iter()
                .filter(|item| item.as_str() != "solar-power" || has_input_device)
                .collect();
            let visible_panel_order_ids: Vec<String> = visible_panel_order
                .iter()
                .map(|item| (*item).clone())
                .collect();
            for item in visible_panel_order {
                let id = match item.as_str() {
                    "power-consumption" => "power-consumption",
                    "solar-power" => "solar-power",
                    "internet-bandwidth" => "internet-bandwidth",
                    "temperature" => "temperature",
                    "humidity" => "humidity",
                    _ => continue,
                };
                let visible = panel_item_is_enabled(&self.settings, id);
                let show_order_controls = !self.settings.panel_multiline
                    || panel_order_group_leader(&visible_panel_order_ids, id, true);
                let mut controls = widget::Row::new()
                    .spacing(spacing.space_xs)
                    .width(cosmic::iced::Length::Shrink)
                    .align_y(cosmic::iced::Alignment::Center);
                for (up, icon, label) in [
                    (true, "go-up-symbolic", "Move up"),
                    (false, "go-down-symbolic", "Move down"),
                ] {
                    if show_order_controls && panel_order_move_available(
                        &self.settings.panel_order,
                        id,
                        up,
                        self.settings.panel_multiline,
                    ) {
                        controls = controls.push(icon_action_button(
                            icon,
                            tr(label),
                            Message::MovePanelItem(id, up),
                        ));
                    } else {
                        // Reserve the same space so reorder controls and switches
                        // never move horizontally when items change position.
                        controls = controls.push(widget::Space::new().width(36));
                    }
                }
                controls = controls.push(
                    widget::toggler(visible)
                        .width(cosmic::iced::Length::Shrink)
                        .on_toggle(move |value| Message::TogglePanelItemVisibility(id, value)),
                );
                let mut section = widget::ListColumn::new()
                    .add(widget::settings::item::builder(tr(panel_item_label(id))).control(controls))
                    .list_item_padding(cosmic::iced::Padding {
                        top: 0.0,
                        right: f32::from(spacing.space_m),
                        bottom: f32::from(spacing.space_xxs),
                        left: f32::from(spacing.space_m + spacing.space_s),
                    });

                // Indent dependent controls without adding top padding or
                // moving their switches away from the parent's right edge.
                if id == "power-consumption" && has_input_device {
                    section = section.add(
                        widget::settings::item::builder(tr("Combine consumption and solar power"))
                            .description(tr("Show one net power value: total consumption minus solar generation."))
                            .toggler(self.settings.panel_net_power, Message::PanelNetPowerChanged),
                    );
                }
                if id == "temperature" || id == "humidity" {
                    let (average, exclude_outdoor, device) = if id == "temperature" {
                        (self.settings.panel_average_temperature, self.settings.panel_exclude_outdoor_temperature, &self.settings.panel_temperature_device)
                    } else {
                        (self.settings.panel_average_humidity, self.settings.panel_exclude_outdoor_humidity, &self.settings.panel_humidity_device)
                    };
                    section = section.add(
                        widget::settings::item::builder(tr("Average sensor readings"))
                            .description(tr("Show the average of all selected, visible sensors instead of one device."))
                            .toggler(average, move |value| Message::PanelAverageSensorReadingsChanged(id, value)),
                    );
                    if average {
                        section = section.list_item_padding(cosmic::iced::Padding {
                            top: 0.0,
                            right: f32::from(spacing.space_m),
                            bottom: f32::from(spacing.space_xxs),
                            left: f32::from(spacing.space_m + 2 * spacing.space_s),
                        }).add(
                            widget::settings::item::builder(tr("Exclude outdoor devices"))
                                .description(tr("Exclude outdoor sensors from the indoor average and show their average separately."))
                                .toggler(exclude_outdoor, move |value| Message::PanelExcludeOutdoorSensorsChanged(id, value)),
                        );
                    } else {
                        let mut ids = vec![String::new()];
                        let mut labels = vec![tr("Automatic").to_owned()];
                        for entry in self.live.entries.iter().filter(|entry| {
                            panel_sensor_is_selected(&self.settings, entry) && panel_sensor_value(entry, id).is_some()
                        }) {
                            ids.push(entry.id.clone());
                            labels.push(entry.name.clone());
                        }
                        if !device.is_empty() && !ids.contains(device) {
                            ids.push(device.clone());
                            labels.push(device.clone());
                        }
                        let selected = ids.iter().position(|key| key == device);
                        section = section.add(widget::settings::item(
                            tr("Sensor"),
                            widget::dropdown::dropdown(labels, selected, move |index| {
                                Message::PanelSensorDeviceChanged(id, ids[index].clone())
                            }),
                        ));
                    }
                }
                content = content.push(widget::settings::section::with_column(section));
            }
        }

        if self.settings.settings_section == "notifications" {
            content = content.push(widget::settings::section().add(
                widget::settings::item::builder(crate::i18n::tr(&self.settings.language, "Mute notifications"))
                    .description(crate::i18n::tr(&self.settings.language, "Alerts trigger only on threshold crossings, at most once per 15 minutes per device and alert type."))
                    .toggler(self.settings.notifications_muted, Message::NotificationsMutedChanged)
            ));
        }

        if self.settings.settings_section == "refresh" {
            content = content.push(widget::settings::section()
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!(
                    "{} · {}",
                    crate::i18n::tr(&self.settings.language, "FRITZ! / Tasmota / Kasa / HTTP"),
                    format_countdown(u64::from(self.settings.refresh_interval_seconds))
                )))
                .push(anchored_settings_slider(self.settings.refresh_interval_seconds as f32, LOCAL_REFRESH_ANCHORS, SliderTarget::DeviceRefresh,
                    |value| Message::RefreshIntervalChanged((value / 10.0).round() as u32 * 10), None))
                .push(quick_slider_anchor_labels(["10s", "30s", "1m", "2m", "5m", "10m", "30m"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!("Hue · {}", format_countdown(u64::from(self.settings.hue_refresh_interval_seconds)))))
                .push(anchored_settings_slider(self.settings.hue_refresh_interval_seconds as f32, LOCAL_REFRESH_ANCHORS, SliderTarget::HueRefresh,
                    |value| Message::HueRefreshIntervalChanged((value / 10.0).round() as u32 * 10), None))
                .push(quick_slider_anchor_labels(["10s", "30s", "1m", "2m", "5m", "10m", "30m"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!("{}: {}", crate::i18n::tr(&self.settings.language, "Router information refresh"), format_duration_minutes(u32::from(self.settings.router_info_refresh_interval_minutes)))))
                .push(anchored_settings_slider(f32::from(self.settings.router_info_refresh_interval_minutes), CLOUD_REFRESH_ANCHORS, SliderTarget::RouterInfoRefresh,
                    |value| Message::RouterInfoRefreshIntervalChanged((value / 5.0).round() as u16 * 5), None))
                .push(quick_slider_anchor_labels(["5m", "10m", "30m", "1h", "2h", "6h", "12h", "24h"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!("{}: {}", crate::i18n::tr(&self.settings.language, "Forecast refresh"), format_duration_minutes(u32::from(self.settings.forecast_refresh_interval_minutes)))))
                .push(anchored_settings_slider(f32::from(self.settings.forecast_refresh_interval_minutes), CLOUD_REFRESH_ANCHORS, SliderTarget::ForecastRefresh,
                    |value| Message::ForecastRefreshIntervalChanged((value / 5.0).round() as u16 * 5), None))
                .push(quick_slider_anchor_labels(["5m", "10m", "30m", "1h", "2h", "6h", "12h", "24h"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!("{}: {}", crate::i18n::tr(&self.settings.language, "Netatmo refresh"), format_duration_minutes(u32::from(self.settings.netatmo_refresh_interval_minutes)))))
                .push(anchored_settings_slider(f32::from(self.settings.netatmo_refresh_interval_minutes), CLOUD_REFRESH_ANCHORS, SliderTarget::NetatmoRefresh,
                    |value| Message::NetatmoRefreshIntervalChanged((value / 5.0).round() as u16 * 5), None))
                .push(quick_slider_anchor_labels(["5m", "10m", "30m", "1h", "2h", "6h", "12h", "24h"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!("{}: {}", crate::i18n::tr(&self.settings.language, "Blink refresh"), format_duration_minutes(u32::from(self.settings.blink_refresh_interval_minutes)))))
                .push(anchored_settings_slider(f32::from(self.settings.blink_refresh_interval_minutes), CLOUD_REFRESH_ANCHORS, SliderTarget::BlinkRefresh,
                    |value| Message::BlinkRefreshIntervalChanged((value / 5.0).round() as u16 * 5), None))
                .push(quick_slider_anchor_labels(["5m", "10m", "30m", "1h", "2h", "6h", "12h", "24h"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!("{}: {}", crate::i18n::tr(&self.settings.language, "Weather refresh"), format_duration_minutes(u32::from(self.settings.weather_refresh_interval_minutes)))))
                .push(anchored_settings_slider(f32::from(self.settings.weather_refresh_interval_minutes), CLOUD_REFRESH_ANCHORS, SliderTarget::WeatherRefresh,
                    |value| Message::WeatherRefreshIntervalChanged((value / 5.0).round() as u16 * 5), None))
                .push(quick_slider_anchor_labels(["5m", "10m", "30m", "1h", "2h", "6h", "12h", "24h"])))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                .push(widget::text::body(format!(
                    "{}: {}",
                    crate::i18n::tr(&self.settings.language, "DAILY ENERGY RETENTION"),
                    format_duration_minutes(self.daily_energy_retention_preview)
                )))
                .push(anchored_settings_slider(self.daily_energy_retention_preview as f32, RETENTION_ANCHORS, SliderTarget::DailyEnergyRetention,
                    |value| Message::DailyEnergyRetentionPreview((value / 60.0).round() as u32 * 60), Some(Message::CommitDailyEnergyRetention)))
                .push(quick_slider_anchor_labels(["7d", "14d", "31d"]))
                .push(widget::text::caption(crate::i18n::tr(
                    &self.settings.language,
                    "Reducing this limit permanently deletes older daily energy totals. Solar input totals are retained for at least 365 days.",
                )))));
        }

        if self.settings.settings_section == "weather" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            content = content.push(widget::settings::section()
                .add(widget::settings::item::builder(tr("Enable weather"))
                    .toggler(self.settings.weather_enabled, Message::WeatherEnabledChanged))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("OpenWeatherMap API key")))
                    .push(widget::secure_input(tr("API key"), &self.settings.openweathermap_api_key, None, true)
                        .on_input(Message::OpenWeatherMapApiKeyChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Location (city or latitude,longitude)")))
                    .push(widget::text_input(tr("e.g. Amsterdam or 52.37,4.90"), &self.settings.weather_location)
                        .on_input(Message::WeatherLocationChanged)))
                .add(widget::settings::item::builder(tr("Show additional Netatmo weather readings"))
                    .description(tr("Show available CO₂ (air quality, ppm), noise (dB) and rainfall (mm) below the weather card, with Netatmo module names. Existing OpenWeatherMap metrics are not duplicated."))
                    .toggler(self.settings.weather_netatmo_extra_metrics, Message::WeatherNetatmoExtraMetricsChanged)));

        }

        if self.settings.settings_section == "connection" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center).push(settings_connection_heading("FRITZ!Box", self.settings.collapsed_menu_sections.contains("connection-fritz"), "connection-fritz".to_string())).push(widget::toggler(self.settings.fritz_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::FritzEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-fritz") {
                content = content.push(widget::settings::section().title("FRITZ!Box")
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("FRITZ!Box URL")))
                    .push(widget::text_input(tr("https://fritz.box"), &self.settings.url).on_input(Message::UrlChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Username")))
                    .push(widget::text_input(tr("Username"), &self.settings.username).on_input(Message::UsernameChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Password")))
                    .push(widget::secure_input(tr("Password"), &self.settings.password, None, true).on_input(Message::PasswordChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Trusted CA certificate (PEM file, optional)")))
                    .push(widget::text_input("/home/user/.config/fritzbox-ca.pem", &self.settings.ca_cert_path).on_input(Message::CaCertPathChanged))
                    .push(widget::text::caption(tr("Leave empty to use the system certificate store"))))
                .add(widget::settings::item::builder(tr("Allow invalid TLS certificates (FRITZ!Box only)"))
                    .description(tr("Unsafe: disables certificate verification only for FRITZ!Box HTTPS. Prefer a trusted CA certificate. Other integrations have separate TLS policies."))
                    .toggler(self.settings.allow_invalid_certs, Message::AllowInvalidCertsChanged)));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center).push(settings_connection_heading(tr("Tasmota devices"), self.settings.collapsed_menu_sections.contains("connection-tasmota"), "connection-tasmota".to_string())).push(widget::toggler(self.settings.tasmota_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::TasmotaEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-tasmota") {
                content = content.push(widget::settings::section().title(tr("Tasmota devices"))
                .add(widget::text::caption(tr("Shared credentials used by all Tasmota devices. These are independent of your FRITZ!Box login.")))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Tasmota username")))
                    .push(widget::text_input(tr("Tasmota username"), &self.settings.tasmota_username).on_input(Message::TasmotaUsernameChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Tasmota password")))
                    .push(widget::secure_input(tr("Tasmota password"), &self.settings.tasmota_password, None, true).on_input(Message::TasmotaPasswordChanged))));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center)
                .push(settings_connection_heading(tr("Kasa devices"), self.settings.collapsed_menu_sections.contains("connection-kasa"), "connection-kasa".to_string()))
                .push(widget::toggler(self.settings.kasa_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::KasaEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-kasa") {
                content = content.push(widget::text::caption(tr("Uses local network access; no TP-Link account is required.")));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center).push(settings_connection_heading("Philips Hue Bridge", self.settings.collapsed_menu_sections.contains("connection-hue"), "connection-hue".to_string())).push(widget::toggler(self.settings.hue_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::HueEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-hue") {
                content = content.push(widget::settings::section().title("Philips Hue Bridge").add(widget::Column::new().spacing(spacing.space_xs)
                .push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Local Hue Bridge (CLIP v2). Hue lights provide on/off state, not measured W or temperature."),
                ))
                .push(widget::text::body(crate::i18n::tr(&self.settings.language, "Bridge IP address")))
                .push(
                    widget::text_input("192.168.1.2", &self.settings.hue_bridge_ip)
                        .on_input(Message::HueBridgeIpChanged),
                )
                .push({
                    let mut discovery = widget::Column::new()
                        .spacing(spacing.space_xxs)
                        .push(
                            widget::button::text(if self.hue_discovering {
                                crate::i18n::tr(&self.settings.language, "Searching for Hue Bridges…")
                            } else {
                                crate::i18n::tr(&self.settings.language, "Find Hue Bridge automatically")
                            })
                            .on_press(Message::DiscoverHueBridges),
                        );
                    if let Some(note) = &self.hue_discovery_note {
                        discovery = discovery.push(widget::text::caption(note.clone()));
                    }
                    for ip in &self.hue_bridges {
                        if ip != &self.settings.hue_bridge_ip {
                            discovery = discovery.push(
                                widget::button::text(format!("Use Hue Bridge at {ip}"))
                                    .on_press(Message::UseHueBridge(ip.clone())),
                            );
                        }
                    }
                    discovery
                })
                .push(widget::text::body(crate::i18n::tr(&self.settings.language, "Hue application key")))
                .push(
                    widget::secure_input(
                        crate::i18n::tr(&self.settings.language, "Hue application key"),
                        &self.settings.hue_application_key,
                        None,
                        true,
                    )
                    .on_input(Message::HueApplicationKeyChanged),
                )
                .push(
                    widget::Row::new()
                        .spacing(spacing.space_xs)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(
                            widget::button::text(if self.hue_pairing {
                                crate::i18n::tr(&self.settings.language, "Pairing…")
                            } else {
                                crate::i18n::tr(&self.settings.language, "Pair Hue Bridge")
                            })
                            .on_press(Message::PairHueBridge),
                        )
                        .push(
                            widget::button::text(crate::i18n::tr(&self.settings.language, "Refresh Hue lights"))
                                .on_press(Message::RefreshHueLights),
                        ),
                )
                .push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Hue's bridge certificate uses a bridge ID instead of its IP. The Hue-only LAN connection skips TLS certificate checks; use a trusted local network."),
                ))
                ));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center).push(settings_connection_heading(tr("Netatmo Weather Stations"), self.settings.collapsed_menu_sections.contains("connection-netatmo"), "connection-netatmo".to_string())).push(widget::toggler(self.settings.netatmo_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::NetatmoEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-netatmo") {
                content = content.push(widget::settings::section().title(tr("Netatmo Weather Stations")).add(widget::Column::new().spacing(spacing.space_xs)
                .push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Read-only Netatmo cloud API. Create an application and generate a refresh token with read_station scope at dev.netatmo.com. These credentials are saved locally (owner-only); readings are refreshed every five minutes."),
                ))
                .push(widget::text::body(crate::i18n::tr(&self.settings.language, "Netatmo application client ID")))
                .push(widget::text_input(
                    crate::i18n::tr(&self.settings.language, "Client ID"),
                    &self.settings.netatmo_client_id,
                ).on_input(Message::NetatmoClientIdChanged))
                .push(widget::text::body(crate::i18n::tr(&self.settings.language, "Netatmo client secret")))
                .push(widget::secure_input(
                    crate::i18n::tr(&self.settings.language, "Client secret"),
                    &self.settings.netatmo_client_secret,
                    None,
                    true,
                ).on_input(Message::NetatmoClientSecretChanged))
                .push(widget::text::body(crate::i18n::tr(&self.settings.language, "Netatmo OAuth refresh token (read_station)")))
                .push(widget::secure_input(
                    crate::i18n::tr(&self.settings.language, "Refresh token"),
                    &self.settings.netatmo_refresh_token,
                    None,
                    true,
                ).on_input(Message::NetatmoRefreshTokenChanged))
                .push(widget::button::text(if self.netatmo_loading {
                    crate::i18n::tr(&self.settings.language, "Loading Netatmo stations…")
                } else {
                    crate::i18n::tr(&self.settings.language, "Connect / Refresh Netatmo")
                }).on_press(Message::RefreshNetatmo))
                .push(widget::text::caption(if self.netatmo_error.is_some() {
                    tr("Not available").to_owned()
                } else if self.netatmo_loading {
                    "Contacting Netatmo's OAuth and Weather Station API…".to_owned()
                } else {
                    format!("Netatmo · {} station/module(s) loaded", self.netatmo_sensors.len())
                }))
                .push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Netatmo requires internet access. This applet supports read-only Weather Station modules, not Netatmo thermostats or cameras.")
                ))
                ));
            }
            let mut blink = widget::settings::section().title(tr("Blink (experimental)"));
            if self.settings.blink_enabled {
                let status = if self.blink_loading {
                    tr("Loading Blink devices…").to_owned()
                } else if self.blink_error.is_some() {
                    tr("Blink connection failed").to_owned()
                } else if self.blink_up {
                    format!("{}: {}", tr("Devices"), self.blink_cameras.len())
                } else { tr("Not configured").to_owned() };
                blink = blink.add(widget::Column::new().spacing(spacing.space_xs)
                    .push(widget::button::text(tr("Connect / Refresh Blink")).on_press(Message::RefreshBlink))
                    .push(widget::text::caption(status)));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center)
                .push(settings_connection_heading(tr("Blink (experimental)"), self.settings.collapsed_menu_sections.contains("connection-blink"), "connection-blink".to_string()))
                .push(widget::toggler(self.settings.blink_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::BlinkEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-blink") {
                content = content.push(blink);
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center).push(settings_connection_heading(tr("Generic HTTP(S) JSON device"), self.settings.collapsed_menu_sections.contains("connection-generic-http"), "connection-generic-http".to_string())).push(widget::toggler(self.settings.generic_http_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::GenericHttpSourceEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-generic-http") {
                content = content.push(widget::text::caption(tr("Configure any number of read-only HTTP(S) JSON sensors. Each device has independent JSON Pointer mappings.")));
                content = content.push(widget::button::text(tr("Add HTTP device")).on_press(Message::GenericHttpDeviceAdded));
                for device in &self.settings.generic_http_devices {
                    let id = device.id.clone();
                    let mut section = widget::settings::section().title(
                        if device.name.trim().is_empty() { tr("HTTP device") } else { device.name.as_str() }
                    )
                    .add(widget::settings::item::builder(tr("Enabled"))
                        .toggler(device.enabled, { let id = id.clone(); move |enabled| Message::GenericHttpDeviceEnabledChanged(id.clone(), enabled) }))
                    .add(widget::Column::new().spacing(spacing.space_xxs)
                        .push(widget::text::body(tr("Device name")))
                        .push(widget::text_input("ESP32 sensor", &device.name)
                            .on_input({ let id = id.clone(); move |value| Message::GenericHttpDeviceFieldChanged(id.clone(), "name", value) })))
                    .add(widget::Column::new().spacing(spacing.space_xxs)
                        .push(widget::text::body(tr("JSON endpoint URL")))
                        .push(widget::text_input("http://esp32.local/data", &device.url)
                            .on_input({ let id = id.clone(); move |value| Message::GenericHttpDeviceFieldChanged(id.clone(), "url", value) })))
                    .add(widget::text::caption(tr("Map JSON fields using JSON Pointer paths (RFC 6901), for example /sensor/temperature. Leave unused fields empty.")));
                    for (label, field, value, placeholder) in [
                        (tr("Power (W)"), "power", device.power_path.as_str(), "/power"),
                        (tr("Temperature (°C)"), "temperature", device.temperature_path.as_str(), "/temperature"),
                        (tr("Humidity (%)"), "humidity", device.humidity_path.as_str(), "/humidity"),
                        (tr("CO₂ (ppm)"), "co2", device.co2_path.as_str(), "/co2"),
                        (tr("Pressure (hPa)"), "pressure", device.pressure_path.as_str(), "/pressure"),
                        (tr("Noise (dB)"), "noise", device.noise_path.as_str(), "/noise"),
                        (tr("Illuminance (lx)"), "illuminance", device.illuminance_path.as_str(), "/illuminance"),
                    ] {
                        section = section.add(widget::Column::new().spacing(spacing.space_xxs)
                            .push(widget::text::body(label))
                            .push(widget::text_input(placeholder, value).on_input({
                                let id = id.clone();
                                move |value| Message::GenericHttpDeviceFieldChanged(id.clone(), field, value)
                            })));
                    }
                    section = section
                        .add(widget::button::text(tr("Test JSON mapping")).on_press(Message::TestGenericHttpDevice(id.clone())))
                        .add(widget::button::text(tr("Remove device")).on_press(Message::GenericHttpDeviceRemoved(id)));
                    content = content.push(section);
                }
                content = content.push(widget::text::caption(tr("HTTP requests are read-only, time out after 10 seconds, and responses are limited to 256 KiB. TLS certificates are verified normally.")));
            }
            if let Some(result) = &self.generic_http_test {
                let detail = match result {
                    Ok(reading) => {
                        let mut values = Vec::new();
                        if reading.has_power_meter { values.push(format!("{} W", reading.power_w)); }
                        if reading.temperature_c.is_finite() { values.push(format!("{:.1} °C", reading.temperature_c)); }
                        for (value, unit) in [(reading.humidity_percent, "%"), (reading.co2_ppm, "ppm"), (reading.pressure_hpa, "hPa"), (reading.noise_db, "dB"), (reading.illuminance_lux, "lx")] {
                            if let Some(value) = value { values.push(format!("{value:.1} {unit}")); }
                        }
                        format!("{} · {}: {}", reading.name, tr("Mapping test succeeded"), values.join(" · "))
                    }
                    Err(error) => format!("{}: {error}", tr("Mapping test failed")),
                };
                content = content.push(widget::text::caption(detail));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center)
                .push(settings_connection_heading(tr("Home Assistant"), self.settings.collapsed_menu_sections.contains("connection-home-assistant"), "connection-home-assistant".to_string()))
                .push(widget::toggler(self.settings.home_assistant_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::HomeAssistantEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-home-assistant") {
                content = content.push(widget::settings::section().title(tr("Home Assistant"))
                
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Home Assistant URL")))
                    .push(widget::text_input("http://homeassistant.local:8123", &self.settings.home_assistant_url).on_input(Message::HomeAssistantUrlChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Long-lived access token")))
                    .push(widget::secure_input(tr("Long-lived access token"), &self.settings.home_assistant_token, None, true).on_input(Message::HomeAssistantTokenChanged)))
                .add(widget::text::caption(tr("Create a long-lived access token in your Home Assistant profile. Only the read-only GET /api/states endpoint is used; the token is saved in the owner-only settings file.")))
                .add(widget::text::caption(tr("Enter entity IDs from Home Assistant. Values are converted from their unit_of_measurement where supported; leave unused fields empty.")))
                .add(widget::button::text(if self.home_assistant_entities_loading { tr("Fetching Home Assistant entities…") } else { tr("Fetch Home Assistant entities") })
                    .on_press(Message::FetchHomeAssistantEntities))
                .add(widget::text::caption(if self.home_assistant_entities.is_empty() {
                    tr("Fetch the entity list to choose sensor IDs from Home Assistant.").to_owned()
                } else {
                    format!("{}: {}", tr("Home Assistant sensor entities fetched"), self.home_assistant_entities.len())
                }))
                .add(self.home_assistant_entity_mapping("Power entity (W / kW)", "power", &self.settings.home_assistant_power_entity))
                .add(self.home_assistant_entity_mapping("Temperature entity", "temperature", &self.settings.home_assistant_temperature_entity))
                .add(self.home_assistant_entity_mapping("Humidity entity", "humidity", &self.settings.home_assistant_humidity_entity))
                .add(self.home_assistant_entity_mapping("CO₂ entity", "co2", &self.settings.home_assistant_co2_entity))
                .add(self.home_assistant_entity_mapping("Pressure entity", "pressure", &self.settings.home_assistant_pressure_entity))
                .add(self.home_assistant_entity_mapping("Noise entity", "noise", &self.settings.home_assistant_noise_entity))
                .add(self.home_assistant_entity_mapping("Illuminance entity", "illuminance", &self.settings.home_assistant_illuminance_entity))
                .add(widget::button::text(tr("Test Home Assistant connection")).on_press(Message::TestHomeAssistant)));
            }
            if let Some(error) = &self.home_assistant_entities_error {
                content = content.push(widget::text::caption(format!("{}: {error}", tr("Home Assistant entity fetch failed"))));
            }
            if let Some(result) = &self.home_assistant_test {
                let detail = match result {
                    Ok(reading) => {
                        let mut values = Vec::new();
                        if reading.has_power_meter { values.push(format!("{} W", reading.power_w)); }
                        if reading.temperature_c.is_finite() { values.push(format!("{:.1} °C", reading.temperature_c)); }
                        for (value, unit) in [(reading.humidity_percent, "%"), (reading.co2_ppm, "ppm"), (reading.pressure_hpa, "hPa"), (reading.noise_db, "dB"), (reading.illuminance_lux, "lx")] {
                            if let Some(value) = value { values.push(format!("{value:.1} {unit}")); }
                        }
                        format!("{} · {}: {}", reading.name, tr("Mapping test succeeded"), values.join(" · "))
                    }
                    Err(error) => format!("{}: {error}", tr("Mapping test failed")),
                };
                content = content.push(widget::text::caption(detail));
            }

            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center)
                .push(settings_connection_heading(tr("MQTT sensor integration"), self.settings.collapsed_menu_sections.contains("connection-mqtt"), "connection-mqtt".to_string()))
                .push(widget::toggler(self.settings.mqtt_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::MqttEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-mqtt") {
                content = content.push(widget::settings::section().title(tr("MQTT sensor integration"))
                
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("MQTT broker URL")))
                    .push(widget::text_input("mqtt://broker.local:1883 or mqtts://broker.local:8883", &self.settings.mqtt_broker_url).on_input(Message::MqttBrokerUrlChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("MQTT username")))
                    .push(widget::text_input(tr("Optional username"), &self.settings.mqtt_username).on_input(Message::MqttUsernameChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("MQTT password")))
                    .push(widget::secure_input(tr("Optional password"), &self.settings.mqtt_password, None, true).on_input(Message::MqttPasswordChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("MQTT client ID")))
                    .push(widget::text_input(tr("Auto (unique per process)"), &self.settings.mqtt_client_id).on_input(Message::MqttClientIdChanged)))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Device name")))
                    .push(widget::text_input("MQTT sensors", &self.settings.mqtt_name).on_input(Message::MqttNameChanged)))
                .add(widget::text::caption(tr("Enter one exact topic per measurement. Payloads must be numeric and use the units shown. Retained MQTT messages are recommended so values are available immediately after connecting.")))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Power topic (W)")))
                    .push(widget::text_input("home/power", &self.settings.mqtt_power_topic).on_input(|value| Message::MqttTopicChanged("power", value))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Temperature topic (°C)")))
                    .push(widget::text_input("home/temperature", &self.settings.mqtt_temperature_topic).on_input(|value| Message::MqttTopicChanged("temperature", value))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Humidity topic (%)")))
                    .push(widget::text_input("home/humidity", &self.settings.mqtt_humidity_topic).on_input(|value| Message::MqttTopicChanged("humidity", value))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("CO₂ topic (ppm)")))
                    .push(widget::text_input("home/co2", &self.settings.mqtt_co2_topic).on_input(|value| Message::MqttTopicChanged("co2", value))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Pressure topic (hPa)")))
                    .push(widget::text_input("home/pressure", &self.settings.mqtt_pressure_topic).on_input(|value| Message::MqttTopicChanged("pressure", value))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Noise topic (dB)")))
                    .push(widget::text_input("home/noise", &self.settings.mqtt_noise_topic).on_input(|value| Message::MqttTopicChanged("noise", value))))
                .add(widget::Column::new().spacing(spacing.space_xxs)
                    .push(widget::text::body(tr("Illuminance topic (lx)")))
                    .push(widget::text_input("home/illuminance", &self.settings.mqtt_illuminance_topic).on_input(|value| Message::MqttTopicChanged("illuminance", value))))
                .add(widget::button::text(tr("Test MQTT connection")).on_press(Message::TestMqttConnection))
                .add(widget::text::caption(tr("MQTT uses a persistent read-only subscription. mqtts:// verifies broker certificates; mqtt:// sends credentials without transport encryption."))));
            }
            if let Some(result) = &self.mqtt_test {
                let detail = match result {
                    Ok(host) => format!("{}: {host}", tr("Connected to MQTT broker")),
                    Err(error) => format!("{}: {error}", tr("MQTT connection test failed")),
                };
                content = content.push(widget::text::caption(detail));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center)
                .push(settings_connection_heading(tr("Prometheus exporter"), self.settings.collapsed_menu_sections.contains("connection-prometheus"), "connection-prometheus".to_string()))
                .push(widget::toggler(self.settings.prometheus_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::PrometheusEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-prometheus") {
                content = content.push(widget::settings::section().title(tr("Prometheus exporter"))
                
                .add(widget::Column::new().spacing(spacing.space_xs)
                .push(widget::text::body(crate::i18n::tr(&self.settings.language, "Bind address (IP:port)")))
                .push(widget::text_input(
                    "127.0.0.1:9817",
                    &self.settings.prometheus_bind_address,
                ).on_input(Message::PrometheusBindChanged))
                .push(widget::text::caption(
                    match crate::prometheus::parse_bind_address(
                        &self.settings.prometheus_bind_address,
                    ) {
                        Some(address) if address.ip().is_loopback() => format!(
                            "When enabled: {} · loopback only. No API calls when scraped.",
                            crate::prometheus::endpoint_url(
                                &self.settings.prometheus_bind_address,
                            ).unwrap_or_default(),
                        ),
                        Some(address) if address.ip().is_unspecified() => format!(
                            "Configured bind {address} (all interfaces). Use this computer's LAN IP to scrape.",
                        ),
                        Some(address) => format!(
                            "Configured bind {address}. Remote clients may access this HTTP endpoint when enabled.",
                        ),
                        None => "Invalid bind address. Enter an IP:port, e.g. 127.0.0.1:9817 or 0.0.0.0:9817. No listener is opened until valid.".into(),
                    },
                ))
                .push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Disabled by default. No authentication or TLS; non-loopback bindings expose device names and IDs to reachable clients. Restrict access with a firewall and trusted networks."),
                ))
                ));
            }
            content = content.push(widget::Row::new().width(cosmic::iced::Length::Fill).align_y(cosmic::iced::Alignment::Center)
                .push(settings_connection_heading(tr("Headless client"), self.settings.collapsed_menu_sections.contains("connection-client"), "connection-client".to_string()))
                .push(widget::toggler(self.settings.client_mode_enabled).width(cosmic::iced::Length::Shrink).on_toggle(Message::ClientModeEnabledChanged)));
            if !self.settings.collapsed_menu_sections.contains("connection-client") {
                content = content.push(widget::settings::section().title(tr("Headless client"))
                    
                    .add(widget::Column::new().spacing(spacing.space_xs)
                        .push(widget::text::body(tr("Headless server URL")))
                        .push(widget::text_input("http://192.168.1.10:9817", &self.settings.client_mode_url)
                            .on_input(Message::ClientModeUrlChanged))
                        .push(widget::text::caption(if crate::remote::normalize_client_url(&self.settings.client_mode_url).is_some() {
                            tr("Restart the applet for client mode changes to take effect.")
                        } else {
                            tr("Enter a valid HTTP(S) base URL, for example http://192.168.1.10:9817.")
                        }))
                        .push(widget::text::caption(tr("Client mode is read-only. The headless server must allow access to its snapshot endpoint; use only a trusted network.")))
                    )
                );
            }
        }
        if self.settings.settings_section == "menu-order" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            let mut section = widget::settings::section()
                .title(tr("Dashboard layout"))
                .add(widget::text::caption(tr("Arrange dashboard items in rows. Add, remove and reorder items; changes are saved automatically.")));
            for (row_index, items) in self.settings.dashboard_rows.iter().enumerate() {
                let mut row_controls = widget::Row::new()
                    .width(cosmic::iced::Length::Shrink)
                    .spacing(spacing.space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::body(format!("{} {}", tr("Row"), row_index + 1)));
                row_controls = row_controls
                    .push(icon_action_button("go-up-symbolic", tr("Move up"), Message::MoveDashboardRow(row_index, true)))
                    .push(icon_action_button("go-down-symbolic", tr("Move down"), Message::MoveDashboardRow(row_index, false)))
                    .push(icon_action_button("list-remove-symbolic", tr("Remove row"), Message::RemoveDashboardRow(row_index)));
                section = section.add(widget::settings::item::builder(format!("{} {}", tr("Row"), row_index + 1)).control(row_controls));

                for id in items {
                    let Some(id) = crate::fritz::DASHBOARD_ITEM_IDS.iter().copied().find(|candidate| *candidate == id.as_str()) else { continue };
                    let label = crate::i18n::tr(&self.settings.language, dashboard_item_label(id, has_input_device));
                    let controls = widget::Row::new()
                        .width(cosmic::iced::Length::Shrink)
                        .spacing(spacing.space_xs)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(icon_action_button("go-up-symbolic", tr("Move up"), Message::MoveDashboardItem(row_index, id, true)))
                        .push(icon_action_button("go-down-symbolic", tr("Move down"), Message::MoveDashboardItem(row_index, id, false)))
                        .push(icon_action_button("list-remove-symbolic", tr("Remove item"), Message::RemoveDashboardItem(row_index, id)));
                    section = section.add(widget::settings::item::builder(label).control(controls));
                }

                let available: Vec<&'static str> = crate::fritz::DASHBOARD_ITEM_IDS.iter().copied()
                    .filter(|id| !self.settings.dashboard_rows.iter().flatten().any(|existing| existing.as_str() == *id))
                    .collect();
                if !available.is_empty() {
                    let options: Vec<String> = available.iter().map(|id| crate::i18n::tr(&self.settings.language, dashboard_item_label(id, has_input_device)).to_owned()).collect();
                    let row = widget::Row::new()
                        .width(cosmic::iced::Length::Shrink)
                        .spacing(spacing.space_xs)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(widget::text::caption(tr("Add item")))
                        .push(widget::dropdown::dropdown(options, None, move |index| Message::AddDashboardItem(row_index, available[index])));
                    section = section.add(row);
                }
            }
            if crate::fritz::DASHBOARD_ITEM_IDS.iter().any(|id| {
                !self.settings.dashboard_rows.iter().flatten().any(|existing| existing.as_str() == *id)
            }) {
                section = section.add(action_button("list-add-symbolic", tr("Add row"), Message::AddDashboardRow));
            }
            content = content.push(section);
        }

        if self.settings.settings_section == "relationships" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            let mut meters: Vec<_> = self.settings.known_devices.iter()
                .filter(|device| device.power_meter_capability != Some(false))
                .map(|device| (crate::fritz::canonical_device_key(&device.ain), device.name.clone()))
                .collect();
            meters.sort_by(|left, right| left.1.cmp(&right.1).then_with(|| left.0.cmp(&right.0)));
            let mut section = widget::settings::section();
            if meters.len() < 2 {
                section = section.add(widget::text::caption(tr("At least two power meters are needed.")));
            }
            for (child, name) in &meters {
                let saved = self.settings.device_parents.get(child);
                let mut ids = vec![String::new()];
                let mut labels = vec![tr("No parent").to_owned()];
                for (id, name) in &meters {
                    if self.settings.can_assign_parent(child, id) {
                        ids.push(id.clone());
                        labels.push(name.clone());
                    }
                }
                if let Some(saved) = saved.filter(|id| !ids.contains(id)) {
                    ids.push(saved.clone());
                    let name = meters.iter().find(|(id, _)| id == saved)
                        .map(|(_, name)| name.as_str()).unwrap_or(saved);
                    labels.push(format!("{} · {}", name, tr("Unavailable")));
                }
                let selected = saved.and_then(|id| ids.iter().position(|candidate| candidate == id)).unwrap_or(0);
                let child = child.clone();
                section = section.add(widget::settings::item(
                    name.clone(),
                    widget::dropdown::dropdown(labels, Some(selected), move |index| {
                        Message::AssignDeviceParent(child.clone(), ids[index].clone())
                    }).width(cosmic::iced::Length::Fixed(150.0)),
                ));
            }
            content = content
                .push(widget::text::caption(tr("Select the upstream meter for each child. Only meters with the same input/output role can be linked.")))
                .push(section);
        }

        if self.settings.settings_section == "temperatures" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            let mut groups = widget::settings::section().add(widget::Row::new().spacing(spacing.space_xs)
                .push(widget::text_input(tr("Group name"), &self.new_group_name).on_input(Message::GroupNameChanged))
                .push(widget::button::text(tr("Add group")).on_press(Message::AddGroup)));
            for (index, group) in self.settings.device_groups.iter().enumerate() {
                let old = group.clone();
                let mut row = widget::Row::new().spacing(spacing.space_xs)
                    .push(widget::text_input(tr("Group name"), self.group_rename_drafts.get(group).unwrap_or(group))
                        .on_input(move |name| Message::GroupRenameChanged(old.clone(), name)))
                    .push(widget::button::text(tr("Rename group")).on_press(Message::RenameGroup(group.clone())))
                    .push(widget::button::text(tr("Delete group")).on_press(Message::DeleteGroup(group.clone())));
                if index > 0 {
                    row = row.push(icon_action_button("go-up-symbolic", tr("Move up"), Message::MoveGroup(group.clone(), true)));
                } else {
                    row = row.push(widget::Space::new().width(cosmic::iced::Length::Fixed(36.0)));
                }
                if index + 1 < self.settings.device_groups.len() {
                    row = row.push(icon_action_button("go-down-symbolic", tr("Move down"), Message::MoveGroup(group.clone(), false)));
                } else {
                    row = row.push(widget::Space::new().width(cosmic::iced::Length::Fixed(36.0)));
                }
                groups = groups.add(row);
            }
            content = content.push(groups);
            let mut assignments = widget::settings::section().title(tr("Devices"));
            let devices = self.ordered_group_devices();
            let device_count = devices.len();
            for (index, (id, name)) in devices.into_iter().enumerate() {
                let mut options = vec![String::new()];
                options.extend(self.settings.device_groups.iter().cloned());
                let selected = self.settings.device_group_assignments.get(&id)
                    .and_then(|group| options.iter().position(|name| name == group)).unwrap_or(0);
                let mut labels = options.clone();
                labels[0] = tr("Unassigned").to_owned();
                let assignment_id = id.clone();
                let mut row = widget::Row::new().spacing(spacing.space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::body(name).width(cosmic::iced::Length::Fill))
                    .push(widget::dropdown::dropdown(labels, Some(selected), move |index| Message::AssignGroup(assignment_id.clone(), options[index].clone()))
                        .width(cosmic::iced::Length::Fixed(150.0)));
                if index > 0 {
                    row = row.push(icon_action_button("go-up-symbolic", tr("Move up"), Message::MoveTemperatureDevice(id.clone(), true)));
                } else {
                    row = row.push(widget::Space::new().width(cosmic::iced::Length::Fixed(36.0)));
                }
                if index + 1 < device_count {
                    row = row.push(icon_action_button("go-down-symbolic", tr("Move down"), Message::MoveTemperatureDevice(id.clone(), false)));
                } else {
                    row = row.push(widget::Space::new().width(cosmic::iced::Length::Fixed(36.0)));
                }
                assignments = assignments.add(row);
            }
            content = content.push(assignments);
        }

        if self.settings.settings_section == "device" {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            let mut preferences = widget::settings::section();
            if has_input_device {
                preferences = preferences.add(widget::settings::item::builder(tr("Uncompensated solar export"))
                    .description(tr("For balcony solar: only simultaneous self-consumption reduces estimated grid imports. Surplus is not credited against later consumption."))
                    .toggler(self.settings.solar_uncompensated_export, Message::SolarUncompensatedExportChanged));
            }
            content = content.push(preferences.add(widget::settings::item::builder(tr("Scan the local subnet"))
                .description(tr("Also scan the FRITZ!Box /24 network every 15 minutes while Tasmota devices are monitored, and during discovery and recovery."))
                .toggler(self.settings.tasmota_subnet_scan, Message::TasmotaSubnetScanChanged)));
            let scan_types = ["All", "FRITZ!Box devices", "Tasmota", "Kasa", "Hue", "Netatmo", "Blink"];
            let scan_labels: Vec<String> =
                scan_types.iter().map(|label| tr(label).to_owned()).collect();
            content = content
                .push(widget::settings::item(
                    tr("Scan for"),
                    widget::dropdown::dropdown(scan_labels, Some(self.device_scan_type.min(6)), Message::DeviceScanTypeChanged),
                ))
                .push(action_button(
                    "view-refresh-symbolic",
                    tr("Discover devices"),
                    Message::DiscoverDevices,
                ));
            // Only offer bulk removal for devices independently confirmed
            // inactive by the last successful poll, not merely unselected
            // or temporarily absent from an in-progress discovery.
            let inactive_saved_devices = inactive_saved_device_ids(
                &self.settings.known_devices,
                &self.settings.ains,
                &self.missing_device_ains,
                &self.readings,
            );
            if !self.devices_loading && !inactive_saved_devices.is_empty() {
                content = content.push(
                    widget::Column::new()
                        .spacing(spacing.space_xxs)
                        .width(cosmic::iced::Length::Fill)
                        .push(action_button(
                            "edit-delete-symbolic",
                            crate::i18n::tr(
                                &self.settings.language,
                                "Remove inactive devices",
                            ),
                            Message::RemoveInactiveDevices,
                        ))
                        .push(widget::text::caption(format!(
                            "{} · {}",
                            inactive_saved_devices.len(),
                            crate::i18n::tr(
                                &self.settings.language,
                                "Remove confirmed-offline devices from the saved list. They can be discovered again.",
                            ),
                        ))),
                );
            }
            if self.devices_loading
                || (self.device_scan_type == 4 && self.hue_loading)
                || (self.device_scan_type == 5 && self.netatmo_loading)
                || (self.device_scan_type == 6 && self.blink_loading)
            {
                content = content.push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Searching for selected device type…"),
                ));
            }
            if let Some(status) = &self.settings_status {
                content = content.push(widget::text::caption(status.clone()));
            }
            content = content.push(
                widget::text_input(crate::i18n::tr(&self.settings.language, "Search devices by name or ID"), &self.device_search)
                    .on_input(Message::DeviceSearchChanged),
            );
            if !self.settings.known_devices.is_empty()
                || !self.hue_lights.is_empty()
                || !self.hue_sensors.is_empty()
                || !self.netatmo_sensors.is_empty()
                || !self.blink_cameras.is_empty()
            {
                content = content.push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "Select visible devices and use the arrow buttons to arrange their saved order. Power-meter input and temperature alerts are only available where supported."),
                ));
                let mut ordered_devices: Vec<SettingsDeviceEntry<'_>> = self
                    .settings.known_devices
                    .iter()
                    .filter(|device| (!crate::device::is_generic_http(&device.ain) || self.settings.generic_http_devices.iter().any(|source| source.enabled && crate::device::selection_key(&source.device_id()) == crate::device::selection_key(&device.ain)))
                        && (!crate::device::is_home_assistant(&device.ain) || crate::home_assistant::configured(&self.settings))
                        && (!crate::device::is_mqtt(&device.ain) || crate::mqtt::configured(&self.settings)))
                    .map(SettingsDeviceEntry::Metered)
                    .chain(self.hue_lights.iter().map(SettingsDeviceEntry::HueLight))
                    .chain(self.hue_sensors.iter().map(SettingsDeviceEntry::HueSensor))
                    .chain(
                        self.netatmo_sensors
                            .iter()
                            .map(SettingsDeviceEntry::Netatmo),
                    )
                    .chain(self.blink_cameras.iter().map(SettingsDeviceEntry::Blink))
                    .collect();
                ordered_devices.sort_by_key(|entry| {
                    device_order_position(&self.settings.device_order, &entry.device_id())
                });
                ordered_devices.retain(|entry| entry.matches_search(&self.device_search));
                if ordered_devices.is_empty() {
                    content = content.push(widget::text::caption(crate::i18n::tr(
                        &self.settings.language,
                        "No devices match your search",
                    )));
                }
                for entry in ordered_devices {
                    let expanded = self.expanded_device_settings.contains(&crate::fritz::canonical_device_key(&entry.device_id()));
                    match entry {
                        SettingsDeviceEntry::Metered(device) => {
                            let selected = self.settings.ains.iter().any(|selected_ain| {
                                crate::fritz::normalize_ain_for_selection(selected_ain)
                                    == crate::fritz::normalize_ain_for_selection(&device.ain)
                            });
                            let ain = device.ain.clone();
                            let row = device_settings_header(
                                &ain, expanded, &self.settings.language,
                                widget::checkbox(selected).label(device.name.clone()).on_toggle({ let ain = ain.clone(); move |checked| Message::ToggleDevice(ain.clone(), checked) }).into(),
                                true,
                            );
                            if !expanded {
                                content = content.push(surface_card(row.into(), 8));
                                continue;
                            }
                            let normalized_ain =
                                crate::fritz::normalize_ain_for_selection(&ain);
                            let is_fritz = crate::device::is_fritz(&ain);
                            let alert_thresholds = (is_fritz)
                                .then(|| {
                                    self.settings
                                        .temperature_alerts
                                        .get(&DeviceId::parse(&normalized_ain))
                                        .copied()
                                })
                                .flatten();
                            let is_input = self.settings.input_ains.contains(&DeviceId::parse(&normalized_ain));
                            let is_external_temperature = is_fritz
                                && !self.settings.weather_temperature_ain.is_empty()
                                && crate::fritz::normalize_ain_for_selection(
                                    &self.settings.weather_temperature_ain,
                                ) == normalized_ain;
                            let mut device_row = widget::Column::new()
                                .spacing(spacing.space_xs)
                                .push(row)
                                .push(widget::text::caption(crate::i18n::tr(&self.settings.language, crate::device::power_provider_label(&ain))))
                                .push(widget::settings::item(
                                    crate::i18n::tr(&self.settings.language, "Input device (separate total)"),
                                    widget::toggler(is_input).on_toggle({
                                        let ain = ain.clone();
                                        move |enabled| Message::ToggleDeviceInput(ain.clone(), enabled)
                                    }).width(cosmic::iced::Length::Shrink),
                                ));
                            device_row = device_row.push(self.temperature_location_button(&ain));
                            if is_fritz {
                                device_row = device_row.push(widget::settings::item(
                                    crate::i18n::tr(&self.settings.language, "Weather temperature source"),
                                    widget::toggler(is_external_temperature).on_toggle({
                                        let ain = ain.clone();
                                        move |enabled| Message::ToggleExternalTemperature(ain.clone(), enabled)
                                    }).width(cosmic::iced::Length::Shrink),
                                ));
                            }
                            if is_fritz {
                                device_row = device_row.push(temperature_alert_controls(
                                    ain.clone(),
                                    alert_thresholds,
                                    &self.settings.language,
                                    &self.settings.temperature_unit,
                                ));
                            }
                            content = content.push(surface_card(device_row.into(), 8));
                        }
                        SettingsDeviceEntry::HueLight(light) => {
                            let id = hue_device_id("light", &light.id);
                            let visible =
                                hue_device_is_visible(&self.settings.hidden_hue_devices, &id);
                            let status = if !light.reachable || light.on.is_none() {
                                crate::i18n::tr(&self.settings.language, "Unavailable")
                            } else if light.on == Some(true) {
                                crate::i18n::tr(&self.settings.language, "On")
                            } else {
                                crate::i18n::tr(&self.settings.language, "Off")
                            };
                            let light_control: cosmic::Element<'static, Message> = if !self.hue_loading
                                && light.reachable
                                && light.on.is_some()
                                && !self.hue_pending.contains(&light.id)
                            {
                                let light_id = light.id.clone();
                                widget::toggler(light.on.unwrap_or(false)).width(cosmic::iced::Length::Shrink)
                                    .on_toggle(move |enabled| {
                                        Message::SetHueLightPower(light_id.clone(), enabled)
                                    })
                                    .into()
                            } else {
                                widget::toggler(light.on.unwrap_or(false)).width(cosmic::iced::Length::Shrink).into()
                            };
                            let location = self.temperature_location_button(&id);
                            content = content.push(hue_settings_card(
                                id,
                                light.name.clone(),
                                visible,
                                expanded,
                                format!("Hue Bridge · {} · {status} · {}", crate::i18n::tr(&self.settings.language, "Light"), crate::i18n::tr(&self.settings.language, "No power meter")),
                                &self.settings.language,
                                Some(light_control),
                                Some(location),
                            ));
                        }
                        SettingsDeviceEntry::Blink(camera) => {
                            let id = camera.id.clone();
                            let check_id = id.clone();
                            let visible = !self.settings.hidden_blink_devices.contains(&id);
                            let row = device_settings_header(
                                &id, expanded, &self.settings.language,
                                widget::checkbox(visible).label(camera.name.clone()).on_toggle(move |value| Message::ToggleBlinkVisible(check_id.clone(), value)).into(),
                                false,
                            );
                            if !expanded {
                                content = content.push(surface_card(row.into(), 8));
                                continue;
                            }
                            let mut details = widget::Column::new().spacing(spacing.space_xs).push(row)
                                .push(widget::text::caption(format!("Blink · {} · {}", tr(if camera.doorbell { "Doorbell" } else { "Camera" }), tr("Last reported cloud readings"))));
                            details = details.push(self.temperature_location_button(&id));
                            let alert = self.settings.temperature_alerts.get(&DeviceId::parse(&id)).copied();
                            if camera.temperature_c.is_some() || alert.is_some() {
                                details = details.push(temperature_alert_controls(id, alert, &self.settings.language, &self.settings.temperature_unit));
                            }
                            content = content.push(surface_card(details.into(), 8));
                        }
                        SettingsDeviceEntry::Netatmo(sensor) => {
                            let id = format!("NETATMO:{}", sensor.id);
                            let visible =
                                !self.settings.hidden_netatmo_devices.contains(&sensor.id);
                            let check_id = sensor.id.clone();
                            let row = device_settings_header(
                                &id, expanded, &self.settings.language,
                                widget::checkbox(visible).label(sensor.name.clone()).on_toggle(move |value| Message::ToggleNetatmoVisible(check_id.clone(), value)).into(),
                                false,
                            );
                            if !expanded {
                                content = content.push(surface_card(row.into(), 8));
                                continue;
                            }
                            let mut details = widget::Column::new().spacing(spacing.space_xs).push(row).push(
                                widget::text::caption(if sensor.reachable {
                                    format!("Netatmo · {} · {}", crate::i18n::tr(&self.settings.language, "Weather Station"), crate::i18n::tr(&self.settings.language, "Read-only cloud sensor"))
                                } else {
                                    format!("Netatmo · {} · {}", crate::i18n::tr(&self.settings.language, "Weather Station"), crate::i18n::tr(&self.settings.language, "Offline or stale data"))
                                }),
                            );
                            if let Some(percent) = sensor.battery_percent {
                                details = details.push(widget::text::caption(format!("{}: {percent:.0}%", tr("Battery"))));
                            }
                            details = details.push(self.temperature_location_button(&id));
                            if sensor.is_outdoor {
                                let source_id = format!("NETATMO:{}", sensor.id);
                                let selected =
                                    self.settings.weather_temperature_ain == source_id;
                                let module_id = sensor.id.clone();
                                details = details.push(widget::settings::item(
                                    crate::i18n::tr(&self.settings.language, "Weather temperature source"),
                                    widget::toggler(selected).on_toggle(move |enabled| {
                                        Message::ToggleNetatmoOutdoorTemperature(module_id.clone(), enabled)
                                    }).width(cosmic::iced::Length::Shrink),
                                ));
                            }
                            // Show CO₂ alarm configuration whenever a module has a
                            // valid CO₂ sensor, including if the reading later goes stale.
                            if sensor.co2_ppm.is_some()
                                || self.settings.netatmo_co2_alerts.contains_key(&sensor.id)
                            {
                                let enabled_threshold =
                                    self.settings.netatmo_co2_alerts.get(&sensor.id).copied();
                                let module_id = sensor.id.clone();
                                details = details.push(widget::settings::item(
                                    crate::i18n::tr(&self.settings.language, "CO₂ notifications"),
                                    widget::toggler(enabled_threshold.is_some()).on_toggle(move |enabled| {
                                        Message::ToggleNetatmoCo2Alert(module_id.clone(), enabled)
                                    }).width(cosmic::iced::Length::Shrink),
                                ));
                                if let Some(threshold) = enabled_threshold {
                                    let module_id = sensor.id.clone();
                                    details = details
                                        .push(widget::text::caption(format!("{}: {threshold} ppm", crate::i18n::tr(&self.settings.language, "CO₂ alert above"))))
                                        .push(anchored_settings_slider(f32::from(threshold),
                                            &[600.0, 800.0, 1000.0, 1200.0, 1500.0, 2000.0, 3000.0, 5000.0],
                                            SliderTarget::Co2(module_id.clone()),
                                            move |value| Message::NetatmoCo2ThresholdChanged(module_id.clone(), (value / 100.0).round() as u16 * 100), None))
                                        .push(widget::text::caption(
                                            crate::i18n::tr(&self.settings.language, "Notify once when CO₂ rises above the limit; re-arm after it returns to the safe range. Disabled by default."),
                                        ));
                                }
                            }
                            if sensor.temperature_c.is_some() {
                                let key = crate::fritz::normalize_ain_for_selection(&id);
                                details = details.push(temperature_alert_controls(
                                    id,
                                    self.settings.temperature_alerts.get(&DeviceId::parse(&key)).copied(),
                                    &self.settings.language,
                                    &self.settings.temperature_unit,
                                ));
                            }
                            content = content.push(surface_card(details.into(), 8));
                        }
                        SettingsDeviceEntry::HueSensor(sensor) => {
                            let id = hue_device_id("sensor", &sensor.id);
                            let visible =
                                hue_device_is_visible(&self.settings.hidden_hue_devices, &id);
                            let temperature = sensor
                                .temperature_c
                                .filter(|_| sensor.reachable)
                                .map(|value| {
                                    format_temperature(value, &self.settings.temperature_unit)
                                })
                                .unwrap_or_else(|| "—".to_string());
                            let lux = sensor
                                .illuminance_lux
                                .filter(|_| sensor.reachable)
                                .map(|value| {
                                    if value >= 100.0 {
                                        format!("{value:.0} lx")
                                    } else {
                                        format!("{value:.1} lx")
                                    }
                                })
                                .unwrap_or_else(|| "—".to_string());
                            let motion = if !sensor.reachable {
                                crate::i18n::tr(&self.settings.language, "Unavailable")
                            } else if sensor.motion_enabled == Some(false) {
                                crate::i18n::tr(&self.settings.language, "Disabled")
                            } else {
                                match sensor.motion {
                                    Some(true) => crate::i18n::tr(&self.settings.language, "Motion detected"),
                                    Some(false) => crate::i18n::tr(&self.settings.language, "No motion"),
                                    None => crate::i18n::tr(&self.settings.language, "Motion unavailable"),
                                }
                            };
                            let alert_key = crate::fritz::normalize_ain_for_selection(&id);
                            let thresholds =
                                self.settings.temperature_alerts.get(&DeviceId::parse(&alert_key)).copied();
                            content = content.push(hue_settings_card(
                                id.clone(),
                                sensor.name.clone(),
                                visible,
                                expanded,
                                format!("Hue Bridge · {} · {temperature} · {lux} · {motion} · {}", crate::i18n::tr(&self.settings.language, "Sensor"), crate::i18n::tr(&self.settings.language, "No measured W or power history")),
                                &self.settings.language,
                                None,
                                Some(widget::Column::new().spacing(spacing.space_xs)
                                    .push(self.temperature_location_button(&id))
                                    .push(temperature_alert_controls(
                                        id,
                                        thresholds,
                                        &self.settings.language,
                                        &self.settings.temperature_unit,
                                    )).into()),
                            ));
                        }
                    }
                }
            } else if self.devices_loaded {
                content = content.push(widget::text::caption(
                    crate::i18n::tr(&self.settings.language, "No devices found. Check the connections and scan again."),
                ));
            }
            if !self.settings.hue_bridge_ip.trim().is_empty() {
                content = content.push(widget::divider::horizontal::default());
                if self.hue_error.is_none() && self.hue_lights.is_empty() && self.hue_sensors.is_empty() {
                    content = content.push(widget::text::caption(
                        if self.hue_loading {
                            crate::i18n::tr(&self.settings.language, "Loading Hue devices from the bridge…")
                        } else {
                            crate::i18n::tr(&self.settings.language, "No Hue devices discovered. Pair the bridge in Connection and scan again.")
                        },
                    ));
                }
                content = content.push(action_button(
                    "view-refresh-symbolic",
                    "Refresh Hue lights",
                    Message::RefreshHueLights,
                ));
            }
        }

        if self.settings.settings_section == "diagnostics" {
            let tr = |key: &'static str| crate::i18n::tr(&self.settings.language, key);
            let status = |loading: bool, error: Option<&str>, available: bool| {
                if loading { (tr("Request in progress").to_owned(), None) }
                else if let Some(error) = error { (error.to_owned(), Some(false)) }
                else if available { (tr("Latest request succeeded").to_owned(), Some(true)) }
                else { (tr("Not checked yet").to_owned(), None) }
            };
            let evidence_view = |reason: String| {
                widget::Column::new()
                    .spacing(spacing.space_xxs)
                    .push(widget::scrollable::horizontal(
                        widget::container(
                            widget::selectable_text::selectable_text(reason.split_whitespace().collect::<Vec<_>>().join(" "))
                                .width(cosmic::iced::Length::Shrink)
                        )
                        .padding([0, 0, spacing.space_s, 0])
                    ).width(cosmic::iced::Length::Fill).height(cosmic::iced::Length::Shrink))
                    .push(action_button("edit-copy-symbolic", tr("Copy"), Message::CopyDiagnostic(reason)))
            };
            let readings_button = |provider: &'static str| action_button(
                if self.expanded_diagnostic_readings.contains(provider) { "pan-up-symbolic" } else { "pan-down-symbolic" },
                tr("Live device data"), Message::ToggleDiagnosticReadings(provider));
            content = content
                .push(action_button("view-refresh-symbolic", tr("Reload now"), Message::Refresh));
            for provider in ["FRITZ!Box", "Tasmota", "Kasa", "HTTP", "Home Assistant", "MQTT"] {
                if provider == "Kasa" && !self.settings.kasa_enabled && !self.settings.ains.iter().any(|id| crate::device::is_kasa(id)) { continue; }
                if provider == "HTTP" && !self.settings.generic_http_devices.iter().any(|device| device.enabled) { continue; }
                if provider == "Home Assistant" && !crate::home_assistant::configured(&self.settings) { continue; }
                if provider == "MQTT" && !crate::mqtt::configured(&self.settings) { continue; }
                content = content.push(widget::text::title3(provider));
                let selected = self.settings.ains.iter().filter(|id| crate::device::power_provider_name(id) == provider).count();
                let readings = self.readings.iter().filter(|r| crate::device::power_provider_name(&r.ain) == provider).count();
                let missing = self.missing_device_ains.iter().filter(|id| crate::device::power_provider_name(id) == provider).count();
                content = content.push(widget::text::caption(format!("{}: {selected} · {}: {readings} · {}: {missing}", tr("Configured devices"), tr("Available readings"), tr("Missing devices"))));
                if provider == "FRITZ!Box" {
                    let (detail, ok) = status(self.refresh_started_at.is_some(), self.fritz_diagnostic_error.as_deref().or(self.error.as_deref()), readings > 0 || self.fritzbox_system_info.is_some());
                    content = content.push(diagnostic_status_row(tr("Connection"), detail, ok));
                }
                if provider == "Home Assistant" && selected > 0 {
                    let id = crate::fritz::normalize_ain_for_selection(crate::home_assistant::DEVICE_ID_KEY);
                    let (detail, ok) = status(
                        self.refresh_started_at.is_some(),
                        self.device_diagnostics.get(&id).map(String::as_str),
                        readings > 0,
                    );
                    content = content.push(diagnostic_status_row(tr("Connection"), detail, ok));
                }
                if provider == "MQTT" && selected > 0 {
                    let id = crate::fritz::normalize_ain_for_selection(crate::mqtt::DEVICE_ID_KEY);
                    let (detail, ok) = status(
                        self.refresh_started_at.is_some(),
                        self.device_diagnostics.get(&id).map(String::as_str),
                        readings > 0,
                    );
                    content = content.push(diagnostic_status_row(tr("Connection"), detail, ok));
                }
                if provider == "Tasmota" {
                    if selected > 0 {
                        let (detail, ok) = status(self.refresh_started_at.is_some(), self.tasmota_diagnostic_error.as_deref().or(self.error.as_deref()), readings > 0);
                        content = content.push(diagnostic_status_row(tr("Connection"), detail, ok));
                    }
                    let available = !self.tasmota_discovering && !self.devices_loading
                        && self.refresh_started_at.is_none() && self.pending_power_targets.is_empty();
                    content = content.push(widget::settings::section()
                        .add(widget::settings::item::builder(tr("Scan the local subnet"))
                            .toggler(self.settings.tasmota_subnet_scan, Message::TasmotaSubnetScanChanged)));
                    content = content.push(widget::button::standard(tr("Find Tasmota devices"))
                        .leading_icon(widget::icon::from_name("view-refresh-symbolic"))
                        .on_press_maybe(available.then_some(Message::DiscoverTasmota)));
                    if let Some(detail) = &self.tasmota_discovery_status {
                        content = content.push(widget::text::caption(detail.clone()));
                    }
                }
                if selected > 0 {
                    content = content.push(readings_button(provider));
                }
                for device in self.settings.known_devices.iter().filter(|d| crate::device::power_provider_name(&d.ain) == provider && self.settings.ains.contains(&d.ain)) {
                    let reading = self.readings.iter().find(|r| r.ain == device.ain);
                    if let Some(reason) = self.device_diagnostics.get(&crate::fritz::normalize_ain_for_selection(&device.ain)) {
                        content = content.push(widget::text::caption(format!("{}: {reason}", device.name)));
                    } else if reading.is_none() || self.missing_device_ains.contains(&device.ain) {
                        content = content.push(widget::text::caption(format!("{}: {}", device.name, tr("No device readings available"))));
                    }
                    if !self.expanded_diagnostic_readings.contains(provider) { continue; }
                    let detail = match reading {
                        Some(r) => {
                            let mut values = Vec::new();
                            if r.has_power_meter { values.push(format!("{} W", r.power_w)); }
                            if r.temperature_c.is_finite() { values.push(format_temperature(r.temperature_c, &self.settings.temperature_unit)); }
                            if let Some(on) = r.power_state { values.push(tr(if on { "On" } else { "Off" }).to_owned()); }
                            if values.is_empty() { tr("No device readings available").to_owned() } else { values.join(" · ") }
                        }
                        None => tr("No device readings available").to_owned(),
                    };
                    content = content.push(widget::text::body(device.name.clone())).push(widget::text::caption(detail));
                }
            }
            content = content.push(widget::divider::horizontal::default()).push(widget::text::title3("Philips Hue"));
            let (detail, ok) = if crate::monitoring::hue_configured(&self.settings) {
                status(self.hue_loading, self.hue_error.as_deref(), !self.hue_lights.is_empty() || !self.hue_sensors.is_empty())
            } else { (tr("Not configured").to_owned(), None) };
            content = content.push(diagnostic_status_row(tr("Connection"), detail, ok));
            if let Some(warning) = &self.hue_sensor_warning {
                content = content.push(widget::text::caption(warning.clone()));
            }
            if !self.hue_lights.is_empty() || !self.hue_sensors.is_empty() {
                content = content.push(readings_button("Hue"));
            }
            for light in &self.hue_lights {
                if !light.reachable || light.on.is_none() {
                    content = content.push(widget::text::caption(format!("{}: {}", light.name, tr(if !light.reachable { "Unreachable" } else { "No device readings available" }))));
                }
                if !self.expanded_diagnostic_readings.contains("Hue") { continue; }
                content = content.push(widget::text::body(light.name.clone())).push(widget::text::caption(
                    tr(if !light.reachable { "Unreachable" } else { match light.on { Some(true) => "On", Some(false) => "Off", None => "No device readings available" } })));
            }
            for sensor in &self.hue_sensors {
                for reason in &sensor.diagnostics {
                    content = content.push(widget::text::body(sensor.name.clone())).push(evidence_view(reason.clone()));
                }
                if !sensor.reachable || (sensor.temperature_c.is_none() && sensor.illuminance_lux.is_none() && sensor.motion.is_none()) {
                    content = content.push(widget::text::caption(format!("{}: {}", sensor.name, tr(if !sensor.reachable { "Unreachable" } else { "No device readings available" }))));
                }
                if !self.expanded_diagnostic_readings.contains("Hue") { continue; }
                let mut values = Vec::new();
                if let Some(v) = sensor.temperature_c { values.push(format_temperature(v, &self.settings.temperature_unit)); }
                if let Some(v) = sensor.illuminance_lux { values.push(format!("{v:.1} lx")); }
                if let Some(v) = sensor.motion { values.push(format!("{}: {}", tr("Motion"), tr(if v { "Yes" } else { "No" }))); }
                let detail = if !sensor.reachable { tr("Unreachable").to_owned() } else if values.is_empty() { tr("No device readings available").to_owned() } else { values.join(" · ") };
                content = content.push(widget::text::body(sensor.name.clone())).push(widget::text::caption(detail));
            }
            content = content.push(widget::divider::horizontal::default()).push(widget::text::title3("Netatmo"));
            let available = self.netatmo_sensors.iter().filter(|s| s.reachable && s.diagnostic.is_none()).count();
            let (detail, ok) = if crate::monitoring::netatmo_configured(&self.settings) {
                if !self.netatmo_loading && self.netatmo_error.is_none() && !self.netatmo_sensors.is_empty() && available < self.netatmo_sensors.len() {
                    (if available == 0 { tr("Devices found but no usable measurements").to_owned() } else { format!("{}: {available}/{}", tr("Available readings"), self.netatmo_sensors.len()) }, Some(false))
                } else { status(self.netatmo_loading, self.netatmo_error.as_deref(), available > 0) }
            } else { (tr("Not configured").to_owned(), None) };
            content = content.push(diagnostic_status_row(tr("Connection"), detail, ok))
                .push(widget::text::caption(format!("{}: {available}/{}", tr("Available readings"), self.netatmo_sensors.len())));
            if !self.netatmo_sensors.is_empty() {
                content = content.push(readings_button("Netatmo"));
            }
            for sensor in &self.netatmo_sensors {
                if let Some(reason) = self.netatmo_error.as_ref().or(sensor.diagnostic.as_ref()) {
                    content = content.push(widget::text::body(sensor.name.clone()))
                        .push(evidence_view(reason.clone()));
                    continue;
                }
                if !sensor.reachable {
                    content = content.push(widget::text::caption(format!("{}: {}", sensor.name, tr("Unreachable"))));
                    continue;
                }
                if !self.expanded_diagnostic_readings.contains("Netatmo") { continue; }
                let mut values = Vec::new();
                if let Some(v) = sensor.temperature_c { values.push(format_temperature(v, &self.settings.temperature_unit)); }
                if let Some(percent) = sensor.battery_percent { values.push(format!("{}: {percent:.0}%", tr("Battery"))); }
                for (value, unit) in [(sensor.humidity_percent, "%"), (sensor.co2_ppm, "ppm"), (sensor.pressure_hpa, "hPa"), (sensor.noise_db, "dB"), (sensor.rain_mm, "mm"), (sensor.wind_kmh, "km/h")] {
                    if let Some(v) = value { values.push(format!("{v:.1} {unit}")); }
                }
                let reason = self.netatmo_error.as_ref().or(sensor.diagnostic.as_ref());
                content = content.push(widget::text::body(sensor.name.clone()))
                    .push(widget::text::caption(if let Some(reason) = reason { reason.clone() } else if values.is_empty() { tr("No device readings available").to_owned() } else { values.join(" · ") }));
            }
            content = content.push(widget::divider::horizontal::default()).push(widget::text::title3("Blink"));
            if self.settings.blink_enabled {
                let (detail, ok) = status(self.blink_loading, self.blink_error.as_deref(), self.blink_up);
                content = content.push(diagnostic_status_row(tr("Connection"), detail, ok))
                    .push(widget::text::caption(format!("{}: {}", tr("Devices"), self.blink_cameras.len())));
            } else {
                content = content.push(widget::text::caption(tr("Not configured")));
            }
            content = content.push(widget::divider::horizontal::default()).push(widget::text::title3(tr("Weather")));
            if self.settings.weather_enabled {
                let (detail, ok) = status(self.weather_request_in_flight, self.weather_error.as_deref(), self.weather.is_some());
                content = content.push(diagnostic_status_row("OpenWeatherMap", detail, ok));
                let (detail, ok) = status(self.weather_forecast_loading, self.weather_forecast_error.as_deref(), self.weather_forecast.is_some());
                content = content.push(diagnostic_status_row("Open-Meteo", detail, ok))
                    .push(action_button("view-refresh-symbolic", tr("Get 7-day forecast"), Message::FetchForecastFromDiagnostics));
            } else {
                content = content.push(widget::text::caption(tr("Not configured")));
            }
            content = content.push(widget::divider::horizontal::default()).push(widget::text::title3(tr("Diagnostics")))
                .push(action_button("document-save-symbolic", tr("Write debug.txt"), Message::WriteDebugFile))
                .push(action_button("preferences-system-notifications-symbolic", tr("Send test notification"), Message::TestNotification));
            if let Some(status) = &self.settings_status {
                content = content.push(widget::selectable_text::selectable_text(status.as_str()).width(cosmic::iced::Length::Fill));
            }
            content = content
                .push(widget::divider::horizontal::default())
                .push(diagnostic_section_heading(
                    crate::i18n::tr(&self.settings.language, "Application & updates"),
                    crate::i18n::tr(
                        &self.settings.language,
                        "Installed version and release status",
                    ),
                ))
                .push(diagnostic_info_row(
                    crate::i18n::tr(&self.settings.language, "Version"),
                    format!("v{}", env!("CARGO_PKG_VERSION")),
                ))
                .push(diagnostic_status_row(
                    crate::i18n::tr(&self.settings.language, "Latest version"),
                    if self.latest_version_loading {
                        crate::i18n::tr(&self.settings.language, "Checking for updates…")
                            .to_string()
                    } else if let Some(Ok(latest)) = &self.latest_version {
                        if is_newer_version(latest, env!("CARGO_PKG_VERSION")) {
                            format!(
                                "{} · {latest}",
                                crate::i18n::tr(&self.settings.language, "Update available")
                            )
                        } else {
                            format!(
                                "{} · {latest}",
                                crate::i18n::tr(&self.settings.language, "Up to date")
                            )
                        }
                    } else if let Some(Err(error)) = &self.latest_version {
                        format!(
                            "{}: {error}",
                            crate::i18n::tr(&self.settings.language, "Version check failed")
                        )
                    } else {
                        crate::i18n::tr(&self.settings.language, "Not checked yet").to_string()
                    },
                    self.latest_version.as_ref().map(|result| match result {
                        Ok(version) => {
                            is_current_or_newer_version(env!("CARGO_PKG_VERSION"), version)
                        }
                        Err(_) => false,
                    }),
                ))
                .push(action_button(
                    "view-refresh-symbolic",
                    crate::i18n::tr(&self.settings.language, "Check for updates"),
                    Message::CheckLatestVersion,
                ));
            if !self.update_installing
                && self.latest_version.as_ref().is_some_and(|result| {
                    result
                        .as_ref()
                        .is_ok_and(|version| is_newer_version(version, env!("CARGO_PKG_VERSION")))
                })
            {
                content = content.push(action_button(
                    "software-update-available-symbolic",
                    crate::i18n::tr(&self.settings.language, "Install update"),
                    Message::InstallLatestUpdate,
                ));
            }
            if self.update_installing {
                content = content.push(widget::text::caption(crate::i18n::tr(
                    &self.settings.language,
                    "Installing update…",
                )));
            }
            if let Some(status) = &self.update_status {
                content = content.push(widget::text::caption(status.clone()));
            }


        }
        content.finish().spacing(spacing.space_s)
            .padding(spacing.space_s)
            .width(cosmic::iced::Length::Fill).into()
    }
}
