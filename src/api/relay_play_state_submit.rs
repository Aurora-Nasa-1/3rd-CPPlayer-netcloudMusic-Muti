use super::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use rand::Rng;
use serde_json::json;

impl ApiClient {
    /// 提交歌曲播放状态（同步自 cria / Node.js module/relay_play_state_submit.js）
    ///
    /// Query 参数：
    /// - `id`：资源 ID，必填；缺省或空串返回 `NcmError::InvalidParam`；
    /// - `sessionId`：会话 ID，缺省时随机生成 12 位大写字母/数字；
    /// - `progress`：播放进度（秒），缺省 `0`；
    /// - `playMode`：播放模式，缺省 `"list_loop"`；
    /// - `type`：资源类型，缺省 `"song"`。
    pub async fn relay_play_state_submit(&self, query: &Query) -> Result<ApiResponse> {
        let Some(id) = query.get("id").filter(|value| !value.is_empty()) else {
            return Err(NcmError::InvalidParam("缺少必要参数：id".to_string()));
        };
        let session_id = query
            .get("sessionId")
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(generate_session_id);
        let progress = query
            .get("progress")
            .and_then(|value| value.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let progress = if progress.fract() == 0.0 {
            json!(progress as i64)
        } else {
            json!(progress)
        };
        let play_mode = query.get_or("playMode", "list_loop");
        let resource_type = query.get_or("type", "song");
        let play_state_submit_req = json!({
            "resource": {
                "id": id,
                "type": resource_type,
            },
            "progress": progress,
            "sessionId": session_id,
            "playMode": play_mode,
        })
        .to_string();
        let data = json!({
            "playStateSubmitReq": play_state_submit_req,
        });
        self.request(
            "/api/relay/play/state/submit",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}

fn generate_session_id() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..12)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}
