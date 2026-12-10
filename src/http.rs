use crate::core::{Plane, Result, Task};
use reqwest::{Method, Url, blocking::Client, header::HeaderValue, redirect::Policy};
use serde_json::{Value, json};
use std::time::Duration;

const AUTH_HEADER: &str = "X-Api-Key";
const API_PATH: [&str; 3] = ["api", "v1", "workspaces"];
const V2_PATH: [&str; 3] = ["api", "v2", "workspaces"];
const ME_PATH: [&str; 4] = ["api", "v1", "users", "me"];
const PROJECTS: &str = "projects";
const ITEMS: &str = "work-items";
const NAME: &str = "name";
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct PlaneHttp {
    client: Client,
    workspace: Url,
    workspace_v2: Url,
    app_workspace: Url,
    me: Url,
    key: HeaderValue,
}

pub(crate) fn append(url: &mut Url, parts: &[&str]) -> Result<()> {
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

pub fn views_url(config: &crate::config::Config, project: Option<&str>) -> Result<Url> {
    const CLOUD_API: &str = "api.plane.so";
    const CLOUD_APP: &str = "app.plane.so";
    const WORKSPACE_VIEWS: &str = "workspace-views";
    const VIEWS: &str = "views";
    let mut url = PlaneHttp::base_url(&config.base_url)?;
    if url.host_str() == Some(CLOUD_API) {
        url.set_host(Some(CLOUD_APP))?;
    }
    append(&mut url, &[&config.workspace])?;
    match project {
        Some(id) => append(&mut url, &[PROJECTS, id, VIEWS])?,
        None => append(&mut url, &[WORKSPACE_VIEWS])?,
    }
    Ok(url)
}

impl PlaneHttp {
    pub fn base_url(base: &str) -> Result<Url> {
        let workspace = Url::parse(base)?;
        if !matches!(workspace.scheme(), "http" | "https")
            || !workspace.username().is_empty()
            || workspace.password().is_some()
            || workspace.query().is_some()
            || workspace.fragment().is_some()
        {
            return Err("Use a Plane base URL with no login, query, or fragment.".into());
        }
        Ok(workspace)
    }

    pub fn new(base: &str, slug: &str, token: &str) -> Result<Self> {
        let mut workspace = Self::base_url(base)?;
        let mut app_workspace = workspace.clone();
        append(&mut app_workspace, &crate::web::APP_PATH)?;
        append(&mut app_workspace, &[slug])?;
        let mut me = workspace.clone();
        append(&mut me, &ME_PATH)?;
        let mut workspace_v2 = workspace.clone();
        append(&mut workspace_v2, &V2_PATH)?;
        append(&mut workspace_v2, &[slug])?;
        append(&mut workspace, &API_PATH)?;
        append(&mut workspace, &[slug])?;
        let mut key = HeaderValue::from_str(token)?;
        key.set_sensitive(true);
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .build()?;
        Ok(Self {
            client,
            workspace,
            workspace_v2,
            app_workspace,
            me,
            key,
        })
    }
}

impl Plane for PlaneHttp {
    fn run(&self, task: Task) -> Result<Value> {
        let mut url = self.workspace.clone();
        let (method, body) = match task {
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
    fn source(&self, url: &str, limit: u64) -> Result<(Vec<u8>, String, String)> {
        crate::file_http::source(url, limit)
    }
    fn upload(
        &self,
        url: &str,
        fields: &Value,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
    ) -> Result<()> {
        crate::file_http::upload(url, fields, name, mime, bytes)
    }
    fn storage_url(&self, path: &[&str]) -> Result<String> {
        let mut url = self.workspace.clone();
        append(&mut url, path)?;
        let response = self.client.get(url).header(AUTH_HEADER, &self.key).send()?;
        if response.status().is_redirection() {
            return Ok(response
                .headers()
                .get(reqwest::header::LOCATION)
                .ok_or("Plane returned no download URL.")?
                .to_str()?
                .to_owned());
        }
        if !response.status().is_success() {
            return Err(format!("Plane returned HTTP {}.", response.status()).into());
        }
        Ok(response.json()?)
    }
    fn download(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        let client = Client::builder().timeout(TIMEOUT).build()?;
        let response = client
            .get(url)
            .send()
            .map_err(|e| e.without_url())?
            .error_for_status()
            .map_err(|e| e.without_url())?;
        crate::file_http::bounded(response, limit)
    }
    fn web_views(&self, path: &[&str]) -> Result<Value> {
        crate::web::list(&self.client, &self.app_workspace, path)
    }
    fn current_user(&self) -> Result<Value> {
        self.send(Method::GET, self.me.clone(), None)
    }
    fn call(
        &self,
        op: crate::resource::Verb,
        path: &[&str],
        query: &[(String, String)],
        data: Option<Value>,
    ) -> Result<Value> {
        self.call_in(&self.workspace, op, path, query, data)
    }
    fn call_v2(
        &self,
        op: crate::resource::Verb,
        path: &[&str],
        query: &[(String, String)],
        data: Option<Value>,
    ) -> Result<Value> {
        self.call_in(&self.workspace_v2, op, path, query, data)
    }
}

impl PlaneHttp {
    fn call_in(
        &self,
        base: &Url,
        op: crate::resource::Verb,
        path: &[&str],
        query: &[(String, String)],
        data: Option<Value>,
    ) -> Result<Value> {
        let mut url = base.clone();
        append(&mut url, path)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        self.send(Method::from_bytes(op.as_str().as_bytes())?, url, data)
    }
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
            let status = response.status();
            return Err(crate::core::ApiError {
                status: status.as_u16(),
                body: response.json().unwrap_or(Value::Null),
                message: format!("Plane returned HTTP {status}."),
            }
            .into());
        }
        let bytes = response.bytes()?;
        if bytes.is_empty() {
            Ok(Value::Null)
        } else {
            Ok(serde_json::from_slice(&bytes)?)
        }
    }
}
