use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const RESOURCE: &str = "project";
const COLLECTION: &str = "projects";
const ID: &str = "project_id";
const FEATURES: &str = "features";
const FEATURE_MODEL: &str = "project_features";
const LIST: &str = "list";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const RETRIEVE: &str = "retrieve";
const ARCHIVE: &str = "archive";
const UNARCHIVE: &str = "unarchive";
const DELETE: &str = "delete";
const GET_FEATURES: &str = "get_features";
const UPDATE_FEATURES: &str = "update_features";
const SUMMARY: &str = "worklog_summary";
const WORKLOGS: &str = "total-worklogs";
const LOG_MODEL: &str = "project_worklog";
const LIST_PATH: &str = "projects-lite";
const LIST_MODEL: &str = "project_page";
const LITE_MODEL: &str = "project_lite";
const RESULTS: &str = "results";
const PAGE_SIZE: &str = "per_page";
const DEFAULT_SIZE: i64 = 100;
const ARCHIVED: &str = "include_archived";
const NETWORK: &str = "network";
const PUBLIC: i64 = 2;
const SECRET: i64 = 0;
const TIMEZONE: &str = "timezone";
const ZONES: &str = include_str!("timezones.txt");
const ARCHIVE_IN: &str = "archive_in";
const CLOSE_IN: &str = "close_in";
const TRACKING: &str = "is_time_tracking_enabled";
const DESCRIPTION: &str = "description";
const HTML: &str = "description_html";
const TYPES: &str = "workitem_types";
const API_TYPES: &str = "work_item_types";

fn body(fields: BTreeMap<String, String>) -> Result<Value> {
    let mut data = Map::new();
    for (key, raw) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
        let value = match key.as_str() {
            ARCHIVE_IN | CLOSE_IN => {
                let days = raw.parse::<i64>()?;
                if days == 0 {
                    continue;
                }
                days.into()
            }
            NETWORK => {
                let level = raw.parse::<i64>()?;
                if !matches!(level, SECRET | PUBLIC) {
                    return Err("Use 0 or 2 for network.".into());
                }
                level.into()
            }
            TRACKING => raw.parse::<bool>()?.into(),
            TIMEZONE if !ZONES.lines().any(|zone| zone == raw) => {
                return Err("Use a valid time zone.".into());
            }
            _ => raw.into(),
        };
        data.insert(key, value);
    }
    if !data.contains_key(HTML)
        && let Some(text) = data.get(DESCRIPTION).and_then(Value::as_str)
    {
        data.insert(HTML.into(), crate::resource::paragraph(text).into());
    }
    Ok(data.into())
}

pub fn check_workspace(plane: &impl PlaneApi) -> Result<Value> {
    const PROBE_SIZE: &str = "1";
    const OK: &str = "ok";
    run(
        plane,
        LIST,
        BTreeMap::from([(PAGE_SIZE.into(), PROBE_SIZE.into())]),
    )?;
    Ok(json!({(OK): true}))
}

pub fn run(
    plane: &impl PlaneApi,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    if action == LIST {
        let size = fields
            .remove(PAGE_SIZE)
            .map(|s| s.parse::<i64>())
            .transpose()?
            .filter(|n| *n != 0)
            .unwrap_or(DEFAULT_SIZE);
        let mut query: Vec<_> = fields
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .collect();
        query.extend([
            (PAGE_SIZE.into(), size.to_string()),
            (ARCHIVED.into(), false.to_string()),
        ]);
        let mut page = plane.call(Verb::Get, &[LIST_PATH], &query, None)?;
        fill_defaults(&mut page, LIST_MODEL)?;
        for row in page[RESULTS]
            .as_array_mut()
            .ok_or("Plane returned a bad project list.")?
        {
            fill_defaults(row, LITE_MODEL)?;
        }
        return Ok(page);
    }
    let id = fields.remove(ID);
    let mut path = vec![COLLECTION];
    if let Some(id) = &id {
        path.push(id);
    }
    let (verb, data, model) = match action {
        CREATE => (Verb::Post, Some(body(fields)?), RESOURCE),
        UPDATE => (Verb::Patch, Some(body(fields)?), RESOURCE),
        RETRIEVE => (Verb::Get, None, RESOURCE),
        DELETE => (Verb::Delete, None, ""),
        ARCHIVE => {
            path.push(ARCHIVE);
            (Verb::Post, Some(json!({})), "")
        }
        UNARCHIVE => {
            path.push(ARCHIVE);
            (Verb::Delete, None, "")
        }
        SUMMARY => {
            path.push(WORKLOGS);
            (Verb::Get, None, LOG_MODEL)
        }
        GET_FEATURES => {
            path.push(FEATURES);
            (Verb::Get, None, FEATURE_MODEL)
        }
        UPDATE_FEATURES => {
            path.push(FEATURES);
            let mut flags = Map::new();
            for (key, value) in fields {
                let field = if key == TYPES { API_TYPES.into() } else { key };
                flags.insert(field, value.parse::<bool>()?.into());
            }
            (Verb::Patch, Some(flags.into()), FEATURE_MODEL)
        }
        _ => return Err("Unknown project action.".into()),
    };
    let mut result = plane.call(verb, &path, &[], data)?;
    if model.is_empty() {
        return Ok(Value::Null);
    }
    if action == SUMMARY {
        for entry in result
            .as_array_mut()
            .ok_or("Plane returned a bad work log.")?
        {
            fill_defaults(entry, model)?;
        }
    } else {
        fill_defaults(&mut result, model)?;
    }
    Ok(result)
}
