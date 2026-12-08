//! FRITZ HTTP transport and SID authentication.
use super::{FritzSettings, find_text, record_http_response_with_method, validate_settings};
use md5::{Digest, Md5};
use reqwest::Client;
use roxmltree::Document;
use std::{fs, time::Duration};

fn challenge_response(challenge: &str, password: &str) -> String {
    let input = format!("{challenge}-{password}");
    let utf16le: Vec<u8> = input.encode_utf16().flat_map(u16::to_le_bytes).collect();
    hex::encode(Md5::digest(utf16le))
}

fn decode_xml_response(bytes: &[u8], context: &str) -> Result<String, String> {
    String::from_utf8(bytes.to_vec())
        .map_err(|error| format!("{context}: response is not valid UTF-8: {error}"))
}

#[allow(clippy::too_many_arguments)] // Keep HTTP diagnostic fields explicit at the call site.
fn format_response_read_error(
    context: &str,
    url_path: &str,
    status: reqwest::StatusCode,
    version: reqwest::Version,
    content_type: Option<&str>,
    content_length: Option<&str>,
    connection: Option<&str>,
    error: &reqwest::Error,
) -> String {
    let error_kind = if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connection"
    } else if error.is_body() {
        "body"
    } else if error.is_decode() {
        "decode"
    } else {
        "other"
    };

    format!(
        "{context}: failed to read response body\\n         Request path: {url_path}\\n         HTTP status: {status}\\n         HTTP version: {version:?}\\n         Content-Type: {}\\n         Content-Length: {}\\n         Connection: {}\\n         Error category: {error_kind}\\n         Error: {error}\\n         Error details: {error:?}",
        content_type.unwrap_or("<missing>"),
        content_length.unwrap_or("<missing>"),
        connection.unwrap_or("<missing>"),
    )
}

fn is_fritzbox_unclean_tls_eof_details(details: &str) -> bool {
    // rustls reports a close-delimited response as UnexpectedEof when some
    // FRITZ!Box firmware closes TLS without sending close_notify. Keep this
    // exception narrow: it must be that exact TLS shutdown error.
    details.contains("UnexpectedEof") && details.contains("close_notify")
}

fn is_fritzbox_unclean_tls_eof(error: &reqwest::Error) -> bool {
    is_fritzbox_unclean_tls_eof_details(&format!("{error:?}"))
}

fn is_complete_protocol_payload(bytes: &[u8]) -> bool {
    let Ok(body) = std::str::from_utf8(bytes) else {
        return false;
    };

    // FRITZ!Box endpoints normally return XML. The switch endpoints also
    // legitimately return the scalar values "0" and "1".
    let body = body.trim();
    body == "0" || body == "1" || Document::parse(body).is_ok()
}

// Avoid unbounded device-info responses exhausting the panel process.
const MAX_FRITZ_XML_BYTES: usize = 4 * 1024 * 1024;

fn xml_chunk_fits(current: usize, incoming: usize) -> bool {
    incoming <= MAX_FRITZ_XML_BYTES.saturating_sub(current)
}

pub(super) async fn read_xml_response(response: reqwest::Response, context: &str) -> Result<String, String> {
    read_xml_response_with_method(response, context, "GET").await
}

pub(super) async fn read_xml_response_with_method(
    mut response: reqwest::Response,
    context: &str,
    method: &'static str,
) -> Result<String, String> {
    let status = response.status();
    record_http_response_with_method(response.url(), status, method);
    if !status.is_success() {
        return Err(format!("{context}: HTTP {status}"));
    }

    let url_path = response.url().path().to_string();
    let version = response.version();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let content_length = response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let connection = response
        .headers()
        .get(reqwest::header::CONNECTION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);

    if response
        .content_length()
        .is_some_and(|length| length > MAX_FRITZ_XML_BYTES as u64)
    {
        return Err(format!(
            "{context}: response exceeds the 4 MiB safety limit"
        ));
    }

    // Read incrementally: Response::bytes() discards already-received bytes
    // when the TLS layer reports an unclean EOF. Keeping chunks lets us verify
    // that the complete application payload arrived before accepting that one
    // known FRITZ!Box shutdown defect.
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if !xml_chunk_fits(bytes.len(), chunk.len()) {
                    return Err(format!(
                        "{context}: response exceeds the 4 MiB safety limit"
                    ));
                }
                bytes.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(error)
                if content_length.is_none()
                    && connection
                        .as_deref()
                        .is_some_and(|value| value.eq_ignore_ascii_case("close"))
                    && is_fritzbox_unclean_tls_eof(&error)
                    && is_complete_protocol_payload(&bytes) =>
            {
                break;
            }
            Err(error) => {
                return Err(format_response_read_error(
                    context,
                    &url_path,
                    status,
                    version,
                    content_type.as_deref(),
                    content_length.as_deref(),
                    connection.as_deref(),
                    &error,
                ));
            }
        }
    }

    decode_xml_response(&bytes, context)
}

fn load_ca_certificate(path: &str) -> Result<Option<reqwest::Certificate>, String> {
    if path.trim().is_empty() {
        return Ok(None);
    }
    let certificate_pem = fs::read(path)
        .map_err(|error| format!("Cannot read FRITZ!Box CA certificate {path}: {error}"))?;
    const PEM_BEGIN: &[u8] = b"-----BEGIN CERTIFICATE-----";
    const PEM_END: &[u8] = b"-----END CERTIFICATE-----";
    if !certificate_pem
        .windows(PEM_BEGIN.len())
        .any(|window| window == PEM_BEGIN)
        || !certificate_pem
            .windows(PEM_END.len())
            .any(|window| window == PEM_END)
    {
        return Err(format!(
            "Invalid FRITZ!Box CA certificate {path}: expected a PEM-encoded certificate"
        ));
    }
    let certificate = reqwest::Certificate::from_pem(&certificate_pem)
        .map_err(|error| format!("Invalid FRITZ!Box CA certificate {path}: {error}"))?;
    Ok(Some(certificate))
}

pub(super) async fn authenticated_client(settings: &FritzSettings) -> Result<(Client, String), String> {
    validate_settings(settings, false)?;
    let mut builder = Client::builder().timeout(Duration::from_secs(10));
    if let Some(certificate) = load_ca_certificate(&settings.ca_cert_path)? {
        builder = builder.add_root_certificate(certificate);
    }
    if settings.allow_invalid_certs {
        builder = builder.danger_accept_invalid_certs(true);
    }
    let client = builder.build().map_err(|error| error.to_string())?;
    let base = settings.url.trim_end_matches('/');
    let challenge_http_response = client
        .get(format!("{base}/login_sid.lua"))
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box connection failed: {error}"))?;
    let challenge_xml = read_xml_response(
        challenge_http_response,
        "FRITZ!Box challenge request failed",
    )
    .await?;
    let challenge_document =
        Document::parse(&challenge_xml).map_err(|error| format!("Invalid login XML: {error}"))?;
    let challenge = find_text(&challenge_document, "Challenge")
        .ok_or_else(|| "FRITZ!Box did not return a login challenge".to_string())?
        .to_string();
    let response = format!(
        "{challenge}-{}",
        challenge_response(&challenge, &settings.password)
    );
    let sid_response = client
        .get(format!("{base}/login_sid.lua"))
        .query(&[
            ("username", settings.username.as_str()),
            ("response", response.as_str()),
        ])
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box login request failed: {error}"))?;
    let sid_xml = read_xml_response(sid_response, "FRITZ!Box login request failed").await?;
    let sid_document =
        Document::parse(&sid_xml).map_err(|error| format!("Invalid session XML: {error}"))?;
    let sid = find_text(&sid_document, "SID")
        .ok_or_else(|| "FRITZ!Box did not return a session ID".to_string())?;
    if sid == "0000000000000000" {
        return Err("FRITZ!Box authentication failed; check username and password".into());
    }
    Ok((client, sid.to_string()))
}
