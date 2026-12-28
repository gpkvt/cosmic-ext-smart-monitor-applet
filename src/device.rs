//! Shared device identity and provider classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Provider {
    Fritz,
    Tasmota,
    Kasa,
    HueLight,
    HueSensor,
    Netatmo,
    Blink,
    GenericHttp,
    HomeAssistant,
    Mqtt,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DeviceId {
    pub provider: Provider,
    key: String,
}

impl DeviceId {
    pub(crate) fn parse(value: &str) -> Self {
        let key = selection_key(value).to_ascii_uppercase();
        let provider = if key.starts_with("MQTT") {
            Provider::Mqtt
        } else if key.starts_with("HOMEASSISTANT") {
            Provider::HomeAssistant
        } else if key.starts_with("GENERIC") {
            Provider::GenericHttp
        } else if key.starts_with("TASMOTA") {
            Provider::Tasmota
        } else if key.starts_with("KASA") {
            Provider::Kasa
        } else if key.starts_with("HUELIGHT") {
            Provider::HueLight
        } else if key.starts_with("HUESENSOR") {
            Provider::HueSensor
        } else if key.starts_with("BLINK") {
            Provider::Blink
        } else if key.starts_with("NETATMO") {
            Provider::Netatmo
        } else {
            Provider::Fritz
        };
        Self { provider, key }
    }

    pub(crate) fn as_str(&self) -> &str { &self.key }

    /// Keep persisted identity keys compatible with existing layouts.
    pub(crate) fn into_key(self) -> String {
        self.key
    }
}

/// Index external selection keys once at the boundary of a calculation.
pub(crate) fn selection_ids(selection: &std::collections::HashSet<String>) -> std::collections::HashSet<DeviceId> {
    selection.iter().map(|key| DeviceId::parse(key)).collect()
}

/// Selection keys retain their original case.
pub(crate) fn selection_key(value: &str) -> String {
    value.chars().filter(|character| character.is_ascii_alphanumeric()).collect()
}

pub(crate) fn is_tasmota(value: &str) -> bool {
    DeviceId::parse(value).provider == Provider::Tasmota
}

pub(crate) fn is_fritz(value: &str) -> bool { DeviceId::parse(value).provider == Provider::Fritz }
pub(crate) fn is_kasa(value: &str) -> bool { DeviceId::parse(value).provider == Provider::Kasa }
pub(crate) fn is_generic_http(value: &str) -> bool { DeviceId::parse(value).provider == Provider::GenericHttp }
pub(crate) fn is_home_assistant(value: &str) -> bool { DeviceId::parse(value).provider == Provider::HomeAssistant }
pub(crate) fn is_mqtt(value: &str) -> bool { DeviceId::parse(value).provider == Provider::Mqtt }
pub(crate) fn power_provider_name(value: &str) -> &'static str {
    match DeviceId::parse(value).provider {
        Provider::Tasmota => "Tasmota", Provider::Kasa => "Kasa", Provider::GenericHttp => "HTTP", Provider::HomeAssistant => "Home Assistant", Provider::Mqtt => "MQTT", _ => "FRITZ!Box",
    }
}
pub(crate) fn power_provider_label(value: &str) -> &'static str {
    match DeviceId::parse(value).provider {
        Provider::Tasmota => "Tasmota device", Provider::Kasa => "Kasa device", Provider::GenericHttp => "HTTP device", Provider::HomeAssistant => "Home Assistant entity", Provider::Mqtt => "MQTT sensor", _ => "FRITZ!Box device",
    }
}
