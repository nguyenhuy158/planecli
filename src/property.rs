use crate::core::{ApiError, Result};
use crate::resource::{PlaneApi, Verb, fill_defaults, ids};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "workitem_property";
const PROPS: &str = "work-item-properties";
const PROJECTS: &str = "projects";
const PROJECT: &str = "project_id";
const TYPES: &str = "work-item-types";
const TYPE_ID: &str = "workitem_type_id";
const LINKS: &str = "properties";
const PROP_ID: &str = "workitem_property_id";
const ID: &str = "id";
const PID: &str = "property_id";
const OID: &str = "option_id";
const ITEM: &str = "workitem_id";
const ITEMS: &str = "work-items";
const VALUES: &str = "values";
const VALUE: &str = "value";
const VALUE_MODEL: &str = "property_value";
const DETAIL: &str = "value_detail";
const RICH: &str = "rich_value";
const HTML: &str = "description_html";
const GET_VALUE: &str = "get_value";
const SET_VALUE: &str = "set_value";
const DEL_VALUE: &str = "delete_value";
const LIST: &str = "list";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const MANAGE: &str = "manage_type_properties";
const ATTACH: &str = "attach_ids";
const DETACH: &str = "detach_ids";
const OPTIONS: &str = "options";
const OPTION_MODEL: &str = "property_option";
const LIST_OPTIONS: &str = "list_options";
const CREATE_OPT: &str = "create_option";
const UPDATE_OPT: &str = "update_option";
const DEL_OPT: &str = "delete_option";
const OPTION_SUFFIX: &str = "_option";
const KIND: &str = "property_type";
const REL: &str = "relation_type";
const TEXT: &str = "TEXT";
const DATE: &str = "DATETIME";
const RELATION: &str = "RELATION";
const KINDS: [&str; 11] = [
    TEXT,
    DATE,
    "DECIMAL",
    "BOOLEAN",
    "OPTION",
    RELATION,
    "URL",
    "EMAIL",
    "FILE",
    "FORMULA",
    "CASCADING",
];
const RELATIONS: [&str; 4] = ["ISSUE", "USER", "RELEASE", "RICH_TEXT"];
const FORMAT: &str = "display_format";
const SETTINGS: &str = "settings";
const TEXT_FORMATS: [&str; 3] = ["single-line", "multi-line", "readonly"];
const DATES: [&str; 4] = ["MMM dd, yyyy", "dd/MM/yyyy", "MM/dd/yyyy", "yyyy/MM/dd"];
const ACTIVE: &str = "is_active";
const DEFAULT: &str = "is_default";
const REQUIRED: &str = "is_required";
const MULTI: &str = "is_multi";
const DEFAULT_VALUE: &str = "default_value";
const NAME: &str = "name";
const COLOR: &str = "color";
const SIZE: &str = "per_page";
const OPTION_KEYS: [&str; 7] = [
    NAME,
    "description",
    ACTIVE,
    DEFAULT,
    "external_source",
    "external_id",
    "parent",
];
const BAD_REQUEST: u16 = 400;
const ABSENT: u16 = 404;
const CODE: &str = "code";
const MANAGED: &str = "workspace_managed";
const RICH_ERROR: &str = "Rich text value must be an object";
type Fields = BTreeMap<String, String>;
type Failure = Box<dyn std::error::Error>;
fn missing(e: &Failure) -> bool {
    e.downcast_ref::<ApiError>()
        .is_some_and(|a| a.status == ABSENT)
}
fn managed(e: &Failure) -> bool {
    e.downcast_ref::<ApiError>()
        .is_some_and(|a| a.status == BAD_REQUEST && a.body[CODE] == MANAGED)
}
fn defaults(row: &mut Value, model: &str) -> Result<()> {
    if let Some(rows) = row.as_array_mut() {
        for row in rows {
            defaults(row, model)?
        }
        return Ok(());
    }
    fill_defaults(row, model)?;
    if model == RESOURCE && row[OPTIONS].is_array() {
        defaults(&mut row[OPTIONS], OPTION_MODEL)?;
    }
    if model == VALUE_MODEL && row[DETAIL].is_object() {
        fill_defaults(&mut row[DETAIL], RICH)?;
    }
    Ok(())
}
fn linked(plane: &impl PlaneApi, kind: &str) -> Result<Value> {
    let get = || -> Result<Value> {
        let ids = plane.call(Verb::Get, &[TYPES, kind, LINKS], &[], None)?;
        let ids = ids
            .as_array()
            .ok_or("Plane returned a bad property ID list.")?;
        if ids.is_empty() {
            return Ok(json!([]));
        }
        let mut rows = plane.call(Verb::Get, &[PROPS], &[], None)?;
        rows.as_array_mut()
            .ok_or("Plane returned a bad property list.")?
            .retain(|r| ids.contains(&r[ID]));
        Ok(rows)
    };
    match get() {
        Err(e) if missing(&e) => Ok(json!([])),
        result => result,
    }
}
fn link(
    plane: &impl PlaneApi,
    project: Option<&str>,
    kind: &str,
    add: &[String],
    remove: &[String],
) -> Result<Value> {
    let mut path = Vec::new();
    if let Some(p) = project {
        path.extend([PROJECTS, p]);
    }
    path.extend([TYPES, kind, LINKS]);
    let mut result = Value::Null;
    if !add.is_empty() {
        let response = plane.call(Verb::Post, &path, &[], Some(json!({(LINKS):add})))?;
        result = if project.is_some() {
            response.get(LINKS).cloned().unwrap_or_else(|| json!([]))
        } else {
            json!(add)
        };
    }
    for id in remove {
        path.push(id);
        plane.call(Verb::Delete, &path, &[], None)?;
        path.pop();
    }
    Ok(result)
}
fn create_linked(plane: &impl PlaneApi, kind: &str, mut body: Value) -> Result<Value> {
    body.as_object_mut()
        .unwrap()
        .entry(ACTIVE)
        .or_insert(true.into());
    let row = plane.call(Verb::Post, &[PROPS], &[], Some(body))?;
    let id = row[ID]
        .as_str()
        .ok_or("Plane returned no property ID.")?
        .to_owned();
    link(plane, None, kind, &[id], &[])?;
    Ok(row)
}
fn payload(mut fields: Fields) -> Result<Value> {
    let mut body = json!({});
    let format = fields.remove(FORMAT);
    if let Some(kind) = fields.get(KIND) {
        if !KINDS.contains(&kind.as_str()) {
            return Err("Enter a valid property type.".into());
        }
        if kind == RELATION && !fields.contains_key(REL) {
            return Err("Enter a relation type.".into());
        }
        let formats: &[&str] = match kind.as_str() {
            TEXT => &TEXT_FORMATS,
            DATE => &DATES,
            _ => &[],
        };
        if !formats.is_empty() {
            let fmt = format.as_deref().unwrap_or(formats[0]);
            if !formats.contains(&fmt) {
                return Err("Enter a valid display format.".into());
            }
            body[SETTINGS] = json!({(FORMAT):fmt});
        }
    }
    for (key, raw) in fields {
        body[&key] = match key.as_str() {
            COLOR => continue,
            REL if !RELATIONS.contains(&raw.as_str()) => {
                return Err("Enter a valid relation type.".into());
            }
            ACTIVE | DEFAULT | REQUIRED | MULTI => json!(raw.parse::<bool>()?),
            DEFAULT_VALUE => {
                if raw.trim_start().starts_with('[') {
                    json!(serde_json::from_str::<Vec<String>>(&raw)?)
                } else {
                    json!([raw.trim()])
                }
            }
            OPTIONS => {
                let mut rows = serde_json::from_str::<Vec<serde_json::Map<String, Value>>>(&raw)?;
                for row in &mut rows {
                    if row.get(NAME).and_then(Value::as_str).is_none() {
                        return Err("Each option needs a name.".into());
                    }
                    row.retain(|k, v| OPTION_KEYS.contains(&k.as_str()) && !v.is_null());
                    for (key, v) in row {
                        if [ACTIVE, DEFAULT].contains(&key.as_str()) {
                            if !v.is_boolean() {
                                *v = json!(
                                    v.as_str().ok_or("Use a boolean value.")?.parse::<bool>()?
                                );
                            }
                        } else if !v.is_string() {
                            return Err("Enter text for the option field.".into());
                        }
                    }
                }
                json!(rows)
            }
            _ => json!(raw),
        }
    }
    Ok(body)
}
pub fn run(plane: &impl PlaneApi, action: &str, mut fields: Fields) -> Result<Value> {
    fields.retain(|_, v| !v.is_empty());
    let project = fields.remove(PROJECT);
    let kind = fields.remove(TYPE_ID);
    let target = fields.remove(PROP_ID);
    let prop = fields.remove(PID);
    let item = fields.remove(ITEM);
    let option = fields.remove(OID);
    let mut path = Vec::new();
    if let Some(p) = &project {
        path.extend([PROJECTS, p]);
    }
    if action == MANAGE {
        let k = kind.as_deref().ok_or("Enter a type ID.")?;
        let parse = |key: &str| ids(fields.get(key).map(String::as_str).unwrap_or_default());
        let (add, remove) = (parse(ATTACH)?, parse(DETACH)?);
        if add.is_empty() && remove.is_empty() {
            return Err("Enter property IDs to attach or detach.".into());
        }
        return match link(plane, project.as_deref(), k, &add, &remove) {
            Err(e) if project.is_some() && managed(&e) => link(plane, None, k, &add, &remove),
            r => r,
        };
    }
    let is_option = action.ends_with(OPTION_SUFFIX) || action == LIST_OPTIONS;
    if let Some(i) = &item {
        path.extend([ITEMS, i]);
    } else if let Some(k) = &kind
        && project.is_some()
        && !is_option
    {
        path.extend([TYPES, k]);
    }
    path.push(PROPS);
    if let Some(id) = target.as_ref().or(prop.as_ref()) {
        path.push(id)
    }
    if is_option {
        path.push(OPTIONS);
        if let Some(id) = &option {
            path.push(id)
        }
    }
    if item.is_some() {
        path.push(VALUES)
    }
    let query = if project.is_some() && matches!(action, LIST | LIST_OPTIONS) {
        if let Some(raw) = fields.get(SIZE)
            && raw.parse::<i64>()? == 0
        {
            fields.remove(SIZE);
        }
        fields.clone().into_iter().collect()
    } else {
        Vec::new()
    };
    let mut row = match action {
        DELETE | DEL_OPT | DEL_VALUE => {
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        LIST if kind.is_some() && project.is_none() => linked(plane, kind.as_deref().unwrap())?,
        LIST => {
            let mut row = match plane.call(Verb::Get, &path, &query, None) {
                Err(e) if project.is_some() && kind.is_none() && missing(&e) => json!([]),
                r => r?,
            };
            if let (Some(p), Some(k)) = (&project, &kind)
                && row.as_array().is_some_and(Vec::is_empty)
            {
                row = match plane.call(Verb::Get, &[PROJECTS, p, PROPS], &query, None) {
                    Err(e) if missing(&e) => json!([]),
                    r => r?,
                };
                if row.as_array().is_some_and(Vec::is_empty) {
                    row = linked(plane, k)?
                }
            }
            row
        }
        SET_VALUE => {
            let html = fields.remove(HTML);
            let val = fields.remove(VALUE);
            let v = match (html, val) {
                (Some(h), None) => json!({(HTML):h}),
                (None, Some(raw)) => {
                    let parsed = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!(raw));
                    if parsed.is_boolean()
                        || parsed.is_number()
                        || parsed.is_string()
                        || parsed
                            .as_array()
                            .is_some_and(|a| a.iter().all(Value::is_string))
                    {
                        parsed
                    } else {
                        json!(raw)
                    }
                }
                _ => return Err("Enter a value or HTML.".into()),
            };
            let rich = v.is_object();
            let mut body = json!(fields);
            body[VALUE] = v;
            match plane.call(Verb::Post, &path, &[], Some(body)) {
                Err(e)
                    if !rich
                        && e.downcast_ref::<ApiError>().is_some_and(|a| {
                            a.status == BAD_REQUEST && a.body.to_string().contains(RICH_ERROR)
                        }) =>
                {
                    return Err("Set this rich text property with --description-html.".into());
                }
                r => r?,
            }
        }
        CREATE | CREATE_OPT | UPDATE | UPDATE_OPT => {
            let body = payload(fields)?;
            if action == CREATE && kind.is_some() && project.is_none() {
                create_linked(plane, kind.as_deref().unwrap(), body)?
            } else {
                match plane.call(
                    if matches!(action, CREATE | CREATE_OPT) {
                        Verb::Post
                    } else {
                        Verb::Patch
                    },
                    &path,
                    &[],
                    Some(body.clone()),
                ) {
                    Err(e) if action == CREATE && kind.is_some() && managed(&e) => {
                        create_linked(plane, kind.as_deref().unwrap(), body)?
                    }
                    r => r?,
                }
            }
        }
        _ => plane.call(Verb::Get, &path, &query, None)?,
    };
    defaults(
        &mut row,
        if is_option {
            OPTION_MODEL
        } else if matches!(action, GET_VALUE | SET_VALUE) {
            VALUE_MODEL
        } else {
            RESOURCE
        },
    )?;
    Ok(row)
}
