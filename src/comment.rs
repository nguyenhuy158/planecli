use crate::core::Result;
use crate::resource::{PlaneApi, Verb, fill_defaults};
use html5gum::{DefaultEmitter, StartTag, Token, Tokenizer};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::BTreeMap, ops::Range, sync::LazyLock};
use uuid::Uuid;
pub const RESOURCE: &str = "workitem_comment";
const ELEMENT: &str = "mention-component";
const ENTITY: &str = "entity_name";
const USER: &str = "user_mention";
const IDENTIFIER: &str = "entity_identifier";
const TOKEN: &str = r"@\[\s*([0-9a-fA-F]{8}-(?:[0-9a-fA-F]{4}-){3}[0-9a-fA-F]{12})\s*\]";
static MENTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(TOKEN).unwrap());
const PROJECT: &str = "project_id";
const ITEM: &str = "workitem_id";
const COMMENT: &str = "comment_id";
const PROJECTS: &str = "projects";
const ITEMS: &str = "work-items";
const COMMENTS: &str = "comments";
const MEMBERS: &str = "project-members";
const ID: &str = "id";
const ACTIVE: &str = "is_active";
const HTML: &str = "comment_html";
const ACCESS: &str = "access";
const LEVELS: [&str; 2] = ["INTERNAL", "EXTERNAL"];
const LIST: &str = "list";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const RESULTS: &str = "results";
const PAGE: &str = "project_page";
const SIZE: &str = "per_page";
const MAX_PAGE: u32 = 100;
pub fn tokens(html: &str) -> impl Iterator<Item = Token<usize>> + '_ {
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    Tokenizer::new_with_emitter(html, emitter).flatten()
}
pub fn attribute<'a>(tag: &'a StartTag<usize>, key: &str) -> Option<&'a str> {
    std::str::from_utf8(&tag.attributes.get(key.as_bytes())?.value).ok()
}
struct Mention {
    span: Range<usize>,
    user: Uuid,
    element: bool,
}
fn mentions(html: &str, write: bool) -> Result<Vec<Mention>> {
    let mut found = Vec::new();
    for token in tokens(html) {
        match token {
            Token::StartTag(tag) if tag.name == ELEMENT.as_bytes() => {
                let entity = attribute(&tag, ENTITY).unwrap_or_default();
                if write && entity.is_empty() {
                    return Err("A mention needs an entity name. Use @[user UUID].".into());
                }
                if entity == USER
                    && let Some(id) =
                        attribute(&tag, IDENTIFIER).and_then(|s| Uuid::parse_str(s.trim()).ok())
                {
                    found.push(Mention {
                        span: tag.span.start..tag.span.end,
                        user: id,
                        element: true,
                    });
                }
            }
            Token::EndTag(tag) if tag.name == ELEMENT.as_bytes() => {
                if let Some(last) = found.last_mut()
                    && last.element
                    && html
                        .get(last.span.end..tag.span.start)
                        .is_some_and(|s| s.trim().is_empty())
                {
                    last.span.end = tag.span.end;
                }
            }
            Token::String(text) if write => {
                let start = text.span.start;
                if let Some(raw) = html.get(start..text.span.end) {
                    for captures in MENTION.captures_iter(raw) {
                        let whole = captures.get(0).unwrap();
                        found.push(Mention {
                            span: start + whole.start()..start + whole.end(),
                            user: Uuid::parse_str(&captures[1])?,
                            element: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    Ok(found)
}
fn replace(html: &str, found: &[Mention], write: bool) -> String {
    let mut result = String::new();
    let mut cursor = 0;
    for m in found {
        result.push_str(&html[cursor..m.span.start]);
        if write {
            result.push_str(&format!(
                "<{ELEMENT} id=\"{}\" {IDENTIFIER}=\"{}\" {ENTITY}=\"{USER}\"></{ELEMENT}>",
                Uuid::new_v4(),
                m.user
            ));
        } else {
            result.push_str(&format!("@[{}]", m.user));
        }
        cursor = m.span.end;
    }
    result.push_str(&html[cursor..]);
    result
}
fn read(record: &mut Value) -> Result<()> {
    fill_defaults(record, RESOURCE)?;
    if let Some(html) = record[HTML].as_str() {
        record[HTML] = json!(replace(html, &mentions(html, false)?, false));
    }
    Ok(())
}
pub fn run(
    plane: &impl PlaneApi,
    action: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<Value> {
    let project = fields.remove(PROJECT).ok_or("Enter a project ID.")?;
    let item = fields.remove(ITEM).ok_or("Enter a work item ID.")?;
    let id = fields.remove(COMMENT);
    let mut path = vec![PROJECTS, &project, ITEMS, &item, COMMENTS];
    if let Some(id) = &id {
        path.push(id)
    }
    fields.retain(|_, v| !v.is_empty());
    if action == LIST {
        if let Some(raw) = fields.get(SIZE) {
            let n = raw.parse::<u32>()?;
            if n > MAX_PAGE {
                return Err("Use up to 100 items per page.".into());
            }
            if n == 0 {
                fields.remove(SIZE);
            }
        }
        let mut page = plane.call(
            Verb::Get,
            &path,
            &fields.into_iter().collect::<Vec<_>>(),
            None,
        )?;
        fill_defaults(&mut page, PAGE)?;
        for row in page[RESULTS]
            .as_array_mut()
            .ok_or("Plane returned a bad comment list.")?
        {
            read(row)?;
        }
        return Ok(page);
    }
    let (verb, body) = match action {
        CREATE | UPDATE => {
            if fields
                .get(ACCESS)
                .is_some_and(|a| !LEVELS.contains(&a.as_str()))
            {
                return Err("Use INTERNAL or EXTERNAL.".into());
            }
            if let Some(html) = fields.get_mut(HTML) {
                let found = mentions(html, true)?;
                if !found.is_empty() {
                    let people =
                        plane.call(Verb::Get, &[PROJECTS, &project, MEMBERS], &[], None)?;
                    let people = people
                        .as_array()
                        .ok_or("Plane returned a bad member list.")?;
                    for m in &found {
                        if !people.iter().any(|p| {
                            p[ACTIVE] != false
                                && p[ID]
                                    .as_str()
                                    .is_some_and(|v| Uuid::parse_str(v) == Ok(m.user))
                        }) {
                            return Err(
                                format!("{} is not an active project member.", m.user).into()
                            );
                        }
                    }
                    *html = replace(html, &found, true);
                }
            }
            (
                if action == CREATE {
                    Verb::Post
                } else {
                    Verb::Patch
                },
                Some(json!(fields)),
            )
        }
        DELETE => {
            plane.call(Verb::Delete, &path, &[], None)?;
            return Ok(Value::Null);
        }
        _ => (Verb::Get, None),
    };
    let mut record = plane.call(verb, &path, &[], body)?;
    read(&mut record)?;
    Ok(record)
}
