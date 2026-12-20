use super::Query;
use crate::error::Result;
/// 发送/删除/回复评论
/// 对应 Node.js module/comment.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 发送/删除/回复评论
    /// 对应 /comment
    /// t: 1=发送, 0=删除, 2=回复
    pub async fn comment(&self, query: &Query) -> Result<ApiResponse> {
        let action = match query.get("t") {
            Some("1") => "add",
            Some("0") => "delete",
            Some("2") => "reply",
            _ => {
                return Err(crate::error::NcmError::InvalidParam(
                    "t 必须为 0、1 或 2".into(),
                ))
            }
        };
        let thread_id = query.action_thread()?;
        let mut data = json!({
            "threadId": thread_id
        });
        match action {
            "add" => {
                data["content"] = json!(query.get_or("content", ""));
            }
            "delete" => {
                data["commentId"] = json!(query.get_or("commentId", "0"));
            }
            "reply" => {
                data["commentId"] = json!(query.get_or("commentId", "0"));
                data["content"] = json!(query.get_or("content", ""));
            }
            _ => {}
        }
        self.request(
            &format!("/api/resource/comments/{}", action),
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
