use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults, ids, paragraph, pql_error};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "workitem";
const PROJECT: &str = "project_id";
const PROJECTS: &str = "projects";
const ITEM_ID: &str = "workitem_id";
const ITEMS: &str = "work-items";
const ARCHIVED_ITEMS: &str = "archived-work-items";
const LIST: &str = "list";
const LIST_ARCHIVED: &str = "list_archived";
const GET: &str = "retrieve";
const BY_IDENTIFIER: &str = "retrieve_by_identifier";
const IDENTIFIER: &str = "workitem_identifier";
const SEARCH: &str = "search";
const QUERY: &str = "query";
const COUNT: &str = "count";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const ARCHIVE: &str = "archive";
const UNARCHIVE: &str = "unarchive";
const ARCHIVED: &str = "archived";
const ASSIGN: &str = "manage_assignee";
const LABEL: &str = "manage_label";
const ASSIGNEES: &str = "assignees";
const LABELS: &str = "labels";
const ADD_USER: &str = "add_user_id";
const REMOVE_USER: &str = "remove_user_id";
const ADD_LABEL: &str = "add_label_id";
const REMOVE_LABEL: &str = "remove_label_id";
const ID: &str = "id";
const HTML: &str = "description_html";
const TEXT: &str = "description_stripped";
const PRIORITY: &str = "priority";
const LEVELS: [&str; 5] = ["urgent", "high", "medium", "low", "none"];
const CLEARABLE: [&str; 3] = ["start_date", "target_date", "parent"];
const POINT: &str = "point";
const SORT: &str = "sort_order";
const DRAFT: &str = "is_draft";
const SIZE: &str = "per_page";
const MAX_PAGE: u32 = 100;
const GROUP: &str = "group_by";
const SUBGROUP: &str = "sub_group_by";
const GROUPS: [&str; 14] = [
    "state_id",
    "state__group",
    PRIORITY,
    PROJECT,
    "type_id",
    "labels__id",
    "assignees__id",
    "issue_module__module_id",
    "release_work_items__release_id",
    "cycle_id",
    "milestone_id",
    "created_by",
    "target_date",
    "start_date",
];
const COUNTS: &str = "grouped_counts";
const SUBCOUNTS: &str = "sub_grouped_counts";
const PQL: &str = "pql";
const FIELDS: &str = "fields";
const ITEM: &str = "work_item";
const DETAIL: &str = "workitem_detail";
const STATE: &str = "state";
const STATE_LITE: &str = "state_lite";
const USER: &str = "user_lite";
const LABEL_MODEL: &str = "label";
const COUNT_MODEL: &str = "item_count";
const READ_IMAGE: &str = "read_description_image";
const ASSET_ID: &str = "asset_id";
const ASSETS: &str = "assets";
const ASSET_URL: &str = "asset_url";
const ASSET_TYPE: &str = "asset_type";
const ASSET_NAME: &str = "asset_name";
const IMAGE_TAG: &str = "image-component";
const SOURCE: &str = "src";
const TYPE: &str = "type";
const IMAGE: &str = "image";
const MIME: &str = "mimeType";
const DATA: &str = "data";
const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];
const MAX_IMAGE: u64 = 5 * 1024 * 1024;
type Fields = BTreeMap<String, String>;
fn image(plane: &impl PlaneApi, path: &[&str], id: &str) -> Result<Value> {
    let item = plane.call(Verb::Get, path, &[], None)?;
    if !crate::comment::tokens(item[HTML].as_str().unwrap_or_default()).any(|token|matches!(token,html5gum::Token::StartTag(tag) if tag.name==IMAGE_TAG.as_bytes() && crate::comment::attribute(&tag,SOURCE)==Some(id))){
        return Err("This image is not in the work item description.".into());
    }
    let asset = plane.call(Verb::Get, &[ASSETS, id], &[], None)?;
    let guess = mime_guess::from_path(asset[ASSET_NAME].as_str().unwrap_or(id)).first_raw();
    let kind = asset[ASSET_TYPE]
        .as_str()
        .filter(|s| !s.is_empty())
        .or(guess)
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !IMAGE_TYPES.contains(&kind.as_str()) {
        return Err("Use a PNG, JPEG, WebP, or GIF image.".into());
    }
    let bytes = plane.download(
        asset[ASSET_URL]
            .as_str()
            .ok_or("Plane returned no image URL.")?,
        MAX_IMAGE,
    )?;
    Ok(json!({(TYPE):IMAGE,(MIME):kind,(DATA):STANDARD.encode(bytes)}))
}
fn payload(mut fields: Fields, create: bool) -> Result<Value> {
    let mut data = json!({});
    if let Some(plain) = fields.remove(TEXT) {
        fields
            .entry(HTML.into())
            .or_insert_with(|| paragraph(&plain));
    }
    for (key, raw) in fields {
        let value = match key.as_str() {
            POINT => {
                let n = raw.parse::<i64>()?;
                if n == 0 {
                    continue;
                }
                json!(n)
            }
            SORT => {
                let n = raw.parse::<f64>()?;
                if !n.is_finite() {
                    return Err("Enter a finite sort order.".into());
                }
                if n == 0.0 {
                    continue;
                }
                json!(n)
            }
            DRAFT => json!(raw.parse::<bool>()?),
            ASSIGNEES | LABELS => json!(ids(&raw)?),
            PRIORITY if !LEVELS.contains(&raw.as_str()) => {
                return Err("Enter a valid priority.".into());
            }
            k if CLEARABLE.contains(&k)
                && matches!(raw.trim().to_ascii_lowercase().as_str(), "null" | "none") =>
            {
                if create {
                    continue;
                }
                Value::Null
            }
            _ => json!(raw),
        };
        data[key] = value;
    }
    Ok(data)
}
fn record(mut data: Value, model: &str) -> Result<Value> {
    fill_defaults(&mut data, model)?;
    if data[STATE].is_object() {
        fill_defaults(&mut data[STATE], STATE_LITE)?
    }
    if model == DETAIL {
        for (key, shape) in [(ASSIGNEES, USER), (LABELS, LABEL_MODEL)] {
            if let Some(rows) = data[key].as_array_mut() {
                for row in rows.iter_mut().filter(|r| r.is_object()) {
                    fill_defaults(row, shape)?
                }
            }
        }
    }
    Ok(data)
}
pub fn run(plane: &impl PlaneApi, action: &str, mut fields: Fields) -> Result<Value> {
    fields.retain(|_, v| !v.is_empty());
    let project = fields.remove(PROJECT);
    let id = fields.remove(ITEM_ID);
    let mut path = Vec::new();
    if let Some(project) = &project
        && action != COUNT
    {
        path.extend([PROJECTS, project])
    }
    path.push(if action == LIST_ARCHIVED {
        ARCHIVED_ITEMS
    } else {
        ITEMS
    });
    if let Some(id) = &id {
        path.push(id)
    }
    let identifier;
    match action {
        BY_IDENTIFIER => {
            let raw = fields.remove(IDENTIFIER).ok_or("Enter an item key.")?;
            let (prefix, seq) = raw
                .rsplit_once('-')
                .filter(|(p, s)| {
                    !p.is_empty() && !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
                })
                .ok_or("Use a work item key like ENG-42.")?;
            let seq = seq.trim_start_matches('0');
            identifier = format!("{prefix}-{}", if seq.is_empty() { "0" } else { seq });
            path.push(&identifier);
        }
        COUNT => {
            for key in [GROUP, SUBGROUP] {
                if fields
                    .get(key)
                    .is_some_and(|s| !GROUPS.contains(&s.as_str()))
                {
                    return Err("Enter a valid group field.".into());
                }
            }
            if fields.contains_key(SUBGROUP) && !fields.contains_key(GROUP) {
                return Err("Enter a group for the subgroup.".into());
            }
            if let Some(proj) = project.as_ref() {
                let scope = format!("project = \"{proj}\"");
                let scoped = fields
                    .remove(PQL)
                    .map(|p| format!("({p}) AND {scope}"))
                    .unwrap_or(scope);
                fields.insert(PQL.into(), scoped);
            }
            path.push(COUNT)
        }
        SEARCH => {
            let query = fields.remove(QUERY).ok_or("Enter a search query.")?;
            fields.insert(SEARCH.into(), query);
            path.push(SEARCH);
        }
        ARCHIVE => {
            let archive = fields
                .get(ARCHIVE)
                .map(|x| x.parse::<bool>())
                .transpose()?
                .unwrap_or(true);
            path.push(if archive { ARCHIVE } else { UNARCHIVE });
            if archive {
                plane.call(Verb::Post, &path, &[], Some(json!({})))?;
            } else {
                plane.call(Verb::Delete, &path, &[], None)?;
            }
            return Ok(json!({(ITEM_ID):id,(ARCHIVED):archive}));
        }
        DELETE => {
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        READ_IMAGE => return image(plane, &path, &fields[ASSET_ID]),
        CREATE | UPDATE => {
            return record(
                plane.call(
                    if action == CREATE {
                        Verb::Post
                    } else {
                        Verb::Patch
                    },
                    &path,
                    &[],
                    Some(payload(fields, action == CREATE)?),
                )?,
                ITEM,
            );
        }
        ASSIGN | LABEL => {
            let (key, add, remove) = if action == ASSIGN {
                (ASSIGNEES, ADD_USER, REMOVE_USER)
            } else {
                (LABELS, ADD_LABEL, REMOVE_LABEL)
            };
            if !fields.contains_key(add) && !fields.contains_key(remove) {
                return Err("Enter IDs to add or remove.".into());
            }
            let get_ids = |k: &str| ids(fields.get(k).map(String::as_str).unwrap_or_default());
            let (add, remove) = (get_ids(add)?, get_ids(remove)?);
            let current = plane.call(Verb::Get, &path, &[], None)?;
            let mut saved: Vec<String> = current[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().or_else(|| v[ID].as_str()))
                .filter(|s| !s.is_empty() && !remove.iter().any(|v| v == s))
                .map(str::to_owned)
                .collect();
            for added in add {
                if !saved.contains(&added) {
                    saved.push(added)
                }
            }
            return record(
                plane.call(Verb::Patch, &path, &[], Some(json!({(key):saved})))?,
                ITEM,
            );
        }
        _ => {}
    }
    if let Some(v) = fields.get(SIZE) {
        let size = v.parse::<u32>()?;
        if size > MAX_PAGE {
            return Err("Use a page size up to 100.".into());
        }
        if size == 0 {
            fields.remove(SIZE);
        }
    }
    let query = fields.clone().into_iter().collect::<Vec<_>>();
    let mut response = match plane.call(Verb::Get, &path, &query, None) {
        Err(e) if matches!(action, COUNT | LIST | LIST_ARCHIVED) => {
            return pql_error(e, RESOURCE, action, fields.get(PQL));
        }
        result => result?,
    };
    match action {
        COUNT => {
            fill_defaults(&mut response, COUNT_MODEL)?;
            if let Some(rows) = response[COUNTS].as_object_mut() {
                for row in rows.values_mut() {
                    row.as_object_mut()
                        .ok_or("Plane returned a bad group.")?
                        .entry(SUBCOUNTS)
                        .or_insert(Value::Null);
                }
            }
            Ok(response)
        }
        LIST | LIST_ARCHIVED => crate::group::item_page(response, fields.get(FIELDS)),
        GET | BY_IDENTIFIER => record(response, DETAIL),
        _ => Ok(response),
    }
}
