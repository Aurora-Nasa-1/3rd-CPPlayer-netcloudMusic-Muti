use super::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse};
use serde_json::json;

#[track_caller]
fn assert_invalid(result: Result<ApiResponse>) {
    assert!(matches!(result, Err(NcmError::InvalidParam(_))));
}

#[tokio::test]
async fn invalid_actions_fail_before_http() {
    let client = ApiClient::new(None);
    let base = Query::new()
        .param("id", "42")
        .param("mvid", "42")
        .param("rid", "42")
        .param("pid", "42")
        .param("tracks", "12,34")
        .param("cid", "7")
        .param("commentId", "7")
        .param("content", "hello")
        .param("type", "0");

    for value in [
        None,
        Some(""),
        Some(" 1"),
        Some("true"),
        Some("-1"),
        Some("2"),
    ] {
        let mut query = base.clone();
        if let Some(t) = value {
            query = query.param("t", t).param("op", t);
        }
        assert_invalid(client.album_sub(&query).await);
        assert_invalid(client.artist_sub(&query).await);
        assert_invalid(client.dj_sub(&query).await);
        assert_invalid(client.mv_sub(&query).await);
        assert_invalid(client.video_sub(&query).await);
        assert_invalid(client.follow(&query).await);
        assert_invalid(client.broadcast_sub(&query).await);
        assert_invalid(client.comment_like(&query).await);
        assert_invalid(client.resource_like(&query).await);
        assert_invalid(client.playlist_tracks(&query).await);
        if value != Some("2") {
            assert_invalid(client.playlist_subscribe(&query).await);
            assert_invalid(client.comment(&query).await);
        }
    }

    for value in ["", "yes", "TRUE", " 0", "1 ", "2"] {
        let query = base.clone().param("like", value).param("asc", value);
        assert_invalid(client.like(&query).await);
        assert_invalid(client.dj_program(&query).await);
    }

    let event = base.clone().param("t", "1").param("type", "6");
    for query in [
        event.clone(),
        event.clone().param("threadId", ""),
        event.param("threadId", "  "),
        base.clone().param("t", "1").param("type", "99"),
    ] {
        assert_invalid(client.comment(&query).await);
        assert_invalid(client.resource_like(&query).await);
        assert_invalid(client.comment_like(&query).await);
    }

    // relay_play_state_submit 缺少 id 在请求前拦截
    assert_invalid(client.relay_play_state_submit(&Query::new()).await);
    assert_invalid(
        client
            .relay_play_state_submit(&Query::new().param("id", ""))
            .await,
    );
}

#[test]
fn business_code_and_require_success_handle_numbers_and_strings() {
    let ok_str = ApiResponse {
        status: 200,
        body: json!({ "code": "200" }),
        cookie: vec![],
    };
    assert_eq!(ok_str.business_code(), Some(200));
    assert!(ok_str.require_success().is_ok());

    let fail_masked = ApiResponse {
        status: 200,
        body: json!({ "code": 301, "msg": "需要登录" }),
        cookie: vec![],
    };
    assert_eq!(fail_masked.business_code(), Some(301));
    assert!(matches!(
        fail_masked.require_success(),
        Err(NcmError::AuthRequired(_))
    ));
}

#[test]
fn client_session_epoch_advances_on_replace_and_clear() {
    let client = ApiClient::new(Some("MUSIC_U=old".into()));
    let e0 = client.session_epoch();
    assert_eq!(client.cookie_value("MUSIC_U").as_deref(), Some("old"));

    let clone = client.clone();
    assert_eq!(clone.session_epoch(), e0);

    client.set_cookie("MUSIC_U=new".into());
    assert!(clone.session_epoch() > e0);
    assert_eq!(clone.cookie_value("MUSIC_U").as_deref(), Some("new"));

    let e1 = clone.session_epoch();
    clone.clear_cookie();
    assert!(client.session_epoch() > e1);
    assert_eq!(client.cookie(), None);
}
