use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults, ids};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;
pub const RESOURCE: &str = "dashboard";
const DASHBOARDS: &str = "dashboards";
const DASHBOARD_ID: &str = "dashboard_id";
const WIDGET_ID: &str = "widget_id";
const WIDGET: &str = "widget";
const WIDGETS: &str = "widgets";
const TYPES_PATH: &str = "widget-types";
const WIDGET_TYPE: &str = "widget_type";
const CHART: &str = "chart";
const CHARTS: &str = "charts";
const CHART_RESULT: &str = "chart_result";
const LIST: &str = "list";
const GET: &str = "retrieve";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const COPY: &str = "copy";
const LIST_TYPES: &str = "list_widget_types";
const LIST_WIDGETS: &str = "list_widgets";
const GET_WIDGET: &str = "retrieve_widget";
const ADD_WIDGET: &str = "create_widget";
const EDIT_WIDGET: &str = "update_widget";
const DELETE_WIDGET: &str = "delete_widget";
const GET_CHART: &str = "get_chart";
const GET_CHARTS: &str = "get_charts";
const DATA: &str = "data";
const RESULTS: &str = "results";
const HAS_MORE: &str = "has_more";
const NEXT: &str = "next_cursor";
const PAGINATE: &str = "paginate";
const CURSOR: &str = "cursor";
const CLEAR: &str = "clear";
const PQL: &str = "pql";
const PQL_FILTERS: &str = "pql_filters";
const STRIPPED: &str = "stripped";
const LAST_FILTER: &str = "last_used_filter";
const PROJECT_IDS: &str = "project_ids";
const ACCESS: &str = "access";
const PRIVATE: &str = "private";
const PUBLIC: &str = "public";
const ACCESS_LEVELS: [&str; 2] = [PRIVATE, PUBLIC];
const CONFIG: &str = "config";
const NUMBERS: [&str; 4] = ["width", "height", "x_axis_coord", "y_axis_coord"];
const WIDGET_IDS: &str = "widget_ids";
const ROW_IDS: &str = "row_ids";
const NONE: &str = "none";
const MAX_CHARTS: usize = 50;
const SCHEMA: &str = "schema";
const CHART_SCHEMA: &str = "chart_schema";
const PAGE: &str = "page";
const COLUMN: &str = "column_page";
const PER_PAGE: &str = "per_page";
static CHOICES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("chart-choices.json")).expect("invalid chart choices")
});
type Fields = BTreeMap<String, String>;

fn allowed(key: &str, value: &str) -> Result<()> {
    if let Some(choices) = CHOICES[key].as_array()
        && !choices.iter().any(|choice| choice.as_str() == Some(value))
    {
        return Err(format!("Choose a valid {key}.").into());
    }
    Ok(())
}
fn body(mut fields: Fields, widget: bool) -> Result<Value> {
    let clear = fields.remove(CLEAR);
    let mut data = Map::new();
    for (key, raw) in fields.into_iter().filter(|(_, s)| !s.is_empty()) {
        allowed(&key, &raw)?;
        match key.as_str() {
            PQL => {
                data.insert(PQL_FILTERS.into(), json!({(STRIPPED):raw}));
                if widget {
                    data.insert(LAST_FILTER.into(), PQL_FILTERS.into());
                }
            }
            ACCESS => {
                let n = ACCESS_LEVELS
                    .iter()
                    .position(|v| *v == raw)
                    .ok_or("Use private or public.")?;
                data.insert(key, n.into());
            }
            PROJECT_IDS => {
                data.insert(key, ids(&raw)?.into());
            }
            CONFIG => {
                data.insert(
                    key,
                    serde_json::from_str::<Map<String, Value>>(&raw)?.into(),
                );
            }
            n if NUMBERS.contains(&n) => {
                data.insert(key, raw.parse::<i64>()?.into());
            }
            _ => {
                data.insert(key, raw.into());
            }
        }
    }
    if let Some(clear) = clear {
        for key in ids(&clear)? {
            allowed(CLEAR, &key)?;
            if data.contains_key(&key) {
                return Err(format!("Choose to set or clear {key}.").into());
            }
            data.insert(key, Value::Null);
        }
    }
    Ok(data.into())
}
fn chart(row: &mut Value) -> Result<()> {
    if let Some(schema) = row.as_object_mut().and_then(|m| m.remove(SCHEMA)) {
        row[CHART_SCHEMA] = schema;
    }
    fill_defaults(row, CHART)
}
pub fn run(plane: &impl PlaneApi, action: &str, mut fields: Fields) -> Result<Value> {
    let dashboard = fields.remove(DASHBOARD_ID);
    let widget = fields.remove(WIDGET_ID);
    let mut path = vec![DASHBOARDS];
    if let Some(id) = &dashboard {
        path.push(id);
    }
    let mut query = Vec::new();
    let widget_action = matches!(
        action,
        LIST_WIDGETS
            | GET_WIDGET
            | ADD_WIDGET
            | EDIT_WIDGET
            | DELETE_WIDGET
            | GET_CHART
            | GET_CHARTS
    );
    if widget_action {
        path.push(WIDGETS);
    }
    if let Some(id) = &widget {
        path.push(id);
    }
    match action {
        LIST_TYPES => path.push(TYPES_PATH),
        GET_CHART => path.push(CHART),
        GET_CHARTS => path.push(CHARTS),
        COPY => path.push(COPY),
        _ => {}
    }
    let (verb, data) = match action {
        LIST | LIST_WIDGETS | GET_CHART | GET_CHARTS => {
            if matches!(action, LIST | LIST_WIDGETS) {
                query.push((PAGINATE.into(), CURSOR.into()));
            }
            for (k, v) in fields.into_iter().filter(|(_, s)| !s.is_empty()) {
                let value = match k.as_str() {
                    PAGE | COLUMN | PER_PAGE => {
                        let n = v.parse::<i64>()?;
                        if n == 0 {
                            continue;
                        }
                        n.to_string()
                    }
                    WIDGET_IDS => {
                        let list = ids(&v)?;
                        if list.is_empty() {
                            continue;
                        }
                        if list.len() > MAX_CHARTS {
                            return Err("Use up to 50 widgets.".into());
                        }
                        list.join(",")
                    }
                    ROW_IDS => {
                        let list = ids(&v)?;
                        if list.is_empty() {
                            continue;
                        }
                        let rows = list
                            .into_iter()
                            .map(|s| {
                                if s.eq_ignore_ascii_case(NONE) {
                                    Ok(String::from("null"))
                                } else {
                                    serde_json::to_string(&s)
                                }
                            })
                            .collect::<std::result::Result<Vec<_>, _>>()?;
                        format!("[{}]", rows.join(", "))
                    }
                    _ => v,
                };
                query.push((k, value));
            }
            (Verb::Get, None)
        }
        GET | GET_WIDGET | LIST_TYPES => (Verb::Get, None),
        DELETE | DELETE_WIDGET => (Verb::Delete, None),
        CREATE | COPY | ADD_WIDGET => (Verb::Post, Some(body(fields, widget_action)?)),
        UPDATE | EDIT_WIDGET => {
            let data = body(fields, widget_action)?;
            if data.as_object().is_some_and(Map::is_empty) {
                return Err("Enter a field to change.".into());
            }
            (Verb::Patch, Some(data))
        }
        _ => return Err("Unknown dashboard action.".into()),
    };
    let mut row = plane.call_v2(verb, &path, &query, data)?;
    if matches!(action, DELETE | DELETE_WIDGET) {
        return Ok(Value::Null);
    }
    if action == GET_CHART {
        chart(&mut row)?;
        return Ok(row);
    }
    if matches!(action, LIST | LIST_WIDGETS | LIST_TYPES | GET_CHARTS) {
        let model = match action {
            LIST => RESOURCE,
            LIST_WIDGETS => WIDGET,
            LIST_TYPES => WIDGET_TYPE,
            _ => CHART_RESULT,
        };
        let mut data = row
            .get_mut(DATA)
            .ok_or("Plane did not return data.")?
            .take();
        for entry in data.as_array_mut().ok_or("Plane returned a bad list.")? {
            if model != RESOURCE {
                fill_defaults(entry, model)?;
            }
            if model == CHART_RESULT
                && let Some(nested) = entry.get_mut(CHART).filter(|v| !v.is_null())
            {
                chart(nested)?;
            }
        }
        if matches!(action, LIST | LIST_WIDGETS) {
            return Ok(
                json!({(RESULTS):data,(HAS_MORE):row.get(HAS_MORE).and_then(Value::as_bool).unwrap_or(false),(NEXT):row[NEXT]}),
            );
        }
        return Ok(data);
    }
    if widget_action {
        fill_defaults(&mut row, WIDGET)?;
    }
    Ok(row)
}
