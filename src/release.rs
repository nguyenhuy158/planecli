use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults, ids, paragraph};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const RELEASE: &str = "release";
const TAG: &str = "release_tag";
const LABEL: &str = "release_label";
const TAG_ID: &str = "tag_id";
const LABEL_ID: &str = "label_id";
const RELEASE_ID: &str = "release_id";
const LABEL_IDS: &str = "label_ids";
const ADD: &str = "add_ids";
const REMOVE: &str = "remove_ids";
const ITEM_IDS: &str = "work_item_ids";
const RELEASES: &str = "releases";
const LABELS: &str = "labels";
const TAGS: &str = "tags";
const ITEMS: &str = "work-items";
const ITEM: &str = "release_workitem";
const CHANGELOG: &str = "changelog";
const CHANGE_MODEL: &str = "release_changelog";
const MANAGE: &str = "manage_workitems";
const LIST_ITEMS: &str = "list_workitems";
const ATTACH: &str = "attach";
const DETACH: &str = "detach";
const GET_LOG: &str = "get_changelog";
const WRITE_LOG: &str = "update_changelog";
const LIST: &str = "list";
const GET: &str = "retrieve";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const HTML: &str = "description_html";
const PLAIN: &str = "description_stripped";
const DOC: &str = "description_json";
const RESULTS: &str = "results";
const PAGE_MODEL: &str = "link_page";
const PER_PAGE: &str = "per_page";
const SORT: &str = "sort_order";
const PRE: &str = "is_prerelease";
const STATUS: &str = "status";
const STATES: [&str; 3] = ["unreleased", "released", "cancelled"];
const LEAD_ID: &str = "lead_id";
const LEAD: &str = "lead";
const TAG_FIELD: &str = "tag";
const TYPE: &str = "type";
const CONTENT: &str = "content";
const TEXT: &str = "text";
const PARAGRAPH: &str = "paragraph";
const DOCUMENT: &str = "doc";

pub fn handles(name: &str) -> bool {
    matches!(name, RELEASE | TAG | LABEL)
}

fn changelog(fields: &BTreeMap<String, String>) -> Result<Value> {
    if let Some(html) = fields.get(HTML).filter(|s| !s.is_empty()) {
        return Ok(json!({(HTML):html}));
    }
    let text = fields
        .get(PLAIN)
        .filter(|s| !s.is_empty())
        .ok_or("Enter text or HTML.")?;
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| {
            if line.is_empty() {
                json!({(TYPE):PARAGRAPH})
            } else {
                json!({(TYPE):PARAGRAPH,(CONTENT):[{(TYPE):TEXT,(TEXT):line}]})
            }
        })
        .collect();
    Ok(json!({(HTML):paragraph(text),(DOC):{(TYPE):DOCUMENT,(CONTENT):lines}}))
}

pub fn run(
    plane: &impl PlaneApi,
    name: &str,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    let mut path = vec![RELEASES];
    let release = fields.remove(RELEASE_ID);
    if let Some(id) = release.as_deref().filter(|s| !s.is_empty()) {
        path.push(id);
    }
    let child = match name {
        LABEL => {
            path.push(LABELS);
            fields.remove(LABEL_ID)
        }
        TAG => {
            path.push(TAGS);
            fields.remove(TAG_ID)
        }
        _ => None,
    };
    if let Some(id) = &child {
        path.push(id);
    }
    if matches!(action, GET_LOG | WRITE_LOG) {
        path.push(CHANGELOG);
    }
    if matches!(action, LIST_ITEMS | MANAGE) {
        path.push(ITEMS);
    }
    if action == MANAGE {
        let mut requests = Vec::new();
        for (key, verb) in [(ADD, Verb::Post), (REMOVE, Verb::Delete)] {
            if let Some(raw) = fields.get(key) {
                let values = ids(raw)?;
                if !values.is_empty() {
                    requests.push((verb, values));
                }
            }
        }
        if requests.is_empty() {
            return Err("Enter work item IDs.".into());
        }
        for (verb, values) in requests {
            plane.call(verb, &path, &[], Some(json!({(ITEM_IDS):values})))?;
        }
        return Ok(Value::Null);
    }
    if matches!(action, ATTACH | DETACH) {
        let labels = ids(fields.get(LABEL_IDS).ok_or("Enter label IDs.")?)?;
        let verb = if action == ATTACH {
            Verb::Post
        } else {
            Verb::Delete
        };
        plane.call(verb, &path, &[], Some(json!({(LABEL_IDS):labels})))?;
        return Ok(Value::Null);
    }
    let mut query = Vec::new();
    let mut data = None;
    if action == WRITE_LOG {
        data = Some(changelog(&fields)?);
    } else if matches!(action, LIST | LIST_ITEMS) {
        for (key, value) in fields {
            if key == PER_PAGE && value.parse::<i64>()? == 0 {
                continue;
            }
            if !value.is_empty() {
                query.push((key, value));
            }
        }
    } else if matches!(action, CREATE | UPDATE) {
        let mut body = Map::new();
        for (key, value) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
            let (field, val) = match key.as_str() {
                SORT => (key, value.parse::<i64>()?.into()),
                PRE => (key, value.parse::<bool>()?.into()),
                TAG_ID => (TAG_FIELD.into(), value.into()),
                LEAD_ID => (LEAD.into(), value.into()),
                STATUS if !STATES.contains(&value.as_str()) => {
                    return Err("Use unreleased, released, or cancelled.".into());
                }
                _ => (key, value.into()),
            };
            body.insert(field, val);
        }
        data = Some(body.into());
    }
    let verb = match action {
        LIST | LIST_ITEMS | GET | GET_LOG => Verb::Get,
        CREATE => Verb::Post,
        UPDATE | WRITE_LOG => Verb::Patch,
        DELETE => Verb::Delete,
        _ => return Err("Unknown release action.".into()),
    };
    let mut result = plane.call(verb, &path, &query, data)?;
    if action == DELETE {
        return Ok(Value::Null);
    }
    if matches!(action, LIST | LIST_ITEMS) {
        fill_defaults(&mut result, PAGE_MODEL)?;
        let model = if action == LIST_ITEMS { ITEM } else { name };
        for row in result[RESULTS]
            .as_array_mut()
            .ok_or("Plane returned a bad list.")?
        {
            fill_defaults(row, model)?;
        }
    } else {
        let model = if matches!(action, GET_LOG | WRITE_LOG) {
            CHANGE_MODEL
        } else {
            name
        };
        fill_defaults(&mut result, model)?;
    }
    Ok(result)
}
