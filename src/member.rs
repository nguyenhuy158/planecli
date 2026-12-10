use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "member";
pub const ME: &str = "me";
const USER: &str = "user_lite";
const LIST_WORKSPACE: &str = "list_workspace";
const LIST_PROJECT: &str = "list_project";
const LIST_ROLES: &str = "list_roles";
const GET_ROLE: &str = "retrieve_role";
const CHANGE_WORKSPACE: &str = "change_workspace_role";
const ADD: &str = "add_to_project";
const CHANGE: &str = "change_project_role";
const MEMBERS: &str = "members";
const MEMBERS_LITE: &str = "members-lite";
const PROJECT_MEMBERS: &str = "project-members";
const PROJECTS: &str = "projects";
const PROJECT_ID: &str = "project_id";
const USER_ID: &str = "user_id";
const MEMBER_ID: &str = "member_id";
const ROLE: &str = "role";
const ROLES: &str = "roles";
const ROLE_ID: &str = "role_id";
const SLUG: &str = "role_slug";
const DATA: &str = "data";
const ID: &str = "id";
const RESULTS: &str = "results";
const PAGE: &str = "project_page";
const IS_ACTIVE: &str = "is_active";
const IS_BOT: &str = "is_bot";
const PER_PAGE: &str = "per_page";
const DEFAULT_SIZE: u32 = 100;
pub fn run(
    plane: &impl PlaneApi,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    let (mut result, model) = match action {
        ME => (plane.current_user()?, USER),
        GET_ROLE => (
            plane.call(Verb::Get, &[ROLES, &fields[ROLE_ID]], &[], None)?,
            ROLE,
        ),
        LIST_WORKSPACE | LIST_ROLES => {
            let (path, model) = if action == LIST_ROLES {
                (ROLES, ROLE)
            } else {
                (MEMBERS_LITE, RESOURCE)
            };
            let size = fields
                .remove(PER_PAGE)
                .map(|v| v.parse::<u32>())
                .transpose()?
                .unwrap_or_default();
            let mut query = Vec::new();
            if size != 0 || action == LIST_WORKSPACE {
                query.push((
                    PER_PAGE.into(),
                    if size == 0 { DEFAULT_SIZE } else { size }.to_string(),
                ))
            }
            for (key, value) in fields.into_iter().filter(|(_, v)| !v.is_empty()) {
                if matches!(key.as_str(), IS_ACTIVE | IS_BOT) {
                    value.parse::<bool>()?;
                }
                query.push((key, value));
            }
            let mut page = plane.call(Verb::Get, &[path], &query, None)?;
            fill_defaults(&mut page, PAGE)?;
            for row in page[RESULTS]
                .as_array_mut()
                .ok_or("Plane returned a bad list.")?
            {
                fill_defaults(row, model)?
            }
            return Ok(page);
        }
        CHANGE_WORKSPACE => (
            plane.call(
                Verb::Patch,
                &[MEMBERS, &fields[USER_ID]],
                &[],
                Some(json!({(SLUG):fields[SLUG]})),
            )?,
            RESOURCE,
        ),
        LIST_PROJECT => {
            let mut rows = plane.call(
                Verb::Get,
                &[PROJECTS, &fields[PROJECT_ID], PROJECT_MEMBERS],
                &[(IS_ACTIVE.into(), true.to_string())],
                None,
            )?;
            if rows.is_null() {
                return Ok(json!([]));
            }
            for item in rows
                .as_array_mut()
                .ok_or("Plane returned a bad member list.")?
            {
                fill_defaults(item, RESOURCE)?
            }
            return Ok(rows);
        }
        _ => {
            let mut path = vec![PROJECTS, &fields[PROJECT_ID], MEMBERS];
            let user = &fields[USER_ID];
            let mut body = json!({});
            if let Some(role) = fields.get(SLUG).filter(|v| !v.is_empty()) {
                body[ROLE] = json!(role)
            }
            if action == ADD {
                body[MEMBER_ID] = json!(user);
                return plane.call_v2(Verb::Post, &path, &[], Some(body));
            }
            let page =
                plane.call_v2(Verb::Get, &path, &[(MEMBER_ID.into(), user.clone())], None)?;
            let id = page[DATA]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|v| v[ID].as_str())
                .ok_or("This person is not a member of the project.")?;
            path.push(id);
            if action == CHANGE {
                return plane.call_v2(Verb::Patch, &path, &[], Some(body));
            }
            plane.call_v2(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
    };
    fill_defaults(&mut result, model)?;
    Ok(result)
}
