use crate::core::{ApiError, Result};
use crate::resource::{PlaneApi, Verb, envelope, fill_defaults, ids};
use serde_json::{Value, json};
use std::collections::BTreeMap;
const STATE: &str = "state";
const TYPE: &str = "workitem_type";
const STATES: &str = "states";
const TYPES: &str = "work-item-types";
const STATE_ID: &str = "state_id";
const TYPE_ID: &str = "workitem_type_id";
const TYPE_IDS: &str = "workitem_type_ids";
const FEATURE: &str = "work_item_types";
const FEATURES: &str = "features";
const RESOLVE: &str = "resolve";
const IMPORT: &str = "import_to_project";
const IMPORT_PATH: &str = "import-work-item-types";
const PROJECT: &str = "project_id";
const PROJECTS: &str = "projects";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const LIST: &str = "list";
const SIZE: &str = "per_page";
const GROUP: &str = "group";
const SEQUENCE: &str = "sequence";
const DEFAULT: &str = "default";
const ACTIVE: &str = "is_active";
const PROJECT_IDS: &str = "project_ids";
const NAME: &str = "name";
const ID: &str = "id";
const CODE: &str = "code";
const ERROR: &str = "error";
const WORKSPACE_OWNS: &str = "workspace_managed";
const PROJECT_OWNS: &str = "workspace_not_managed";
const TYPE_PROSE: &str = "workspace work item type";
const DISABLED: &str = "not enabled";
const PLAN: &str = "upgrade your plan";
const PLAN_FEATURE: &str = "upgrade your plan to enable ";
const GROUPS: [&str; 5] = ["backlog", "unstarted", "started", "completed", "cancelled"];
const BAD_REQUEST: u16 = 400;
const PAYMENT_REQUIRED: u16 = 402;
type Fields = BTreeMap<String, String>;
type Failure = Box<dyn std::error::Error>;
pub fn handles(name: &str) -> bool {
    matches!(name, STATE | TYPE)
}
fn managed(error: &ApiError, kind: &str) -> bool {
    error.status == BAD_REQUEST
        && (error.body[CODE] == WORKSPACE_OWNS
            || (kind == TYPE && error.body.get(FEATURE).is_some()))
}
fn explain(error: Failure, kind: &str, project: bool) -> Failure {
    let Some(api) = error.downcast_ref::<ApiError>() else {
        return error;
    };
    let label = if kind == STATE {
        STATES
    } else {
        "work item types"
    };
    if managed(api, kind) {
        return format!(
            "This workspace owns its {label}. Omit project_id to work with the catalogue."
        )
        .into();
    }
    let prose = api.body[ERROR]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !project
        && api.status == BAD_REQUEST
        && (api.body[CODE] == PROJECT_OWNS
            || (prose.contains(TYPE_PROSE) && prose.contains(DISABLED)))
    {
        return format!("This workspace keeps {label} per project. Pass project_id.").into();
    }
    let body = api.body.to_string();
    if kind == TYPE
        && (api.status == PAYMENT_REQUIRED
            || api.status == BAD_REQUEST && body.to_ascii_lowercase().contains(PLAN))
    {
        let lower = body.to_ascii_lowercase();
        let feature = lower
            .find(PLAN_FEATURE)
            .map(|start| {
                body[start + PLAN_FEATURE.len()..]
                    .split(['.', '"', '\''])
                    .next()
                    .unwrap_or_default()
                    .trim()
            })
            .filter(|s| !s.is_empty())
            .unwrap_or(label);
        return format!("{feature} is not available on this workspace's plan.").into();
    }
    error
}
fn named(plane: &impl PlaneApi, path: &[&str], name: &str) -> Result<Option<Value>> {
    Ok(plane
        .call(Verb::Get, path, &[], None)?
        .as_array()
        .ok_or("Plane returned a bad type list.")?
        .iter()
        .find(|v| v[NAME].as_str().is_some_and(|s| s.trim() == name.trim()))
        .cloned())
}
fn resolve(plane: &impl PlaneApi, project: &str, name: &str) -> Result<Value> {
    let types = [PROJECTS, project, TYPES];
    if let Some(found) = named(plane, &types, name)? {
        return Ok(found);
    }
    let features = [PROJECTS, project, FEATURES];
    let mut workspace = plane.call(Verb::Get, &[FEATURES], &[], None)?[FEATURE] == true;
    if !workspace && plane.call(Verb::Get, &features, &[], None)?[FEATURE] != true {
        match plane.call(Verb::Patch, &features, &[], Some(json!({(FEATURE):true}))) {
            Err(e)
                if e.downcast_ref::<ApiError>()
                    .is_some_and(|api| managed(api, TYPE)) =>
            {
                workspace = true
            }
            result => {
                result?;
            }
        }
    }
    let data = Some(json!({(NAME):name}));
    if !workspace {
        return plane.call(Verb::Post, &types, &[], data);
    }
    let found = match named(plane, &[TYPES], name)? {
        Some(row) => row,
        None => plane.call(Verb::Post, &[TYPES], &[], data)?,
    };
    let id = found[ID].as_str().ok_or("Plane returned no type ID.")?;
    plane.call(
        Verb::Post,
        &[PROJECTS, project, IMPORT_PATH],
        &[],
        Some(json!({(FEATURE):[id]})),
    )?;
    Ok(found)
}
pub fn run(plane: &impl PlaneApi, kind: &str, action: &str, fields: Fields) -> Result<Value> {
    let project = fields.get(PROJECT).is_some_and(|v| !v.is_empty());
    execute(plane, kind, action, fields).map_err(|e| explain(e, kind, project))
}
fn execute(plane: &impl PlaneApi, kind: &str, action: &str, mut fields: Fields) -> Result<Value> {
    fields.retain(|_, v| !v.is_empty());
    let project = fields.remove(PROJECT);
    let state = kind == STATE;
    let id = fields.remove(if state { STATE_ID } else { TYPE_ID });
    let mut path = Vec::new();
    if let Some(project) = &project {
        path.extend([PROJECTS, project]);
    }
    if action == IMPORT {
        path.push(IMPORT_PATH);
        plane.call(
            Verb::Post,
            &path,
            &[],
            Some(json!({(FEATURE):ids(&fields[TYPE_IDS])?})),
        )?;
        return Ok(Value::Null);
    }
    path.push(if state { STATES } else { TYPES });
    if let Some(id) = &id {
        path.push(id)
    }
    let mut result = match action {
        RESOLVE => resolve(
            plane,
            project.as_deref().ok_or("Enter a project ID.")?,
            &fields[NAME],
        )?,
        LIST => {
            if !state && project.is_none() {
                fields.clear();
            }
            if let Some(raw) = fields.get(SIZE)
                && raw.parse::<i64>()? == 0
            {
                fields.remove(SIZE);
            }
            let mut rows = plane.call(
                Verb::Get,
                &path,
                &fields.into_iter().collect::<Vec<_>>(),
                None,
            )?;
            if state {
                return envelope(rows, kind);
            }
            for row in rows
                .as_array_mut()
                .ok_or("Plane returned a bad type list.")?
            {
                fill_defaults(row, kind)?
            }
            return Ok(rows);
        }
        DELETE => {
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        CREATE | UPDATE => {
            if state && project.is_none() {
                if fields.contains_key(SEQUENCE) || fields.contains_key(DEFAULT) {
                    return Err("Use a project ID for sequence or default.".into());
                }
                if action == CREATE && !fields.contains_key(GROUP) {
                    return Err("Enter a group.".into());
                }
            }
            let mut body = json!({});
            for (key, raw) in fields {
                body[&key] = match key.as_str() {
                    GROUP if !GROUPS.contains(&raw.as_str()) => {
                        return Err("Enter a valid state group.".into());
                    }
                    SEQUENCE => {
                        let n = raw.parse::<f64>()?;
                        if !n.is_finite() {
                            return Err("Enter a finite sequence.".into());
                        }
                        json!(n)
                    }
                    DEFAULT | ACTIVE => json!(raw.parse::<bool>()?),
                    PROJECT_IDS => json!(ids(&raw)?),
                    _ => json!(raw),
                };
            }
            plane.call(
                if action == CREATE {
                    Verb::Post
                } else {
                    Verb::Patch
                },
                &path,
                &[],
                Some(body),
            )?
        }
        _ => plane.call(Verb::Get, &path, &[], None)?,
    };
    fill_defaults(&mut result, kind)?;
    Ok(result)
}
