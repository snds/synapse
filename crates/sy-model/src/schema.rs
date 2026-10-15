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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn repo() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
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
