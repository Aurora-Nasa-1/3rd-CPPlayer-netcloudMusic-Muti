use super::Query;
use crate::error::Result;
/// 收藏/取消收藏歌单
/// 对应 Node.js module/playlist_subscribe.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 收藏/取消收藏歌单
    /// 对应 /playlist/subscribe
    pub async fn playlist_subscribe(&self, query: &Query) -> Result<ApiResponse> {
        let path = match query.get("t") {
            Some("1") => "subscribe",
            Some("0") | Some("2") => "unsubscribe",
            _ => {
                return Err(crate::error::NcmError::InvalidParam(
                    "t 必须为 0、1 或 2".into(),
                ))
            }
        };
        let data = json!({
            "id": query.get_or("id", "0")
        });
        self.request(
            &format!("/api/playlist/{}", path),
            data,
            query.to_option(CryptoType::Eapi),
        )
        .await
    }
}
