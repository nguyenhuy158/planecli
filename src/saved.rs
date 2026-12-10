use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};

const TEMPLATE: &str = "template";
const VIEW: &str = "view";
const VIEWS: &str = "views";
const TEMPLATES: &str = "templates";
const PROJECT: &str = "project";
const PROJECT_ID: &str = "project_id";
const TPL_ID: &str = "template_id";
const VIEW_ID: &str = "view_id";
const PROJECTS: &str = "projects";
const WORKSPACE: &str = "workspace";
const WORKITEM: &str = "workitem";
const WORKITEMS: &str = "workitems";
const PAGE: &str = "page";
const PAGES: &str = "pages";
const KIND: &str = "kind";
const BODY: &str = "template_data";
const DESCRIPTION: &str = "description";
const HTML: &str = "description_html";
const SHORT: &str = "short_description";
const LIST: &str = "list";
const GET: &str = "retrieve";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const RESULTS: &str = "results";
const DATA: &str = "data";
const FIELDS: &str = "fields";
const LIST_FIELDS: &str = "id,name,description,access,pql_filters,owned_by_id";
const PAGINATION: &str = "pagination";
const STYLE: &str = "style";
const CURSOR: &str = "cursor";
const OFFSET: &str = "offset";
const NEXT_CURSOR: &str = "next_cursor";
const MORE: &str = "has_more";
const NEXT: &str = "next";
const PQL: &str = "pql";
const FILTER: &str = "pql_filters";
const STRIPPED: &str = "stripped";
const NULL: &str = "null";
const ACCESS: &str = "access";
const LEVELS: [&str; 2] = ["private", "public"];
type Fields = BTreeMap<String, String>;
pub fn handles(name: &str) -> bool {
    matches!(name, VIEW | TEMPLATE)
}

fn views(plane: &impl PlaneApi, path: &[&str]) -> Result<Value> {
    let mut rows = Vec::new();
    let mut visited = HashSet::new();
    let mut page = None;
    loop {
        let mut query = vec![(FIELDS.into(), LIST_FIELDS.into())];
        if let Some(marker) = &page {
            query.push(Clone::clone(marker));
        }
        let mut response = match plane.call_v2(Verb::Get, path, &query, None) {
            Ok(response) => response,
            Err(error)
                if page.is_none()
                    && error
                        .downcast_ref::<crate::core::ApiError>()
                        .is_some_and(|api| {
                            api.status == reqwest::StatusCode::NOT_FOUND.as_u16()
                        }) =>
            {
                return plane.web_views(path);
            }
            Err(error) => return Err(error),
        };
        rows.append(
            response[DATA]
                .as_array_mut()
                .ok_or("Plane returned a bad view list.")?,
        );
        page = match response[PAGINATION][STYLE].as_str() {
            Some(CURSOR) if response[MORE].as_bool() == Some(true) => response[NEXT_CURSOR]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(|v| (CURSOR.into(), v.to_owned())),
            Some(CURSOR) => None,
            Some(OFFSET) => response[NEXT]
                .as_i64()
                .map(|v| (OFFSET.into(), v.to_string())),
            _ => return Err("Plane returned a bad page type.".into()),
        };
        let Some(marker) = &page else {
            break;
        };
        if !visited.insert(marker.clone()) {
            return Err("Plane returned the same page twice.".into());
        }
    }
    Ok(rows.into())
}

pub fn run(plane: &impl PlaneApi, name: &str, action: &str, mut fields: Fields) -> Result<Value> {
    let project = fields.remove(PROJECT_ID).filter(|v| !v.is_empty());
    let mut path = Vec::new();
    if let Some(id) = &project {
        path.extend([PROJECTS, id]);
    }
    let kind = fields.remove(KIND);
    let id = if name == VIEW {
        fields.remove(VIEW_ID)
    } else {
        fields.remove(TPL_ID)
    };
    let model = if name == VIEW {
        path.push(VIEWS);
        VIEW.into()
    } else {
        let kind = kind.as_deref().ok_or("Enter a template kind.")?;
        let part = match kind {
            WORKITEM => WORKITEMS,
            PAGE => PAGES,
            PROJECT if project.is_none() => PROJECTS,
            _ => return Err("Use a valid kind for this scope.".into()),
        };
        path.extend([part, TEMPLATES]);
        let scope = if project.is_some() {
            PROJECT
        } else {
            WORKSPACE
        };
        format!("{scope}_{kind}_{TEMPLATE}")
    };
    if let Some(id) = &id {
        path.push(id);
    }
    if name == VIEW && action == LIST {
        return views(plane, &path);
    }
    let mut body = Map::new();
    for (key, raw) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
        match key.as_str() {
            BODY => {
                let data = serde_json::from_str::<Map<String, Value>>(&raw)?;
                if action == UPDATE && data.is_empty() {
                    return Err("Enter at least one template field.".into());
                }
                body.insert(key, data.into());
            }
            DESCRIPTION if name == TEMPLATE => {
                let target = if project.is_some() {
                    SHORT
                } else if kind.as_deref() == Some(PROJECT) {
                    DESCRIPTION
                } else {
                    HTML
                };
                body.insert(target.into(), raw.into());
            }
            PQL => {
                body.insert(
                    FILTER.into(),
                    json!({(STRIPPED):if raw==NULL{""}else{&raw}}),
                );
            }
            ACCESS => {
                let n = LEVELS
                    .iter()
                    .position(|v| *v == raw)
                    .ok_or("Use private or public.")?;
                body.insert(key, n.into());
            }
            _ => {
                body.insert(key, raw.into());
            }
        }
    }
    if action == UPDATE && name == TEMPLATE && body.is_empty() {
        return Err("Enter a field to change.".into());
    }
    let (verb, data) = match action {
        LIST | GET => (Verb::Get, None),
        DELETE => (Verb::Delete, None),
        CREATE => (Verb::Post, Some(body.into())),
        UPDATE => (Verb::Patch, Some(body.into())),
        _ => return Err("Unknown action.".into()),
    };
    let mut row = if name == VIEW {
        plane.call_v2(verb, &path, &[], data)?
    } else {
        plane.call(verb, &path, &[], data)?
    };
    if action == DELETE {
        return Ok(Value::Null);
    }
    if action == LIST {
        if project.is_some()
            && let Some(results) = row.get_mut(RESULTS)
        {
            row = results.take();
        }
        for item in row
            .as_array_mut()
            .ok_or("Plane returned a bad template list.")?
        {
            fill_defaults(item, &model)?;
        }
    } else {
        fill_defaults(&mut row, &model)?;
    }
    Ok(row)
}
