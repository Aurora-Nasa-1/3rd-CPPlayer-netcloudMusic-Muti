//! Song style/genre tag catalog, style track browsing and per-track tags.

use super::parsers::{ncm_err, parse_track};
use crate::api::Query;
use crate::request::ApiClient;
use crate::sdk::models::*;
use serde_json::Value;
use std::collections::HashSet;

const MAX_TAGS: usize = 500;
const MAX_TAG_DEPTH: usize = 4;
const MAX_TRACK_TAGS: usize = 32;

fn id_string(value: &Value) -> Option<String> {
    value
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| value.as_str().map(String::from))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn non_empty(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn collect_tags(
    nodes: &[Value],
    parent_id: Option<&str>,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<StyleTag>,
) {
    if depth > MAX_TAG_DEPTH || out.len() >= MAX_TAGS {
        return;
    }
    for node in nodes {
        if out.len() >= MAX_TAGS {
            break;
        }
        let Some(id) = id_string(&node["tagId"]) else { continue };
        let Some(name) = non_empty(&node["tagName"]) else { continue };
        if seen.insert(id.clone()) {
            let level = node["level"]
                .as_i64()
                .map(|n| n as i32)
                .unwrap_or(if parent_id.is_some() { 2 } else { 1 });
            out.push(StyleTag {
                id: id.clone(),
                name,
                englishName: non_empty(&node["enName"]),
                parentId: parent_id.map(String::from),
                level,
            });
        }
        if let Some(children) = node["childrenTags"].as_array() {
            collect_tags(children, Some(&id), depth + 1, seen, out);
        }
    }
}

pub async fn get_style_tags(client: &ApiClient, _req: Bytes) -> Result<StyleTagPage, Failure> {
    let res = client.style_list(&Query::new()).await.map_err(ncm_err)?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    if let Some(groups) = res.body["data"].as_array() {
        collect_tags(groups, None, 1, &mut seen, &mut items);
    }
    Ok(StyleTagPage { items })
}

pub async fn get_style_tracks(
    client: &ApiClient,
    req: StyleTracksRequest,
) -> Result<StyleTrackPage, Failure> {
    let tag_id = req.tagId.trim();
    if tag_id.is_empty() || tag_id.len() > 128 {
        return Err(Failure {
            category: "Runtime".to_string(),
            message: "Style tag ID must be nonblank and at most 128 characters".to_string(),
        });
    }
    let limit = req.limit.clamp(1, 500);
    let cursor = req
        .cursor
        .as_deref()
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);

    let mut q = Query::new();
    q.params.insert("tagId".to_string(), tag_id.to_string());
    q.params.insert("size".to_string(), limit.to_string());
    q.params.insert("cursor".to_string(), cursor.to_string());
    q.params.insert("sort".to_string(), "0".to_string());

    let res = client.style_song(&q).await.map_err(ncm_err)?;
    let data = &res.body["data"];
    let items: Vec<Track> = data["songs"]
        .as_array()
        .map(|songs| songs.iter().take(limit as usize).map(parse_track).collect())
        .unwrap_or_default();
    let page = &data["page"];
    let total = page["total"].as_i64().or_else(|| data["total"].as_i64());
    let has_more = page["more"]
        .as_bool()
        .or_else(|| total.map(|total| cursor + (items.len() as i64) < total));
    let next_cursor = if has_more == Some(true) && !items.is_empty() {
        Some((cursor + items.len() as i64).to_string())
    } else {
        None
    };

    Ok(StyleTrackPage {
        items,
        total,
        hasMore: has_more,
        nextCursor: next_cursor,
    })
}

fn tag_id_from_url(url: &str) -> Option<String> {
    let start = url.find("tagId=")? + "tagId=".len();
    let rest = &url[start..];
    let end = rest.find(|c| c == '&' || c == '#').unwrap_or(rest.len());
    let value = rest[..end].trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn collect_track_tags(
    node: &Value,
    seen: &mut HashSet<(String, String)>,
    out: &mut Vec<TrackTag>,
) {
    if out.len() >= MAX_TRACK_TAGS {
        return;
    }
    match node {
        Value::Object(map) => {
            if let Some(kind) = map.get("creativeType").and_then(Value::as_str) {
                let category = match kind {
                    "songTag" => Some("style"),
                    "songBizTag" => Some("mood"),
                    _ => None,
                };
                if let Some(category) = category {
                    if let Some(resources) = map.get("resources").and_then(Value::as_array) {
                        for resource in resources {
                            let title = resource
                                .pointer("/uiElement/mainTitle/title")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|s| !s.is_empty());
                            let Some(name) = title else { continue };
                            let tag_id = resource
                                .pointer("/uiElement/mainTitle/action/clickAction/targetUrl")
                                .and_then(Value::as_str)
                                .and_then(tag_id_from_url);
                            if seen.insert((category.to_string(), name.to_string())) {
                                out.push(TrackTag {
                                    name: name.to_string(),
                                    category: category.to_string(),
                                    tagId: tag_id,
                                });
                            }
                            if out.len() >= MAX_TRACK_TAGS {
                                return;
                            }
                        }
                    }
                }
            }
            for value in map.values() {
                collect_track_tags(value, seen, out);
                if out.len() >= MAX_TRACK_TAGS {
                    return;
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_track_tags(value, seen, out);
                if out.len() >= MAX_TRACK_TAGS {
                    return;
                }
            }
        }
        _ => {}
    }
}

pub async fn get_track_tags(client: &ApiClient, req: IdRequest) -> Result<TrackTags, Failure> {
    let id = req.id.trim();
    if id.is_empty() {
        return Err(Failure {
            category: "Runtime".to_string(),
            message: "Track ID must not be blank".to_string(),
        });
    }
    let mut q = Query::new();
    q.params.insert("id".to_string(), id.to_string());
    let res = client.song_wiki_summary(&q).await.map_err(ncm_err)?;
    let mut tags = Vec::new();
    let mut seen = HashSet::new();
    if let Some(blocks) = res.body["data"]["blocks"].as_array() {
        collect_track_tags(&Value::Array(blocks.clone()), &mut seen, &mut tags);
    }
    Ok(TrackTags {
        id: req.id,
        tags,
    })
}
