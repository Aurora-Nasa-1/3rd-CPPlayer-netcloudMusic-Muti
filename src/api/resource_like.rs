use super::Query;
use crate::error::Result;
/// 点赞与取消点赞资源
/// 对应 Node.js module/resource_like.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 点赞与取消点赞资源
    /// 对应 /resource/like
    pub async fn resource_like(&self, query: &Query) -> Result<ApiResponse> {
        let t = if query.toggle()? { "like" } else { "unlike" };
        let thread_id = query.action_thread()?;

        let data = json!({
            "threadId": thread_id
        });
        self.request(
            &format!("/api/resource/{}", t),
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
