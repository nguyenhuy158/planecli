use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const RESOURCE: &str = "workitem_attachment";
const PROJECTS: &str = "projects";
const PROJECT: &str = "project_id";
const ITEMS: &str = "work-items";
const ITEM: &str = "workitem_id";
const FILES: &str = "attachments";
const ID: &str = "id";
const ATTACH_ID: &str = "attachment_id";
const ATTR: &str = "attributes";
const NAME: &str = "name";
const SIZE: &str = "size";
const TYPE: &str = "type";
const CONTENT: &str = "content_type";
const GENERIC: &str = "application/octet-stream";
const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];
const TEXT_TYPES: [&str; 10] = [
    "text/plain",
    "text/markdown",
    "text/csv",
    "text/html",
    "text/xml",
    "text/yaml",
    "application/json",
    "application/xml",
    "application/yaml",
    "application/x-yaml",
];
const MAX_IMAGE: u64 = 5 * 1024 * 1024;
const MAX_TEXT: u64 = 1024 * 1024;
const UPLOAD: &str = "upload_from_url";
const URL: &str = "url";
const UPLOAD_DATA: &str = "upload_data";
const ASSET: &str = "asset_id";
const UPLOADED: &str = "is_uploaded";
const ATTACHMENT: &str = "attachment";
const FIELDS: &str = "fields";
const LIST: &str = "list";
const DELETE: &str = "delete";
const DOWNLOAD: &str = "download_url";
const IMAGE: &str = "image";
const MIME: &str = "mimeType";
const DATA: &str = "data";
fn render(mut row: Value) -> Result<Value> {
    fill_defaults(&mut row, RESOURCE)?;
    row[NAME] = row[ATTR][NAME].clone();
    if row[ATTR][SIZE].as_u64().is_some_and(|n| n > 0) {
        row[SIZE] = row[ATTR][SIZE].clone();
    } else if row.get(SIZE).is_none() {
        row[SIZE] = Value::Null;
    }
    row[CONTENT] = row[ATTR][TYPE].clone();
    Ok(row)
}
fn mime<'a>(raw: &'a str, name: &str) -> &'a str {
    if raw.is_empty() || raw == GENERIC {
        mime_guess::from_path(name).first_raw().unwrap_or(GENERIC)
    } else {
        raw
    }
}
pub fn run(plane: &impl PlaneApi, action: &str, fields: BTreeMap<String, String>) -> Result<Value> {
    let mut path = vec![PROJECTS, &fields[PROJECT], ITEMS, &fields[ITEM], FILES];
    if action == UPLOAD {
        let (bytes, raw, filename) = plane.source(&fields[URL], MAX_IMAGE)?;
        let name = fields
            .get(NAME)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(if filename.is_empty() {
                ATTACHMENT
            } else {
                &filename
            });
        let kind = mime(&raw, name);
        let record = plane.call(
            Verb::Post,
            &path,
            &[],
            Some(json!({(NAME):name,(TYPE):kind,(SIZE):bytes.len()})),
        )?;
        let id = record[ASSET]
            .as_str()
            .ok_or("Plane returned no asset ID.")?;
        let upload = &record[UPLOAD_DATA];
        let result = render(record[ATTACHMENT].clone())?;
        plane.upload(
            upload[URL]
                .as_str()
                .ok_or("Plane returned no upload URL.")?,
            &upload[FIELDS],
            name,
            kind,
            bytes,
        )?;
        path.push(id);
        plane.call(Verb::Patch, &path, &[], Some(json!({(UPLOADED):true})))?;
        return Ok(result);
    }
    if action == DELETE {
        path.push(&fields[ATTACH_ID]);
        plane.call(Verb::Delete, &path, &[], None)?;
        return Ok(Value::Null);
    }
    let list = plane.call(Verb::Get, &path, &[], None)?;
    let rows = list.as_array().map(Vec::as_slice).unwrap_or_default();
    if action == LIST {
        return Ok(rows
            .iter()
            .cloned()
            .map(render)
            .collect::<Result<Vec<_>>>()?
            .into());
    }
    let id = &fields[ATTACH_ID];
    let row = rows
        .iter()
        .find(|r| r[ID].as_str() == Some(id))
        .ok_or("This work item has no attachment with that ID.")?;
    path.push(id);
    let name = row[ATTR][NAME]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(id);
    if action == DOWNLOAD {
        return Ok(json!({(DOWNLOAD):plane.storage_url(&path)?,(ATTACH_ID):id,(NAME):name}));
    }
    let kind = mime(row[ATTR][TYPE].as_str().unwrap_or_default(), name);
    let image = IMAGE_TYPES.contains(&kind);
    if !image && !TEXT_TYPES.contains(&kind) {
        return Err("Use download-url for this file type.".into());
    }
    let data = plane.download(
        &plane.storage_url(&path)?,
        if image { MAX_IMAGE } else { MAX_TEXT },
    )?;
    if image {
        Ok(json!({(TYPE):IMAGE,(MIME):kind,(DATA):STANDARD.encode(data)}))
    } else {
        Ok(json!(String::from_utf8_lossy(&data)))
    }
}
