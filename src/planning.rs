use crate::core::Result;
use crate::resource::{PlaneApi, Verb, envelope, fill_defaults};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const ESTIMATE: &str = "project_estimate";
const INTAKE: &str = "intake";
const PROJECTS: &str = "projects";
const PROJECT_ID: &str = "project_id";
const ESTIMATE_ID: &str = "estimate_id";
const POINT_ID: &str = "estimate_point_id";
const ITEM_ID: &str = "workitem_id";
const INBOX: &str = "intake-issues";
const ESTIMATES: &str = "estimates";
const POINTS_PATH: &str = "estimate-points";
const POINT_MODEL: &str = "estimate_point";
const POINTS: &str = "points";
const KEY: &str = "key";
const VALUE: &str = "value";
const POINT_FIELDS: [&str; 5] = [VALUE, KEY, "description", "external_id", "external_source"];
const MAX_VALUE: usize = 20;
const KIND: &str = "type";
const KINDS: [&str; 3] = ["categories", POINTS, "time"];
const LAST_USED: &str = "last_used";
const STATUS: &str = "status";
const SNOOZE: i64 = 0;
const DUPLICATE: i64 = 2;
const PENDING: i64 = -2;
const SNOOZED_TILL: &str = "snoozed_till";
const DUPLICATE_TO: &str = "duplicate_to";
const PRIORITY: &str = "priority";
const PRIORITIES: [&str; 5] = ["urgent", "high", "medium", "low", "none"];
const ISSUE: &str = "issue";
const PROJECT: &str = "project";
const ESTIMATE_FIELD: &str = "estimate";
const ISSUE_DETAIL: &str = "issue_detail";
const EXPAND: &str = "workitem_expand";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const LIST: &str = "list";
const GET: &str = "retrieve";
const LINK: &str = "link";
const LIST_POINTS: &str = "list_points";
const CREATE_POINTS: &str = "create_points";
const UPDATE_POINT: &str = "update_point";
const DELETE_POINT: &str = "delete_point";
const PER_PAGE: &str = "per_page";
type Fields = BTreeMap<String, String>;
pub fn handles(name: &str) -> bool {
    matches!(name, ESTIMATE | INTAKE)
}

fn points(raw: &str) -> Result<Value> {
    let mut rows = serde_json::from_str::<Vec<Map<String, Value>>>(raw)?;
    if rows.is_empty() {
        return Err("Enter at least one estimate point.".into());
    }
    for row in &mut rows {
        row.retain(|k, v| POINT_FIELDS.contains(&k.as_str()) && !v.is_null());
        if row
            .get(VALUE)
            .and_then(Value::as_str)
            .is_none_or(|s| s.chars().count() > MAX_VALUE)
        {
            return Err("Use a point value of up to 20 letters.".into());
        }
        for (k, v) in row {
            if k == KEY {
                let number = if let Some(n) = v.as_i64() {
                    n
                } else {
                    v.as_str().ok_or("Use a whole number for key.")?.parse()?
                };
                *v = number.into();
            } else if !v.is_string() {
                return Err(format!("Enter text for {k}.").into());
            }
        }
    }
    Ok(json!(rows))
}

fn intake(plane: &impl PlaneApi, project: &str, action: &str, mut fields: Fields) -> Result<Value> {
    let id = fields.remove(ITEM_ID);
    let mut path = vec![PROJECTS, project, INBOX];
    if let Some(id) = &id {
        path.push(id);
    }
    let mut query = Vec::new();
    let (verb, body) = match action {
        LIST => {
            for (k, v) in fields {
                if !v.is_empty() && !(k == PER_PAGE && v.parse::<u32>()? == 0) {
                    query.push((k, v));
                }
            }
            (Verb::Get, None)
        }
        GET => (Verb::Get, None),
        DELETE => (Verb::Delete, None),
        CREATE => {
            fields.retain(|_, v| !v.is_empty());
            if fields
                .get(PRIORITY)
                .is_some_and(|s| !PRIORITIES.contains(&s.as_str()))
            {
                return Err("Enter a valid priority.".into());
            }
            (Verb::Post, Some(json!({(ISSUE):fields})))
        }
        UPDATE => {
            let status = fields
                .remove(STATUS)
                .map(|s| s.parse::<i64>())
                .transpose()?;
            fields.retain(|_, v| !v.is_empty());
            if status == Some(SNOOZE) && !fields.contains_key(SNOOZED_TILL) {
                return Err("Enter a snooze date.".into());
            }
            if status == Some(DUPLICATE) && !fields.contains_key(DUPLICATE_TO) {
                return Err("Enter the duplicate work item ID.".into());
            }
            if status.is_some_and(|n| !(PENDING..=DUPLICATE).contains(&n)) {
                return Err("Enter a valid intake status.".into());
            }
            if status.is_some()
                || fields.contains_key(SNOOZED_TILL)
                || fields.contains_key(DUPLICATE_TO)
            {
                path.push(STATUS);
            }
            let mut body: Map<_, _> = fields.into_iter().map(|(k, v)| (k, v.into())).collect();
            if let Some(n) = status {
                body.insert(STATUS.into(), n.into());
            }
            if body.is_empty() {
                return Err("Enter a status or a field to change.".into());
            }
            (Verb::Patch, Some(body.into()))
        }
        _ => return Err("Unknown intake action.".into()),
    };
    let mut result = plane.call(verb, &path, &query, body)?;
    if action == DELETE {
        return Ok(Value::Null);
    }
    if action == LIST {
        return envelope(result, INTAKE);
    }
    fill_defaults(&mut result, INTAKE)?;
    Ok(result)
}

pub fn fill_intake(row: &mut Value) -> Result<()> {
    for (key, model) in [(PROJECT, PROJECT), (ISSUE_DETAIL, EXPAND)] {
        if let Some(obj) = row.get_mut(key).filter(|v| v.is_object()) {
            fill_defaults(obj, model)?;
        }
    }
    Ok(())
}

pub fn run(plane: &impl PlaneApi, name: &str, action: &str, mut fields: Fields) -> Result<Value> {
    let project = fields.remove(PROJECT_ID).ok_or("Enter a project ID.")?;
    if name == INTAKE {
        return intake(plane, &project, action, fields);
    }
    let estimate = fields.remove(ESTIMATE_ID);
    let point = fields.remove(POINT_ID);
    let mut path = vec![PROJECTS, &project];
    if action == LINK {
        let mut row = plane.call(
            Verb::Patch,
            &path,
            &[],
            Some(json!({(ESTIMATE_FIELD):estimate.ok_or("Enter an estimate ID.")?})),
        )?;
        fill_defaults(&mut row, PROJECT)?;
        return Ok(row);
    }
    path.push(ESTIMATES);
    if let Some(id) = &estimate {
        path.extend([id, POINTS_PATH]);
    }
    if let Some(id) = &point {
        path.push(id);
    }
    let (verb, body) = match action {
        GET | LIST_POINTS => (Verb::Get, None),
        DELETE | DELETE_POINT => (Verb::Delete, None),
        CREATE_POINTS => (
            Verb::Post,
            Some(points(fields.get(POINTS).ok_or("Enter estimate points.")?)?),
        ),
        CREATE | UPDATE | UPDATE_POINT => {
            let mut data = Map::new();
            if action == CREATE {
                data.insert(LAST_USED.into(), true.into());
            }
            for (k, s) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
                let value = match k.as_str() {
                    KEY => s.parse::<i64>()?.into(),
                    LAST_USED => s.parse::<bool>()?.into(),
                    KIND if !KINDS.contains(&s.as_str()) => {
                        return Err("Use categories, points, or time.".into());
                    }
                    VALUE if s.chars().count() > MAX_VALUE => {
                        return Err("Use a point value of up to 20 letters.".into());
                    }
                    _ => s.into(),
                };
                data.insert(k, value);
            }
            (
                if action == CREATE {
                    Verb::Post
                } else {
                    Verb::Patch
                },
                Some(data.into()),
            )
        }
        _ => return Err("Unknown estimate action.".into()),
    };
    let mut result = plane.call(verb, &path, &[], body)?;
    if matches!(action, DELETE | DELETE_POINT) {
        return Ok(Value::Null);
    }
    if matches!(action, LIST_POINTS | CREATE_POINTS) {
        for row in result.as_array_mut().ok_or("Plane returned a bad list.")? {
            fill_defaults(row, POINT_MODEL)?;
        }
    } else {
        fill_defaults(
            &mut result,
            if action == UPDATE_POINT {
                POINT_MODEL
            } else {
                ESTIMATE
            },
        )?;
    }
    Ok(result)
}
