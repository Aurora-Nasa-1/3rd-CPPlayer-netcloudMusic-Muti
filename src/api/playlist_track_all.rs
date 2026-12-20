use super::Query;
use crate::error::{NcmError, Result};
/// 歌单所有歌曲
/// 对应 Node.js module/playlist_track_all.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Debug, Serialize)]
struct TrackId {
    id: u64,
}

/// 一次歌单详情中的有序歌曲 ID 快照。克隆共享列表，刷新歌单时重建；
/// 越界取页返回空页，不崩溃也不发空 ID 请求。
#[derive(Clone, Debug)]
pub struct PlaylistSnapshot(Arc<Vec<TrackId>>);

impl PlaylistSnapshot {
    /// 从 `ApiClient::playlist_detail` 的回包构造快照。
    pub fn from_detail(response: &ApiResponse) -> Result<Self> {
        response.require_success()?;
        let items = response
            .body
            .pointer("/playlist/trackIds")
            .and_then(Value::as_array)
            .ok_or_else(|| NcmError::Api {
                code: 502,
                msg: "Missing playlist.trackIds".into(),
            })?;
        let ids = items
            .iter()
            .map(|item| {
                let value = &item["id"];
                value
                    .as_u64()
                    .or_else(|| value.as_str()?.parse().ok())
                    .filter(|id| *id > 0)
                    .map(|id| TrackId { id })
                    .ok_or_else(|| NcmError::Api {
                        code: 502,
                        msg: "Invalid playlist track ID".into(),
                    })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self(Arc::new(ids)))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// 一页歌单曲目，外加同一次歌单详情里的总数与是否还有下一页。
pub struct PlaylistTrackPage {
    pub response: ApiResponse,
    /// 歌单 `trackIds` 总数（不是本页条数）。
    pub total: i64,
    pub has_more: bool,
}

/// 把请求的 `offset` / `limit` 收敛到 `[0, total]`。
///
/// 上游的 `trackIds` 可能比 `trackCount` 短（歌曲被删除/下架），调用方也可能
/// 因为分页状态错位而请求越界的 offset。`&track_ids[start..end]` 在
/// `start > len` 时会 panic，C ABI 只能把它报成笼统的 `InvalidResponse` ——
/// 歌单其实好好的，用户却看到音源坏了。
pub fn page_bounds(total: usize, offset: i64, limit: i64) -> (usize, usize) {
    let start = (offset.max(0) as usize).min(total);
    let end = start.saturating_add(limit.max(0) as usize).min(total);
    (start, end)
}

impl ApiClient {
    /// 从一次打开持有的 [`PlaylistSnapshot`] 取页，不再请求歌单详情。
    /// 越界时返回空页而不发空 ID 请求。
    pub async fn playlist_tracks_page(
        &self,
        snapshot: &PlaylistSnapshot,
        offset: usize,
        limit: usize,
        query: &Query,
    ) -> Result<ApiResponse> {
        if limit == 0 {
            return Err(NcmError::InvalidParam("limit must be positive".into()));
        }
        let total = snapshot.0.len();
        let start = offset.min(total);
        let end = start.saturating_add(limit).min(total);
        let sliced = &snapshot.0[start..end];
        if sliced.is_empty() {
            return Ok(ApiResponse {
                status: 200,
                body: json!({ "code": 200, "songs": [], "privileges": [] }),
                cookie: Vec::new(),
            });
        }
        let c = serde_json::to_string(sliced).unwrap_or_else(|_| "[]".to_string());
        self.request(
            "/api/v3/song/detail",
            json!({ "c": c }),
            query.to_option(CryptoType::default()),
        )
        .await
    }

    /// 歌单所有歌曲（两步请求：先获取 trackIds，再获取歌曲详情）
    /// 对应 /playlist/track/all
    pub async fn playlist_track_page(&self, query: &Query) -> Result<PlaylistTrackPage> {
        let id = query.get_or("id", "0");
        let limit = query.get_or("limit", "1000").parse::<i64>().unwrap_or(1000);
        let offset = query.get_or("offset", "0").parse::<i64>().unwrap_or(0);
        let operation = self.operation(query);

        // Step 1: 获取歌单详情（含 trackIds）
        let data1 = json!({
            "id": id,
            "n": 100000,
            "s": query.get_or("s", "8").parse::<i64>().unwrap_or(8)
        });
        let res = operation
            .request(
                "/api/v6/playlist/detail",
                data1,
                query.to_option(CryptoType::default()),
            )
            .await?;

        if res.status != 200 || res.business_code() != Some(200) {
            return Ok(PlaylistTrackPage {
                response: res.into_failed_step(),
                total: 0,
                has_more: false,
            });
        }

        // Step 2: 从 trackIds 中截取分页范围
        let track_ids = match res.body["playlist"]["trackIds"].as_array() {
            Some(track_ids) => track_ids.clone(),
            None => {
                return Ok(PlaylistTrackPage {
                    response: res,
                    total: 0,
                    has_more: false,
                });
            }
        };

        let total = track_ids.len();
        let (start, end) = page_bounds(total, offset, limit);
        let sliced = &track_ids[start..end];

        if sliced.is_empty() {
            return Ok(PlaylistTrackPage {
                response: ApiResponse {
                    status: 200,
                    body: json!({ "code": 200, "songs": [], "privileges": [] }),
                    cookie: res.cookie,
                },
                total: total as i64,
                has_more: false,
            });
        }

        let c: Vec<String> = sliced
            .iter()
            .filter_map(|t| t["id"].as_i64())
            .map(|id| format!(r#"{{"id":{}}}"#, id))
            .collect();

        let data2 = json!({
            "c": format!("[{}]", c.join(","))
        });
        let mut response = operation
            .request(
                "/api/v3/song/detail",
                data2,
                query.to_option(CryptoType::default()),
            )
            .await?;
        if !res.cookie.is_empty() {
            let mut merged = res.cookie;
            merged.append(&mut response.cookie);
            response.cookie = merged;
        }

        Ok(PlaylistTrackPage {
            response,
            total: total as i64,
            has_more: end < total,
        })
    }

    /// 兼容旧调用：只要歌曲详情响应，不要分页元数据。
    pub async fn playlist_track_all(&self, query: &Query) -> Result<ApiResponse> {
        Ok(self.playlist_track_page(query).await?.response)
    }
}

#[cfg(test)]
mod tests {
    use super::{page_bounds, PlaylistSnapshot};
    use crate::request::ApiResponse;
    use serde_json::json;

    #[test]
    fn page_bounds_clamps_past_the_end() {
        assert_eq!(page_bounds(410, 300, 300), (300, 410));
        assert_eq!(page_bounds(410, 410, 300), (410, 410));
        assert_eq!(page_bounds(410, 600, 300), (410, 410));
        assert_eq!(page_bounds(410, -5, 300), (0, 300));
        assert_eq!(page_bounds(0, 0, 300), (0, 0));
        assert_eq!(page_bounds(410, 0, 0), (0, 0));
    }

    #[test]
    fn snapshot_validates_business_code_and_ids() {
        let ok = ApiResponse {
            status: 200,
            body: json!({ "code": "200", "playlist": { "trackIds": [{ "id": 1 }, { "id": "2" }] } }),
            cookie: vec![],
        };
        let snap = PlaylistSnapshot::from_detail(&ok).unwrap();
        assert_eq!(snap.len(), 2);
        assert!(!snap.is_empty());

        let bad_code = ApiResponse {
            status: 200,
            body: json!({ "code": 404, "msg": "not found" }),
            cookie: vec![],
        };
        assert!(PlaylistSnapshot::from_detail(&bad_code).is_err());
    }
}
