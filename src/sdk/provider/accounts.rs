//! User profiles, listening records, library likes, following, cloud library, and authentication.

use super::parsers::{
    parse_album, parse_catalog_artist, parse_dj_radio, parse_playlist, parse_track,
    parse_user_profile, parse_video_item,
};
use crate::api::Query;
use crate::request::ApiClient;
use crate::sdk::models::*;

pub async fn get_user_profile(
    client: &ApiClient,
    req: UserRequest,
) -> Result<UserProfile, Failure> {
    let mut q = Query::new();
    q.params.insert("uid".to_string(), req.id.clone());

    let res = client.user_detail(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    if res.body["profile"].is_object() {
        Ok(parse_user_profile(&res.body["profile"]))
    } else {
        Err(Failure {
            category: "NotFound".to_string(),
            message: format!("User {} not found", req.id),
        })
    }
}

pub async fn get_user_records(
    client: &ApiClient,
    req: UserRecordsRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("uid".to_string(), req.id);
    q.params.insert("type".to_string(), req.r#type.to_string());

    let res = client.user_record(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let record_list = res.body["allData"]
        .as_array()
        .or_else(|| res.body["weekData"].as_array());

    let items = match record_list {
        Some(arr) => arr.iter().map(|item| parse_track(&item["song"])).collect(),
        None => vec![],
    };

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_user_follows(
    client: &ApiClient,
    req: UserListRequest,
) -> Result<ArtistPage, Failure> {
    let mut q = Query::new();
    q.params.insert("uid".to_string(), req.id);
    q.params.insert("limit".to_string(), req.limit.to_string());
    q.params
        .insert("offset".to_string(), req.offset.to_string());

    let res = client.user_follows(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["follow"]
        .as_array()
        .map(|arr| arr.iter().map(parse_catalog_artist).collect())
        .unwrap_or_default();

    let more = res.body["more"].as_bool();

    Ok(ArtistPage {
        items,
        total: None,
        hasMore: more,
    })
}

pub async fn get_user_followeds(
    client: &ApiClient,
    req: UserListRequest,
) -> Result<ArtistPage, Failure> {
    let mut q = Query::new();
    q.params.insert("uid".to_string(), req.id);
    q.params.insert("limit".to_string(), req.limit.to_string());
    q.params
        .insert("offset".to_string(), req.offset.to_string());

    let res = client.user_followeds(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["followeds"]
        .as_array()
        .map(|arr| arr.iter().map(parse_catalog_artist).collect())
        .unwrap_or_default();

    let more = res.body["more"].as_bool();

    Ok(ArtistPage {
        items,
        total: None,
        hasMore: more,
    })
}

pub async fn get_user_cloud(
    client: &ApiClient,
    req: UserListRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());
    q.params
        .insert("offset".to_string(), req.offset.to_string());

    let res = client.user_cloud(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| parse_track(&item["simpleSong"]))
                .collect()
        })
        .unwrap_or_default();

    let has_more = res.body["hasMore"].as_bool();
    let count = res.body["count"].as_i64();

    Ok(TrackPage {
        items,
        total: count,
        hasMore: has_more,
    })
}

pub async fn get_like_list(client: &ApiClient, req: UserRequest) -> Result<IdList, Failure> {
    let mut q = Query::new();
    q.params.insert("uid".to_string(), req.id);

    let res = client.likelist(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["ids"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_i64().map(|n| n.to_string()))
                .collect()
        })
        .unwrap_or_default();

    Ok(IdList { items })
}

pub async fn get_like_list_page(
    client: &ApiClient,
    req: PagedIdRequest,
) -> Result<IdPage, Failure> {
    let all = get_like_list(client, UserRequest { id: req.id }).await?;
    let total = all.items.len();
    let offset = req.offset.max(0) as usize;
    let limit = if req.limit <= 0 {
        30
    } else {
        req.limit as usize
    };
    let items = if offset >= total {
        vec![]
    } else {
        let end = (offset + limit).min(total);
        all.items[offset..end].to_vec()
    };
    let has_more = offset + items.len() < total;
    Ok(IdPage {
        items,
        total: Some(total as i64),
        hasMore: has_more,
    })
}

pub async fn get_user_albums(
    client: &ApiClient,
    req: UserListRequest,
) -> Result<AlbumPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());
    q.params
        .insert("offset".to_string(), req.offset.to_string());

    let res = client.album_sublist(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["data"]
        .as_array()
        .map(|arr| arr.iter().map(parse_album).collect())
        .unwrap_or_default();

    let has_more = res.body["hasMore"].as_bool();
    let count = res.body["count"].as_i64();

    Ok(AlbumPage {
        items,
        total: count,
        hasMore: has_more,
    })
}

/// Map the NetEase VIP info payload to the host's `accountType` / `expiresAtEpochMs`.
///
/// The upstream field names follow `vip_info_v2` (`redVipLevel` / `vipLevel` /
/// `vipType`, `redVipExpireTime` / `expireTime` in epoch milliseconds).  Any unknown
/// or malformed payload degrades to `(None, None)` so the basic account session keeps
/// working even when the VIP endpoint is unavailable.
fn parse_vip_info(data: &serde_json::Value) -> (Option<String>, Option<i64>) {
    let red_level = data["redVipLevel"].as_i64().unwrap_or(0);
    let vip_level = data["vipLevel"].as_i64().unwrap_or(0);
    let vip_type = data["vipType"].as_i64().unwrap_or(0);
    let red_expire = data["redVipExpireTime"].as_i64().filter(|v| *v > 0);
    let expire = data["expireTime"].as_i64().filter(|v| *v > 0);

    // 没有任何会员字段 = 上游返回了未知结构，宁可不填也不要误标成 Free。
    let has_vip_fields = data.get("vipLevel").is_some()
        || data.get("redVipLevel").is_some()
        || data.get("vipType").is_some();
    if !has_vip_fields {
        return (None, None);
    }
    if red_level <= 0 && vip_level <= 0 && vip_type <= 0 {
        return (Some("Free".to_string()), None);
    }
    let tier = if red_level > 0 { "SVIP" } else { "VIP" };
    let expires = match (red_expire, expire) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    };
    (Some(tier.to_string()), expires)
}

pub async fn get_current_account(
    client: &ApiClient,
    _req: Bytes,
) -> Result<AccountSession, Failure> {
    let q = Query::new();
    let res = client.user_account(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    if res.body["profile"].is_object() {
        let p = &res.body["profile"];
        let user_id = p["userId"].as_i64().map(|n| n.to_string());

        // VIP 信息是附加展示数据，失败不影响登录态判定。
        let (account_type, expires_at_epoch_ms) = match user_id.as_deref() {
            Some(uid) if !uid.is_empty() => {
                let mut vip_q = Query::new();
                vip_q.params.insert("uid".to_string(), uid.to_string());
                match client.vip_info_v2(&vip_q).await {
                    Ok(vip) if vip.body["code"].as_i64().unwrap_or(0) == 200 => {
                        parse_vip_info(&vip.body["data"])
                    }
                    _ => (None, None),
                }
            }
            _ => (None, None),
        };

        Ok(AccountSession {
            loggedIn: true,
            userId: user_id,
            nickname: p["nickname"].as_str().map(String::from),
            avatarUrl: p["avatarUrl"].as_str().map(String::from),
            accountType: account_type,
            expiresAtEpochMs: expires_at_epoch_ms,
        })
    } else {
        Ok(AccountSession {
            loggedIn: false,
            userId: None,
            nickname: None,
            avatarUrl: None,
            accountType: None,
            expiresAtEpochMs: None,
        })
    }
}

/// Validate the typed country-code field before mapping it to an upstream query.
fn auth_country_code(req: &AuthActionRequest) -> Result<Option<String>, Failure> {
    let Some(raw) = req.countryCode.as_deref() else {
        return Ok(None);
    };
    if !(1..=4).contains(&raw.len()) || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Failure {
            category: "Runtime".to_string(),
            message: "phone countryCode must contain 1..4 digits".to_string(),
        });
    }
    Ok(Some(raw.to_string()))
}

fn add_auth_country_code(
    query: &mut Query,
    req: &AuthActionRequest,
    upstream_key: &str,
) -> Result<(), Failure> {
    if let Some(country_code) = auth_country_code(req)? {
        query.params.insert(upstream_key.to_string(), country_code);
    }
    Ok(())
}

/// 读取登录风控链接：上游不同接口分别放在 `verifyUrl` / `redirectUrl`。
fn auth_verify_url(body: &serde_json::Value) -> Option<String> {
    body["verifyUrl"]
        .as_str()
        .or_else(|| body["data"]["verifyUrl"].as_str())
        .or_else(|| body["redirectUrl"].as_str())
        .or_else(|| body["data"]["redirectUrl"].as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// 账号风控的判定：`250` 是验证码挑战，`10004` 是邮箱/手机号的「账号有安全风险」。
fn auth_challenge(body: &serde_json::Value, code: Option<i64>) -> bool {
    matches!(code, Some(250) | Some(10004))
        || body["needVerify"].as_bool().unwrap_or(false)
        || auth_verify_url(body).is_some()
}

fn auth_result_from_body(
    body: &serde_json::Value,
    response_cookies: &[String],
) -> AuthActionResult {
    let code = body["code"].as_i64().or_else(|| body["status"].as_i64());
    let cookie = body["cookie"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| {
            if response_cookies.is_empty() {
                None
            } else {
                Some(response_cookies.join("; "))
            }
        });
    let challenge = auth_challenge(body, code);
    AuthActionResult {
        success: code == Some(200) && !challenge,
        code: code.map(|n| n as i32),
        status: code.map(|n| n as i32),
        cookie,
        challenge,
        verifyUrl: auth_verify_url(body),
        message: body["message"]
            .as_str()
            .or_else(|| body["msg"].as_str())
            .map(String::from),
        ..Default::default()
    }
}

fn phone_login_result(body: &serde_json::Value, response_cookies: &[String]) -> AuthActionResult {
    auth_result_from_body(body, response_cookies)
}

/// 从 `AuthActionRequest.extraJson` 中提取 `url` 字段。
fn auth_extra_url(extra_json: Option<&str>) -> Option<String> {
    let raw = extra_json?.trim();
    if raw.is_empty() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    val.get("url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// 严格校验并提取网易云登录二维码里的 `codekey`（接受纯 key 或 `https://music.163.com/...codekey=...`）。
fn extract_netease_qr_login_key(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains("://") {
        // 纯 key 仅允许常见 URL-safe 字符，避免注入到查询串
        return trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
            .then(|| trimmed.to_string());
    }
    let parsed = reqwest::Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "music.163.com" {
        return None;
    }
    parsed
        .query_pairs()
        .find(|(k, _)| k.eq_ignore_ascii_case("codekey"))
        .map(|(_, v)| v.into_owned())
        .filter(|v| {
            !v.is_empty()
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        })
}

/// 严格校验网易云风控验证二维码 URL（仅放行 `https://st.music.163.com/encrypt-pages`）。
fn extract_netease_verify_qr_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let parsed = reqwest::Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host == "st.music.163.com" && parsed.path().starts_with("/encrypt-pages") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

pub async fn authenticate(
    client: &ApiClient,
    req: AuthActionRequest,
) -> Result<AuthActionResult, Failure> {
    match req.action.to_ascii_lowercase().as_str() {
        "qr.key" | "qr_key" | "qrkey" => {
            let q = Query::new();
            let res = client.login_qr_key(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let key = res.body["data"]["unkey"]
                .as_str()
                .or_else(|| res.body["data"]["unikey"].as_str())
                .or_else(|| res.body["unikey"].as_str())
                .or_else(|| res.body["unkey"].as_str())
                .or_else(|| res.body["data"].as_str())
                .map(String::from);
            let code = res.body["code"]
                .as_i64()
                .or_else(|| res.body["data"]["code"].as_i64())
                .map(|n| n as i32);
            let success = key.is_some();
            Ok(AuthActionResult {
                success,
                code,
                status: code,
                key,
                message: res.body["message"].as_str().map(String::from),
                ..Default::default()
            })
        }
        "qr.create" | "qr_create" | "qrcreate" => {
            let mut q = Query::new();
            if let Some(k) = &req.key {
                q.params.insert("key".to_string(), k.clone());
            }
            q.params.insert("qrimg".to_string(), "true".to_string());
            let res = client.login_qr_create(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let url = res.body["data"]["qrurl"]
                .as_str()
                .map(String::from)
                .or_else(|| {
                    req.key
                        .as_ref()
                        .map(|k| format!("https://music.163.com/login?codekey={}", k))
                });
            let img = res.body["data"]["qrimg"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from);
            let success = url.is_some() || img.is_some();
            Ok(AuthActionResult {
                success,
                code: Some(200),
                status: Some(200),
                url,
                imageBase64: img,
                ..Default::default()
            })
        }
        "qr.check" | "qr_check" | "qrcheck" => {
            let mut q = Query::new();
            if let Some(k) = req.key {
                q.params.insert("key".to_string(), k);
            }
            let res = client.login_qr_check(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let code = res.body["code"]
                .as_i64()
                .or_else(|| res.body["status"].as_i64());
            let cookie = res.body["cookie"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| {
                    if !res.cookie.is_empty() {
                        Some(res.cookie.join("; "))
                    } else {
                        None
                    }
                });
            Ok(AuthActionResult {
                success: code == Some(803),
                code: code.map(|n| n as i32),
                status: code.map(|n| n as i32),
                cookie,
                message: res.body["message"].as_str().map(String::from),
                ..Default::default()
            })
        }
        "qr.scan" | "qr_scan" | "qrscan" => {
            let extra_url = auth_extra_url(req.extraJson.as_deref());
            let candidate = extra_url
                .as_deref()
                .or(req.key.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| Failure {
                    category: "Validation".to_string(),
                    message: "qr.scan requires key or extraJson.url".to_string(),
                })?;

            if let Some(verify_url) = extract_netease_verify_qr_url(candidate) {
                return Ok(AuthActionResult {
                    success: true,
                    code: Some(200),
                    status: Some(200),
                    url: Some(verify_url.clone()),
                    verifyUrl: Some(verify_url),
                    challenge: true,
                    message: Some("请在安全验证页面完成核验".to_string()),
                    ..Default::default()
                });
            }

            if let Some(codekey) = extract_netease_qr_login_key(candidate) {
                let confirm_url = format!("https://music.163.com/login?codekey={}", codekey);
                return Ok(AuthActionResult {
                    success: true,
                    code: Some(801),
                    status: Some(801),
                    key: Some(codekey),
                    url: Some(confirm_url.clone()),
                    verifyUrl: Some(confirm_url),
                    challenge: true,
                    message: Some("请在官方确认页完成授权登录".to_string()),
                    ..Default::default()
                });
            }

            Err(Failure {
                category: "Validation".to_string(),
                message: "Unsupported or untrusted NetEase QR payload".to_string(),
            })
        }
        "qr.confirm" | "qr_confirm" | "qrconfirm" => {
            let extra_url = auth_extra_url(req.extraJson.as_deref());
            let candidate = req
                .key
                .as_deref()
                .or(extra_url.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| Failure {
                    category: "Validation".to_string(),
                    message: "qr.confirm requires key or extraJson.url".to_string(),
                })?;
            let codekey = extract_netease_qr_login_key(candidate).ok_or_else(|| Failure {
                category: "Validation".to_string(),
                message: "Invalid NetEase login QR codekey".to_string(),
            })?;
            let confirm_url = format!("https://music.163.com/login?codekey={}", codekey);
            // 上游 Node.js API 未封装官方移动端确认接口，先返回 challenge=true + 官方确认页 URL，
            // 由宿主进入受控网页等待页完成授权；后续抓包核实原生接口后再切直连。
            Ok(AuthActionResult {
                success: false,
                code: Some(802),
                status: Some(802),
                key: Some(codekey),
                url: Some(confirm_url.clone()),
                verifyUrl: Some(confirm_url),
                challenge: true,
                message: Some("请在官方网页确认页点击确认登录".to_string()),
                ..Default::default()
            })
        }
        "qr.cancel" | "qr_cancel" | "qrcancel" => Ok(AuthActionResult {
            success: true,
            code: Some(200),
            status: Some(200),
            key: req.key,
            message: Some("已取消授权".to_string()),
            ..Default::default()
        }),
        "login.phone" | "login_phone" | "cellphone" | "phone" => {
            let mut q = Query::new();
            add_auth_country_code(&mut q, &req, "countrycode")?;
            if let Some(phone) = req.phone {
                q.params.insert("phone".to_string(), phone);
            }
            if let Some(pwd) = req.password {
                q.params.insert(
                    if req.md5 { "md5_password" } else { "password" }.to_string(),
                    pwd,
                );
            }
            if let Some(captcha) = req.captcha {
                q.params.insert("captcha".to_string(), captcha);
            }
            let res = client.login_cellphone(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            Ok(phone_login_result(&res.body, &res.cookie))
        }
        "login.email" | "login_email" | "email" => {
            let mut q = Query::new();
            if let Some(email) = req.email {
                q.params.insert("email".to_string(), email);
            }
            if let Some(pwd) = req.password {
                q.params.insert(
                    if req.md5 { "md5_password" } else { "password" }.to_string(),
                    pwd,
                );
            }
            let res = client.login(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            Ok(auth_result_from_body(&res.body, &res.cookie))
        }
        "captcha.send" | "captcha_send" | "captcha_sent" => {
            let mut q = Query::new();
            add_auth_country_code(&mut q, &req, "ctcode")?;
            if let Some(phone) = req.phone {
                q.params.insert("phone".to_string(), phone);
            }
            let res = client.captcha_sent(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            Ok(auth_result_from_body(&res.body, &res.cookie))
        }
        "login.anonymous" | "login_anonymous" | "anonymous" => {
            let q = Query::new();
            let res = client.register_anonimous(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let code = res.body["code"].as_i64();
            let cookie = res.body["cookie"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| {
                    if !res.cookie.is_empty() {
                        Some(res.cookie.join("; "))
                    } else {
                        None
                    }
                });
            Ok(AuthActionResult {
                success: code == Some(200) || cookie.is_some(),
                code: code.map(|n| n as i32),
                status: code.map(|n| n as i32),
                cookie,
                message: res.body["message"]
                    .as_str()
                    .or_else(|| res.body["msg"].as_str())
                    .map(String::from),
                ..Default::default()
            })
        }
        "logout" => {
            let q = Query::new();
            let res = client.logout(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let code = res.body["code"].as_i64();
            Ok(AuthActionResult {
                success: code == Some(200) || code.is_none(),
                code: code.map(|n| n as i32),
                status: code.map(|n| n as i32),
                ..Default::default()
            })
        }
        "verify.url" | "verify_url" => {
            let mut q = Query::new();
            if let Some(vid) = req.verifyId {
                q.params.insert("verifyId".to_string(), vid);
            }
            let res = client.verify_get_qr(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let code = res.body["code"].as_i64();
            let qr_code = res.body["data"]["qrCode"].as_str().map(String::from);
            let qr_url = res.body["data"]["qrurl"].as_str().map(String::from);
            Ok(AuthActionResult {
                success: code == Some(200) || qr_url.is_some(),
                code: code.map(|n| n as i32),
                status: code.map(|n| n as i32),
                key: qr_code,
                url: qr_url,
                message: res.body["message"].as_str().map(String::from),
                ..Default::default()
            })
        }
        "verify.check" | "verify_check" => {
            let mut q = Query::new();
            if let Some(k) = req.key {
                q.params.insert("qr".to_string(), k);
            }
            let res = client.verify_qrcodestatus(&q).await.map_err(|e| Failure {
                category: "Authentication".to_string(),
                message: e.to_string(),
            })?;
            let code = res.body["code"].as_i64();
            let cookie = res.body["cookie"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| {
                    if !res.cookie.is_empty() {
                        Some(res.cookie.join("; "))
                    } else {
                        None
                    }
                });
            Ok(AuthActionResult {
                success: code == Some(200) || code == Some(803),
                code: code.map(|n| n as i32),
                status: code.map(|n| n as i32),
                cookie,
                message: res.body["message"].as_str().map(String::from),
                ..Default::default()
            })
        }
        _ => Err(Failure {
            category: "Unsupported".to_string(),
            message: format!("Unsupported auth action: {}", req.action),
        }),
    }
}

pub async fn update_user_profile(
    client: &ApiClient,
    req: UserProfileUpdateRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    if let Some(nick) = req.nickname {
        q.params.insert("nickname".to_string(), nick);
    }
    if let Some(sig) = req.signature {
        q.params.insert("signature".to_string(), sig);
    }
    if let Some(gender) = req.gender {
        q.params.insert("gender".to_string(), gender.to_string());
    }
    if let Some(birthday) = req.birthdayEpochMs {
        q.params
            .insert("birthday".to_string(), birthday.to_string());
    }
    if let Some(province) = req.province {
        q.params
            .insert("province".to_string(), province.to_string());
    }
    if let Some(city) = req.city {
        q.params.insert("city".to_string(), city.to_string());
    }

    let res = client.user_update(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: None,
    })
}

pub async fn daily_signin(client: &ApiClient, _req: Bytes) -> Result<SigninResult, Failure> {
    let q = Query::new();
    let res = client.daily_signin(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    let point = res.body["point"].as_i64().map(|n| n as i32);
    Ok(SigninResult {
        success: code == 200,
        points: point,
    })
}

pub async fn follow_user(
    client: &ApiClient,
    req: FollowUserRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("id".to_string(), req.id.clone());
    q.params.insert(
        "t".to_string(),
        if req.followed { "1" } else { "0" }.to_string(),
    );

    let res = client.follow(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: Some(req.id),
    })
}

pub async fn get_recent_tracks(client: &ApiClient, req: PageRequest) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client.record_recent_song(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["data"]["list"]
        .as_array()
        .map(|arr| arr.iter().map(|item| parse_track(&item["data"])).collect())
        .unwrap_or_default();

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_recent_albums(client: &ApiClient, req: PageRequest) -> Result<AlbumPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client.record_recent_album(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["data"]["list"]
        .as_array()
        .map(|arr| arr.iter().map(|item| parse_album(&item["data"])).collect())
        .unwrap_or_default();

    Ok(AlbumPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_recent_playlists(
    client: &ApiClient,
    req: PageRequest,
) -> Result<PlaylistPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client
        .record_recent_playlist(&q)
        .await
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let items = res.body["data"]["list"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| parse_playlist(&item["data"]))
                .collect()
        })
        .unwrap_or_default();

    Ok(PlaylistPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_recent_videos(client: &ApiClient, req: PageRequest) -> Result<VideoPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client.record_recent_video(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["data"]["list"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| parse_video_item(&item["data"]))
                .collect()
        })
        .unwrap_or_default();

    Ok(VideoPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_recent_dj_radios(
    client: &ApiClient,
    req: PageRequest,
) -> Result<DjRadioPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client.record_recent_dj(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["data"]["list"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| parse_dj_radio(&item["data"]))
                .collect()
        })
        .unwrap_or_default();

    Ok(DjRadioPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn cloud_import(
    client: &ApiClient,
    req: CloudImportRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("songid".to_string(), req.id.clone());
    q.params.insert("adjustid".to_string(), req.matchId);

    let res = client.cloud_match(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: Some(req.id),
    })
}

pub async fn cloud_match(
    client: &ApiClient,
    req: CloudMatchRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("userId".to_string(), req.userId);
    q.params.insert("songId".to_string(), req.id.clone());
    q.params.insert("adjustId".to_string(), req.adjustId);

    let res = client.cloud_match(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: Some(req.id),
    })
}

pub async fn delete_user_cloud(
    client: &ApiClient,
    req: BatchRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    for (i, id) in req.ids.iter().enumerate() {
        q.params.insert(format!("songid[{}]", i), id.clone());
    }

    let res = client.user_cloud_del(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: None,
    })
}

pub async fn get_user_bindings(
    client: &ApiClient,
    req: UserRequest,
) -> Result<AccountBindingPage, Failure> {
    let mut q = Query::new();
    q.params.insert("uid".to_string(), req.id);

    let res = client.user_binding(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let mut items = vec![];
    if let Some(arr) = res.body["bindings"].as_array() {
        for b in arr {
            items.push(AccountBinding {
                id: b["id"].as_i64().map(|n| n.to_string()).unwrap_or_default(),
                r#type: b["type"]
                    .as_i64()
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                name: None,
                maskedAccount: None,
            });
        }
    }

    Ok(AccountBindingPage { items })
}

pub async fn bind_phone(
    client: &ApiClient,
    req: PhoneBindingRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("cellphone".to_string(), req.phone);
    q.params.insert("countrycode".to_string(), req.countryCode);
    q.params.insert("captcha".to_string(), req.captcha);

    let res = client
        .cellphone_existence_check(&q)
        .await
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: None,
    })
}

pub async fn replace_phone(
    client: &ApiClient,
    req: PhoneReplacementRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("phone".to_string(), req.phone);
    q.params.insert("countrycode".to_string(), req.countryCode);
    q.params.insert("captcha".to_string(), req.captcha);
    q.params.insert("oldcaptcha".to_string(), req.oldCaptcha);

    let res = client.user_replacephone(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: None,
    })
}

pub async fn like_song(
    client: &ApiClient,
    req: SongLikeRequest,
) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("id".to_string(), req.id.clone());
    q.params.insert("like".to_string(), req.liked.to_string());

    let res = client.like(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(MutationResult {
        success: code == 200,
        id: Some(req.id),
    })
}

pub async fn dislike_song(client: &ApiClient, req: IdRequest) -> Result<MutationResult, Failure> {
    let mut q = Query::new();
    q.params.insert("id".to_string(), req.id.clone());

    let res = client.fm_trash(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    Ok(MutationResult {
        success: res.business_code() == Some(200),
        id: Some(req.id),
    })
}

pub async fn dislike_recommendation(
    client: &ApiClient,
    req: DislikeFeedbackRequest,
) -> Result<DislikeFeedbackResult, Failure> {
    let scene = req.scene.trim().to_ascii_lowercase();
    let mut q = Query::new();
    q.params.insert("id".to_string(), req.id.clone());

    if scene == "daily" || scene == "home_daily" || scene == "daily_recommend" {
        let res = client.recommend_songs_dislike(&q).await.map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;
        let code = res.body["code"].as_i64().unwrap_or(0);
        let replacement_tracks = extract_replacement_tracks(&res.body);
        return Ok(DislikeFeedbackResult {
            success: code == 200,
            id: Some(req.id),
            replacementTracks: replacement_tracks,
        });
    }

    let time_secs = req.playedSeconds.unwrap_or(25).max(0);
    q.params.insert("time".to_string(), time_secs.to_string());
    let res = client.fm_trash(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;
    let code = res.body["code"].as_i64().unwrap_or(0);
    Ok(DislikeFeedbackResult {
        success: code == 200,
        id: Some(req.id),
        replacementTracks: Vec::new(),
    })
}

fn extract_replacement_tracks(body: &serde_json::Value) -> Vec<Track> {
    let data = &body["data"];
    if let Some(arr) = data.as_array() {
        return arr
            .iter()
            .filter(|item| item.is_object())
            .map(parse_track)
            .filter(|t| !t.id.is_empty() && !t.title.is_empty())
            .collect();
    }
    if data.is_object() {
        let candidate = if data.get("song").is_some_and(|v| v.is_object()) {
            &data["song"]
        } else {
            data
        };
        let track = parse_track(candidate);
        if !track.id.is_empty() && !track.title.is_empty() {
            return vec![track];
        }
    }
    Vec::new()
}

pub async fn get_listening_stats(
    client: &ApiClient,
    req: ListeningStatsRequest,
) -> Result<ListeningStats, Failure> {
    let range = match req.range.as_str() {
        "week" | "month" | "year" => req.range.clone(),
        _ => "month".to_string(),
    };

    let mut rank_q = Query::new();
    rank_q.params.insert("type".to_string(), range.clone());
    let rank_tracks = match client.listen_data_song_play_rank(&rank_q).await {
        Ok(res) if res.business_code() == Some(200) => {
            let list = res.body["data"]["list"]
                .as_array()
                .or_else(|| res.body["data"]["songs"].as_array())
                .or_else(|| res.body["data"].as_array());
            list.map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let song_val = item
                            .get("song")
                            .or_else(|| item.get("simpleSong"))
                            .unwrap_or(item);
                        let track = parse_track(song_val);
                        if track.id.is_empty() || track.title.is_empty() {
                            return None;
                        }
                        let play_count = item
                            .get("playCount")
                            .or_else(|| item.get("count"))
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0);
                        let score = item
                            .get("score")
                            .and_then(|v| v.as_i64())
                            .map(|n| n as i32);
                        Some(RankedTrack {
                            track,
                            playCount: play_count,
                            score,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
        }
        _ => Vec::new(),
    };

    let mut total_play_count: Option<i64> = None;
    let mut total_duration_ms: Option<i64> = None;
    if let Ok(res) = client.listen_data_total(&Query::new()).await {
        if res.business_code() == Some(200) {
            let data = &res.body["data"];
            total_play_count = data
                .get("totalPlayCount")
                .or_else(|| data.get("playCount"))
                .or_else(|| data.get("listenCount"))
                .and_then(|v| v.as_i64());
            total_duration_ms = data
                .get("totalPlayDuration")
                .or_else(|| data.get("duration"))
                .and_then(|v| v.as_i64())
                .map(|v| if v > 0 && v < 10_000_000 { v * 1000 } else { v });
        }
    }

    if range != "year" && total_duration_ms.is_none() {
        let mut rt_q = Query::new();
        rt_q.params.insert("type".to_string(), range.clone());
        if let Ok(res) = client.listen_data_realtime_report(&rt_q).await {
            if res.business_code() == Some(200) {
                let data = &res.body["data"];
                total_duration_ms = data
                    .get("totalDuration")
                    .or_else(|| data.get("duration"))
                    .or_else(|| data.get("listenTime"))
                    .and_then(|v| v.as_i64())
                    .map(|v| if v > 0 && v < 10_000_000 { v * 1000 } else { v });
                if total_play_count.is_none() {
                    total_play_count = data
                        .get("totalPlayCount")
                        .or_else(|| data.get("playCount"))
                        .and_then(|v| v.as_i64());
                }
            }
        }
    }

    let today_play_count = match client.listen_data_today_song(&Query::new()).await {
        Ok(res) if res.business_code() == Some(200) => res.body["data"]["songs"]
            .as_array()
            .or_else(|| res.body["data"].as_array())
            .map(|arr| arr.len() as i32)
            .or_else(|| res.body["data"]["count"].as_i64().map(|n| n as i32)),
        _ => None,
    };

    Ok(ListeningStats {
        range,
        totalPlayCount: total_play_count,
        totalDurationMs: total_duration_ms,
        todayPlayCount: today_play_count,
        rankTracks: rank_tracks,
    })
}

pub async fn get_dislike_list(
    client: &ApiClient,
    req: PageRequest,
) -> Result<TrackPage, Failure> {
    let res = client.dislike_list(&Query::new()).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    if res.business_code().is_some_and(|code| code != 200) {
        let msg = res.body["msg"]
            .as_str()
            .or_else(|| res.body["message"].as_str())
            .unwrap_or("Failed to load dislike list")
            .to_string();
        return Err(Failure {
            category: if res.business_code() == Some(301) {
                "Authentication".to_string()
            } else {
                "Network".to_string()
            },
            message: msg,
        });
    }

    let raw_list = res.body["data"]["list"]
        .as_array()
        .or_else(|| res.body["data"]["songs"].as_array())
        .or_else(|| res.body["data"].as_array())
        .or_else(|| res.body["songs"].as_array());

    let all: Vec<Track> = raw_list
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let song_val = item
                        .get("song")
                        .or_else(|| item.get("track"))
                        .or_else(|| item.get("simpleSong"))
                        .unwrap_or(item);
                    let track = parse_track(song_val);
                    if track.id.is_empty() || track.title.is_empty() {
                        None
                    } else {
                        Some(track)
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let total = all.len();
    let start = (req.offset.max(0) as usize).min(total);
    let end = start.saturating_add(req.limit.max(0) as usize).min(total);
    Ok(TrackPage {
        items: all[start..end].to_vec(),
        total: Some(total as i64),
        hasMore: Some(end < total),
    })
}

#[cfg(test)]
mod phone_auth_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_country_code_validates_and_maps_to_upstream_parameter_names() {
        let req = AuthActionRequest {
            action: "login.phone".to_string(),
            countryCode: Some("44".to_string()),
            ..Default::default()
        };
        assert_eq!(auth_country_code(&req).unwrap().as_deref(), Some("44"));

        let four_digits = AuthActionRequest {
            countryCode: Some("1234".to_string()),
            ..Default::default()
        };
        assert_eq!(
            auth_country_code(&four_digits).unwrap().as_deref(),
            Some("1234")
        );

        for invalid_code in ["", "+44", "12345", "4x"] {
            let invalid = AuthActionRequest {
                countryCode: Some(invalid_code.to_string()),
                ..Default::default()
            };
            assert_eq!(
                auth_country_code(&invalid).unwrap_err().category,
                "Runtime",
                "invalid country code: {invalid_code}"
            );
        }

        let mut login = Query::new();
        add_auth_country_code(&mut login, &req, "countrycode").unwrap();
        assert_eq!(
            login.params.get("countrycode").map(String::as_str),
            Some("44")
        );
        let mut captcha = Query::new();
        add_auth_country_code(&mut captcha, &req, "ctcode").unwrap();
        assert_eq!(captcha.params.get("ctcode").map(String::as_str), Some("44"));

        let omitted = AuthActionRequest::default();
        assert_eq!(auth_country_code(&omitted).unwrap(), None);
        let mut default_query = Query::new();
        add_auth_country_code(&mut default_query, &omitted, "countrycode").unwrap();
        assert!(!default_query.params.contains_key("countrycode"));
    }

    #[test]
    fn phone_login_result_returns_success_and_cookie_from_response_headers() {
        let result = phone_login_result(
            &json!({ "code": 200, "msg": "ok" }),
            &["MUSIC_U=token".to_string(), "NMTID=abc".to_string()],
        );
        assert!(result.success);
        assert_eq!(result.code, Some(200));
        assert_eq!(result.status, Some(200));
        assert_eq!(result.cookie.as_deref(), Some("MUSIC_U=token; NMTID=abc"));
        assert_eq!(result.message.as_deref(), Some("ok"));
    }

    #[test]
    fn phone_login_result_preserves_challenge_without_claiming_success() {
        let result = phone_login_result(
            &json!({ "code": 250, "data": { "verifyUrl": "https://example.test/verify" } }),
            &[],
        );
        assert!(!result.success);
        assert!(result.challenge);
        assert_eq!(result.code, Some(250));
        assert_eq!(
            result.verifyUrl.as_deref(),
            Some("https://example.test/verify")
        );
        assert!(result.cookie.is_none());

        let flag_only = phone_login_result(&json!({ "code": 200, "needVerify": true }), &[]);
        assert!(flag_only.challenge);
        assert!(!flag_only.success);
    }

    #[test]
    fn phone_login_result_does_not_treat_failure_as_success_and_body_cookie_wins() {
        let result = phone_login_result(
            &json!({ "status": 401, "cookie": "body-cookie", "message": "denied" }),
            &["header-cookie".to_string()],
        );
        assert!(!result.success);
        assert!(!result.challenge);
        assert_eq!(result.code, Some(401));
        assert_eq!(result.cookie.as_deref(), Some("body-cookie"));
        assert_eq!(result.message.as_deref(), Some("denied"));
    }

    #[test]
    fn email_login_result_maps_redirect_url_to_verify_url() {
        let result = auth_result_from_body(
            &json!({
                "code": 10004,
                "loginType": 0,
                "message": "账号有安全风险",
                "redirectUrl": "https://id.163.com/mail/stable.html?username=a%40b.c"
            }),
            &[],
        );
        assert!(!result.success);
        assert!(result.challenge);
        assert_eq!(result.code, Some(10004));
        assert_eq!(
            result.verifyUrl.as_deref(),
            Some("https://id.163.com/mail/stable.html?username=a%40b.c")
        );
        assert!(result.cookie.is_none());
    }

    #[test]
    fn email_login_result_reads_nested_redirect_url_and_reports_password_error() {
        let nested = auth_result_from_body(
            &json!({ "code": 250, "data": { "redirectUrl": "https://example.test/verify" } }),
            &[],
        );
        assert!(nested.challenge);
        assert!(!nested.success);
        assert_eq!(
            nested.verifyUrl.as_deref(),
            Some("https://example.test/verify")
        );

        let bad_password = auth_result_from_body(
            &json!({ "code": 502, "msg": "账号或密码错误", "message": "账号或密码错误" }),
            &[],
        );
        assert!(!bad_password.success);
        assert!(!bad_password.challenge);
        assert_eq!(bad_password.message.as_deref(), Some("账号或密码错误"));
    }
}

#[cfg(test)]
mod vip_info_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn vip_info_maps_tier_and_max_expiry() {
        let (tier, expiry) = parse_vip_info(&json!({
            "vipLevel": 3,
            "redVipLevel": 0,
            "vipType": 1,
            "expireTime": 1767225600000i64,
            "redVipExpireTime": 0
        }));
        assert_eq!(tier.as_deref(), Some("VIP"));
        assert_eq!(expiry, Some(1767225600000));

        let (tier, expiry) = parse_vip_info(&json!({
            "vipLevel": 0,
            "redVipLevel": 5,
            "expireTime": 1767225600000i64,
            "redVipExpireTime": 1798761600000i64
        }));
        assert_eq!(tier.as_deref(), Some("SVIP"));
        assert_eq!(expiry, Some(1798761600000));
    }

    #[test]
    fn vip_info_degrades_for_unknown_payload() {
        let (tier, expiry) = parse_vip_info(&json!({ "code": 200, "message": "ok" }));
        assert_eq!(tier, None);
        assert_eq!(expiry, None);

        let (tier, expiry) = parse_vip_info(&json!({
            "vipLevel": 0,
            "redVipLevel": 0,
            "vipType": 0
        }));
        assert_eq!(tier.as_deref(), Some("Free"));
        assert_eq!(expiry, None);

        let (tier, expiry) = parse_vip_info(&json!({
            "vipLevel": 1,
            "expireTime": "not-a-number"
        }));
        assert_eq!(tier.as_deref(), Some("VIP"));
        assert_eq!(expiry, None);
    }
}
