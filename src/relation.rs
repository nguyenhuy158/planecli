use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults, ids};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};

pub const RESOURCE: &str = "workitem_relation";
const DEFINITIONS: &str = "work-item-relation-definitions";
const DEFINITION: &str = "relation_definition";
const RELATED: &str = "related_item";
const DEPENDENCIES: &str = "dependencies";
const CUSTOM_PATH: &str = "work-item-relations";
const LABELS: [&str; 6] = [
    "blocking",
    "blocked_by",
    "start_before",
    "start_after",
    "finish_before",
    "finish_after",
];
const LIST_DEFS: &str = "list_definitions";
const CREATE_DEF: &str = "create_definition";
const UPDATE_DEF: &str = "update_definition";
const DELETE_DEF: &str = "delete_definition";
const DEF_ID: &str = "definition_id";
const IS_ACTIVE: &str = "is_active";
const IS_DEFAULT: &str = "is_default";
const IS_DEP: &str = "is_dependency";
const PER_PAGE: &str = "per_page";
const PAGE_SIZE: &str = "100";
const CURSOR: &str = "cursor";
const NEXT_CURSOR: &str = "next_cursor";
const MORE: &str = "next_page_results";
const RESULTS: &str = "results";
const BUILT_IN: &str = "built_in_dependencies";
const CUSTOM_DEFS: &str = "custom_definitions";
const PROJECTS: &str = "projects";
const PROJECT_ID: &str = "project_id";
const ITEMS: &str = "work-items";
const ITEM_ID: &str = "workitem_id";
const RELATED_ID: &str = "related_workitem_id";
const IDS: &str = "workitem_ids";
const TARGET_IDS: &str = "work_item_ids";
const KIND: &str = "relation_type";
const CUSTOM_ID: &str = "relation_definition_id";
const CUSTOM_LABEL: &str = "relation_definition_label";
const CUSTOM_TYPE: &str = "relation_definition_type";
const CUSTOM: &str = "custom";
const LIST: &str = "list";
const DELETE: &str = "delete";
type Fields = BTreeMap<String, String>;

fn rows(rows: &mut Value, model: &str) -> Result<()> {
    for row in rows.as_array_mut().ok_or("Plane returned a bad list.")? {
        fill_defaults(row, model)?;
    }
    Ok(())
}

fn definitions(plane: &impl PlaneApi, fields: Fields) -> Result<Value> {
    let mut all = Vec::new();
    let mut seen = HashSet::new();
    let mut base = vec![(PER_PAGE.into(), PAGE_SIZE.into())];
    for key in [IS_DEFAULT, IS_ACTIVE] {
        if let Some(value) = fields.get(key) {
            base.push((key.into(), value.parse::<bool>()?.to_string()));
        }
    }
    let mut query = base.clone();
    loop {
        let mut page = plane.call(Verb::Get, &[DEFINITIONS], &query, None)?;
        rows(&mut page[RESULTS], DEFINITION)?;
        all.append(page[RESULTS].as_array_mut().unwrap());
        let Some(next) = page[NEXT_CURSOR]
            .as_str()
            .filter(|s| !s.is_empty() && page[MORE] == true)
        else {
            break;
        };
        if !seen.insert(next.to_owned()) {
            return Err("Plane returned the same page twice.".into());
        }
        query = base.clone();
        query.push((CURSOR.into(), next.into()));
    }
    Ok(json!({(BUILT_IN):LABELS,(CUSTOM_DEFS):all}))
}

pub fn run(plane: &impl PlaneApi, action: &str, mut fields: Fields) -> Result<Value> {
    if action == LIST_DEFS {
        return definitions(plane, fields);
    }
    if matches!(action, CREATE_DEF | UPDATE_DEF | DELETE_DEF) {
        let id = fields.remove(DEF_ID);
        let mut path = vec![DEFINITIONS];
        if let Some(id) = &id {
            path.push(id)
        }
        if action == DELETE_DEF {
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        let mut data = Map::new();
        for (k, v) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
            let value = if k == IS_ACTIVE {
                Value::Bool(v.parse()?)
            } else {
                v.into()
            };
            data.insert(k, value);
        }
        let verb = if action == CREATE_DEF {
            Verb::Post
        } else {
            Verb::Patch
        };
        let mut result = plane.call(verb, &path, &[], Some(data.into()))?;
        fill_defaults(&mut result, DEFINITION)?;
        return Ok(result);
    }
    let mut path = vec![PROJECTS, &fields[PROJECT_ID], ITEMS, &fields[ITEM_ID]];
    if action == LIST {
        path.push(DEPENDENCIES);
        let mut deps = plane.call(Verb::Get, &path, &[], None)?;
        fill_defaults(&mut deps, DEPENDENCIES)?;
        for kind in LABELS {
            rows(&mut deps[kind], RELATED)?
        }
        path.pop();
        path.push(CUSTOM_PATH);
        let mut custom = plane.call(Verb::Get, &path, &[], None)?;
        for entries in custom
            .as_object_mut()
            .ok_or("Plane returned bad relations.")?
            .values_mut()
        {
            rows(entries, RELATED)?
        }
        return Ok(json!({(DEPENDENCIES):deps,(CUSTOM):custom}));
    }
    if action == DELETE {
        let dependency = fields
            .get(IS_DEP)
            .map(|x| x.parse::<bool>())
            .transpose()?
            .unwrap_or(false);
        path.extend([
            if dependency {
                DEPENDENCIES
            } else {
                CUSTOM_PATH
            },
            &fields[RELATED_ID],
        ]);
        plane.call(Verb::Delete, &path, &[], None)?;
        return Ok(Value::Null);
    }
    let targets = ids(&fields[IDS])?;
    if targets.is_empty() {
        return Err("Enter at least one work item ID.".into());
    }
    let mut data = json!({(TARGET_IDS):targets});
    if let Some(kind) = fields.get(KIND).filter(|x| !x.is_empty()) {
        if !LABELS.contains(&kind.as_str()) {
            return Err("Enter a valid dependency type.".into());
        }
        path.push(DEPENDENCIES);
        data[KIND] = json!(kind);
    } else {
        for (key, target) in [(CUSTOM_ID, CUSTOM_ID), (CUSTOM_LABEL, CUSTOM_TYPE)] {
            data[target] = json!(
                fields
                    .get(key)
                    .filter(|v| !v.is_empty())
                    .ok_or("Enter a relation type or a definition ID and label.")?
            );
        }
        path.push(CUSTOM_PATH);
    }
    let mut result = plane.call(Verb::Post, &path, &[], Some(data))?;
    rows(&mut result, RELATED)?;
    Ok(result)
}
