use ferrohost_contracts::{
    Adapter, AdapterDescriptor, Catalog, ColourToken, EffortOption, ModelOption, Provenance,
    VendorCatalog,
};

const BUILT_IN_MODELS: [&str; 5] = [
    "gemini-4-argon",
    "gemini-3.8-flash",
    "claude-opus-5-5",
    "claude-sonnet-5-5",
    MEDIUM_ONLY_MODEL,
];

pub(super) const MEDIUM_ONLY_MODEL: &str = "gpt-oss-120b";
pub(super) const DEFAULT_EFFORT: &str = "medium";
const EFFORTS: [(&str, &str); 3] = [("low", "Low"), (DEFAULT_EFFORT, "Medium"), ("high", "High")];

/// The Antigravity model catalog compiled into the adapter. The application supplies permissions.
#[derive(Debug, Default, Clone, Copy)]
pub struct AntigravityCatalogAdapter;

impl Adapter for AntigravityCatalogAdapter {
    fn vendor_id(&self) -> &'static str {
        "antigravity"
    }
}

impl Catalog for AntigravityCatalogAdapter {
    fn descriptor(&self) -> AdapterDescriptor {
        AdapterDescriptor {
            label: "Google Antigravity".to_owned(),
            colour: ColourToken::Violet,
        }
    }

    fn built_in(&self) -> VendorCatalog {
        VendorCatalog {
            models: BUILT_IN_MODELS.into_iter().map(built_in_model).collect(),
            models_source: Provenance::built_in(),
            permission_modes: Vec::new(),
            permission_presets: Vec::new(),
            permission_source: Provenance::built_in(),
        }
    }
}

fn built_in_model(id: &str) -> ModelOption {
    let efforts: Vec<_> = EFFORTS
        .into_iter()
        .filter(|&(effort, _)| id != MEDIUM_ONLY_MODEL || effort == DEFAULT_EFFORT)
        .map(|(id, label)| EffortOption {
            id: id.to_owned(),
            label: Some(label.to_owned()),
        })
        .collect();
    ModelOption {
        id: id.to_owned(),
        label: None,
        is_default: false,
        effort_required: efforts.len() > 1,
        efforts,
        default_effort: Some(DEFAULT_EFFORT.to_owned()),
        context_window: None,
        selectable_windows: Vec::new(),
    }
}

pub(super) fn is_effort(value: &str) -> bool {
    EFFORTS.iter().any(|&(effort, _)| effort == value)
}

/// Split a trailing `-low`, `-medium` or `-high` from a nonempty model base.
pub fn split_agy_thinking_suffix(model_id: &str) -> (String, Option<String>) {
    match model_id.rsplit_once('-') {
        Some((base, effort)) if !base.is_empty() && is_effort(effort) => {
            (base.to_owned(), Some(effort.to_owned()))
        }
        _ => (model_id.to_owned(), None),
    }
}

/// Format the native `agy --model` value. An explicit supported effort replaces the suffix.
pub fn agy_cli_model_id(model: &str, thinking_level: Option<&str>) -> String {
    let model = model.trim().to_ascii_lowercase();
    if model.is_empty() {
        return String::new();
    }
    let (base, existing) = split_agy_thinking_suffix(&model);
    let base = match base.as_str() {
        "argon" | "argon-4" | "argon-4.0" | "gemini-4.0-argon" => "gemini-4-argon",
        other => other,
    };
    if base == MEDIUM_ONLY_MODEL {
        return format!("{base}-{DEFAULT_EFFORT}");
    }
    let explicit = thinking_level
        .map(|effort| effort.trim().to_ascii_lowercase())
        .filter(|effort| is_effort(effort));
    let effort = explicit
        .as_deref()
        .or(existing.as_deref())
        .unwrap_or(DEFAULT_EFFORT);
    format!("{base}-{effort}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrohost_contracts::CatalogContext;
    use std::path::Path;
    use std::time::Instant;

    #[test]
    fn built_in_catalog_preserves_model_order_and_effort_choices() {
        let adapter = AntigravityCatalogAdapter;
        assert_eq!(adapter.vendor_id(), "antigravity");
        assert_eq!(
            adapter.descriptor(),
            AdapterDescriptor {
                label: "Google Antigravity".into(),
                colour: ColourToken::Violet,
            }
        );

        let catalog = adapter.built_in();
        assert_eq!(catalog.models_source, Provenance::built_in());
        assert_eq!(catalog.permission_source, Provenance::built_in());
        assert!(catalog.permission_modes.is_empty());
        assert!(catalog.permission_presets.is_empty());
        assert_eq!(
            catalog
                .models
                .iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            [
                "gemini-4-argon",
                "gemini-3.8-flash",
                "claude-opus-5-5",
                "claude-sonnet-5-5",
                "gpt-oss-120b",
            ]
        );
        for model in &catalog.models {
            let medium_only = model.id == "gpt-oss-120b";
            let expected: &[(&str, Option<&str>)] = if medium_only {
                &[("medium", Some("Medium"))]
            } else {
                &[
                    ("low", Some("Low")),
                    ("medium", Some("Medium")),
                    ("high", Some("High")),
                ]
            };
            assert_eq!(
                model
                    .efforts
                    .iter()
                    .map(|effort| (effort.id.as_str(), effort.label.as_deref()))
                    .collect::<Vec<_>>(),
                expected,
            );
            assert_eq!(model.default_effort.as_deref(), Some("medium"));
            assert_eq!(model.effort_required, !medium_only);
            assert!(!model.is_default);
            assert!(model.label.is_none());
            assert!(model.context_window.is_none());
            assert!(model.selectable_windows.is_empty());
        }
        assert_eq!(catalog.validate(), Ok(()));
    }

    #[test]
    fn catalog_returns_the_built_in_answer_without_vendor_access() {
        let adapter = AntigravityCatalogAdapter;
        let context = CatalogContext::new(
            Some(Path::new("unused-vendor-home")),
            &|_| panic!("the built-in catalog does not read the environment"),
            Instant::now(),
        );
        assert!(!adapter.reads_vendor_files());
        assert_eq!(adapter.catalog(&context).unwrap(), adapter.built_in());
    }

    #[test]
    fn launch_model_id_applies_the_same_effort_rules() {
        let cases = [
            ("", None, ""),
            ("  \t", Some("low"), ""),
            ("  Gemini-4-Argon-Low  ", None, "gemini-4-argon-low"),
            ("argon-4.0-low", Some(" HIGH "), "gemini-4-argon-high"),
            ("gemini-4.0-argon", Some("unknown"), "gemini-4-argon-medium"),
            (
                "gemini-3.8-flash-low",
                Some("unknown"),
                "gemini-3.8-flash-low",
            ),
            ("gpt-oss-120b-high", Some("low"), "gpt-oss-120b-medium"),
            ("future-model", None, "future-model-medium"),
        ];
        for (id, effort, expected) in cases {
            assert_eq!(agy_cli_model_id(id, effort), expected);
        }
    }

    #[test]
    fn thinking_suffix_parsing_preserves_unknown_and_empty_bases() {
        let cases = [
            ("gemini-4-argon-high", "gemini-4-argon", Some("high")),
            (
                "gemini-3.8-flash-medium",
                "gemini-3.8-flash",
                Some("medium"),
            ),
            ("future-model-low", "future-model", Some("low")),
            ("future-model", "future-model", None),
            ("future-model-HIGH", "future-model-HIGH", None),
            ("-high", "-high", None),
        ];
        for (id, base, effort) in cases {
            let (actual_base, actual_effort) = split_agy_thinking_suffix(id);
            assert_eq!(actual_base, base);
            assert_eq!(actual_effort.as_deref(), effort);
        }
    }
}
