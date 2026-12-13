//! Recursive SKILL.md frontmatter validation, including duplicate YAML keys.

use serde::{
    Deserialize,
    de::{MapAccess, SeqAccess, Visitor},
};
use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

const REQUIRED_KEYS: &[&str] = &["name", "description"];

/// Validate every SKILL.md below `root/harnesses` and return repository-relative errors.
pub fn validate_root(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_skill_files(&root.join("harnesses"), &mut files);
    files.sort();
    let mut failures = Vec::new();
    for file in files {
        let relative = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();
        let content = match fs::read_to_string(&file) {
            Ok(content) => content,
            Err(error) => {
                failures.push(format!("{relative}: {error}"));
                continue;
            }
        };
        let Some(yaml) = extract_frontmatter(&content) else {
            failures.push(format!("{relative}: no frontmatter block"));
            continue;
        };
        match serde_yaml::from_str::<UniqueYaml>(yaml) {
            Ok(UniqueYaml::Mapping(entries)) => {
                for required in REQUIRED_KEYS {
                    let value = entries.iter().find_map(|(key, value)| {
                        if key == &UniqueYaml::String((*required).into()) {
                            Some(value)
                        } else {
                            None
                        }
                    });
                    if !matches!(value, Some(UniqueYaml::String(value)) if !value.trim().is_empty())
                    {
                        failures.push(format!("{relative}: missing `{required}`"));
                    }
                }
            }
            Ok(_) => failures.push(format!("{relative}: frontmatter must be a YAML mapping")),
            Err(error) => failures.push(format!(
                "{relative}: {}",
                error.to_string().lines().next().unwrap_or("invalid YAML")
            )),
        }
    }
    failures
}

fn collect_skill_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect_skill_files(&path, files);
        } else if entry.file_name() == "SKILL.md" {
            files.push(path);
        }
    }
}

fn extract_frontmatter(content: &str) -> Option<&str> {
    let content = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))?;
    let end = content.find("\n---").or_else(|| content.find("\r\n---"))?;
    Some(content[..end].strip_suffix('\r').unwrap_or(&content[..end]))
}

#[derive(Debug, PartialEq)]
enum UniqueYaml {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Sequence(Vec<UniqueYaml>),
    Mapping(Vec<(UniqueYaml, UniqueYaml)>),
}

impl<'de> Deserialize<'de> for UniqueYaml {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct UniqueVisitor;
        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = UniqueYaml;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a YAML value with unique mapping keys")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(UniqueYaml::Null)
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(UniqueYaml::Null)
            }
            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(UniqueYaml::Bool(value))
            }
            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
                Ok(UniqueYaml::Integer(value))
            }
            fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
                i64::try_from(value)
                    .map(UniqueYaml::Integer)
                    .map_err(serde::de::Error::custom)
            }
            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
                Ok(UniqueYaml::Float(value))
            }
            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
                Ok(UniqueYaml::String(value.into()))
            }
            fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
                Ok(UniqueYaml::String(value))
            }
            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut values = Vec::new();
                while let Some(value) = seq.next_element()? {
                    values.push(value);
                }
                Ok(UniqueYaml::Sequence(values))
            }
            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut entries: Vec<(UniqueYaml, UniqueYaml)> = Vec::new();
                while let Some(key) = map.next_key::<UniqueYaml>()? {
                    if entries.iter().any(|(seen, _)| seen == &key) {
                        return Err(serde::de::Error::custom("duplicate mapping key"));
                    }
                    entries.push((key, map.next_value()?));
                }
                Ok(UniqueYaml::Mapping(entries))
            }
        }
        deserializer.deserialize_any(UniqueVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_lf_and_crlf_frontmatter() {
        assert_eq!(
            extract_frontmatter("---\nname: x\n---\nbody"),
            Some("name: x")
        );
        assert_eq!(
            extract_frontmatter("---\r\nname: x\r\n---\r\nbody"),
            Some("name: x")
        );
        assert_eq!(extract_frontmatter("no frontmatter"), None);
    }

    #[test]
    fn rejects_duplicate_keys_at_any_depth() {
        assert!(serde_yaml::from_str::<UniqueYaml>("name: x\nname: y").is_err());
        assert!(
            serde_yaml::from_str::<UniqueYaml>("name: x\nnested:\n  key: a\n  key: b").is_err()
        );
        assert!(serde_yaml::from_str::<UniqueYaml>("name: x\nnested:\n  key: a").is_ok());
    }
}
