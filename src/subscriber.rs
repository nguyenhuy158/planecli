use crate::core::Result;
use crate::resource::{PlaneApi, Verb, ids};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "workitem_subscriber";
const IDENTIFIER: &str = "workitem_identifier";
const PROJECT_ID: &str = "project_id";
const ITEM_ID: &str = "workitem_id";
const ITEMS: &str = "work-items";
const PROJECTS: &str = "projects";
const SUBSCRIBERS: &str = "subscribers";
const LIST: &str = "list";
const ADD: &str = "add_user_id";
const REMOVE: &str = "remove_user_id";
const ADD_KEY: &str = "add";
const REMOVE_KEY: &str = "remove";
const MAX_USERS: usize = 100;
pub fn run(plane: &impl PlaneApi, action: &str, fields: BTreeMap<String, String>) -> Result<Value> {
    let read = |key: &str| {
        fields
            .get(key)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
    };
    let path = if let Some(id) = read(IDENTIFIER) {
        vec![ITEMS, id, SUBSCRIBERS]
    } else {
        vec![
            PROJECTS,
            read(PROJECT_ID).ok_or("Enter a work item key or a project and item ID.")?,
            ITEMS,
            read(ITEM_ID).ok_or("Enter a work item ID.")?,
            SUBSCRIBERS,
        ]
    };
    if action == LIST {
        return plane.call_v2(Verb::Get, &path, &[], None);
    }
    let mut data = Map::new();
    for (key, target) in [(ADD, ADD_KEY), (REMOVE, REMOVE_KEY)] {
        if let Some(raw) = read(key) {
            let users = ids(raw)?;
            if users.len() > MAX_USERS {
                return Err("Use up to 100 user IDs per list.".into());
            }
            data.insert(target.into(), users.into());
        }
    }
    if data.is_empty() {
        return Err("Enter user IDs to add or remove.".into());
    }
    plane.call_v2(Verb::Patch, &path, &[], Some(data.into()))
}
