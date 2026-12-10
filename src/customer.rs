use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults, ids};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const CUSTOMER: &str = "customer";
const REQUEST: &str = "customer_request";
const CUSTOMERS: &str = "customers";
const REQUESTS: &str = "requests";
const CUSTOMER_ID: &str = "customer_id";
const REQUEST_ID: &str = "request_id";
const REQUEST_FILTER: &str = "customer_request_id";
const SEARCH: &str = "search";
const ITEMS: &str = "issues";
const ITEM: &str = "customer_workitem";
const LINK: &str = "link_ids";
const UNLINK: &str = "unlink_ids";
const ISSUE_IDS: &str = "issue_ids";
const WORKITEM_IDS: &str = "workitem_ids";
const WORK_ITEM_IDS: &str = "work_item_ids";
const EMPLOYEES: &str = "employees";
const EXTERNAL_SOURCE: &str = "external_source";
const EXTERNAL_ID: &str = "external_id";
const PER_PAGE: &str = "per_page";
const RESULTS: &str = "results";
const PAGE: &str = "link_page";
const LIST: &str = "list";
const GET: &str = "retrieve";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const LIST_ITEMS: &str = "list_workitems";
const MANAGE: &str = "manage_workitems";
const PROJECT_ALIAS: &str = "project__identifier";
const PROJECT_FIELD: &str = "project_identifier";

pub fn handles(name: &str) -> bool {
    matches!(
        name,
        CUSTOMER | REQUEST | crate::customer_property::RESOURCE
    )
}

fn workitems(
    plane: &impl PlaneApi,
    path: &mut Vec<&str>,
    action: &str,
    fields: &BTreeMap<String, String>,
) -> Result<Value> {
    path.push(ITEMS);
    let query: Vec<_> = [REQUEST_FILTER, SEARCH]
        .into_iter()
        .filter_map(|k| {
            fields
                .get(k)
                .filter(|v| !v.is_empty())
                .map(|v| (k.into(), v.clone()))
        })
        .collect();
    if action == LIST_ITEMS {
        let mut rows = plane.call(Verb::Get, path, &query, None)?;
        for row in rows.as_array_mut().ok_or("Plane returned a bad list.")? {
            if let Some(alias) = row
                .as_object_mut()
                .and_then(|obj| obj.remove(PROJECT_ALIAS))
            {
                row[PROJECT_FIELD] = alias;
            }
            fill_defaults(row, ITEM)?;
        }
        return Ok(rows);
    }
    let links = ids(fields.get(LINK).map(String::as_str).unwrap_or_default())?;
    let unlinks = ids(fields.get(UNLINK).map(String::as_str).unwrap_or_default())?;
    if links.is_empty() && unlinks.is_empty() {
        return Err("Enter IDs to link or unlink.".into());
    }
    if !links.is_empty() {
        plane.call(Verb::Post, path, &query, Some(json!({(ISSUE_IDS):links})))?;
    }
    for id in &unlinks {
        let mut item_path = path.clone();
        item_path.push(id);
        plane.call(Verb::Delete, &item_path, &query, None)?;
    }
    Ok(Value::Null)
}

pub fn run(
    plane: &impl PlaneApi,
    name: &str,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    let id = fields.remove(CUSTOMER_ID).filter(|v| !v.is_empty());
    let request = fields.remove(REQUEST_ID);
    let property = fields.remove(crate::customer_property::ID);
    if name == crate::customer_property::RESOURCE
        && crate::customer_property::is_value_action(action)
    {
        return crate::customer_property::values(
            plane,
            action,
            id.as_deref(),
            property.as_deref(),
            fields,
        );
    }
    let mut path = if name == crate::customer_property::RESOURCE {
        vec![crate::customer_property::COLLECTION]
    } else {
        vec![CUSTOMERS]
    };
    if let Some(id) = &property {
        path.push(id);
    }
    if let Some(id) = &id {
        path.push(id);
    }
    if name == REQUEST {
        path.push(REQUESTS);
        if let Some(id) = &request {
            path.push(id);
        }
    }
    if matches!(action, LIST_ITEMS | MANAGE) {
        return workitems(plane, &mut path, action, &fields);
    }
    let mut query = Vec::new();
    let mut data = None;
    let verb = match action {
        LIST => {
            for (k, v) in fields {
                if !v.is_empty() && !(k == PER_PAGE && v.parse::<i64>()? == 0) {
                    query.push((k, v));
                }
            }
            Verb::Get
        }
        GET => Verb::Get,
        CREATE | UPDATE if name == crate::customer_property::RESOURCE => {
            data = Some(crate::customer_property::body(action == CREATE, fields)?);
            if action == CREATE {
                Verb::Post
            } else {
                Verb::Patch
            }
        }
        CREATE | UPDATE => {
            let mut body = Map::new();
            for (k, v) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
                match k.as_str() {
                    EMPLOYEES => {
                        let n = v.parse::<i64>()?;
                        if n != 0 {
                            body.insert(k, n.into());
                        }
                    }
                    WORKITEM_IDS => {
                        body.insert(WORK_ITEM_IDS.into(), ids(&v)?.into());
                    }
                    _ => {
                        body.insert(k, v.into());
                    }
                }
            }
            data = Some(body.into());
            if action == CREATE {
                Verb::Post
            } else {
                Verb::Patch
            }
        }
        DELETE => {
            if name == CUSTOMER && id.is_none() {
                for key in [EXTERNAL_SOURCE, EXTERNAL_ID] {
                    query.push((
                        key.into(),
                        fields
                            .get(key)
                            .filter(|s| !s.is_empty())
                            .ok_or("Enter a customer ID or both external fields.")?
                            .clone(),
                    ));
                }
            }
            Verb::Delete
        }
        _ => return Err("Unknown customer action.".into()),
    };
    let mut result = plane.call(verb, &path, &query, data)?;
    if action == DELETE {
        return Ok(Value::Null);
    }
    if action == LIST {
        fill_defaults(&mut result, PAGE)?;
        for row in result[RESULTS]
            .as_array_mut()
            .ok_or("Plane returned a bad list.")?
        {
            complete(row, name)?;
        }
    } else {
        complete(&mut result, name)?;
    }
    Ok(result)
}

fn complete(row: &mut Value, name: &str) -> Result<()> {
    fill_defaults(row, name)?;
    if name == crate::customer_property::RESOURCE {
        crate::customer_property::complete_options(row)?;
    }
    Ok(())
}
