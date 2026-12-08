//! FRITZ TR-064/SOAP service discovery, authentication and router metadata.
use super::{FritzSettings, FritzBoxSystemInfo, FritzWanLinkInfo, record_http_response_with_method};
use super::transport::{read_xml_response, read_xml_response_with_method};
use md5::{Digest, Md5};
use reqwest::Client;
use roxmltree::Document;
use std::{collections::HashMap, time::Duration};

fn upnp_control_url(base: &str, path: &str) -> Option<reqwest::Url> {
    let mut url = reqwest::Url::parse(base).ok()?;
    let port = if url.scheme() == "https" {
        49_443
    } else {
        49_000
    };
    url.set_port(Some(port)).ok()?;
    url.set_path(path);
    url.set_query(None);
    url.set_fragment(None);
    Some(url)
}

pub(super) fn wan_common_interface_url(base: &str) -> Option<reqwest::Url> {
    upnp_control_url(base, "/igdupnp/control/WANCommonIFC1")
}

pub(super) fn device_info_url(base: &str) -> Option<reqwest::Url> {
    upnp_control_url(base, "/upnp/control/deviceinfo")
}

fn parse_optional_text(document: &Document<'_>, name: &str) -> Option<String> {
    document
        .descendants()
        .find(|node| node.has_tag_name(name))?
        .text()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

pub(super) fn parse_device_info(xml: &str) -> Option<FritzBoxSystemInfo> {
    let document = Document::parse(xml).ok()?;
    let uptime_seconds =
        parse_optional_text(&document, "NewUpTime").and_then(|value| value.parse::<u64>().ok());
    Some(FritzBoxSystemInfo {
        manufacturer: parse_optional_text(&document, "NewManufacturerName"),
        model: parse_optional_text(&document, "NewModelName"),
        product_class: parse_optional_text(&document, "NewProductClass"),
        hardware_version: parse_optional_text(&document, "NewHardwareVersion"),
        software_version: parse_optional_text(&document, "NewSoftwareVersion"),
        uptime_seconds,
        wan: None,
    })
}

pub(super) fn parse_wan_link_info(xml: &str) -> Option<FritzWanLinkInfo> {
    let document = Document::parse(xml).ok()?;
    let read_rate = |name: &str| {
        document
            .descendants()
            .find(|node| node.has_tag_name(name))?
            .text()?
            .trim()
            .parse::<u64>()
            .ok()
    };
    Some(FritzWanLinkInfo {
        access_type: parse_optional_text(&document, "NewWANAccessType"),
        physical_link_status: parse_optional_text(&document, "NewPhysicalLinkStatus"),
        download_bits_per_second: read_rate("NewLayer1DownstreamMaxBitRate"),
        upload_bits_per_second: read_rate("NewLayer1UpstreamMaxBitRate"),
    })
}

// SOAP authentication is independent of the Smart Home SID.
fn soap_digest(challenge: &str, path: &str, username: &str, password: &str) -> Option<String> {
    let (scheme, parameters) = challenge.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("Digest") { return None; }
    let mut fields = HashMap::new();
    let mut rest = parameters.trim();
    while !rest.is_empty() {
        let (key, value) = rest.split_once('=')?;
        let value = value.trim_start();
        let (field, tail) = if let Some(quoted) = value.strip_prefix('"') {
            quoted.split_once('"')?
        } else {
            value.split_once(',').unwrap_or((value, ""))
        };
        fields.insert(key.trim().to_ascii_lowercase(), field.trim());
        rest = tail.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
    }
    let realm = *fields.get("realm")?;
    let nonce = *fields.get("nonce")?;
    if fields.get("algorithm").is_some_and(|algorithm| !algorithm.eq_ignore_ascii_case("MD5")) {
        return None;
    }
    let hash = |value: &str| hex::encode(Md5::digest(value.as_bytes()));
    let ha1 = hash(&format!("{username}:{realm}:{password}"));
    let ha2 = hash(&format!("POST:{path}"));
    let cnonce = hash(&format!("{nonce}:{}", chrono::Utc::now().timestamp_nanos_opt()?));
    let quote = |value: &str| value.replace('\\', "\\\\").replace('"', "\\\"");
    let (digest, extra) = if let Some(qop) = fields.get("qop") {
        if !qop.split(',').any(|value| value.trim() == "auth") { return None; }
        (hash(&format!("{ha1}:{nonce}:00000001:{cnonce}:auth:{ha2}")),
            format!(", qop=auth, nc=00000001, cnonce=\"{cnonce}\""))
    } else {
        (hash(&format!("{ha1}:{nonce}:{ha2}")), String::new())
    };
    let opaque = fields.get("opaque").map(|value| format!(", opaque=\"{}\"", quote(value))).unwrap_or_default();
    Some(format!("Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{}\", response=\"{digest}\", algorithm=MD5{extra}{opaque}",
        quote(username), quote(realm), quote(nonce), quote(path)))
}

fn parse_box_info(xml: &str) -> Option<FritzBoxSystemInfo> {
    let document = Document::parse(xml).ok()?;
    let root = document.root_element();
    if root.tag_name().name() != "BoxInfo" {
        return None;
    }
    let model = parse_optional_text(&document, "Name");
    let software_version = parse_optional_text(&document, "Version");
    if model.is_none() && software_version.is_none() {
        return None;
    }
    Some(FritzBoxSystemInfo {
        manufacturer: None,
        model,
        product_class: None,
        hardware_version: None,
        software_version,
        uptime_seconds: None,
        wan: None,
    })
}

pub(super) async fn fetch_box_info(client: &Client, base: &str) -> Option<FritzBoxSystemInfo> {
    let response = client.get(format!("{base}/jason_boxinfo.xml")).send().await.ok()?;
    let xml = read_xml_response(response, "FRITZ!Box identity request failed").await.ok()?;
    parse_box_info(&xml)
}

pub(super) const DEVICE_INFO_SERVICE: &str = "urn:dslforum-org:service:DeviceInfo:1";
pub(super) const WAN_SERVICE: &str = "urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1";

/// Resolve only local control URLs. Never send router credentials to a host
/// or port supplied by a service description.
fn discover_control_url(xml: &str, description: &reqwest::Url, service: &str) -> Option<reqwest::Url> {
    let document = Document::parse(xml).ok()?;
    for node in document.descendants().filter(|node| node.has_tag_name("service")) {
        let child = |name| node.children().find(|child| child.has_tag_name(name)).and_then(|child| child.text()).map(str::trim);
        if child("serviceType") != Some(service) {
            continue;
        }
        let Some(url) = child("controlURL").and_then(|path| description.join(path).ok()) else { continue; };
        if url.origin() == description.origin() && url.username().is_empty()
            && url.password().is_none() && url.query().is_none() && url.fragment().is_none() {
            return Some(url);
        }
    }
    None
}

pub(super) struct FritzSoapClient<'a> {
    client: &'a Client,
    settings: &'a FritzSettings,
    description: Option<(reqwest::Url, String)>,
}

impl<'a> FritzSoapClient<'a> {
    pub(super) async fn new(client: &'a Client, settings: &'a FritzSettings) -> Self {
        let description = async {
            let url = upnp_control_url(settings.url.trim_end_matches('/'), "/tr64desc.xml")?;
            let response = client.get(url.clone()).send().await.ok()?;
            if response.url().origin() != url.origin() { return None; }
            let xml = read_xml_response(response, "FRITZ!Box service discovery failed").await.ok()?;
            Some((url, xml))
        };
        Self {
            client,
            settings,
            description: tokio::time::timeout(Duration::from_secs(2), description).await.ok().flatten(),
        }
    }

    pub(super) fn endpoint(&self, service: &str, fallback: fn(&str) -> Option<reqwest::Url>) -> Option<reqwest::Url> {
        self.description.as_ref()
            .and_then(|(url, xml)| discover_control_url(xml, url, service))
            .or_else(|| fallback(self.settings.url.trim_end_matches('/')))
    }

    pub(super) async fn call(&self, endpoint: reqwest::Url, service: &str, action: &str) -> Result<(u16, String), String> {
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
            <s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"
              s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
              <s:Body><u:{action} xmlns:u="{service}"></u:{action}></s:Body>
            </s:Envelope>"#
        );
        let request = || self.client.post(endpoint.clone())
            .header(reqwest::header::CONTENT_TYPE, "text/xml; charset=\"utf-8\"")
            .header("SOAPACTION", format!("\"{service}#{action}\""))
            .body(body.clone());
        let mut response = request().send().await.map_err(|error| error.without_url().to_string())?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            record_http_response_with_method(response.url(), response.status(), "POST");
            if response.url() != &endpoint {
                return Err("FRITZ!Box SOAP authentication refused after redirect".into());
            }
            let authorization = response.headers().get_all(reqwest::header::WWW_AUTHENTICATE)
                .iter().filter_map(|header| header.to_str().ok())
                .find_map(|challenge| soap_digest(challenge, endpoint.path(), &self.settings.username, &self.settings.password))
                .ok_or_else(|| "FRITZ!Box SOAP authentication challenge unsupported".to_string())?;
            response = request().header(reqwest::header::AUTHORIZATION, authorization)
                .send().await.map_err(|error| error.without_url().to_string())?;
        }
        let status = response.status().as_u16();
        let xml = read_xml_response_with_method(response, "FRITZ!Box SOAP request failed", "POST").await?;
        if Document::parse(&xml).ok().is_some_and(|doc| doc.descendants().any(|node| node.has_tag_name("Fault"))) {
            return Err("FRITZ!Box SOAP service returned a fault".into());
        }
        Ok((status, xml))
    }

    pub(super) async fn device_info(&self) -> Option<FritzBoxSystemInfo> {
        let endpoint = self.endpoint(DEVICE_INFO_SERVICE, device_info_url)?;
        match self.call(endpoint, DEVICE_INFO_SERVICE, "GetInfo").await {
            Ok((_, xml)) => parse_device_info(&xml),
            Err(error) => {
                crate::diagnostics::debug(format!("FRITZ DeviceInfo: {error}"));
                None
            }
        }
    }

    pub(super) async fn wan_info(&self) -> Option<FritzWanLinkInfo> {
        let endpoint = self.endpoint(WAN_SERVICE, wan_common_interface_url)?;
        match self.call(endpoint, WAN_SERVICE, "GetCommonLinkProperties").await {
            Ok((_, xml)) => parse_wan_link_info(&xml),
            Err(error) => {
                crate::diagnostics::debug(format!("FRITZ WAN information: {error}"));
                None
            }
        }
    }
}
