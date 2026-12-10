use crate::{core::Result, http::PlaneHttp, project};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};
use tempfile::NamedTempFile;

const APP: &str = "planecli";
const FILE: &str = "config.json";
const XDG: &str = "XDG_CONFIG_HOME";
const HOME: &str = "HOME";
const PROFILE: &str = "USERPROFILE";
const WORKSPACE: &str = "PLANE_WORKSPACE_SLUG";
const BASE: &str = "PLANE_BASE_URL";
const KEY: &str = "PLANE_API_KEY";
const CLOUD: &str = "https://api.plane.so";

#[derive(Default, Deserialize, Serialize)]
pub struct Config {
    pub workspace: String,
    pub base_url: String,
}

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| !s.trim().is_empty())
}

pub fn path() -> Result<PathBuf> {
    let root = setting(XDG)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            setting(HOME)
                .or_else(|| setting(PROFILE))
                .map(|p| PathBuf::from(p).join(".config"))
        })
        .ok_or("Set XDG_CONFIG_HOME or HOME.")?;
    Ok(root.join(APP).join(FILE))
}

impl Config {
    pub fn load() -> Result<Self> {
        let mut config: Self = match fs::read(path()?) {
            Ok(data) => serde_json::from_slice(&data).map_err(
                |_| "Check planecli/config.json. It needs workspace and base_url strings.",
            )?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.into()),
        };
        if let Some(slug) = setting(WORKSPACE) {
            config.workspace = slug;
        }
        if let Some(base) = setting(BASE) {
            config.base_url = base;
        }
        if config.base_url.is_empty() {
            config.base_url = CLOUD.into();
        }
        Ok(config)
    }

    fn entry(&self) -> Result<keyring::Entry> {
        Ok(keyring::Entry::new(APP, &self.base_url)?)
    }

    pub fn client(&self) -> Result<PlaneHttp> {
        if self.workspace.is_empty() {
            return Err("Run planecli login or set PLANE_WORKSPACE_SLUG.".into());
        }
        let key = match setting(KEY) {
            Some(key) => key,
            None => self
                .entry()?
                .get_password()
                .map_err(|_| "Run planecli login or set PLANE_API_KEY.")?,
        };
        PlaneHttp::new(&self.base_url, &self.workspace, &key)
    }
}

pub fn login(workspace: Option<String>, base_url: Option<String>, use_env_key: bool) -> Result<()> {
    let mut config = Config::load()?;
    if let Some(slug) = workspace {
        config.workspace = slug;
    }
    if let Some(url) = base_url {
        config.base_url = url;
    }
    if config.workspace.trim().is_empty() {
        eprint!("Workspace slug: ");
        io::stderr().flush()?;
        io::stdin().read_line(&mut config.workspace)?;
        config.workspace = config.workspace.trim().to_owned();
    }
    if config.workspace.is_empty() {
        return Err("Enter a workspace slug.".into());
    }
    PlaneHttp::base_url(&config.base_url)?;
    eprintln!(
        "Sign in to {} for workspace {}.",
        config.base_url, config.workspace
    );
    let key = if use_env_key {
        setting(KEY).ok_or("Set PLANE_API_KEY.")?
    } else {
        rpassword::prompt_password("Plane personal access token (hidden): ")?
    };
    if key.trim().is_empty() {
        return Err("Enter a Plane personal access token.".into());
    }
    project::check_workspace(&PlaneHttp::new(&config.base_url, &config.workspace, &key)?)?;
    let destination = path()?;
    let parent = destination.parent().ok_or("Invalid config path.")?;
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut tmp, &config)?;
    writeln!(tmp)?;
    tmp.as_file().sync_all()?;
    if !use_env_key {
        config.entry()?.set_password(&key)?;
    }
    tmp.persist(destination)?;
    println!("{}", serde_json::to_string(&config)?);
    Ok(())
}
