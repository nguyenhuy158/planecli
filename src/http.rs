use crate::core::{Plane, Result, Task};
use reqwest::{Method, Url, blocking::Client, header::HeaderValue, redirect::Policy};
use serde_json::{Value, json};
use std::{env, time::Duration};

const API_KEY: &str = "PLANE_API_KEY";
const BASE_URL: &str = "PLANE_BASE_URL";
pub const WORKSPACE: &str = "PLANE_WORKSPACE_SLUG";
const CLOUD: &str = "https://api.plane.so";
const AUTH_HEADER: &str = "X-Api-Key";
const API_PATH: [&str; 3] = ["api", "v1", "workspaces"];
const PROJECTS: &str = "projects";
const PROJECT_LIST: &str = "projects-lite";
const ITEMS: &str = "work-items";
const NAME: &str = "name";
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct PlaneHttp {
    client: Client,
    workspace: Url,
    key: HeaderValue,
}

fn required(name: &str) -> Result<String> {
    env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("Set {name}.").into())
}

fn append(url: &mut Url, parts: &[&str]) -> Result<()> {
    if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
        return Err("Enter a valid path or ID.".into());
    }
    url.path_segments_mut()
        .map_err(|_| "Use an HTTP or HTTPS URL.")?
        .pop_if_empty()
        .extend(parts.iter().copied())
        .push("");
    Ok(())
}

impl PlaneHttp {
    pub fn from_env() -> Result<Self> {
        let mut workspace = Url::parse(&env::var(BASE_URL).unwrap_or_else(|_| CLOUD.into()))?;
        if !matches!(workspace.scheme(), "http" | "https")
            || !workspace.username().is_empty()
            || workspace.password().is_some()
            || workspace.query().is_some()
            || workspace.fragment().is_some()
        {
            return Err("Use a Plane base URL with no login, query, or fragment.".into());
        }
        append(&mut workspace, &API_PATH)?;
        append(&mut workspace, &[&required(WORKSPACE)?])?;
        let mut key = HeaderValue::from_str(&required(API_KEY)?)?;
        key.set_sensitive(true);
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .build()?;
        Ok(Self {
            client,
            workspace,
            key,
        })
    }
}

impl Plane for PlaneHttp {
    fn run(&self, task: Task) -> Result<Value> {
        let mut url = self.workspace.clone();
        let (method, body) = match task {
            Task::ListProjects => {
                append(&mut url, &[PROJECT_LIST])?;
                (Method::GET, None)
            }
            Task::ListItems { project } => {
                if let Some(id) = project {
                    append(&mut url, &[PROJECTS, &id])?;
                }
                append(&mut url, &[ITEMS])?;
                (Method::GET, None)
            }
            Task::ReadItem { project, id } => {
                append(&mut url, &[PROJECTS, &project, ITEMS, &id])?;
                (Method::GET, None)
            }
            Task::CreateItem { project, name } => {
                append(&mut url, &[PROJECTS, &project, ITEMS])?;
                (Method::POST, Some(json!({(NAME): name})))
            }
            Task::UpdateItem {
                project,
                id,
                fields,
            } => {
                append(&mut url, &[PROJECTS, &project, ITEMS, &id])?;
                (Method::PATCH, Some(fields))
            }
        };
        self.send(method, url, body)
    }
}

impl crate::resource::PlaneApi for PlaneHttp {
    fn call(
        &self,
        op: crate::resource::Verb,
        path: &[&str],
        query: &[(String, String)],
        data: Option<Value>,
    ) -> Result<Value> {
        let mut url = self.workspace.clone();
        append(&mut url, path)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        self.send(Method::from_bytes(op.as_str().as_bytes())?, url, data)
    }
}

impl PlaneHttp {
    fn send(&self, method: Method, url: Url, body: Option<Value>) -> Result<Value> {
        let mut request = self
            .client
            .request(method, url)
            .header(AUTH_HEADER, &self.key);
        if let Some(data) = body {
            request = request.json(&data);
        }
        let response = request.send()?;
        if !response.status().is_success() {
            return Err(format!("Plane returned HTTP {}.", response.status()).into());
        }
        let bytes = response.bytes()?;
        if bytes.is_empty() {
            Ok(Value::Null)
        } else {
            Ok(serde_json::from_slice(&bytes)?)
        }
    }
}
