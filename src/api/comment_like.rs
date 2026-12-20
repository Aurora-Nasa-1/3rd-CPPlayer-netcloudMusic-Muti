use super::Query;
use crate::error::Result;
/// 评论点赞
/// 对应 Node.js module/comment_like.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 评论点赞/取消点赞
    /// 对应 /comment/like
    pub async fn comment_like(&self, query: &Query) -> Result<ApiResponse> {
        let path = if query.toggle()? { "like" } else { "unlike" };
        let thread_id = query.action_thread()?;
        let data = json!({
            "threadId": thread_id,
            "commentId": query.get_or("cid", "0")
        });
        self.request(
            &format!("/api/v1/comment/{}", path),
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
