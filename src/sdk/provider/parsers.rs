//! Parsers for converting NetEase API JSON responses into SDK DTO models.

use crate::error::NcmError;
use crate::sdk::models::*;
use serde_json::Value;

/// Map transport/API errors onto the SDK Failure categories
/// (Unsupported / NotFound / Authentication / Network / RateLimit / Timeout /
/// InvalidResponse / Runtime). Contract rule: never collapse everything to
/// "Network" — Authentication in particular must stay distinguishable so the
/// host can prompt a login instead of retrying.
pub fn ncm_err(e: NcmError) -> Failure {
    let category = match &e {
        NcmError::Http(err) => {
            if err.is_timeout() {
                "Timeout"
            } else {
                "Network"
            }
        }
        NcmError::AuthRequired(_) => "Authentication",
        NcmError::RateLimited(_) => "RateLimit",
        NcmError::Timeout(_) => "Timeout",
        // A request the upstream rejected as malformed is a provider-side
        // defect (we built the request), not a transport problem.
        NcmError::InvalidParam(_) => "Runtime",
        NcmError::Crypto(_) | NcmError::Json(_) | NcmError::Unknown(_) => "InvalidResponse",
        NcmError::Api { code, .. } => match *code {
            301 | 881 => "Authentication",
            404 | -404 => "NotFound",
            503 => "RateLimit",
            408 => "Timeout",
            // Remaining business rejections surface the upstream message as a
            // failed operation; the request was answered, just not fulfilled.
            _ => "Runtime",
        },
    };
    Failure {
        category: category.to_string(),
        message: e.to_string(),
    }
}

/// Map the SDK resource-type names onto the numeric thread codes the
/// upstream comment endpoints expect (`RESOURCE_TYPE_MAP` keys).
/// Accepts both the contract names and the numeric codes verbatim.
pub fn comment_type_code(t: &str) -> Option<&'static str> {
    match t {
        "music" | "song" | "0" => Some("0"),
        "mv" | "1" => Some("1"),
        "playlist" | "2" => Some("2"),
        "album" | "3" => Some("3"),
        "dj" | "4" => Some("4"),
        "video" | "5" => Some("5"),
        "event" | "6" => Some("6"),
        "7" => Some("7"),
        _ => None,
    }
}

/// Map SDK sort semantics (1 = recommended, 2 = hot, 3 = latest) onto the
/// upstream `comment_new` sortType codes (99 = recommended, 2 = hot, 3 = latest).
pub fn comment_sort_upstream(sort: i32) -> i64 {
    match sort {
        2 => 2,
        3 => 3,
        _ => 99,
    }
}

/// Map an upstream `comment_new` sortType back to the SDK sort semantics.
pub fn comment_sort_sdk(sort: i64) -> i32 {
    match sort {
        2 => 2,
        3 => 3,
        99 | 1 => 1,
        other => other as i32,
    }
}

/// Extract plain message text from an upstream message field.
///
/// The upstream `msg`/`lastMsg` fields are often a *stringified* JSON envelope
/// (`{"msg":"你好","type":0}`); a few providers send plain text instead.
/// Recognise both: parse when the value looks like a JSON object and fall back
/// to the raw string. Never return the envelope itself.
pub fn extract_message_text(v: &Value) -> String {
    let raw = v.as_str().unwrap_or_default().to_string();
    if raw.trim_start().starts_with('{') {
        if let Ok(obj) = serde_json::from_str::<Value>(&raw) {
            if let Some(inner) = obj.get("msg").and_then(|m| m.as_str()) {
                return inner.to_string();
            }
        }
    }
    raw
}

struct EventPayload {
    text: String,
    image_urls: Vec<String>,
    resource_id: Option<String>,
    resource_type: Option<String>,
    resource_title: Option<String>,
    resource_subtitle: Option<String>,
    resource_cover_url: Option<String>,
    forwarded: Option<Value>,
}

fn text_of(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
}

fn id_string(value: &Value) -> Option<String> {
    value
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| value.as_str().map(String::from))
        .filter(|s| !s.is_empty())
}

/// Parse the stringified `json` envelope of a social event.
///
/// The event list endpoints carry the payload as a JSON *string* under
/// `json`, e.g. `{"msg":"...","pics":[{"originUrl":"..."}],"song":{...}}`.
/// Flatten only display-safe fields; never expose the raw envelope.
fn parse_event_payload(event: &Value) -> EventPayload {
    let json_field = &event["json"];
    let decoded = json_field.as_str().and_then(|raw| serde_json::from_str::<Value>(raw).ok());
    let payload = decoded.as_ref().or_else(|| json_field.is_object().then_some(json_field))
        .unwrap_or(&Value::Null);

    let text = text_of(payload.get("msg").unwrap_or(&Value::Null)).unwrap_or_default();

    let image_urls = event["pics"].as_array().filter(|pics| !pics.is_empty())
        .or_else(|| payload["pics"].as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|pic| {
                    if let Some(s) = pic.as_str() {
                        return Some(s.to_string());
                    }
                    pic["originUrl"]
                        .as_str()
                        .or_else(|| pic["url"].as_str())
                        .or_else(|| pic["picUrl"].as_str())
                        .map(String::from)
                })
                .collect()
        })
        .unwrap_or_default();

    // Associated resource: first typed payload object wins.
    let mut resource_id = None;
    let mut resource_type = None;
    let mut resource_title = None;
    let mut resource_subtitle = None;
    let mut resource_cover_url = None;
    for (key, kind) in [
        ("song", "song"),
        ("playlist", "playlist"),
        ("album", "album"),
        ("mv", "mv"),
        ("video", "video"),
        ("dj", "dj"),
        ("program", "dj"),
        ("event", "event"),
    ] {
        if let Some(obj) = payload.get(key).and_then(|v| v.as_object()) {
            if let Some(id) = id_string(obj.get("id").unwrap_or(&Value::Null)) {
                resource_id = Some(id);
                resource_type = Some(kind.to_string());
                resource_title = text_of(obj.get("name").unwrap_or(&Value::Null))
                    .or_else(|| text_of(obj.get("title").unwrap_or(&Value::Null)));
                resource_subtitle = obj
                    .get("ar")
                    .and_then(|v| v.as_array())
                    .or_else(|| obj.get("artists").and_then(|v| v.as_array()))
                    .or_else(|| obj.get("artist").and_then(|v| v.as_array()))
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|artist| text_of(&artist["name"]))
                            .collect::<Vec<_>>()
                            .join(" / ")
                    })
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        obj.get("creator")
                            .and_then(|c| text_of(c.get("nickname").unwrap_or(&Value::Null)))
                    })
                    .or_else(|| text_of(obj.get("artistName").unwrap_or(&Value::Null)));
                resource_cover_url = text_of(obj.get("picUrl").unwrap_or(&Value::Null))
                    .or_else(|| text_of(obj.get("coverUrl").unwrap_or(&Value::Null)))
                    .or_else(|| text_of(obj.get("cover").unwrap_or(&Value::Null)))
                    .or_else(|| text_of(obj.get("imgUrl").unwrap_or(&Value::Null)))
                    .or_else(|| obj.get("al").and_then(|al| text_of(&al["picUrl"])));
                break;
            }
        }
    }

    EventPayload {
        text,
        image_urls,
        resource_id,
        resource_type,
        resource_title,
        resource_subtitle,
        resource_cover_url,
        forwarded: payload.get("event").filter(|v| v.is_object()).cloned(),
    }
}

/// Build a SocialEvent from one upstream event entry.
pub fn parse_event(ev: &Value) -> SocialEvent {
    parse_event_with_forward(ev)
}

pub(super) fn event_id(ev: &Value) -> Option<String> {
    let id = id_string(&ev["id"])?;
    let thread = ev["info"]["threadId"].as_str().or_else(|| ev["threadId"].as_str());
    Some(match thread.filter(|value| value.starts_with("A_EV_2_")) {
        Some(thread) => format!("{id}~{thread}"),
        None => id,
    })
}

fn parse_event_origin(ev: &Value) -> EventOrigin {
    let payload = parse_event_payload(ev);
    let info = &ev["info"];
    EventOrigin {
        id: event_id(ev).unwrap_or_default(),
        user: parse_social_user(&ev["user"]),
        text: payload.text,
        publishedAtEpochMs: ev["eventTime"].as_i64().unwrap_or(0),
        resourceId: payload.resource_id,
        resourceType: payload.resource_type,
        resourceTitle: payload.resource_title,
        resourceCoverUrl: payload.resource_cover_url,
        resourceSubtitle: payload.resource_subtitle,
        imageUrls: payload.image_urls,
        liked: info["liked"].as_bool().unwrap_or(false),
        likedCount: info["likedCount"]
            .as_i64()
            .unwrap_or(0)
            .clamp(0, i32::MAX as i64) as i32,
        commentCount: info["commentCount"]
            .as_i64()
            .unwrap_or(0)
            .clamp(0, i32::MAX as i64) as i32,
        forwardCount: info["shareCount"]
            .as_i64()
            .or_else(|| info["forwardCount"].as_i64())
            .unwrap_or(0)
            .clamp(0, i32::MAX as i64) as i32,
        location: text_of(
            ev.get("eventInfo")
                .and_then(|v| v.get("location"))
                .unwrap_or(&Value::Null),
        )
        .or_else(|| text_of(ev.get("location").unwrap_or(&Value::Null))),
    }
}

fn parse_event_with_forward(ev: &Value) -> SocialEvent {
    let payload = parse_event_payload(ev);
    let info = &ev["info"];
    SocialEvent {
        id: event_id(ev).unwrap_or_default(),
        user: parse_social_user(&ev["user"]),
        text: payload.text,
        publishedAtEpochMs: ev["eventTime"].as_i64().unwrap_or(0),
        resourceId: payload.resource_id,
        resourceType: payload.resource_type,
        resourceTitle: payload.resource_title,
        resourceCoverUrl: payload.resource_cover_url,
        resourceSubtitle: payload.resource_subtitle,
        imageUrls: payload.image_urls,
        liked: info["liked"].as_bool().unwrap_or(false),
        likedCount: info["likedCount"]
            .as_i64()
            .unwrap_or(0)
            .clamp(0, i32::MAX as i64) as i32,
        commentCount: info["commentCount"]
            .as_i64()
            .unwrap_or(0)
            .clamp(0, i32::MAX as i64) as i32,
        forwardCount: info["shareCount"]
            .as_i64()
            .or_else(|| info["forwardCount"].as_i64())
            .unwrap_or(0)
            .clamp(0, i32::MAX as i64) as i32,
        forwardedFrom: payload.forwarded.as_ref().map(parse_event_origin),
        location: text_of(
            ev.get("eventInfo")
                .and_then(|v| v.get("location"))
                .unwrap_or(&Value::Null),
        )
        .or_else(|| text_of(ev.get("location").unwrap_or(&Value::Null))),
    }
}

pub fn parse_artist(ar: &Value) -> Artist {
    Artist {
        id: ar["id"]
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| ar["id"].as_str().map(String::from)),
        name: ar["name"].as_str().unwrap_or_default().to_string(),
    }
}

pub fn parse_track(song: &Value) -> Track {
    let id = song["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| song["id"].as_str().map(String::from))
        .unwrap_or_default();

    let title = song["name"].as_str().unwrap_or_default().to_string();

    let artists = song["ar"]
        .as_array()
        .or_else(|| song["artists"].as_array())
        .map(|arr| arr.iter().map(parse_artist).collect())
        .unwrap_or_default();

    let duration_ms = song["dt"]
        .as_i64()
        .or_else(|| song["duration"].as_i64())
        .unwrap_or(0);

    let album = song["al"]["name"]
        .as_str()
        .or_else(|| song["album"]["name"].as_str())
        .map(String::from);

    let cover_url = song["al"]["picUrl"]
        .as_str()
        .or_else(|| song["album"]["picUrl"].as_str())
        .map(String::from);

    // 契约修订 2 追加的可选字段：上游给的是专辑裸 ID，宿主用它打开专辑页。
    // 取不到就是 None，宿主回落到「不可跳转」，不影响播放。
    let album_id = song["al"]["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| song["album"]["id"].as_i64().map(|n| n.to_string()));

    // 契约修订 4 追加的可选字段：上游用 mv / mvid / mvId 表示歌曲关联 MV ID，0 视为无 MV。
    let mv_id = ["mv", "mvid", "mvId"]
        .into_iter()
        .find_map(|key| {
            song.get(key).and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str()?.trim().parse::<i64>().ok())
            })
        })
        .filter(|&id| id > 0);

    Track {
        id,
        title,
        artists,
        durationMs: duration_ms,
        album,
        coverUrl: cover_url,
        albumId: album_id,
        mvId: mv_id,
    }
}

/// 读取歌手对象里第一个非空图片地址，并统一升级为 HTTPS。
///
/// 不同接口暴露的头像字段并不一致：搜索/歌手分类/`v1/artist` 用 `picUrl` 与
/// `img1v1Url`，而 `/api/artist/head/info/get`（歌手详情）只返回 `avatar`
/// 与 `cover`。旧接口给出的还是 `http://` 明文地址，Android 等平台默认禁止
/// 明文流量，直接透传会让头像一直加载失败，因此这里一并升级到 `https://`。
fn artist_image_url(ar: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        ar[*key]
            .as_str()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(|url| match url.strip_prefix("http://") {
                Some(rest) => format!("https://{rest}"),
                None => url.to_string(),
            })
    })
}

pub fn parse_catalog_artist(ar: &Value) -> CatalogArtist {
    let id = ar["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| ar["id"].as_str().map(String::from))
        .unwrap_or_default();

    let name = ar["name"].as_str().unwrap_or_default().to_string();

    // 详情接口（avatar/cover）在前，列表接口（picUrl/img1v1Url）兜底。
    let avatar_url = artist_image_url(ar, &["avatar", "picUrl", "img1v1Url", "cover"]);

    let description = ar["briefDesc"]
        .as_str()
        .or_else(|| ar["desc"].as_str())
        .map(String::from);

    let aliases = ar["alias"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let album_count = ar["albumSize"].as_i64().map(|n| n as i32);
    let track_count = ar["musicSize"].as_i64().map(|n| n as i32);

    CatalogArtist {
        id,
        name,
        avatarUrl: avatar_url,
        description,
        aliases,
        albumCount: album_count,
        trackCount: track_count,
    }
}

pub fn parse_playlist(pl: &Value) -> Playlist {
    let id = pl["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| pl["id"].as_str().map(String::from))
        .unwrap_or_default();

    let title = pl["name"].as_str().unwrap_or_default().to_string();

    let cover_url = pl["coverImgUrl"]
        .as_str()
        .or_else(|| pl["picUrl"].as_str())
        .map(String::from);

    let track_count = pl["trackCount"].as_i64().map(|n| n as i32);

    let creator_id = pl["creator"]["userId"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| pl["creator"]["userId"].as_str().map(String::from));

    let creator_name = pl["creator"]["nickname"].as_str().map(String::from);
    let description = pl["description"].as_str().map(String::from);

    Playlist {
        id,
        title,
        coverUrl: cover_url,
        trackCount: track_count,
        creatorId: creator_id,
        creatorName: creator_name,
        description,
    }
}

pub fn parse_album(al: &Value) -> Album {
    let id = al["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| al["id"].as_str().map(String::from))
        .unwrap_or_default();

    let title = al["name"].as_str().unwrap_or_default().to_string();

    let artists = al["artists"]
        .as_array()
        .map(|arr| arr.iter().map(parse_artist).collect())
        .unwrap_or_default();

    let cover_url = al["picUrl"].as_str().map(String::from);
    let track_count = al["size"].as_i64().map(|n| n as i32);
    let released_at = al["publishTime"].as_i64();
    let company = al["company"].as_str().map(String::from);
    let description = al["description"].as_str().map(String::from);

    Album {
        id,
        title,
        artists,
        coverUrl: cover_url,
        trackCount: track_count,
        releasedAtEpochMs: released_at,
        company,
        description,
    }
}

pub fn parse_social_user(u: &Value) -> SocialUser {
    SocialUser {
        id: u["userId"]
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| u["userId"].as_str().map(String::from))
            .or_else(|| u["id"].as_i64().map(|n| n.to_string()))
            .or_else(|| u["id"].as_str().map(String::from))
            .unwrap_or_default(),
        nickname: u["nickname"]
            .as_str()
            .or_else(|| u["userName"].as_str())
            .unwrap_or_default()
            .to_string(),
        avatarUrl: u["avatarUrl"].as_str().map(String::from),
    }
}

pub fn parse_user_profile(user: &Value) -> UserProfile {
    let id = user["userId"]
        .as_i64()
        .map(|n| n.to_string())
        .unwrap_or_default();

    let nickname = user["nickname"].as_str().unwrap_or_default().to_string();
    let avatar_url = user["avatarUrl"].as_str().map(String::from);
    let signature = user["signature"].as_str().map(String::from);
    let playlist_count = user["playlistCount"].as_i64().unwrap_or(0) as i32;
    let follows = user["follows"].as_i64().unwrap_or(0) as i32;
    let followeds = user["followeds"].as_i64().unwrap_or(0) as i32;

    UserProfile {
        id,
        nickname,
        avatarUrl: avatar_url,
        signature,
        playlistCount: playlist_count,
        follows,
        followeds,
    }
}

pub fn parse_comment(c: &Value) -> CommentItem {
    let id = c["commentId"]
        .as_i64()
        .or_else(|| c["id"].as_i64())
        .unwrap_or(0);
    let content = c["content"].as_str().unwrap_or_default().to_string();
    let user = c["user"]["nickname"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let avatar = c["user"]["avatarUrl"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    // Display-time text only; never fall back to the raw numeric `time` value
    // (that would stuff "1413530574252" into a display string).
    let time = c["timeStr"].as_str().map(String::from).unwrap_or_default();
    let liked_count = c["likedCount"].as_i64().unwrap_or(0) as i32;
    let liked = c["liked"].as_bool().unwrap_or(false);
    let reply_count = c["replyCount"].as_i64().unwrap_or(0) as i32;

    let be_replied = c["beReplied"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|r| CommentReply {
                    userId: r["user"]["userId"].as_i64().unwrap_or(0),
                    nickname: r["user"]["nickname"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    content: r["content"].as_str().unwrap_or_default().to_string(),
                })
                .collect()
        })
        .unwrap_or_default();

    let user_id = c["user"]["userId"].as_i64().unwrap_or(0);
    let time_ms = c["time"].as_i64().unwrap_or(0);
    let parent_comment_id = c["parentCommentId"].as_i64().unwrap_or(0);
    // v2 comments carry `ipLocation` as an object ({ip, location, userId});
    // older responses may use a plain string.
    let ip_location = if let Some(s) = c["ipLocation"].as_str() {
        s.to_string()
    } else {
        c["ipLocation"]["location"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    let is_hot = c["hot"].as_bool().unwrap_or(false);

    CommentItem {
        id,
        content,
        user,
        avatar,
        time,
        likedCount: liked_count,
        liked,
        replyCount: reply_count,
        beReplied: be_replied,
        userId: user_id,
        timeMs: time_ms,
        parentCommentId: parent_comment_id,
        ipLocation: ip_location,
        isHot: is_hot,
        topReplies: vec![],
    }
}

pub fn parse_video_item(v: &Value) -> VideoItem {
    let id = v["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| v["id"].as_str().map(String::from))
        .or_else(|| v["vid"].as_str().map(String::from))
        .unwrap_or_default();

    let title = v["name"]
        .as_str()
        .or_else(|| v["title"].as_str())
        .unwrap_or_default()
        .to_string();

    let cover_url = v["cover"]
        .as_str()
        .or_else(|| v["coverUrl"].as_str())
        .map(String::from);

    let duration_ms = v["duration"]
        .as_i64()
        .or_else(|| v["durationms"].as_i64())
        .unwrap_or(0);

    let creators = v["artists"]
        .as_array()
        .or_else(|| v["creator"].as_array())
        .map(|arr| arr.iter().map(parse_artist).collect())
        .unwrap_or_default();

    let description = v["desc"]
        .as_str()
        .or_else(|| v["description"].as_str())
        .map(String::from);

    let play_count = v["playCount"].as_i64();

    VideoItem {
        id,
        title,
        coverUrl: cover_url,
        durationMs: duration_ms,
        creators,
        description,
        playCount: play_count,
    }
}

pub fn parse_dj_radio(d: &Value) -> DjRadio {
    let id = d["id"].as_i64().map(|n| n.to_string()).unwrap_or_default();

    let title = d["name"].as_str().unwrap_or_default().to_string();
    let cover_url = d["picUrl"].as_str().map(String::from);
    let description = d["desc"].as_str().map(String::from);
    let creator = if d["dj"].is_object() {
        Some(parse_social_user(&d["dj"]))
    } else {
        None
    };
    let program_count = d["programCount"].as_i64().map(|n| n as i32);

    DjRadio {
        id,
        title,
        coverUrl: cover_url,
        description,
        creator,
        programCount: program_count,
    }
}

pub fn parse_dj_program(p: &Value) -> DjProgram {
    let id = p["id"].as_i64().map(|n| n.to_string()).unwrap_or_default();

    let title = p["name"].as_str().unwrap_or_default().to_string();
    let radio_id = p["radio"]["id"].as_i64().map(|n| n.to_string());
    let track = parse_track(&p["mainSong"]);
    let description = p["description"].as_str().map(String::from);
    let published_at = p["createTime"].as_i64();

    DjProgram {
        id,
        title,
        radioId: radio_id,
        track,
        description,
        publishedAtEpochMs: published_at,
    }
}

pub fn parse_banner(b: &Value) -> Banner {
    Banner {
        id: b["bannerId"]
            .as_str()
            .map(String::from)
            .or_else(|| b["targetId"].as_i64().map(|n| n.to_string()))
            .unwrap_or_default(),
        imageUrl: b["pic"]
            .as_str()
            .or_else(|| b["imageUrl"].as_str())
            .unwrap_or_default()
            .to_string(),
        title: b["typeTitle"].as_str().unwrap_or_default().to_string(),
        targetType: b["targetType"].as_i64().unwrap_or(0) as i32,
        targetId: b["targetId"]
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| b["targetId"].as_str().map(String::from))
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `/api/artist/head/info/get` 只返回 avatar/cover，且是明文 http。
    #[test]
    fn catalog_artist_reads_avatar_from_artist_detail_payload() {
        let artist = parse_catalog_artist(&json!({
            "id": 6452,
            "name": "周杰伦",
            "avatar": "http://p4.music.126.net/avatar==/109951169164936940.jpg",
            "cover": "http://p3.music.126.net/cover==/109951169164936450.jpg",
            "briefDesc": "bio",
            "albumSize": 49,
            "musicSize": 591,
            "alias": ["Jay Chou"]
        }));

        assert_eq!(artist.id, "6452");
        assert_eq!(
            artist.avatarUrl.as_deref(),
            Some("https://p4.music.126.net/avatar==/109951169164936940.jpg")
        );
        assert_eq!(artist.description.as_deref(), Some("bio"));
        assert_eq!(artist.albumCount, Some(49));
        assert_eq!(artist.trackCount, Some(591));
    }

    /// 列表/搜索接口仍然使用 picUrl，且已经带 https。
    #[test]
    fn catalog_artist_reads_pic_url_from_list_payload() {
        let artist = parse_catalog_artist(&json!({
            "id": "3685",
            "name": "林宥嘉",
            "picUrl": "https://p3.music.126.net/pic==/1.jpg",
            "img1v1Url": "https://p4.music.126.net/img==/2.jpg"
        }));

        assert_eq!(
            artist.avatarUrl.as_deref(),
            Some("https://p3.music.126.net/pic==/1.jpg")
        );
    }

    #[test]
    fn catalog_artist_falls_back_to_cover_and_skips_blank_fields() {
        let artist = parse_catalog_artist(&json!({
            "id": 1,
            "name": "A",
            "avatar": "   ",
            "cover": "http://p3.music.126.net/cover==/3.jpg"
        }));

        assert_eq!(
            artist.avatarUrl.as_deref(),
            Some("https://p3.music.126.net/cover==/3.jpg")
        );
    }
}
