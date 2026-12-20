use super::Query;
use crate::error::Result;
/// 收藏/取消收藏歌手
/// 对应 Node.js module/artist_sub.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 收藏/取消收藏歌手
    /// 对应 /artist/sub
    pub async fn artist_sub(&self, query: &Query) -> Result<ApiResponse> {
        let path = query.subscription_action()?;
        let id = query.get_or("id", "0");
        let data = json!({
            "artistId": id,
            "artistIds": format!("[{}]", id)
        });
        self.request(
            &format!("/api/artist/{}", path),
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
