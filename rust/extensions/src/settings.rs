//! Setting description: type, default value, validation and group for the UI.
//! A JSON schema is generated from the description, from which the UI renders forms
//! (the same mechanism for built-in groups and for `plugin.<id>.*` extensions).

use serde::Serialize;
use serde_json::{Value, json};

use crate::types::JsonSchema;

#[derive(Debug, Clone, Serialize)]
pub struct SettingGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Order in the UI.
    pub order: i32,
}

#[derive(Debug, Clone)]
pub enum SettingType {
    String {
        min_len: usize,
        max_len: usize,
    },
    /// Absolute `http(s)` URL, or an empty string if `allow_empty`.
    Url {
        allow_empty: bool,
    },
    Integer {
        min: i64,
        max: i64,
    },
    Bool,
    Enum(&'static [&'static str]),
    /// List of integers from an allowed set (e.g. image widths).
    IntegerSet(&'static [i64]),
    /// Ordered list of values from an allowed set (e.g. codec priority).
    EnumList(&'static [&'static str]),
    /// Cron expression with seconds (6 fields), or an empty string = disabled.
    Cron,
    /// Log level filter (`info`, `debug,sqlx=warn`...).
    LogFilter,
    /// Arbitrary JSON object.
    JsonObject,
    /// JSON object verified by a custom function (e.g. capability profiles). An error = a message for the user.
    ValidatedJson(fn(&Value) -> Result<(), String>),
}

/// Form section: a heading and description above a group of fields (e.g. "Import" and "Export").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub description: &'static str,
}

/// The field is shown only while another field of the same form has one of `values` (e.g. the
/// key of the chosen AI provider). The value is still stored and validated when hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleIf {
    pub key: &'static str,
    pub values: &'static [&'static str],
}

#[derive(Debug, Clone)]
pub struct SettingDef {
    /// `tmdb.language`, `hls.segment_seconds`, `plugin.csfd.api_key`...
    pub key: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub ty: SettingType,
    pub default: Value,
    /// Stored encrypted and never returned by the API.
    pub secret: bool,
    /// Section the field starts (the UI renders a heading above it).
    pub section: Option<Section>,
    /// Labels of enum values for the UI (in the same order as the values), empty = the values.
    pub labels: &'static [&'static str],
    /// Shown only when another field has one of the values (`x-visible-if` in the schema).
    pub visible_if: Option<VisibleIf>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{key}: {message}")]
pub struct ValidationError {
    pub key: String,
    pub message: String,
}

impl SettingDef {
    /// Validates and normalizes the value (e.g. trims whitespace, removes the trailing slash of a URL).
    pub fn validate(&self, value: &Value) -> Result<Value, ValidationError> {
        let err = |message: String| ValidationError {
            key: self.key.to_owned(),
            message,
        };
        match &self.ty {
            SettingType::String { min_len, max_len } => {
                let s = value
                    .as_str()
                    .ok_or_else(|| err("must be text".into()))?
                    .trim();
                let len = s.chars().count();
                if len < *min_len || len > *max_len {
                    return Err(err(format!(
                        "length must be {min_len}–{max_len} characters"
                    )));
                }
                Ok(Value::String(s.to_owned()))
            }
            SettingType::Url { allow_empty } => {
                let s = value
                    .as_str()
                    .ok_or_else(|| err("must be text".into()))?
                    .trim();
                if s.is_empty() && *allow_empty {
                    return Ok(Value::String(String::new()));
                }
                let valid = (s.starts_with("http://") || s.starts_with("https://"))
                    && s.len() > "https://".len()
                    && !s.contains(char::is_whitespace);
                if !valid {
                    return Err(err("must be an absolute http(s) URL".into()));
                }
                Ok(Value::String(s.trim_end_matches('/').to_owned()))
            }
            SettingType::Integer { min, max } => {
                let n = value
                    .as_i64()
                    .ok_or_else(|| err("must be an integer".into()))?;
                if n < *min || n > *max {
                    return Err(err(format!("must be in the range {min}–{max}")));
                }
                Ok(Value::from(n))
            }
            SettingType::Bool => value
                .as_bool()
                .map(Value::Bool)
                .ok_or_else(|| err("must be true or false".into())),
            SettingType::Enum(allowed) => {
                let s = value.as_str().ok_or_else(|| err("must be text".into()))?;
                if !allowed.contains(&s) {
                    return Err(err(format!("allowed values: {}", allowed.join(", "))));
                }
                Ok(Value::String(s.to_owned()))
            }
            SettingType::IntegerSet(allowed) => {
                let items = value
                    .as_array()
                    .ok_or_else(|| err("must be a list".into()))?;
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let n = item
                        .as_i64()
                        .filter(|n| allowed.contains(n))
                        .ok_or_else(|| err(format!("allowed values: {allowed:?}")))?;
                    if !out.contains(&n) {
                        out.push(n);
                    }
                }
                out.sort_unstable();
                Ok(json!(out))
            }
            SettingType::EnumList(allowed) => {
                let items = value
                    .as_array()
                    .ok_or_else(|| err("must be a list".into()))?;
                let mut out: Vec<&str> = Vec::with_capacity(items.len());
                for item in items {
                    let s = item
                        .as_str()
                        .filter(|s| allowed.contains(s))
                        .ok_or_else(|| err(format!("allowed values: {}", allowed.join(", "))))?;
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
                if out.is_empty() {
                    return Err(err("list must not be empty".into()));
                }
                Ok(json!(out))
            }
            SettingType::Cron => {
                let s = value
                    .as_str()
                    .ok_or_else(|| err("must be text".into()))?
                    .trim();
                if !s.is_empty() && s.split_whitespace().count() != 6 {
                    return Err(err(
                        "cron expression must have 6 fields (s m h day month weekday)".into(),
                    ));
                }
                if !s.is_empty() {
                    <cron::Schedule as std::str::FromStr>::from_str(s)
                        .map_err(|e| err(format!("invalid cron expression: {e}")))?;
                }
                Ok(Value::String(s.to_owned()))
            }
            SettingType::LogFilter => {
                let s = value
                    .as_str()
                    .ok_or_else(|| err("must be text".into()))?
                    .trim();
                let valid = !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_:,=-.".contains(c));
                if !valid {
                    return Err(err("invalid log filter".into()));
                }
                Ok(Value::String(s.to_owned()))
            }
            SettingType::JsonObject => {
                if !value.is_object() {
                    return Err(err("must be a JSON object".into()));
                }
                Ok(value.clone())
            }
            SettingType::ValidatedJson(check) => {
                if !value.is_object() {
                    return Err(err("must be a JSON object".into()));
                }
                check(value).map_err(err)?;
                Ok(value.clone())
            }
        }
    }

    /// JSON schema of a single value (a property in the group schema).
    pub fn schema(&self) -> Value {
        let mut schema = match &self.ty {
            SettingType::String { min_len, max_len } => {
                json!({ "type": "string", "minLength": min_len, "maxLength": max_len })
            }
            SettingType::Url { .. } => json!({ "type": "string", "format": "uri" }),
            SettingType::Integer { min, max } => {
                json!({ "type": "integer", "minimum": min, "maximum": max })
            }
            SettingType::Bool => json!({ "type": "boolean" }),
            SettingType::Enum(allowed) => json!({ "type": "string", "enum": allowed }),
            SettingType::IntegerSet(allowed) => json!({
                "type": "array", "uniqueItems": true, "items": { "type": "integer", "enum": allowed }
            }),
            SettingType::EnumList(allowed) => json!({
                "type": "array", "uniqueItems": true, "minItems": 1,
                "items": { "type": "string", "enum": allowed }
            }),
            SettingType::Cron => json!({ "type": "string", "format": "x-cron" }),
            SettingType::LogFilter => json!({ "type": "string", "format": "x-log-filter" }),
            SettingType::JsonObject | SettingType::ValidatedJson(_) => json!({ "type": "object" }),
        };
        let obj = schema.as_object_mut().expect("schema is an object");
        obj.insert("title".into(), json!(self.title));
        obj.insert("description".into(), json!(self.description));
        if let Some(section) = self.section {
            obj.insert(
                "x-section".into(),
                json!({ "title": section.title, "description": section.description }),
            );
        }
        if !self.labels.is_empty() {
            obj.insert("x-enum-labels".into(), json!(self.labels));
        }
        if let Some(cond) = self.visible_if {
            obj.insert(
                "x-visible-if".into(),
                json!({ "key": cond.key, "values": cond.values }),
            );
        }
        if self.secret {
            obj.insert("writeOnly".into(), json!(true));
            obj.insert("format".into(), json!("password"));
        } else {
            obj.insert("default".into(), self.default.clone());
        }
        schema
    }
}

/// JSON schema of a group: an object whose properties are the setting keys in the given order.
pub fn group_schema<'a>(
    group: &SettingGroup,
    defs: impl Iterator<Item = &'a SettingDef>,
) -> JsonSchema {
    let mut properties = serde_json::Map::new();
    let mut order = Vec::new();
    for def in defs {
        properties.insert(def.key.to_owned(), def.schema());
        order.push(def.key);
    }
    JsonSchema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "title": group.title,
        "description": group.description,
        "properties": properties,
        "x-order": order,
        "additionalProperties": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(ty: SettingType) -> SettingDef {
        SettingDef {
            key: "k",
            group: "g",
            title: "t",
            description: "d",
            ty,
            default: Value::Null,
            secret: false,
            section: None,
            labels: &[],
            visible_if: None,
        }
    }

    #[test]
    fn visible_if_goes_into_the_schema() {
        let mut d = def(SettingType::Bool);
        assert!(d.schema().get("x-visible-if").is_none());
        d.visible_if = Some(VisibleIf {
            key: "plugin.x.provider",
            values: &["a", "b"],
        });
        assert_eq!(
            d.schema()["x-visible-if"],
            json!({ "key": "plugin.x.provider", "values": ["a", "b"] })
        );
    }

    #[test]
    fn url_is_normalized() {
        let d = def(SettingType::Url { allow_empty: true });
        assert_eq!(
            d.validate(&json!(" https://kino.example/ ")).unwrap(),
            json!("https://kino.example")
        );
        assert_eq!(d.validate(&json!("")).unwrap(), json!(""));
        assert!(d.validate(&json!("ftp://x")).is_err());
        assert!(
            def(SettingType::Url { allow_empty: false })
                .validate(&json!(""))
                .is_err()
        );
    }

    #[test]
    fn integer_range() {
        let d = def(SettingType::Integer { min: 1, max: 10 });
        assert!(d.validate(&json!(5)).is_ok());
        assert!(d.validate(&json!(0)).is_err());
        assert!(d.validate(&json!("5")).is_err());
    }

    #[test]
    fn integer_set_dedups_and_sorts() {
        let d = def(SettingType::IntegerSet(&[200, 400, 800]));
        assert_eq!(
            d.validate(&json!([800, 200, 800])).unwrap(),
            json!([200, 800])
        );
        assert!(d.validate(&json!([300])).is_err());
    }

    #[test]
    fn enum_list_keeps_order() {
        let d = def(SettingType::EnumList(&["eac3", "ac3", "aac"]));
        assert_eq!(
            d.validate(&json!(["aac", "eac3"])).unwrap(),
            json!(["aac", "eac3"])
        );
        assert!(d.validate(&json!([])).is_err());
        assert!(d.validate(&json!(["dts"])).is_err());
    }

    #[test]
    fn cron_requires_six_fields_or_empty() {
        let d = def(SettingType::Cron);
        assert!(d.validate(&json!("0 0 4 * * *")).is_ok());
        assert!(d.validate(&json!("")).is_ok());
        assert!(d.validate(&json!("0 4 * * *")).is_err());
    }

    #[test]
    fn log_filter() {
        let d = def(SettingType::LogFilter);
        assert!(d.validate(&json!("info,sqlx=warn")).is_ok());
        assert!(d.validate(&json!("info; rm")).is_err());
    }

    #[test]
    fn secret_schema_has_no_default() {
        let mut d = def(SettingType::String {
            min_len: 0,
            max_len: 10,
        });
        d.secret = true;
        d.default = json!("tajne");
        let schema = d.schema();
        assert_eq!(schema["writeOnly"], true);
        assert!(schema.get("default").is_none());
    }
}
