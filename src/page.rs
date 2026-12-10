use crate::core::Result;
use crate::resource::{PlaneApi, Verb, envelope, fill_defaults};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const RESOURCE: &str = "page";
const PROJECT: &str = "project_id";
const PROJECTS: &str = "projects";
const PAGES: &str = "pages";
const PAGE_ID: &str = "page_id";
const PAGE_IDS: &str = "page_ids";
const COLLECTIONS: &str = "collections";
const COLLECTION: &str = "collection";
const COLLECTION_ID: &str = "collection_id";
const MEMBERSHIP: &str = "page_collection_id";
const ID: &str = "id";
const PARENT: &str = "parent_id";
const ACCESS: &str = "access";
const LOCK: &str = "is_locked";
const ITEM_ID: &str = "workitem_id";
const ITEMS: &str = "work-items";
const LINK_ID: &str = "workitem_page_id";
const LINK: &str = "workitem_page";
const LITE: &str = "workitem_page_lite";
const LIST: &str = "list";
const LIST_LINKS: &str = "list_workitem_pages";
const ATTACH: &str = "attach_to_workitem";
const DETACH: &str = "detach_from_workitem";
const SET_COLLECTION: &str = "set_collection";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const ARCHIVE: &str = "archive";
const ARCHIVED: &str = "archived";
const RESULTS: &str = "results";
const SIZE: &str = "per_page";
const MAX_PAGE: u32 = 100;
fn set_collection(plane: &impl PlaneApi, page: &str, target: &str) -> Result<Value> {
    let state = plane.call(Verb::Get, &[PAGES, page], &[], None)?;
    let member = match state[COLLECTION_ID].as_str().filter(|s| !s.is_empty()) {
        None => {
            let added = plane.call(
                Verb::Post,
                &[COLLECTIONS, target, PAGES],
                &[],
                Some(json!({(PAGE_IDS):[page]})),
            )?;
            let Some(row) = added
                .as_array()
                .ok_or("Plane returned a bad page list.")?
                .first()
            else {
                return Ok(Value::Null);
            };
            row[ID].clone()
        }
        Some(current) if current == target => state[MEMBERSHIP].clone(),
        Some(current) => {
            let member = state[MEMBERSHIP]
                .as_str()
                .ok_or("Plane returned no page link ID.")?;
            plane.call(
                Verb::Patch,
                &[COLLECTIONS, current, PAGES, member],
                &[],
                Some(json!({(COLLECTION):target})),
            )?[ID]
                .clone()
        }
    };
    Ok(
        json!({(PAGE_ID):page,(COLLECTION_ID):target,(MEMBERSHIP):member.as_str().unwrap_or("None")}),
    )
}
fn link_defaults(row: &mut Value) -> Result<()> {
    fill_defaults(row, LINK)?;
    if row[RESOURCE].is_object() {
        fill_defaults(&mut row[RESOURCE], LITE)?
    }
    Ok(())
}
pub fn run(
    plane: &impl PlaneApi,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    fields.retain(|_, v| !v.is_empty());
    let project = fields.remove(PROJECT);
    let page = fields.remove(PAGE_ID);
    let item = fields.remove(ITEM_ID);
    let mut path = Vec::new();
    if let Some(id) = &project {
        path.extend([PROJECTS, id]);
    }
    if let Some(id) = &item {
        path.extend([ITEMS, id]);
    }
    path.push(PAGES);
    if let Some(id) = &page
        && action != ATTACH
    {
        path.push(id)
    }
    match action {
        SET_COLLECTION => {
            return set_collection(
                plane,
                page.as_deref().ok_or("Enter a page ID.")?,
                &fields[COLLECTION_ID],
            );
        }
        LIST => {
            if let Some(raw) = fields.get(SIZE) {
                let n = raw.parse::<u32>()?;
                if n > MAX_PAGE {
                    return Err("Use up to 100 pages.".into());
                }
                if n == 0 {
                    fields.remove(SIZE);
                }
            }
            return envelope(
                plane.call(
                    Verb::Get,
                    &path,
                    &fields.into_iter().collect::<Vec<_>>(),
                    None,
                )?,
                RESOURCE,
            );
        }
        ARCHIVE => {
            let archive = fields
                .get(ARCHIVE)
                .map(|s| s.parse::<bool>())
                .transpose()?
                .unwrap_or(true);
            path.push(ARCHIVE);
            plane.call(
                if archive { Verb::Post } else { Verb::Delete },
                &path,
                &[],
                None,
            )?;
            return Ok(json!({(PAGE_ID):page,(ARCHIVED):archive}));
        }
        DELETE | DETACH => {
            if action == DETACH {
                path.push(&fields[LINK_ID])
            }
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        LIST_LINKS => {
            let result = plane.call(Verb::Get, &path, &[], None)?;
            let mut rows = result[RESULTS]
                .as_array()
                .ok_or("Plane returned a bad page list.")?
                .clone();
            for row in &mut rows {
                link_defaults(row)?;
            }
            return Ok(rows.into());
        }
        ATTACH => {
            let mut row = plane.call(Verb::Post, &path, &[], Some(json!({(PAGE_ID):page})))?;
            link_defaults(&mut row)?;
            return Ok(row);
        }
        _ => {}
    }
    let (verb, data) = match action {
        CREATE => {
            if fields.contains_key(COLLECTION_ID)
                && (project.is_some() || fields.contains_key(PARENT))
            {
                return Err("Only top-level workspace pages can set a collection.".into());
            }
            let access = fields
                .remove(ACCESS)
                .map(|s| s.parse::<i64>())
                .transpose()?;
            let lock = fields.remove(LOCK).map(|s| s.parse::<bool>()).transpose()?;
            let mut data = json!(fields);
            if let Some(n) = access {
                data[ACCESS] = json!(n)
            }
            if let Some(v) = lock {
                data[LOCK] = json!(v)
            }
            (Verb::Post, Some(data))
        }
        UPDATE => {
            if fields.is_empty() {
                return Err("Enter a name or HTML for the page.".into());
            }
            (Verb::Put, Some(json!(fields)))
        }
        _ => (Verb::Get, None),
    };
    let mut page = plane.call(verb, &path, &[], data)?;
    fill_defaults(&mut page, RESOURCE)?;
    Ok(page)
}
