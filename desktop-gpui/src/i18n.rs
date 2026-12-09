//! Lightweight 1-JSON-per-language internationalization (`en.json`, `es.json`, `de.json`).
//!
//! Adding a new language requires dropping a single `<code >.json` file in `assets/i18n/`
//! and registering its `AppLanguage` variant here.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const EN_JSON: &str = include_str!("../assets/i18n/en.json");
const ES_JSON: &str = include_str!("../assets/i18n/es.json");
const DE_JSON: &str = include_str!("../assets/i18n/de.json");

static EN_CATALOG: OnceLock<BTreeMap<String, String>> = OnceLock::new();
static ES_CATALOG: OnceLock<BTreeMap<String, String>> = OnceLock::new();
static DE_CATALOG: OnceLock<BTreeMap<String, String>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppLanguage {
    #[default]
    En,
    Es,
    De,
}

impl AppLanguage {
    pub const ALL: [AppLanguage; 3] = [Self::En, Self::Es, Self::De];

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
            Self::De => "de",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Es => "ES",
            Self::De => "DE",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Es => "Español",
            Self::De => "Deutsch",
        }
    }

    /// Parses `"en"`, `"es"`, `"de"` (case-insensitive, including locale tags like `"es-ES"`),
    /// defaulting to [`AppLanguage::En`] for any unrecognized or empty input.
    pub fn from_code(raw: &str) -> Self {
        let primary = raw
            .trim()
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match primary.as_str() {
            "es" => Self::Es,
            "de" => Self::De,
            _ => Self::En,
        }
    }

    pub fn raw_json(self) -> &'static str {
        match self {
            Self::En => EN_JSON,
            Self::Es => ES_JSON,
            Self::De => DE_JSON,
        }
    }
}

fn flatten_value(
    prefix: &str,
    value: &Value,
    out: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let next_key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_value(&next_key, v, out)?;
            }
            Ok(())
        }
        Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
            Ok(())
        }
        other => Err(format!(
            "Unsupported i18n JSON value at key '{prefix}': {other}"
        )),
    }
}

pub fn parse_catalog_json(raw: &str) -> Result<BTreeMap<String, String>, String> {
    let parsed: Value =
        serde_json::from_str(raw).map_err(|err| format!("Invalid i18n JSON: {err}"))?;
    let mut out = BTreeMap::new();
    flatten_value("", &parsed, &mut out)?;
    Ok(out)
}

pub fn catalog_for(lang: AppLanguage) -> &'static BTreeMap<String, String> {
    let lock = match lang {
        AppLanguage::En => &EN_CATALOG,
        AppLanguage::Es => &ES_CATALOG,
        AppLanguage::De => &DE_CATALOG,
    };
    lock.get_or_init(|| {
        parse_catalog_json(lang.raw_json()).expect("embedded i18n JSON pack must be valid")
    })
}

/// Looks up a dot-separated translation key in `lang`, falling back to English (`en.json`)
/// and finally the raw key itself if unknown.
pub fn t(lang: AppLanguage, key: &str) -> &str {
    if let Some(val) = catalog_for(lang).get(key) {
        return val.as_str();
    }
    if lang != AppLanguage::En {
        if let Some(val) = catalog_for(AppLanguage::En).get(key) {
            return val.as_str();
        }
    }
    key
}

/// Looks up a translation key and substitutes `{name}` placeholders.
pub fn t_fmt(lang: AppLanguage, key: &str, params: &[(&str, &str)]) -> String {
    let mut rendered = t(lang, key).to_string();
    for (name, value) in params {
        rendered = rendered.replace(&format!("{{{name}}}"), value);
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn all_language_packs_have_exact_key_parity_and_non_empty_values() {
        let en = parse_catalog_json(EN_JSON).expect("en.json must parse");
        let es = parse_catalog_json(ES_JSON).expect("es.json must parse");
        let de = parse_catalog_json(DE_JSON).expect("de.json must parse");

        assert!(!en.is_empty(), "en.json must not be empty");
        let en_keys: BTreeSet<&String> = en.keys().collect();
        let es_keys: BTreeSet<&String> = es.keys().collect();
        let de_keys: BTreeSet<&String> = de.keys().collect();

        assert_eq!(en_keys, es_keys, "es.json keys must match en.json 100%");
        assert_eq!(en_keys, de_keys, "de.json keys must match en.json 100%");

        for (lang_name, map) in [("en", &en), ("es", &es), ("de", &de)] {
            for (k, v) in map {
                assert!(
                    !v.trim().is_empty(),
                    "{lang_name}.json has empty value for key '{k}'"
                );
            }
        }
    }

    #[test]
    fn all_language_packs_contain_zero_forbidden_terms() {
        const FORBIDDEN_SUBSTRINGS: &[&str] = &[
            "beta",
            "coworker",
            "connector",
            "integration",
            "integración",
            "integracion",
            "--",
            "qwen",
            "mistral",
            "deepseek",
            "gemma",
            "minimax",
            "runpod",
            "vast.ai",
            "coreweave",
            "lambda labs",
            "h100",
            "a100",
        ];
        // Whole-word checks for base model tokens that can appear as substrings of allowed harness names (e.g. Ollama).
        const FORBIDDEN_WORDS: &[&str] = &["llama", "ergo", "kimi"];

        for lang in AppLanguage::ALL {
            let map = catalog_for(lang);
            for (key, value) in map {
                let lc = value.to_ascii_lowercase();
                for forbidden in FORBIDDEN_SUBSTRINGS {
                    assert!(
                        !lc.contains(forbidden),
                        "forbidden term '{forbidden}' found in {}.json[{key}]: {value}",
                        lang.code()
                    );
                }
                for word in lc.split(|c: char| !c.is_alphanumeric()) {
                    for forbidden in FORBIDDEN_WORDS {
                        assert_ne!(
                            word,
                            *forbidden,
                            "forbidden word '{forbidden}' found in {}.json[{key}]: {value}",
                            lang.code()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lookup_translates_falls_back_to_english_and_formats_placeholders() {
        assert_eq!(t(AppLanguage::En, "nav.models"), "Models");
        assert_eq!(t(AppLanguage::Es, "nav.models"), "Modelos");
        assert_eq!(t(AppLanguage::De, "nav.models"), "Modelle");

        assert_eq!(
            t(AppLanguage::En, "onboarding.step1.title"),
            "Choose your language"
        );
        assert_eq!(
            t(AppLanguage::Es, "onboarding.step1.title"),
            "Elige tu idioma"
        );
        assert_eq!(
            t(AppLanguage::De, "onboarding.step1.title"),
            "Wähle deine Sprache"
        );

        assert_eq!(
            t_fmt(
                AppLanguage::En,
                "onboarding.stepProgress",
                &[("step", "1"), ("total", "5")]
            ),
            "Step 1 of 5"
        );
        assert_eq!(
            t_fmt(
                AppLanguage::Es,
                "onboarding.stepProgress",
                &[("step", "2"), ("total", "5")]
            ),
            "Paso 2 de 5"
        );
        assert_eq!(
            t_fmt(
                AppLanguage::De,
                "onboarding.stepProgress",
                &[("step", "4"), ("total", "5")]
            ),
            "Schritt 4 von 5"
        );

        assert_eq!(t(AppLanguage::Es, "nonexistent.key"), "nonexistent.key");
        assert_eq!(AppLanguage::from_code("es-ES"), AppLanguage::Es);
        assert_eq!(AppLanguage::from_code("de_CH"), AppLanguage::De);
        assert_eq!(AppLanguage::from_code("fr"), AppLanguage::En);
        assert_eq!(AppLanguage::from_code(""), AppLanguage::En);
    }
}
