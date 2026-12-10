use crate::core::Result;
use crate::resource::{PlaneApi, Verb, envelope, fill_defaults, ids};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "collection";
const COLLECTIONS: &str = "collections";
const ID: &str = "collection_id";
const PAGES: &str = "pages";
const SEARCH: &str = "pages-search";
const MEMBERS: &str = "members";
const MEMBER_ID: &str = "collection_member_id";
const PAGE_ID: &str = "page_collection_id";
const PAGE_IDS: &str = "page_ids";
const MEMBER: &str = "member";
const USER: &str = "user_id";
const ACCESS: &str = "access";
const MEMBER_ACCESS: &str = "member_access";
const SORT: &str = "sort_order";
const ARCHIVE: &str = "archive_pages";
const PER_PAGE: &str = "per_page";
const MEMBER_MODEL: &str = "collection_member";
const BRANCH_MODEL: &str = "collection_branch";
const PAGE_MODEL: &str = "collection_page";
const SEARCH_MODEL: &str = "collection_search";
const LIST: &str = "list";
const READ: &str = "retrieve";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const LIST_PAGES: &str = "list_pages";
const SEARCH_PAGES: &str = "search_pages";
const ADD_PAGES: &str = "add_pages";
const REMOVE_PAGE: &str = "remove_page";
const LIST_MEMBERS: &str = "list_members";
const ADD_MEMBER: &str = "add_member";
const UPDATE_MEMBER: &str = "update_member";
const REMOVE_MEMBER: &str = "remove_member";
const ACCESS_LEVELS: [&str; 2] = ["public", "private"];
const MEMBER_LEVELS: [&str; 3] = ["view", "comment", "edit"];
pub fn run(
    plane: &impl PlaneApi,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    let id = fields.remove(ID);
    let member = fields.remove(MEMBER_ID);
    let page = fields.remove(PAGE_ID);
    let mut path = vec![COLLECTIONS];
    if let Some(id) = &id {
        path.push(id);
    }
    let model = match action {
        LIST_PAGES => {
            path.push(PAGES);
            BRANCH_MODEL
        }
        SEARCH_PAGES => {
            path.push(SEARCH);
            SEARCH_MODEL
        }
        ADD_PAGES | REMOVE_PAGE => {
            path.push(PAGES);
            PAGE_MODEL
        }
        LIST_MEMBERS | ADD_MEMBER | UPDATE_MEMBER | REMOVE_MEMBER => {
            path.push(MEMBERS);
            MEMBER_MODEL
        }
        _ => RESOURCE,
    };
    if let Some(id) = member.as_ref().or(page.as_ref()) {
        path.push(id);
    }
    let mut query = vec![];
    let mut data = Map::new();
    for (key, raw) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
        match key.as_str() {
            ACCESS | MEMBER_ACCESS => {
                let levels: &[&str] = if key == ACCESS {
                    &ACCESS_LEVELS
                } else {
                    &MEMBER_LEVELS
                };
                let level = levels
                    .iter()
                    .position(|v| *v == raw)
                    .ok_or("Choose a valid access level.")?;
                data.insert(ACCESS.into(), level.into());
            }
            ARCHIVE => query.push((key, raw.parse::<bool>()?.to_string())),
            PER_PAGE => {
                let n = raw.parse::<u32>()?;
                if n > 0 {
                    query.push((key, n.to_string()));
                }
            }
            SORT => {
                data.insert(
                    key,
                    serde_json::from_str::<serde_json::Number>(&raw)?.into(),
                );
            }
            USER => {
                data.insert(MEMBER.into(), raw.into());
            }
            PAGE_IDS => {
                let values = ids(&raw)?;
                if values.is_empty() {
                    return Err("Enter page IDs.".into());
                }
                data.insert(key, values.into());
            }
            _ if matches!(action, LIST_PAGES | SEARCH_PAGES) => query.push((key, raw)),
            _ => {
                data.insert(key, raw.into());
            }
        }
    }
    if action == UPDATE && data.is_empty() {
        return Err("Enter a name or sort order.".into());
    }
    let (verb, body) = match action {
        CREATE | ADD_PAGES | ADD_MEMBER => (Verb::Post, Some(data.into())),
        UPDATE | UPDATE_MEMBER => (Verb::Patch, Some(data.into())),
        DELETE | REMOVE_MEMBER | REMOVE_PAGE => (Verb::Delete, None),
        LIST | READ | LIST_PAGES | LIST_MEMBERS | SEARCH_PAGES => (Verb::Get, None),
        _ => return Err("Unknown collection action.".into()),
    };
    let mut result = plane.call(verb, &path, &query, body)?;
    if matches!(action, DELETE | REMOVE_MEMBER | REMOVE_PAGE) {
        return Ok(Value::Null);
    }
    if action == LIST_PAGES {
        return envelope(result, model);
    }
    if matches!(action, LIST | LIST_MEMBERS | ADD_PAGES | SEARCH_PAGES) {
        for row in result.as_array_mut().ok_or("Plane returned a bad list.")? {
            fill_defaults(row, model)?;
        }
    } else {
        fill_defaults(&mut result, model)?;
    }
    Ok(result)
}
