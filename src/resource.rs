use crate::core::Result;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

const SPECS: &str = include_str!("resources.json");
pub static RESOURCES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(SPECS).expect("invalid command list"));
const DEFAULTS: &str = include_str!("model-defaults.json");
static MODELS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(DEFAULTS).expect("invalid model defaults"));
pub const REFERENCE: &str = "get_pql_reference";
pub const WORKSPACE: &str = "workspace";
const FEATURES: &str = "features";
const GET_FEATURES: &str = "get_features";
const DETAIL: &str = "detail";
const BRIEF: &str = "brief";
const FULL: &str = "full";
const REF_TEXT: &str = "reference";
const MILESTONE_ITEM: &str = "milestone_item";
pub const REQUIRED: &str = "required";
pub const OPTIONAL: &str = "optional";
pub const PROJECT: &str = "project_id";
const CURSOR: &str = "cursor";
const PER_PAGE: &str = "per_page";
const SORT: &str = "sort_order";
const RESULT: &str = "results";
const PAGE: [&str; 7] = [
    RESULT,
    "total_count",
    "count",
    "next_cursor",
    "prev_cursor",
    "next_page_results",
    "prev_page_results",
];
const LINK: &str = "workitem_link";
const LOG: &str = "work_log";
const ACTIVITY: &str = "workitem_activity";
const DURATION: &str = "duration";
const ITEM_ID: &str = "workitem_id";
const LINK_PAGE: &str = "link_page";
const MILESTONE: &str = "milestone";
const LABELS: &str = "labels";
const MILESTONES: &str = "milestones";
const PROJECTS: &str = "projects";
const WORK_ITEMS: &str = "work-items";
const ADD: &str = "add_ids";
const REMOVE: &str = "remove_ids";
const ISSUES: &str = "issues";
const LIST: &str = "list";
pub const RETRIEVE: &str = "retrieve";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const LIST_ITEMS: &str = "list_workitems";
const MANAGE_ITEMS: &str = "manage_workitems";

pub enum Verb {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}
impl Verb {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Post => "POST",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

pub trait PlaneApi {
    fn source(&self, url: &str, limit: u64) -> Result<(Vec<u8>, String, String)>;
    fn upload(
        &self,
        url: &str,
        fields: &Value,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
    ) -> Result<()>;
    fn storage_url(&self, path: &[&str]) -> Result<String>;
    fn download(&self, url: &str, limit: u64) -> Result<Vec<u8>>;
    fn web_views(&self, path: &[&str]) -> Result<Value>;
    fn current_user(&self) -> Result<Value>;
    fn call(
        &self,
        op: Verb,
        path: &[&str],
        query: &[(String, String)],
        data: Option<Value>,
    ) -> Result<Value>;
    fn call_v2(
        &self,
        op: Verb,
        path: &[&str],
        query: &[(String, String)],
        data: Option<Value>,
    ) -> Result<Value>;
}

pub fn names<'a>(spec: &'a Value, key: &str) -> impl Iterator<Item = &'a str> {
    spec[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

pub fn ids(raw: &str) -> Result<Vec<String>> {
    if raw.trim_start().starts_with('[') {
        return Ok(serde_json::from_str(raw)?);
    }
    Ok(raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect())
}

pub fn execute(
    plane: &impl PlaneApi,
    name: &str,
    action: &str,
    mut args: std::collections::BTreeMap<String, String>,
) -> Result<Value> {
    for key in names(&RESOURCES[name][action], REQUIRED) {
        if args.get(key).is_none_or(|value| value.trim().is_empty()) {
            return Err(format!("Enter {key}.").into());
        }
    }
    if name == crate::initiative::RESOURCE {
        return crate::initiative::run(plane, action, args);
    }
    if crate::catalog::handles(name) {
        return crate::catalog::run(plane, name, action, args);
    }
    if name == crate::attachment::RESOURCE {
        return crate::attachment::run(plane, action, args);
    }
    if name == crate::property::RESOURCE {
        return crate::property::run(plane, action, args);
    }
    if name == crate::page::RESOURCE {
        return crate::page::run(plane, action, args);
    }
    if name == crate::comment::RESOURCE {
        return crate::comment::run(plane, action, args);
    }
    if name == crate::workitem::RESOURCE {
        return crate::workitem::run(plane, action, args);
    }
    if crate::group::handles(name) {
        return crate::group::run(plane, name, action, args);
    }
    if name == crate::member::RESOURCE {
        return crate::member::run(plane, action, args);
    }
    if name == crate::relation::RESOURCE {
        return crate::relation::run(plane, action, args);
    }
    if crate::saved::handles(name) {
        return crate::saved::run(plane, name, action, args);
    }
    if name == crate::dashboard::RESOURCE {
        return crate::dashboard::run(plane, action, args);
    }
    if name == crate::collection::RESOURCE {
        return crate::collection::run(plane, action, args);
    }
    if name == crate::subscriber::RESOURCE {
        return crate::subscriber::run(plane, action, args);
    }
    if crate::planning::handles(name) {
        return crate::planning::run(plane, name, action, args);
    }
    if crate::customer::handles(name) {
        return crate::customer::run(plane, name, action, args);
    }
    if crate::release::handles(name) {
        return crate::release::run(plane, name, action, args);
    }
    if name == crate::project::RESOURCE {
        return crate::project::run(plane, action, args);
    }
    if name == WORKSPACE {
        let mut result = if action == GET_FEATURES {
            plane.call(Verb::Get, &[FEATURES], &[], None)?
        } else {
            let mut fields = Map::new();
            for (flag, value) in args {
                fields.insert(flag, value.parse::<bool>()?.into());
            }
            plane.call(Verb::Patch, &[FEATURES], &[], Some(fields.into()))?
        };
        fill_defaults(&mut result, name)?;
        return Ok(result);
    }
    let project = args.remove(PROJECT).ok_or("Enter a project ID.")?;
    let item = args.remove(ITEM_ID);
    let (collection, key) = match name {
        MILESTONE => (MILESTONES, "milestone_id"),
        LINK => ("links", "link_id"),
        LOG => ("worklogs", "work_log_id"),
        ACTIVITY => ("activities", "activity_id"),
        "label" => (LABELS, "label_id"),
        _ => return Err("Unknown resource.".into()),
    };
    let id = args.remove(key);
    let mut path = vec![PROJECTS, &project];
    if let Some(item) = &item {
        path.extend([WORK_ITEMS, item]);
    }
    path.push(collection);
    if let Some(id) = &id {
        path.push(id);
    }
    if matches!(action, LIST_ITEMS | MANAGE_ITEMS) {
        path.push(WORK_ITEMS);
    }
    if action == MANAGE_ITEMS {
        let add = ids(args.get(ADD).map(String::as_str).unwrap_or_default())?;
        let remove = ids(args.get(REMOVE).map(String::as_str).unwrap_or_default())?;
        if add.is_empty() && remove.is_empty() {
            return Err("Enter IDs to add or remove.".into());
        }
        for (method, values) in [(Verb::Post, add), (Verb::Delete, remove)] {
            if !values.is_empty() {
                plane.call(method, &path, &[], Some(json!({(ISSUES): values})))?;
            }
        }
        return Ok(Value::Null);
    }
    let mut query = Vec::new();
    let mut body = Map::new();
    for (field, value) in args {
        if value.is_empty() {
            continue;
        }
        match field.as_str() {
            CURSOR => query.push((field, value)),
            PER_PAGE => {
                let size: u32 = value.parse()?;
                if size > 0 {
                    query.push((field, size.to_string()));
                }
            }
            DURATION => {
                let minutes: i64 = value.parse()?;
                if minutes != 0 {
                    body.insert(field, minutes.into());
                } else if action == CREATE {
                    return Err("Enter a duration.".into());
                }
            }
            SORT => {
                body.insert(
                    field,
                    serde_json::from_str::<serde_json::Number>(&value)?.into(),
                );
            }
            _ => {
                body.insert(field, Value::String(value));
            }
        }
    }
    if name == LINK && action == UPDATE && body.is_empty() {
        return Err("Enter a URL or title.".into());
    }
    let (method, data) = match action {
        LIST | LIST_ITEMS | RETRIEVE => (Verb::Get, None),
        CREATE => (Verb::Post, Some(body.into())),
        UPDATE => (Verb::Patch, Some(body.into())),
        DELETE => (Verb::Delete, None),
        _ => return Err("Unknown action.".into()),
    };
    let result = plane.call(method, &path, &query, data)?;
    if action == DELETE {
        return Ok(Value::Null);
    }
    if action == LIST && name == LOG {
        let mut rows = result;
        for row in rows.as_array_mut().ok_or("Plane returned a bad list.")? {
            fill_defaults(row, name)?;
        }
        return Ok(rows);
    }
    if action == LIST && name == LINK {
        let mut page = result;
        fill_defaults(&mut page, LINK_PAGE)?;
        for row in page[RESULT]
            .as_array_mut()
            .ok_or("Plane returned a bad list.")?
        {
            fill_defaults(row, name)?;
        }
        return Ok(page);
    }
    if matches!(action, LIST | LIST_ITEMS) {
        let model = if action == LIST_ITEMS {
            MILESTONE_ITEM
        } else {
            name
        };
        return envelope(result, model);
    }
    let mut record = result;
    fill_defaults(&mut record, name)?;
    Ok(record)
}

pub fn fill_defaults(record: &mut Value, model: &str) -> Result<()> {
    let object = record
        .as_object_mut()
        .ok_or("Plane returned a bad record.")?;
    for (key, value) in MODELS[model].as_object().unwrap() {
        object.entry(key).or_insert_with(|| value.clone());
    }
    if model == "intake" {
        crate::planning::fill_intake(record)?;
    }
    Ok(())
}

pub fn reference(args: &std::collections::BTreeMap<String, String>) -> Result<Value> {
    let detail = args.get(DETAIL).map(String::as_str).unwrap_or(FULL);
    let text = match detail {
        FULL => include_str!("pql-full.txt"),
        BRIEF => include_str!("pql-brief.txt"),
        _ => return Err("Use full or brief.".into()),
    };
    Ok(json!({(DETAIL): detail,(REF_TEXT):text}))
}

pub fn workspace_info(slug: String) -> Value {
    const SLUG: &str = "slug";
    const ID: &str = "id";
    const NAME: &str = "name";
    const VIA: &str = "connected_via";
    const ENV: &str = "environment";
    json!({(SLUG):slug,(ID):null,(NAME):null,(VIA):ENV})
}

pub fn paragraph(text: &str) -> String {
    let escaped = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
        .replace('\n', "<br/>");
    format!("<p>{escaped}</p>")
}

pub fn pql_error(
    error: Box<dyn std::error::Error>,
    tool: &str,
    action: &str,
    query: Option<&String>,
) -> Result<Value> {
    const BAD_REQUEST: u16 = 400;
    const PQL: &str = "pql";
    const FILTER: &str = "filter";
    const MESSAGE: &str = "message";
    const ERROR: &str = "error";
    const FAILED: &str = "failed_pql";
    const REF: &str = "pql_reference";
    const HINT: &str = "hint";
    let Some(api) = error.downcast_ref::<crate::core::ApiError>() else {
        return Err(error);
    };
    let Some(query) = query.filter(|q| !q.is_empty()) else {
        return Err(error);
    };
    if api.status != BAD_REQUEST || !api.body.is_object() {
        return Err(error);
    }
    let body = &api.body;
    let detail = if let Some(value) = body.get(PQL) {
        value
    } else {
        let text = body.to_string().to_lowercase();
        if !text.contains(PQL) && !text.contains(FILTER) {
            return Err(error);
        }
        [MESSAGE, ERROR, DETAIL]
            .iter()
            .filter_map(|key| body.get(key))
            .find(|v| !v.is_null() && v.as_str() != Some(""))
            .unwrap_or(body)
    };
    if detail.is_null() {
        return Err(error);
    }
    Ok(
        json!({(ERROR):detail,(FAILED):query,(REF):include_str!("pql-full.txt"),(HINT):format!("The PQL above failed. Fix it using the reference and retry {tool} {action}.")}),
    )
}

pub fn envelope(result: Value, model: &str) -> Result<Value> {
    let mut page = Map::new();
    for field in PAGE {
        page.insert(
            field.into(),
            result
                .get(field)
                .ok_or_else(|| format!("Plane did not return {field}."))?
                .clone(),
        );
    }
    let rows = page
        .get_mut(RESULT)
        .and_then(Value::as_array_mut)
        .ok_or("Plane returned a bad list.")?;
    for row in rows {
        fill_defaults(row, model)?;
    }
    Ok(page.into())
}
