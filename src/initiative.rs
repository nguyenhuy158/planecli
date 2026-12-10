use crate::core::Result;
use crate::resource::{PlaneApi, Verb, envelope, fill_defaults, ids};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "initiative";
const ROOT: &str = "initiatives";
const FEATURES: &str = "features";
const ID: &str = "initiative_id";
const STATE: &str = "state";
const STATES: [&str; 5] = ["DRAFT", "PLANNED", "ACTIVE", "COMPLETED", "CLOSED"];
const LIST: &str = "list";
const GET: &str = "retrieve";
const DELETE: &str = "delete";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const LIST_PROJECTS: &str = "list_projects";
const ADD_PROJECTS: &str = "add_projects";
const REMOVE_PROJECTS: &str = "remove_projects";
const PROJECTS: &str = "projects";
const PROJECT: &str = "project";
const PROJECT_IDS: &str = "project_ids";
const ITEMS: &str = "work-items";
const LIST_ITEMS: &str = "list_workitems";
const MANAGE: &str = "manage_workitems";
const ADD: &str = "add_ids";
const REMOVE: &str = "remove_ids";
const ITEM_IDS: &str = "work_item_ids";
const SIZE: &str = "per_page";
pub fn run(
    plane: &impl PlaneApi,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    fields.retain(|_, v| !v.is_empty());
    if fields
        .get(STATE)
        .is_some_and(|s| !STATES.contains(&s.as_str()))
    {
        return Err("Enter a valid initiative state.".into());
    }
    if plane.call(Verb::Get, &[FEATURES], &[], None)?[ROOT] != true {
        return Err(match action{
            ADD_PROJECTS|REMOVE_PROJECTS|LIST_PROJECTS|LIST_ITEMS|MANAGE=>"Enable initiatives in workspace settings to use initiative links.",
            _=>"This workspace uses Initiative work items. Run workitem-type resolve with the project ID and the name Initiative. Use the type ID to list or create work items."
        }.into());
    }
    let id = fields.remove(ID);
    let mut path = vec![ROOT];
    if let Some(id) = &id {
        path.push(id)
    }
    match action {
        LIST_PROJECTS | ADD_PROJECTS | REMOVE_PROJECTS => path.push(PROJECTS),
        MANAGE | LIST_ITEMS => path.push(ITEMS),
        _ => {}
    }
    if matches!(action, LIST | LIST_PROJECTS | LIST_ITEMS) {
        if let Some(raw) = fields.get(SIZE)
            && raw.parse::<i64>()? == 0
        {
            fields.remove(SIZE);
        }
        let page = plane.call(
            Verb::Get,
            &path,
            &fields.into_iter().collect::<Vec<_>>(),
            None,
        )?;
        return match action {
            LIST_PROJECTS => envelope(page, PROJECT),
            LIST_ITEMS => crate::group::item_page(page, None),
            _ => envelope(page, RESOURCE),
        };
    }
    let mut row = match action {
        DELETE => {
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        MANAGE => {
            let parse = |key: &str| ids(fields.get(key).map(String::as_str).unwrap_or_default());
            let (add, remove) = (parse(ADD)?, parse(REMOVE)?);
            if add.is_empty() && remove.is_empty() {
                return Err("Enter work item IDs to add or remove.".into());
            }
            for (op, values) in [(Verb::Delete, remove), (Verb::Post, add)] {
                if !values.is_empty() {
                    plane.call(op, &path, &[], Some(json!({(ITEM_IDS):values})))?;
                }
            }
            return Ok(Value::Null);
        }
        ADD_PROJECTS | REMOVE_PROJECTS => {
            let values = ids(&fields[PROJECT_IDS])?;
            plane.call(
                if action == ADD_PROJECTS {
                    Verb::Post
                } else {
                    Verb::Delete
                },
                &path,
                &[],
                Some(json!({(PROJECT_IDS):values})),
            )?;
            return Ok(Value::Null);
        }
        CREATE | UPDATE => plane.call(
            if action == CREATE {
                Verb::Post
            } else {
                Verb::Patch
            },
            &path,
            &[],
            Some(json!(fields)),
        )?,
        GET => plane.call(Verb::Get, &path, &[], None)?,
        _ => return Err("Unknown initiative action.".into()),
    };
    fill_defaults(&mut row, RESOURCE)?;
    Ok(row)
}
