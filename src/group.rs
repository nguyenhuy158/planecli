use crate::core::Result;
use crate::resource::{PlaneApi, Verb, envelope, fill_defaults, ids};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, Utc};
use serde_json::{Value, json};
use std::collections::BTreeMap;
const CYCLE: &str = "cycle";
const MODULE: &str = "module";
const CYCLES: &str = "cycles";
const MODULES: &str = "modules";
const CYCLE_ID: &str = "cycle_id";
const MODULE_ID: &str = "module_id";
const PROJECTS: &str = "projects";
const PROJECT_ID: &str = "project_id";
const CYCLE_LITE: &str = "cycles-lite";
const MODULE_LITE: &str = "modules-lite";
const LITE_C: &str = "cycle_lite";
const LITE_M: &str = "module_lite";
const ARCHIVED_C: &str = "archived-cycles";
const ARCHIVED_M: &str = "archived-modules";
const ISSUE_C: &str = "cycle-issues";
const ISSUE_M: &str = "module-issues";
const TRANSFER: &str = "transfer_workitems";
const TRANSFER_PATH: &str = "transfer-issues";
const ARCHIVED: &str = "archived";
const ARCHIVE: &str = "archive";
const UNARCHIVE: &str = "unarchive";
const COMPLETE: &str = "complete";
const LIST: &str = "list";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const LIST_ITEMS: &str = "list_workitems";
const MANAGE: &str = "manage_workitems";
const ADD: &str = "add_ids";
const REMOVE: &str = "remove_ids";
const ISSUES: &str = "issues";
const MEMBERS: &str = "members";
const STATUS: &str = "status";
const C_STATUSES: [&str; 5] = ["current", "upcoming", "completed", "draft", "incomplete"];
const M_STATUSES: [&str; 6] = [
    "backlog",
    "planned",
    "in-progress",
    "paused",
    "completed",
    "cancelled",
];
const END: &str = "end_date";
const FIELDS: &str = "fields";
const RESULTS: &str = "results";
const PAGE: &str = "project_page";
const ITEM: &str = "work_item";
const STATE: &str = "state";
const STATE_LITE: &str = "state_lite";
const PQL: &str = "pql";
const MAX_ITEMS: u32 = 100;
const MAX_GROUPS: u32 = 1000;
const SIZE: &str = "per_page";
const DATE: &str = "%Y-%m-%d";
const DATE_TIME: &str = "%Y-%m-%dT%H:%M:%S%.f";
const DATE_WIDTH: usize = 10;
type Fields = BTreeMap<String, String>;
pub fn handles(name: &str) -> bool {
    matches!(name, CYCLE | MODULE)
}
fn running(end: Option<&str>) -> bool {
    let Some(end) = end.filter(|s| !s.is_empty()) else {
        return true;
    };
    if let Ok(dt) = DateTime::parse_from_rfc3339(end) {
        return dt > Utc::now();
    }
    let end_time = NaiveDateTime::parse_from_str(&end.replace(' ', "T"), DATE_TIME)
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(end, DATE)
                .ok()?
                .and_hms_opt(0, 0, 0)
        });
    if let Some(dt) = end_time {
        return dt.and_utc() > Utc::now();
    }
    end.chars().take(DATE_WIDTH).collect::<String>() > Local::now().date_naive().to_string()
}
fn manage(plane: &impl PlaneApi, path: &[&str], fields: &Fields) -> Result<Value> {
    let items = |key: &str| ids(fields.get(key).map(String::as_str).unwrap_or_default());
    let (add, remove) = (items(ADD)?, items(REMOVE)?);
    if add.is_empty() && remove.is_empty() {
        return Err("Enter items to add or remove.".into());
    }
    if !add.is_empty() {
        plane.call(Verb::Post, path, &[], Some(json!({(ISSUES):add})))?;
    }
    for id in remove {
        let mut entry = path.to_vec();
        entry.push(&id);
        plane.call(Verb::Delete, &entry, &[], None)?;
    }
    Ok(Value::Null)
}
pub fn run(plane: &impl PlaneApi, name: &str, action: &str, mut fields: Fields) -> Result<Value> {
    let cycle = name == CYCLE;
    let (id_key, base, lite, lite_model, archived_path, items) = if cycle {
        (CYCLE_ID, CYCLES, CYCLE_LITE, LITE_C, ARCHIVED_C, ISSUE_C)
    } else {
        (MODULE_ID, MODULES, MODULE_LITE, LITE_M, ARCHIVED_M, ISSUE_M)
    };
    let project = fields.remove(PROJECT_ID).ok_or("Enter project ID.")?;
    let id = fields.remove(id_key);
    let archived = fields
        .remove(ARCHIVED)
        .map(|s| s.parse::<bool>())
        .transpose()?
        .unwrap_or(false);
    fields.retain(|_, v| !v.is_empty());
    if cycle && archived {
        fields.remove(STATUS);
    }
    let statuses: &[&str] = if cycle { &C_STATUSES } else { &M_STATUSES };
    if fields
        .get(STATUS)
        .is_some_and(|s| !statuses.contains(&s.as_str()))
    {
        return Err("Enter a valid status.".into());
    }
    let route = match action {
        LIST if archived => archived_path,
        LIST => lite,
        UNARCHIVE => archived_path,
        _ => base,
    };
    let mut path = vec![PROJECTS, &project, route];
    if let Some(id) = &id {
        path.push(id)
    }
    if matches!(action, LIST_ITEMS | MANAGE) {
        path.push(items)
    }
    match action {
        LIST | LIST_ITEMS => {
            if let Some(raw) = fields.get(SIZE) {
                let size = raw.parse::<u32>()?;
                let max = if action == LIST_ITEMS {
                    MAX_ITEMS
                } else {
                    MAX_GROUPS
                };
                if size > max {
                    return Err(format!("Use a page size up to {max}.").into());
                }
                if size == 0 {
                    fields.remove(SIZE);
                }
            }
            let query = fields.clone().into_iter().collect::<Vec<_>>();
            let mut page = match plane.call(Verb::Get, &path, &query, None) {
                Err(error) if action == LIST_ITEMS => {
                    return crate::resource::pql_error(error, name, action, fields.get(PQL));
                }
                result => result?,
            };
            if action == LIST_ITEMS {
                page = envelope(page, ITEM)?;
                let requested = fields
                    .get(FIELDS)
                    .map(|f| {
                        f.split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                for row in page[RESULTS]
                    .as_array_mut()
                    .ok_or("Plane returned a bad list.")?
                {
                    if row[STATE].is_object() {
                        fill_defaults(&mut row[STATE], STATE_LITE)?;
                    }
                    if !requested.is_empty() {
                        row.as_object_mut()
                            .ok_or("Plane returned a bad item.")?
                            .retain(|k, _| requested.contains(&k.as_str()));
                    }
                }
            } else {
                fill_defaults(&mut page, PAGE)?;
                for row in page[RESULTS]
                    .as_array_mut()
                    .ok_or("Plane returned a bad list.")?
                {
                    fill_defaults(row, if archived { name } else { lite_model })?
                }
            }
            Ok(page)
        }
        MANAGE => manage(plane, &path, &fields),
        DELETE | TRANSFER => {
            if action == TRANSFER {
                path.push(TRANSFER_PATH);
                plane.call(Verb::Post, &path, &[], Some(json!(fields)))?;
            } else {
                plane.call(Verb::Delete, &path, &[], None)?;
            }
            Ok(Value::Null)
        }
        ARCHIVE | UNARCHIVE => {
            if action == ARCHIVE
                && cycle
                && running(plane.call(Verb::Get, &path, &[], None)?[END].as_str())
            {
                plane.call(
                    Verb::Patch,
                    &path,
                    &[],
                    Some(json!({(END):Local::now().date_naive().to_string()})),
                )?;
            }
            path.push(action);
            if action == ARCHIVE {
                plane.call(Verb::Post, &path, &[], Some(json!({})))?;
            } else {
                plane.call(Verb::Delete, &path, &[], None)?;
            }
            Ok(if cycle {
                Value::Bool(true)
            } else {
                Value::Null
            })
        }
        _ => {
            let (verb, body) = match action {
                CREATE | UPDATE => {
                    if action == CREATE && cycle {
                        fields.insert(PROJECT_ID.into(), project.clone());
                    }
                    let members = fields.remove(MEMBERS);
                    let mut data = json!(fields);
                    if let Some(raw) = members {
                        data[MEMBERS] = json!(ids(&raw)?)
                    }
                    (
                        if action == CREATE {
                            Verb::Post
                        } else {
                            Verb::Patch
                        },
                        Some(data),
                    )
                }
                COMPLETE => (
                    Verb::Patch,
                    Some(json!({(END):Local::now().date_naive().to_string()})),
                ),
                _ => (Verb::Get, None),
            };
            let mut result = plane.call(verb, &path, &[], body)?;
            fill_defaults(&mut result, name)?;
            Ok(result)
        }
    }
}
