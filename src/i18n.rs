//! Multilingual interface translations with desktop locale detection.

use std::env;

use chrono::Datelike;

/// Format dates using the system LC_TIME category, independently of the UI language.
/// A private locale avoids changing the process-wide locale on the UI thread.
pub fn system_date(date: chrono::NaiveDate) -> String {
    system_calendar_label(date, c"%x", "%Y-%m-%d")
}

pub(crate) fn system_month(date: chrono::NaiveDate) -> String {
    system_calendar_label(date, c"%B %Y", "%Y-%m")
}

pub(crate) fn system_weekday(date: chrono::NaiveDate) -> String {
    system_calendar_label(date, c"%a", "%a")
}

fn system_calendar_label(date: chrono::NaiveDate, format: &std::ffi::CStr, fallback: &str) -> String {
    format_date_in_locale(date, c"", format)
        .or_else(|| format_date_in_locale(date, c"C", format))
        .unwrap_or_else(|| date.format(fallback).to_string())
}

fn format_date_in_locale(date: chrono::NaiveDate, name: &std::ffi::CStr, format: &std::ffi::CStr) -> Option<String> {
    // All pointers refer to live local storage; the locale is released after use.
    unsafe {
        let locale = libc::newlocale(libc::LC_TIME_MASK, name.as_ptr(), std::ptr::null_mut());
        if locale.is_null() {
            return None;
        }
        let mut tm: libc::tm = std::mem::zeroed();
        tm.tm_year = date.year().checked_sub(1900).unwrap_or_default();
        tm.tm_mon = date.month0() as libc::c_int;
        tm.tm_mday = date.day() as libc::c_int;
        tm.tm_wday = date.weekday().num_days_from_sunday() as libc::c_int;
        tm.tm_yday = date.ordinal0() as libc::c_int;
        let mut buffer = [0_u8; 256];
        let length = libc::strftime_l(
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            format.as_ptr(),
            &tm,
            locale,
        );
        libc::freelocale(locale);
        if length == 0 {
            return None;
        }
        String::from_utf8(buffer[..length].to_vec()).ok()
    }
}

/// Keep an explicitly selected supported language instead of silently resetting it to system.
pub fn language_setting(value: &str) -> &'static str {
    match value {
        "en" => "en",
        "de" => "de",
        _ => "system",
    }
}

/// Resolve the configured language. `system` follows the desktop locale.
pub fn language(setting: &str) -> &'static str {
    fn from_locale(value: &str) -> Option<&'static str> {
        let value = value.to_ascii_lowercase();
        let value = value.split(':').next().unwrap_or(&value);
        let value = value.split(['_', '-', '.']).next().unwrap_or(value);
        match value {
            "de" => Some("de"),
            "en" => Some("en"),
            _ => None,
        }
    }

    if setting != "system"
        && let Some(language) = from_locale(setting)
    {
        return language;
    }
    for key in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = env::var(key)
            && let Some(language) = from_locale(&value)
        {
            return language;
        }
    }
    "en"
}

use fluent::{FluentBundle, FluentResource};
use std::collections::HashMap;
use std::sync::LazyLock;

#[path = "locales/keys.rs"]
mod keys;
#[path = "locales/trivia.rs"]
mod trivia;

const RESOURCES: &[(&str, &str)] = &[
    ("en", concat!(include_str!("locales/en.ftl"), "\n", include_str!("locales/trivia-en.ftl"))),
    ("de", concat!(include_str!("locales/de.ftl"), "\n", include_str!("locales/trivia-de.ftl"))),
];

type Messages = HashMap<&'static str, &'static str>;

// Format the fixed, argument-free interface messages once. The existing public API
// returns static strings, so keep only these bounded, immutable cached results.
// No Fluent parsing, formatting, allocation or linear scan occurs on hover.
fn catalogs() -> &'static HashMap<&'static str, Messages> {
    static CATALOGS: LazyLock<HashMap<&'static str, Messages>> = LazyLock::new(|| {
        RESOURCES.iter().map(|&(locale, source)| {
            let resource = FluentResource::try_new(source.to_owned())
                .unwrap_or_else(|(_, errors)| panic!("invalid Fluent resource {locale}: {errors:?}"));
            let mut bundle = FluentBundle::new(vec![locale.parse().expect("valid locale")]);
            bundle.set_use_isolating(false);
            bundle.add_resource(resource).expect("unique Fluent message IDs");
            let mut messages = HashMap::new();
            for id in keys::KEYS.iter().map(|&(_, id)| id).chain(trivia::DATE_KEYS.iter().copied()) {
                if let Some(pattern) = bundle.get_message(id).and_then(|message| message.value()) {
                    let mut errors = Vec::new();
                    let value = bundle.format_pattern(pattern, None, &mut errors).into_owned();
                    assert!(errors.is_empty(), "invalid Fluent message {locale}/{id}: {errors:?}");
                    let value: &'static str = Box::leak(value.into_boxed_str());
                    messages.insert(id, value);
                }
            }
            (locale, messages)
        }).collect()
    });
    &CATALOGS
}

/// Translate an English source string; unknown strings fall back to English.
/// All languages use the same Fluent catalog and lookup path.
pub fn tr(setting: &str, key: &'static str) -> &'static str {
    static IDS: LazyLock<HashMap<&'static str, &'static str>> =
        LazyLock::new(|| keys::KEYS.iter().copied().collect());
    let Some(id) = IDS.get(key) else { return key; };
    translated_message(setting, id).unwrap_or(key)
}

fn translated_message(setting: &str, id: &str) -> Option<&'static str> {
    let catalogs = catalogs();
    catalogs.get(language(setting))
        .and_then(|messages| messages.get(id))
        .or_else(|| catalogs.get("en").and_then(|messages| messages.get(id)))
        .copied()
}

/// Date-specific computing history and geek culture, available offline.
pub(crate) fn daily_trivia(setting: &str, date: chrono::NaiveDate) -> &'static str {
    translated_message(setting, trivia::key(date)).expect("complete daily trivia calendar")
}

/// The summary is formatted only on clipboard requests, not during UI rendering.
pub(crate) fn summary_bundle(setting: &str) -> FluentBundle<FluentResource> {
    let (locale, source) = if language(setting) == "de" {
        ("de", include_str!("locales/summary-de.ftl"))
    } else {
        ("en", include_str!("locales/summary-en.ftl"))
    };
    let mut bundle = FluentBundle::new(vec![locale.parse().expect("valid locale")]);
    bundle.set_use_isolating(false);
    bundle.add_resource(FluentResource::try_new(source.to_owned())
        .unwrap_or_else(|(_, errors)| panic!("invalid summary resource: {errors:?}")))
        .expect("unique summary message IDs");
    bundle
}
