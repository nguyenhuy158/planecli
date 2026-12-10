use crate::{
    config::Config,
    core::{ApiError, Result},
    http::{PlaneHttp, append},
};
use reqwest::{
    StatusCode, Url,
    blocking::Client,
    header::{COOKIE, ORIGIN, REFERER, SET_COOKIE},
    redirect::Policy,
};
use serde_json::Value;
use std::{
    io::{self, Write},
    time::Duration,
};

pub const APP_PATH: [&str; 2] = ["api", "workspaces"];
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
const SERVICE: &str = "planecli-web";
const CSRF: &str = "csrftoken";
const CSRF_FIELD: &str = "csrf_token";
const SESSION: &str = "session-id";
const VIEWS: &str = "views";
const LOGIN: [&str; 2] = ["auth", "sign-in"];
const TOKEN: [&str; 2] = ["auth", "get-csrf-token"];
const LOGIN_HINT: &str = "Run planecli login --web to read saved views, or use planecli view list --web-url for a browser link.";
const TIMEOUT: Duration = Duration::from_secs(30);
const FORM_EMAIL: &str = "email";
const FORM_PASSWORD: &str = "password";
const FORM_CSRF: &str = "csrfmiddlewaretoken";

fn secure(url: &Url) -> Result<()> {
    let loopback = url
        .host_str()
        .and_then(|host| {
            host.trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .ok()
        })
        .is_some_and(|ip| ip.is_loopback());
    if url.scheme() != "https" && !loopback {
        return Err("Use HTTPS for Plane web login.".into());
    }
    Ok(())
}

fn cookie(response: &reqwest::blocking::Response, name: &str) -> Result<String> {
    response.headers().get_all(SET_COOKIE).iter().filter_map(|h| h.to_str().ok())
        .filter_map(|h| h.split(';').next()?.split_once('='))
        .find(|(key,value)| *key == name && !value.is_empty())
        .map(|(key,value)| format!("{key}={value}")).ok_or_else(|| "Plane did not issue a login cookie. Check your email, password and server sign-in method.".into())
}

fn sign_in(client: &Client, base: &Url, email: &str, password: &str) -> Result<String> {
    secure(base)?;
    let mut url = base.clone();
    append(&mut url, &TOKEN)?;
    let response = client.get(url).send()?.error_for_status()?;
    let csrf = cookie(&response, CSRF)?;
    let data: Value = response.json()?;
    let token = data[CSRF_FIELD]
        .as_str()
        .ok_or("Plane did not return a CSRF token.")?;
    let mut url = base.clone();
    append(&mut url, &LOGIN)?;
    let response = client
        .post(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .header(REFERER, base.as_str())
        .header(ORIGIN, base.origin().ascii_serialization())
        .header(COOKIE, csrf)
        .form(&[
            (FORM_EMAIL, email),
            (FORM_PASSWORD, password),
            (FORM_CSRF, token),
        ])
        .send()?;
    if !(response.status().is_success() || response.status().is_redirection()) {
        return Err(format!("Web sign-in returned HTTP {}.", response.status()).into());
    }
    cookie(&response, SESSION)
}

fn fetch(client: &Client, workspace: &Url, path: &[&str], session: &str) -> Result<Value> {
    let mut url = workspace.clone();
    append(&mut url, path)?;
    let response = client.get(url).header(COOKIE, session).send()?;
    let status = response.status();
    if !status.is_success() {
        let message = if status == StatusCode::UNAUTHORIZED || status.is_redirection() {
            LOGIN_HINT
        } else {
            "Check your workspace, project and access."
        };
        return Err(ApiError {
            status: status.as_u16(),
            body: Value::Null,
            message: format!("Plane web API returned HTTP {status}. {message}"),
        }
        .into());
    }
    let rows: Value = response.json()?;
    if !rows.is_array() {
        return Err("Plane returned a bad web view list.".into());
    }
    Ok(rows)
}

pub fn list(client: &Client, workspace: &Url, path: &[&str]) -> Result<Value> {
    secure(workspace)?;
    let session = keyring::Entry::new(SERVICE, workspace.as_str())?
        .get_password()
        .map_err(|_| ApiError {
            status: StatusCode::NOT_FOUND.as_u16(),
            body: Value::Null,
            message: format!("Plane returned HTTP 404 for the saved views API. {LOGIN_HINT}"),
        })?;
    fetch(client, workspace, path, &session)
}

pub fn login() -> Result<()> {
    let config = Config::load()?;
    let base = PlaneHttp::base_url(&config.base_url)?;
    secure(&base)?;
    let mut workspace = base.clone();
    append(&mut workspace, &APP_PATH)?;
    append(&mut workspace, &[&config.workspace])?;
    eprintln!("Web sign-in to {base} for workspace {}.", config.workspace);
    eprint!("Plane email: ");
    io::stderr().flush()?;
    let mut email = String::new();
    io::stdin().read_line(&mut email)?;
    let password = rpassword::prompt_password("Plane password (hidden): ")?;
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(TIMEOUT)
        .build()?;
    let session = sign_in(&client, &base, email.trim(), &password)?;
    fetch(&client, &workspace, &[VIEWS], &session)?;
    keyring::Entry::new(SERVICE, workspace.as_str())?.set_password(&session)?;
    println!("Web session saved. Run planecli view list.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read},
        net::TcpListener,
        thread,
    };

    #[test]
    fn email_login_and_views_use_separate_credentials() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = Url::parse(&format!("http://{}/", server.local_addr().unwrap())).unwrap();
        let fixture = thread::spawn(move || {
            for (route, status, headers, body) in [
                (
                    "GET /auth/get-csrf-token/",
                    "200 OK",
                    "Set-Cookie: csrftoken=csrf\r\n",
                    r#"{"csrf_token":"form"}"#,
                ),
                (
                    "POST /auth/sign-in/",
                    "302 Found",
                    "Set-Cookie: session-id=fixture; HttpOnly\r\nLocation: https://example.invalid/\r\n",
                    "",
                ),
                (
                    "GET /api/workspaces/demo/views/",
                    "200 OK",
                    "",
                    r#"[{"name":"Demo"}]"#,
                ),
            ] {
                let (mut socket, _) = server.accept().unwrap();
                let mut reader = BufReader::new(&socket);
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut request).unwrap(), 0);
                }
                assert!(request.starts_with(route));
                let headers_lower = request.to_lowercase();
                assert!(!headers_lower.contains("x-api-key:"));
                if route.starts_with("POST") {
                    assert!(headers_lower.contains(&format!("user-agent: {USER_AGENT}\r\n")));
                    assert!(headers_lower.contains("cookie: csrftoken=csrf\r\n"));
                    let size = headers_lower
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .unwrap()
                        .parse()
                        .unwrap();
                    let mut form = vec![0; size];
                    reader.read_exact(&mut form).unwrap();
                    assert_eq!(
                        form,
                        b"email=test%40example.org&password=fake&csrfmiddlewaretoken=form"
                    );
                } else if route.ends_with("views/") {
                    assert!(headers_lower.contains("cookie: session-id=fixture\r\n"));
                    assert!(!headers_lower.contains("csrftoken"));
                }
                write!(socket,"HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            }
        });
        let client = Client::builder().redirect(Policy::none()).build().unwrap();
        let session = sign_in(&client, &base, "test@example.org", "fake").unwrap();
        let workspace = base.join("api/workspaces/demo/").unwrap();
        assert_eq!(
            fetch(&client, &workspace, &[VIEWS], &session).unwrap()[0]["name"],
            "Demo"
        );
        fixture.join().unwrap();
        assert!(secure(&Url::parse("http://example.org").unwrap()).is_err());
    }
}
