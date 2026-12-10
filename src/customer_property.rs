use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const RESOURCE: &str = "customer_property";
pub const COLLECTION: &str = "customer-properties";
pub const ID: &str = "property_id";
const GET_VALUES: &str = "get_values";
const SET_VALUES: &str = "set_values";
const CUSTOMERS: &str = "customers";
const VALUE_PATH: &str = "property-values";
const VALUES: &str = "values";
const VALUE_MAP: &str = "customer_property_values";
const KIND: &str = "property_type";
const TEXT: &str = "TEXT";
const DATE: &str = "DATETIME";
const KINDS: [&str; 9] = [
    TEXT, DATE, "DECIMAL", "BOOLEAN", "OPTION", "RELATION", "URL", "EMAIL", "FILE",
];
const RELATION: &str = "relation_type";
const RELATIONS: [&str; 2] = ["ISSUE", "USER"];
const FORMAT: &str = "display_format";
const TEXT_FORMATS: [&str; 3] = ["single-line", "multi-line", "readonly"];
const DATES: [&str; 4] = ["MMM dd, yyyy", "dd/MM/yyyy", "MM/dd/yyyy", "yyyy/MM/dd"];
const SETTINGS: &str = "settings";
const DISPLAY: &str = "display_name";
const NAME: &str = "name";
const OPTIONS: &str = "options";
const OPTION: &str = "customer_option";
const OPTION_KEYS: [&str; 4] = ["id", NAME, "description", "is_default"];
const DEFAULT: &str = "default_value";
const REQUIRED: &str = "is_required";
const ACTIVE: &str = "is_active";
const MULTI: &str = "is_multi";

pub fn is_value_action(action: &str) -> bool {
    matches!(action, GET_VALUES | SET_VALUES)
}
pub fn values(
    plane: &impl PlaneApi,
    action: &str,
    customer: Option<&str>,
    id: Option<&str>,
    fields: BTreeMap<String, String>,
) -> Result<Value> {
    let mut path = vec![
        CUSTOMERS,
        customer.ok_or("Enter a customer ID.")?,
        VALUE_PATH,
    ];
    if action == SET_VALUES {
        let map: BTreeMap<String, Vec<String>> =
            serde_json::from_str(fields.get(VALUES).ok_or("Enter property values.")?)?;
        plane.call(Verb::Post, &path, &[], Some(json!({(VALUE_MAP):map})))?;
        return Ok(Value::Null);
    }
    if let Some(id) = id.filter(|s| !s.is_empty()) {
        path.push(id);
    }
    let result = plane.call(Verb::Get, &path, &[], None)?;
    let mut map: BTreeMap<String, Vec<String>> = if result.is_null() {
        BTreeMap::new()
    } else {
        serde_json::from_value(result)?
    };
    if let Some(key) = id.filter(|s| !s.is_empty()) {
        return Ok(json!({(key):map.remove(key).unwrap_or_default()}));
    }
    Ok(serde_json::to_value(map)?)
}

pub fn body(create: bool, mut fields: BTreeMap<String, String>) -> Result<Value> {
    let mut body = Map::new();
    if create {
        let kind = fields.get(KIND).ok_or("Enter a property type.")?;
        if !KINDS.contains(&kind.as_str()) {
            return Err("Choose a valid property type.".into());
        }
        let formats: &[&str] = match kind.as_str() {
            TEXT => &TEXT_FORMATS,
            DATE => &DATES,
            _ => &[],
        };
        let format = fields.remove(FORMAT).unwrap_or_default();
        if let Some(first) = formats.first() {
            let selected = if format.is_empty() {
                *first
            } else {
                format.as_str()
            };
            if !formats.contains(&selected) {
                return Err("Choose a valid display format.".into());
            }
            body.insert(SETTINGS.into(), json!({(FORMAT):selected}));
        }
        body.insert(
            NAME.into(),
            fields
                .get(DISPLAY)
                .ok_or("Enter a display name.")?
                .clone()
                .into(),
        );
    }
    for (key, raw) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
        let value = match key.as_str() {
            RELATION if !RELATIONS.contains(&raw.as_str()) => {
                return Err("Use ISSUE or USER.".into());
            }
            MULTI if !create => continue,
            REQUIRED | ACTIVE | MULTI => raw.parse::<bool>()?.into(),
            DEFAULT => {
                let values = if raw.trim_start().starts_with('[') {
                    serde_json::from_str::<Vec<String>>(&raw).unwrap_or_else(|_| vec![raw])
                } else {
                    vec![raw.trim().to_owned()]
                };
                values.into()
            }
            OPTIONS => {
                let Ok(mut items) = serde_json::from_str::<Vec<Map<String, Value>>>(&raw) else {
                    continue;
                };
                for item in &mut items {
                    item.retain(|k, v| {
                        OPTION_KEYS.contains(&k.as_str())
                            && !(create && k == OPTION_KEYS[0])
                            && !v.is_null()
                    });
                    if create && item.get(NAME).and_then(Value::as_str).is_none() {
                        return Err("Enter an option name.".into());
                    }
                }
                json!(items)
            }
            _ => raw.into(),
        };
        body.insert(key, value);
    }
    Ok(body.into())
}
pub fn complete_options(row: &mut Value) -> Result<()> {
    if let Some(options) = row[OPTIONS].as_array_mut() {
        for item in options {
            fill_defaults(item, OPTION)?;
        }
    }
    Ok(())
}
