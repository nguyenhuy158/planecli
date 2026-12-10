use crate::core::Result;
use hyper_util::client::proxy::matcher::Matcher;
use ipnet::IpNet;
use reqwest::{
    Proxy, Url,
    blocking::{Client, Response, multipart},
    header::{CONTENT_TYPE, LOCATION},
    redirect::Policy,
};
use serde_json::Value;
use std::{
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    sync::LazyLock,
    time::Duration,
};
const NON_PUBLIC: &str = "0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24 192.168.0.0/16 198.18.0.0/15 198.51.100.0/24 203.0.113.0/24 224.0.0.0/4 240.0.0.0/4 ::/96 64:ff9b:1::/48 100::/64 2001::/23 2001:db8::/32 2002::/16 3fff::/20 fc00::/7 fe80::/10 fec0::/10 ff00::/8";
static NETWORKS: LazyLock<Vec<IpNet>> = LazyLock::new(|| {
    NON_PUBLIC
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect()
});
const NAT64: [u16; 6] = [0x64, 0xff9b, 0, 0, 0, 0];
const HTTP: &str = "http";
const HTTPS: &str = "https";
const MAX_REDIRECTS: usize = 5;
const CONNECT: Duration = Duration::from_secs(10);
const READ: Duration = Duration::from_secs(60);
const UPLOAD: Duration = Duration::from_secs(120);
const FILE: &str = "file";
fn public(ip: IpAddr) -> bool {
    if let IpAddr::V6(v) = ip {
        if let Some(v4) = v.to_ipv4_mapped() {
            return public(v4.into());
        }
        if v.segments()[..NAT64.len()] == NAT64 {
            return public(std::net::Ipv4Addr::from(u128::from(v) as u32).into());
        }
    }
    !NETWORKS.iter().any(|net| net.contains(&ip))
}
pub fn bounded(response: Response, limit: u64) -> Result<Vec<u8>> {
    if response.content_length().is_some_and(|n| n > limit) {
        return Err("The file is too large.".into());
    }
    let mut data = Vec::new();
    response.take(limit + 1).read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err("The file is too large.".into());
    }
    Ok(data)
}
pub fn source(raw: &str, limit: u64) -> Result<(Vec<u8>, String, String)> {
    let mut url = Url::parse(raw)?;
    let name = url
        .path()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    let matcher = Matcher::from_env();
    for _ in 0..=MAX_REDIRECTS {
        if !matches!(url.scheme(), HTTP | HTTPS)
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Use a public HTTP or HTTPS file URL without a login.".into());
        }
        let host = url
            .host_str()
            .ok_or("Enter a hostname.")?
            .trim_matches(['[', ']']);
        let safe = |ip| {
            if public(ip) {
                Ok(())
            } else {
                Err("Use a public file address.")
            }
        };
        if let Ok(ip) = host.parse::<IpAddr>() {
            safe(ip)?
        }
        let mut builder = Client::builder()
            .no_proxy()
            .timeout(READ)
            .connect_timeout(CONNECT)
            .redirect(Policy::none());
        if let Some(target) = matcher.intercept(&url.as_str().parse()?) {
            let mut proxy = Proxy::all(target.uri().to_string())?;
            if let Some(auth) = target.basic_auth() {
                proxy = proxy.custom_http_auth(auth.clone());
            }
            builder = builder.proxy(proxy);
        } else {
            let addresses = (host, url.port_or_known_default().ok_or("Enter a port.")?)
                .to_socket_addrs()?
                .collect::<Vec<_>>();
            if addresses.is_empty() {
                return Err("The file host has no address.".into());
            }
            for addr in &addresses {
                safe(addr.ip())?
            }
            builder = builder.resolve_to_addrs(host, &addresses);
        }
        let response = builder
            .build()?
            .get(url.clone())
            .send()
            .map_err(|e| e.without_url())?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(LOCATION)
                .ok_or("Redirect has no location.")?
                .to_str()?;
            url = url.join(location)?;
            continue;
        }
        let response = response.error_for_status().map_err(|e| e.without_url())?;
        let kind = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned();
        return Ok((bounded(response, limit)?, kind, name));
    }
    Err("Too many redirects.".into())
}
pub fn upload(url: &str, fields: &Value, name: &str, mime: &str, data: Vec<u8>) -> Result<()> {
    let mut form = multipart::Form::new();
    if let Some(fields) = fields.as_object() {
        for (k, v) in fields {
            form = form.text(
                k.clone(),
                v.as_str().ok_or("Invalid upload form field.")?.to_owned(),
            );
        }
    }
    let file = multipart::Part::bytes(data)
        .file_name(name.to_owned())
        .mime_str(mime)?;
    let response = Client::builder()
        .redirect(Policy::none())
        .timeout(UPLOAD)
        .build()?
        .post(url)
        .multipart(form.part(FILE, file))
        .send()
        .map_err(|e| e.without_url())?;
    if !response.status().is_success() {
        return Err(format!("File storage returned HTTP {}.", response.status()).into());
    }
    Ok(())
}
