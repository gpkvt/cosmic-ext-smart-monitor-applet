//! FRITZ HTTP request telemetry and diagnostic export.
use super::{FritzSettings, FritzBoxSystemInfo};
use super::transport::{authenticated_client, read_xml_response};
use super::soap::{wan_common_interface_url, device_info_url, parse_device_info, parse_wan_link_info, DEVICE_INFO_SERVICE, WAN_SERVICE, FritzSoapClient};
use roxmltree::{Document, Node};
use std::{collections::VecDeque, sync::{LazyLock, Mutex}};

#[derive(Debug, Clone, PartialEq)]
pub struct HttpRequestDiagnostic {
    pub timestamp: String,
    pub method: &'static str,
    pub path: String,
    pub status: u16,
    pub https: bool,
}

static HTTP_REQUEST_LOG: LazyLock<Mutex<VecDeque<HttpRequestDiagnostic>>> =
    LazyLock::new(|| Mutex::new(VecDeque::new()));

pub fn http_request_diagnostics() -> Vec<HttpRequestDiagnostic> {
    HTTP_REQUEST_LOG
        .lock()
        .map(|log| log.iter().cloned().collect())
        .unwrap_or_default()
}

/// Keep journal labels constant: even a malformed configured URL cannot
/// leak query parameters, session IDs or other private network details.
fn syslog_fritz_endpoint(path: &str) -> &'static str {
    match path {
        "/login_sid.lua" => "authentication",
        "/webservices/homeautoswitch.lua" => "Smart Home API",
        "/upnp/control/deviceinfo" => "DeviceInfo SOAP",
        "/jason_boxinfo.xml" => "router identity",
        "/tr64desc.xml" => "TR-064 discovery",
        "/igdupnp/control/WANCommonIFC1" => "WAN SOAP",
        _ => "other endpoint",
    }
}

pub(super) fn record_http_response_with_method(
    url: &reqwest::Url,
    status: reqwest::StatusCode,
    method: &'static str,
) {
    crate::diagnostics::debug(format!(
        "FRITZ HTTP {method} {} responded {} (HTTPS: {})",
        syslog_fritz_endpoint(url.path()),
        status.as_u16(),
        url.scheme() == "https"
    ));
    if let Ok(mut log) = HTTP_REQUEST_LOG.lock() {
        log.push_back(HttpRequestDiagnostic {
            timestamp: chrono::Local::now()
                .format("%Y-%m-%d %H:%M:%S%.3f")
                .to_string(),
            method,
            path: {
                let mut path = url.path().to_string();
                if let Some(command) = url
                    .query_pairs()
                    .find(|(key, _)| key == "switchcmd")
                    .map(|(_, value)| value)
                {
                    path.push_str("?switchcmd=");
                    path.push_str(&command);
                }
                path
            },
            status: status.as_u16(),
            https: url.scheme() == "https",
        });
        while log.len() > 30 {
            log.pop_front();
        }
    }
}

fn redact_device_info_json(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;

    match value {
        Value::Object(mut object) => {
            for key in ["NewSerialNumber", "NewProvisioningCode", "NewDeviceLog"] {
                if object.contains_key(key) {
                    object.insert(key.to_string(), Value::String("<redacted>".into()));
                }
            }
            for child in object.values_mut() {
                *child = redact_device_info_json(std::mem::take(child));
            }
            Value::Object(object)
        }
        Value::Array(values) => {
            Value::Array(values.into_iter().map(redact_device_info_json).collect())
        }
        other => other,
    }
}

fn xml_response_as_json(xml: &str) -> serde_json::Value {
    use serde_json::{Map, Value, json};

    fn node_value(node: Node<'_, '_>) -> Value {
        let mut object = Map::new();
        for attribute in node.attributes() {
            object.insert(format!("@{}", attribute.name()), json!(attribute.value()));
        }
        for child in node.children().filter(|child| child.is_element()) {
            let name = child.tag_name().name().to_string();
            let value = node_value(child);
            match object.get_mut(&name) {
                Some(Value::Array(values)) => values.push(value),
                Some(existing) => {
                    let previous = std::mem::replace(existing, Value::Null);
                    *existing = Value::Array(vec![previous, value]);
                }
                None => {
                    object.insert(name, value);
                }
            }
        }
        let text = node.text().unwrap_or("").trim();
        if object.is_empty() {
            json!(text)
        } else {
            if !text.is_empty() {
                object.insert("#text".into(), json!(text));
            }
            Value::Object(object)
        }
    }

    Document::parse(xml)
        .ok()
        .map(|document| node_value(document.root_element()))
        .unwrap_or_else(|| json!({"raw": xml}))
}

/// Collect a fresh, credential-safe FRITZ!Box endpoint dump for diagnostics.
/// Authentication responses are intentionally represented by status metadata only:
/// they contain a live SID and must never be written to a shareable report.
pub async fn collect_fritzbox_debug_dump(settings: FritzSettings) -> serde_json::Value {
    use serde_json::json;

    let base = settings.url.trim_end_matches('/');
    let mut endpoints = Vec::new();
    let (client, sid) = match authenticated_client(&settings).await {
        Ok(session) => session,
        Err(error) => {
            return json!({
                "base_url": {
                    "scheme": reqwest::Url::parse(base).map(|url| url.scheme().to_string()).unwrap_or_default(),
                    "host": reqwest::Url::parse(base).ok().and_then(|url| url.host_str().map(str::to_string)),
                },
                "authentication": {"success": false, "error": error},
                "endpoints": endpoints,
            });
        }
    };

    // The login endpoint is part of every session. Do not include the SID or
    // the authentication response body in a diagnostic export.
    endpoints.push(json!({
        "name": "authentication",
        "method": "GET",
        "endpoint": "/login_sid.lua",
        "authenticated": true,
        "response_body": "<redacted: session identifier>",
    }));

    let device_response = client
        .get(format!("{base}/webservices/homeautoswitch.lua"))
        .query(&[("sid", sid.as_str()), ("switchcmd", "getdevicelistinfos")])
        .send()
        .await;
    let mut device_xml = None;
    match device_response {
        Ok(response) => {
            let status = response.status().as_u16();
            match read_xml_response(response, "FRITZ!Box debug device-list request failed").await {
                Ok(body) => {
                    device_xml = Some(body.clone());
                    endpoints.push(json!({
                        "name": "device_list_and_all_device_data",
                        "method": "GET",
                        "endpoint": "/webservices/homeautoswitch.lua?switchcmd=getdevicelistinfos",
                        "status": status,
                        "body_json": xml_response_as_json(&body),
                        "body_raw": body,
                    }));
                }
                Err(error) => endpoints.push(json!({
                    "name": "device_list_and_all_device_data",
                    "method": "GET",
                    "endpoint": "/webservices/homeautoswitch.lua?switchcmd=getdevicelistinfos",
                    "status": status,
                    "error": error,
                })),
            }
        }
        Err(error) => endpoints.push(json!({
            "name": "device_list_and_all_device_data",
            "method": "GET",
            "endpoint": "/webservices/homeautoswitch.lua?switchcmd=getdevicelistinfos",
            "error": error.without_url().to_string(),
        })),
    }

    // Query switch state individually for every switch-capable device present
    // in the full inventory response, not just devices selected for the panel.
    if let Some(xml) = device_xml.as_deref()
        && let Ok(document) = Document::parse(xml)
    {
        for device in document
            .descendants()
            .filter(|node| node.has_tag_name("device"))
        {
            let Some(ain) = device.attribute("identifier") else {
                continue;
            };
            if !device.descendants().any(|node| node.has_tag_name("switch")) {
                continue;
            }
            let response = client
                .get(format!("{base}/webservices/homeautoswitch.lua"))
                .query(&[
                    ("sid", sid.as_str()),
                    ("switchcmd", "getswitchstate"),
                    ("ain", ain),
                ])
                .send()
                .await;
            match response {
                Ok(response) => {
                    let status = response.status().as_u16();
                    let device_name = device
                        .children()
                        .find(|node| node.has_tag_name("name"))
                        .and_then(|node| node.text())
                        .unwrap_or("Unnamed device");
                    match read_xml_response(response, "FRITZ!Box debug switch-state request failed")
                        .await
                    {
                        Ok(body) => endpoints.push(json!({
                            "name": "device_switch_state",
                            "method": "GET",
                            "endpoint": "/webservices/homeautoswitch.lua?switchcmd=getswitchstate",
                            "device_name": device_name,
                            "device_ain": ain,
                            "status": status,
                            "body_json": xml_response_as_json(&body),
                            "body_raw": body,
                        })),
                        Err(error) => endpoints.push(json!({
                            "name": "device_switch_state",
                            "method": "GET",
                            "endpoint": "/webservices/homeautoswitch.lua?switchcmd=getswitchstate",
                            "device_name": device_name,
                            "device_ain": ain,
                            "status": status,
                            "error": error,
                        })),
                    }
                }
                Err(error) => endpoints.push(json!({
                    "name": "device_switch_state",
                    "method": "GET",
                    "endpoint": "/webservices/homeautoswitch.lua?switchcmd=getswitchstate",
                    "device_ain": ain,
                    "error": error.without_url().to_string(),
                })),
            }
        }
    }

    let soap = FritzSoapClient::new(&client, &settings).await;
    let mut system_info: Option<FritzBoxSystemInfo> = None;
    for (name, service, action, fallback) in [
        ("device_information", DEVICE_INFO_SERVICE, "GetInfo", device_info_url as fn(&str) -> Option<reqwest::Url>),
        ("wan_common_interface_link_properties", WAN_SERVICE, "GetCommonLinkProperties", wan_common_interface_url),
    ] {
        let Some(endpoint) = soap.endpoint(service, fallback) else { continue; };
        let endpoint_path = endpoint.path().to_string();
        match soap.call(endpoint, service, action).await {
            Ok((status, xml)) => {
                if service == DEVICE_INFO_SERVICE {
                    system_info = parse_device_info(&xml);
                } else if let Some(wan) = parse_wan_link_info(&xml) {
                    system_info.get_or_insert(FritzBoxSystemInfo {
                        manufacturer: None, model: None, product_class: None,
                        hardware_version: None, software_version: None,
                        uptime_seconds: None, wan: None,
                    }).wan = Some(wan);
                }
                // Never export raw DeviceInfo XML, serial numbers or device logs.
                endpoints.push(json!({
                    "name": name, "method": "POST", "endpoint": endpoint_path,
                    "soap_action": format!("{service}#{action}"), "status": status,
                    "body_json": redact_device_info_json(xml_response_as_json(&xml)),
                }));
            }
            Err(error) => endpoints.push(json!({
                "name": name, "method": "POST", "endpoint": endpoint_path,
                "soap_action": format!("{service}#{action}"), "error": error,
            })),
        }
    }

    let system_info_json = system_info.as_ref().map(|info| {
        json!({
            "manufacturer": info.manufacturer,
            "model": info.model,
            "product_class": info.product_class,
            "hardware_version": info.hardware_version,
            "software_version": info.software_version,
            "uptime_seconds": info.uptime_seconds,
            "wan": info.wan.as_ref().map(|wan| json!({
                "access_type": wan.access_type,
                "physical_link_status": wan.physical_link_status,
                "download_bits_per_second": wan.download_bits_per_second,
                "upload_bits_per_second": wan.upload_bits_per_second,
            })),
        })
    });

    json!({
        "system_info": system_info_json,
        "base_url": {
            "scheme": reqwest::Url::parse(base).map(|url| url.scheme().to_string()).unwrap_or_default(),
            "host": reqwest::Url::parse(base).ok().and_then(|url| url.host_str().map(str::to_string)),
        },
        "authentication": {"success": true, "session_id": "<redacted>"},
        "endpoints": endpoints,
    })
}
