// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Texts. English is written in the code, every other language is one JSON file in `ui/lang`
//! that core and interface share: `{"English text with {value}": "Übersetzung mit {value}"}`.
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{OnceLock, RwLock};

/// Add a language here and as `ui/lang/<code>.json`.
const CATALOGS: [(&str, &str); 1] = [("de", include_str!("../../ui/lang/de.json"))];

static CURRENT: RwLock<&str> = RwLock::new("en");

fn catalogs() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static ALL: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();
    ALL.get_or_init(|| CATALOGS.iter().map(|(code, json)| (*code, serde_json::from_str(json).expect("ui/lang is valid JSON"))).collect())
}

/// Unknown languages fall back to English.
pub fn set(code: &str) {
    *CURRENT.write().unwrap() = CATALOGS.iter().map(|c| c.0).find(|c| *c == code).unwrap_or("en");
}

/// Code of the current language, e.g. "de".
pub fn current() -> &'static str {
    *CURRENT.read().unwrap()
}

/// Translates a text into the current language. Use [`crate::tr!`] instead.
pub fn text(source: &str) -> String {
    translate(current(), source)
}

fn translate(lang: &str, source: &str) -> String {
    catalogs().get(lang).and_then(|c| c.get(source)).map_or(source, String::as_str).to_string()
}

/// Translates a text and fills in `{name}` placeholders. Use [`crate::tr!`] instead.
pub fn fill(source: &str, values: &[(&str, &dyn Display)]) -> String {
    values.iter().fold(text(source), |t, (k, v)| t.replace(&format!("{{{k}}}"), &v.to_string()))
}

/// "29.97" → "29,97" where that is how people write it.
pub fn decimal(number: impl Display) -> String {
    let n = number.to_string();
    if current() == "de" {
        n.replace('.', ",")
    } else {
        n
    }
}

/// `tr!("Camera refused ({code})", code = 5)`
#[macro_export]
macro_rules! tr {
    ($s:literal) => { $crate::i18n::text($s) };
    ($s:literal, $($k:ident = $v:expr),+ $(,)?) => { $crate::i18n::fill($s, &[$((stringify!($k), &$v)),+]) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_and_fallback() {
        assert_eq!(translate("de", "Camera not found"), "Kamera nicht gefunden");
        assert_eq!(translate("de", "no such text"), "no such text");
        assert_eq!(translate("en", "Camera not found"), "Camera not found");
        assert_eq!(fill("{a} and {b}", &[("a", &1), ("b", &"x")]), "1 and x");
    }

    /// Placeholders decide whether a message is complete, so they have to survive translation.
    #[test]
    fn placeholders_match() {
        let names = |s: &str| {
            let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0.to_string()).collect();
            v.sort();
            v
        };
        for (lang, c) in catalogs() {
            for (k, v) in c {
                assert_eq!(names(k), names(v), "{lang}: {k}");
                assert!(!v.trim().is_empty(), "{lang}: {k}");
            }
        }
    }
}
