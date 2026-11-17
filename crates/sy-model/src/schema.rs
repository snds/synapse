//! JSON Schema validation for every model v1 schema, offline (standards check, D74).
//!
//! The schemas in schemas/v1 are baked in at build time. Cross-references between them use the
//! `urn:sy:schema:v1:*` ids, resolved from the embedded set; nothing is fetched. Format checks are
//! on, because draft 2020-12 treats `format` as an annotation unless asked.

use std::collections::BTreeMap;

use jsonschema::{Draft, Registry, Validator};
use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/schemas.rs"));

/// Every model v1 schema, compiled and ready to validate.
pub struct Schemas {
    validators: BTreeMap<String, Validator>,
}

impl Schemas {
    /// Compiles the embedded schemas. Fails only if a schema itself is broken.
    pub fn load() -> Result<Self, String> {
        let parsed: Vec<(&str, Value)> = EMBEDDED
            .iter()
            .map(|(name, text)| {
                serde_json::from_str(text)
                    .map(|v| (*name, v))
                    .map_err(|e| format!("{name}: {e}"))
            })
            .collect::<Result<_, _>>()?;
        let mut pairs = Vec::new();
        for (name, schema) in &parsed {
            let id = schema
                .get("$id")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{name}: no $id"))?;
            pairs.push((id.to_owned(), schema.clone()));
        }
        let registry = Registry::new()
            .extend(pairs)
            .and_then(|b| b.prepare())
            .map_err(|e| format!("schema registry: {e}"))?;
        let mut validators = BTreeMap::new();
        for (name, schema) in &parsed {
            // offline(): a reference outside the embedded set fails here instead of being fetched.
            let validator = jsonschema::options()
                .with_draft(Draft::Draft202012)
                .should_validate_formats(true)
                .offline()
                .with_registry(&registry)
                .build(schema)
                .map_err(|e| format!("{name}: {e}"))?;
            validators.insert((*name).to_owned(), validator);
        }
        Ok(Self { validators })
    }

    /// The schema names, such as `tool` or `surface-catalog`.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.validators.keys().map(String::as_str)
    }

    /// Checks `instance` against the named schema. The error lists each problem with its path.
    pub fn validate(&self, name: &str, instance: &Value) -> Result<(), Vec<String>> {
        let v = self
            .validators
            .get(name)
            .ok_or_else(|| vec![format!("no schema named {name}")])?;
        let errors: Vec<String> = v
            .iter_errors(instance)
            .map(|e| format!("{}: {}", e.instance_path(), e))
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// One field of a frontmatter form, built from a node type's schema (Stage 2 item 9).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Field {
    /// The key, with its parent for a nested one: `metadata.tier`.
    pub key: String,
    /// `text`, `long`, `choice`, `list` (a YAML list), `commas` (comma-separated text), `flag`,
    /// `number` or `date`.
    pub kind: String,
    /// The allowed values, for `choice`.
    pub options: Vec<String>,
    pub required: bool,
    pub description: Option<String>,
}

fn source(name: &str) -> Option<Value> {
    EMBEDDED
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, t)| serde_json::from_str(t).ok())
}

/// Follows a `$ref` into the embedded set: `urn:sy:schema:v1:<name>#/$defs/<def>`.
fn follow(v: &Value, depth: usize) -> (Value, Option<String>) {
    let Some(r) = v.get("$ref").and_then(Value::as_str) else {
        return (v.clone(), None);
    };
    let Some((doc, pointer)) = r
        .strip_prefix("urn:sy:schema:v1:")
        .and_then(|r| r.split_once('#'))
    else {
        return (v.clone(), None);
    };
    let def = pointer.rsplit('/').next().map(str::to_owned);
    match source(doc).and_then(|s| s.pointer(pointer).cloned()) {
        Some(target) if depth < 4 => (follow(&target, depth + 1).0, def),
        _ => (v.clone(), def),
    }
}

fn kind(key: &str, v: &Value, def: Option<&str>) -> Option<(String, Vec<String>)> {
    if let Some(options) = v.get("enum").and_then(Value::as_array) {
        let options = options
            .iter()
            .filter_map(|o| o.as_str().map(str::to_owned))
            .collect();
        return Some(("choice".to_owned(), options));
    }
    let k = match (v.get("type").and_then(Value::as_str), def) {
        (_, Some("commaList")) => "commas",
        (_, Some("isoDate")) => "date",
        (Some("boolean"), _) => "flag",
        (Some("integer" | "number"), _) => "number",
        (Some("array"), _)
            if v.pointer("/items/type").and_then(Value::as_str) == Some("string") =>
        {
            "list"
        }
        (Some("string"), _)
            if key == "description"
                || v.get("maxLength")
                    .and_then(Value::as_u64)
                    .is_some_and(|m| m > 200) =>
        {
            "long"
        }
        (Some("string"), _) => "text",
        _ => return None,
    };
    Some((k.to_owned(), Vec::new()))
}

/// The form for a node type's frontmatter: every field the schema describes simply, top-level
/// first, then one level of nesting (`metadata`). Fields it can't describe simply are left to
/// plain-text editing.
pub fn form(name: &str) -> Option<Vec<Field>> {
    let schema = source(name)?;
    let mut out = Vec::new();
    let walk = |obj: &Value, prefix: &str, out: &mut Vec<Field>| {
        let required: Vec<&str> = obj
            .get("required")
            .and_then(Value::as_array)
            .map(|r| r.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let Some(props) = obj.get("properties").and_then(Value::as_object) else {
            return Vec::new();
        };
        let mut nested = Vec::new();
        for (key, raw) in props {
            let (v, def) = follow(raw, 0);
            if v.get("type").and_then(Value::as_str) == Some("object") && prefix.is_empty() {
                nested.push((key.clone(), v));
                continue;
            }
            if let Some((kind, options)) = kind(key, &v, def.as_deref()) {
                out.push(Field {
                    key: format!("{prefix}{key}"),
                    kind,
                    options,
                    required: required.contains(&key.as_str()),
                    description: v
                        .get("description")
                        .or_else(|| raw.get("description"))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                });
            }
        }
        nested
    };
    for (key, v) in walk(&schema, "", &mut out) {
        walk(&v, &format!("{key}."), &mut out);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn repo() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
    }

    #[test]
    fn the_skill_form() {
        let f = form("skill").unwrap();
        let get = |k: &str| {
            f.iter()
                .find(|x| x.key == k)
                .unwrap_or_else(|| panic!("{k}"))
        };
        assert_eq!(
            (get("name").kind.as_str(), get("name").required),
            ("text", true)
        );
        assert_eq!(get("description").kind, "long");
        assert_eq!(get("aliases").kind, "list");
        let tier = get("metadata.tier");
        assert_eq!((tier.kind.as_str(), tier.required), ("choice", true));
        assert_eq!(
            tier.options,
            ["foundation", "hub", "spoke", "cross-cutting"]
        );
        assert_eq!(get("metadata.triggers").kind, "commas");
        assert!(form("no-such-schema").is_none());
        for name in Schemas::load().unwrap().names() {
            form(name).unwrap();
        }
    }

    #[test]
    fn every_schema_compiles() {
        let s = Schemas::load().expect("schemas compile");
        assert_eq!(s.names().count(), EMBEDDED.len());
        assert!(EMBEDDED.len() >= 25);
    }

    /// The same expectations scripts/check-schemas.py applies: `<schema>.valid*.json` passes and
    /// `<schema>.invalid*.json` fails.
    #[test]
    fn examples_match_check_schemas() {
        let s = Schemas::load().unwrap();
        let mut checked = 0;
        for entry in fs::read_dir(repo().join("schemas/v1/examples")).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let stem = file.trim_end_matches(".json");
            let (name, kind) = stem.split_once('.').expect("<schema>.<kind>.json");
            let instance: Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let result = s.validate(name, &instance);
            if kind.starts_with("valid") {
                assert!(result.is_ok(), "{file} should be valid: {result:?}");
            } else {
                assert!(result.is_err(), "{file} should be rejected");
            }
            checked += 1;
        }
        assert!(checked >= 30, "only {checked} examples found");
    }

    /// The committed data files check-schemas.py validates.
    #[test]
    fn committed_data_files_are_valid() {
        let s = Schemas::load().unwrap();
        for (file, name) in [
            ("catalog/surfaces.json", "surface-catalog"),
            ("catalog/standards.json", "standards"),
            ("catalog/starter/sources.json", "starter-sources"),
            ("brand/brand.json", "brand"),
            ("brand/name-ledger.json", "name-ledger"),
        ] {
            let instance: Value =
                serde_json::from_str(&fs::read_to_string(repo().join(file)).unwrap()).unwrap();
            assert!(
                s.validate(name, &instance).is_ok(),
                "{file}: {:?}",
                s.validate(name, &instance)
            );
        }
    }

    #[test]
    fn format_checks_are_on() {
        let s = Schemas::load().unwrap();
        let mut brand: Value =
            serde_json::from_str(&fs::read_to_string(repo().join("brand/brand.json")).unwrap())
                .unwrap();
        brand["former_names"][0]["until"] = Value::from("14 October 2026");
        assert!(
            s.validate("brand", &brand).is_err(),
            "a non-ISO date must fail"
        );
    }
}
