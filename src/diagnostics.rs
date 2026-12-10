use crate::{
    config,
    core::{ApiError, Result},
};
use clap::ArgMatches;
use std::{
    error::Error,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

const LOG_FILE: &str = "planecli.log";

pub fn path() -> Result<PathBuf> {
    Ok(config::path()?.with_file_name(LOG_FILE))
}

pub fn record(mut matches: &ArgMatches, error: &(dyn Error + 'static)) -> Result<()> {
    let mut command = Vec::new();
    while let Some((name, sub)) = matches.subcommand() {
        command.push(name);
        matches = sub;
    }
    let status = error.downcast_ref::<ApiError>().map(|e| e.status);
    let event = serde_json::json!({
        "time": chrono::Utc::now().to_rfc3339(),
        "command": command.join(" "),
        "http_status": status,
        "version": env!("CARGO_PKG_VERSION"),
    });
    let path = path()?;
    fs::create_dir_all(path.parent().ok_or("Invalid log path.")?)?;
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        const PRIVATE_FILE: u32 = 0o600;
        options
            .mode(PRIVATE_FILE)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err("Invalid log file.".into());
    }
    file.write_all(format!("{event}\n").as_bytes())?;
    Ok(())
}
