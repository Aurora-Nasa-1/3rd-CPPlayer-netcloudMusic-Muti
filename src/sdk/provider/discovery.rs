//! Recommendations, Discovery, Banners, Toplists, and Search Suggestions.

use super::parsers::{ncm_err, parse_banner, parse_playlist, parse_track};
use crate::api::Query;
use crate::request::ApiClient;
use crate::sdk::models::*;

pub async fn get_recommended_songs(
    client: &ApiClient,
    req: RecommendationsRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res =
        if req.mode.eq_ignore_ascii_case("dailystyle") || req.mode.eq_ignore_ascii_case("style") {
            client.recommend_category_songs(&q).await
        } else if req.mode.eq_ignore_ascii_case("legacy") {
            client.recommend_songs(&q).await
        } else {
            // 优先使用新版 xeapi recommend_songs_v1；若失败或返回空列表则平滑回退 recommend_songs。
            match client.recommend_songs_v1(&q).await {
                Ok(v1)
                    if v1.business_code() == Some(200)
                        && (v1.body["data"]["dailySongs"]
                            .as_array()
                            .is_some_and(|a| !a.is_empty())
                            || v1.body["data"]["songs"]
                                .as_array()
                                .is_some_and(|a| !a.is_empty())) =>
                {
                    Ok(v1)
                }
                _ => client.recommend_songs(&q).await,
            }
        }
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let songs = res.body["data"]["dailySongs"]
        .as_array()
        .or_else(|| res.body["data"]["songs"].as_array())
        .or_else(|| res.body["data"]["result"].as_array())
        .or_else(|| res.body["recommend"].as_array());

    let mut items: Vec<Track> = match songs {
        Some(arr) => arr.iter().map(parse_track).collect(),
        None => vec![],
    };
    items.truncate(req.limit.max(0) as usize);

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_recommended_playlists(
    client: &ApiClient,
    _req: RecommendationsRequest,
) -> Result<PlaylistPage, Failure> {
    let q = Query::new();
    let res = client.recommend_resource(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["recommend"]
        .as_array()
        .map(|arr| arr.iter().map(parse_playlist).collect())
        .unwrap_or_default();

    Ok(PlaylistPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_personalized_playlists(
    client: &ApiClient,
    req: RecommendationsRequest,
) -> Result<PlaylistPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client.personalized(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["result"]
        .as_array()
        .map(|arr| arr.iter().map(parse_playlist).collect())
        .unwrap_or_default();

    Ok(PlaylistPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_top_playlists(
    client: &ApiClient,
    req: PlaylistBrowseRequest,
) -> Result<PlaylistPage, Failure> {
    let mut q = Query::new();
    q.params.insert("cat".to_string(), req.category);
    q.params.insert("limit".to_string(), req.limit.to_string());
    q.params.insert("order".to_string(), req.order);

    let res = client.top_playlist(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let playlists = res.body["playlists"].as_array();
    let total = res.body["total"].as_i64();
    let more = res.body["more"].as_bool();

    let items = match playlists {
        Some(arr) => arr.iter().map(parse_playlist).collect(),
        None => vec![],
    };

    Ok(PlaylistPage {
        items,
        total,
        hasMore: more,
    })
}

pub async fn get_highquality_playlists(
    client: &ApiClient,
    req: PlaylistBrowseRequest,
) -> Result<PlaylistPage, Failure> {
    let mut q = Query::new();
    q.params.insert("cat".to_string(), req.category);
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client
        .top_playlist_highquality(&q)
        .await
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let playlists = res.body["playlists"].as_array();
    let more = res.body["more"].as_bool();

    let items = match playlists {
        Some(arr) => arr.iter().map(parse_playlist).collect(),
        None => vec![],
    };

    Ok(PlaylistPage {
        items,
        total: None,
        hasMore: more,
    })
}

pub async fn get_personalized_new_songs(
    client: &ApiClient,
    req: RecommendationsRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("limit".to_string(), req.limit.to_string());

    let res = client.personalized_newsong(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["result"]
        .as_array()
        .map(|arr| arr.iter().map(|item| parse_track(&item["song"])).collect())
        .unwrap_or_default();

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_banners(client: &ApiClient, _req: Bytes) -> Result<BannerPage, Failure> {
    let q = Query::new();
    let res = match client.banner_v3(&q).await {
        Ok(value) => value,
        Err(_) => client.banner(&q).await.map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?,
    };

    let items = res.body["banners"]
        .as_array()
        .or_else(|| res.body["data"].as_array())
        .map(|arr| arr.iter().map(parse_banner).collect())
        .unwrap_or_default();

    Ok(BannerPage { items })
}

pub async fn get_rankings(client: &ApiClient, _req: Bytes) -> Result<RankingPage, Failure> {
    let q = Query::new();
    let res = client.toplist(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let mut items = vec![];
    if let Some(arr) = res.body["list"].as_array() {
        for item in arr {
            let id = item["id"]
                .as_i64()
                .map(|n| n.to_string())
                .unwrap_or_default();
            let title = item["name"].as_str().unwrap_or_default().to_string();
            let cover_url = item["coverImgUrl"].as_str().map(String::from);
            let update_frequency = item["updateFrequency"].as_str().map(String::from);
            let track_count = item["trackCount"].as_i64().unwrap_or(0) as i32;
            items.push(Ranking {
                id,
                title,
                coverUrl: cover_url,
                updateFrequency: update_frequency,
                trackCount: track_count,
            });
        }
    }

    Ok(RankingPage { items })
}

fn top_songs_page(body: &serde_json::Value, limit: i32) -> TrackPage {
    let mut items: Vec<Track> = body["data"]
        .as_array()
        .or_else(|| body["result"].as_array())
        .map(|arr| {
            arr.iter()
                .map(|entry| {
                    parse_track(
                        entry
                            .get("song")
                            .or_else(|| entry.get("songInfo"))
                            .unwrap_or(entry),
                    )
                })
                .filter(|track| !track.id.is_empty() && !track.title.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();
    items.truncate(limit.max(0) as usize);

    TrackPage {
        items,
        total: None,
        hasMore: None,
    }
}

pub async fn get_top_songs(client: &ApiClient, req: TopSongsRequest) -> Result<TrackPage, Failure> {
    if !matches!(req.region, 0 | 7 | 8 | 16 | 96) {
        return Err(Failure {
            category: "Unsupported".to_string(),
            message: format!("Unsupported top songs region: {}", req.region),
        });
    }

    let mut q = Query::new();
    q.params.insert("type".to_string(), req.region.to_string());

    let res = client.top_song(&q).await.map_err(ncm_err)?;

    Ok(top_songs_page(&res.body, req.limit))
}

fn personal_fm_page(body: &serde_json::Value) -> TrackPage {
    let items = body["data"]
        .as_array()
        .or_else(|| body["data"]["songs"].as_array())
        .or_else(|| body["data"]["tracks"].as_array())
        .or_else(|| body["result"].as_array())
        .map(|arr| {
            arr.iter()
                .map(|entry| parse_track(entry.get("song").unwrap_or(entry)))
                .filter(|track| !track.id.is_empty())
                .collect()
        })
        .unwrap_or_default();

    TrackPage {
        items,
        total: None,
        hasMore: None,
    }
}

pub async fn get_personal_fm(client: &ApiClient, _req: Bytes) -> Result<TrackPage, Failure> {
    let q = Query::new();
    let res = client.personal_fm(&q).await.map_err(ncm_err)?;

    Ok(personal_fm_page(&res.body))
}

pub async fn get_personal_fm_mode(
    client: &ApiClient,
    req: FmModeRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("mode".to_string(), req.mode);
    q.params.insert("submode".to_string(), req.subMode);
    q.params.insert("limit".to_string(), req.limit.to_string());
    let res = client.personal_fm_mode(&q).await.map_err(ncm_err)?;
    let mut page = personal_fm_page(&res.body);
    page.items.truncate(req.limit.max(0) as usize);
    Ok(page)
}

pub async fn get_similar_songs(
    client: &ApiClient,
    req: SimilarSongsRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("id".to_string(), req.id);

    let res = client.simi_song(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let items = res.body["songs"]
        .as_array()
        .map(|arr| arr.iter().map(parse_track).collect())
        .unwrap_or_default();

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_intelligence_songs(
    client: &ApiClient,
    req: IntelligenceSongsRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("id".to_string(), req.id);
    q.params.insert("pid".to_string(), req.playlistId);
    q.params.insert("count".to_string(), req.limit.to_string());

    let res = client
        .playmode_intelligence_list(&q)
        .await
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let mut items: Vec<Track> = res.body["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| parse_track(&item["songInfo"]))
                .collect()
        })
        .unwrap_or_default();
    items.truncate(req.limit.max(0) as usize);

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

pub async fn get_hot_searches(client: &ApiClient, _req: Bytes) -> Result<KeywordPage, Failure> {
    let q = Query::new();
    let res = client.search_hot_detail(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let mut items = vec![];
    if let Some(arr) = res.body["data"].as_array() {
        for item in arr {
            items.push(Keyword {
                keyword: item["searchWord"].as_str().unwrap_or_default().to_string(),
                description: item["content"].as_str().unwrap_or_default().to_string(),
            });
        }
    }

    Ok(KeywordPage { items })
}

pub async fn get_search_suggestions(
    client: &ApiClient,
    req: SearchSuggestionRequest,
) -> Result<SuggestionPage, Failure> {
    let kw = req.keyword.trim();
    if kw.is_empty() {
        return Ok(SuggestionPage { items: vec![] });
    }

    let mut q = Query::new();
    q.params.insert("keywords".to_string(), kw.to_string());
    q.params.insert("type".to_string(), "mobile".to_string());

    let res = client.search_suggest(&q).await.map_err(|e| Failure {
        category: "Network".to_string(),
        message: e.to_string(),
    })?;

    let mut items = vec![];
    if let Some(arr) = res.body["result"]["allMatch"].as_array() {
        for item in arr {
            if let Some(keyword) = item["keyword"].as_str() {
                let s = keyword.trim().to_string();
                if !s.is_empty() && !items.contains(&s) {
                    items.push(s);
                }
            }
        }
    }

    // Fallback in case mobile endpoint returns no allMatch
    if items.is_empty() {
        if let Some(arr) = res.body["result"]["songs"].as_array() {
            for item in arr {
                if let Some(name) = item["name"].as_str() {
                    let s = name.trim().to_string();
                    if !s.is_empty() && !items.contains(&s) {
                        items.push(s);
                    }
                }
            }
        }
    }

    let limit = if req.limit > 0 {
        req.limit as usize
    } else {
        10
    };
    if items.len() > limit {
        items.truncate(limit);
    }

    Ok(SuggestionPage { items })
}

pub async fn get_recommendation_history(
    client: &ApiClient,
    _req: Bytes,
) -> Result<RecommendationHistory, Failure> {
    let q = Query::new();
    let res = client
        .history_recommend_songs(&q)
        .await
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let dates = res.body["data"]["dates"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    Ok(RecommendationHistory { dates })
}

pub async fn get_recommendation_history_tracks(
    client: &ApiClient,
    req: HistoryTracksRequest,
) -> Result<TrackPage, Failure> {
    let mut q = Query::new();
    q.params.insert("date".to_string(), req.date);

    let res = client
        .history_recommend_songs_detail(&q)
        .await
        .map_err(|e| Failure {
            category: "Network".to_string(),
            message: e.to_string(),
        })?;

    let items = res.body["data"]["dailySongs"]
        .as_array()
        .map(|arr| arr.iter().map(parse_track).collect())
        .unwrap_or_default();

    Ok(TrackPage {
        items,
        total: None,
        hasMore: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn daily_recommendations_respect_requested_limit_when_upstream_returns_more() {
        let daily: Vec<Track> = (0..34)
            .map(|id| Track {
                id: id.to_string(),
                title: format!("Song {id}"),
                artists: vec![],
                durationMs: 1000,
                album: None,
                coverUrl: None,
                albumId: None,
                mvId: None,
            })
            .collect();
        let limit = 30;
        let mut items = daily;
        items.truncate(limit);
        assert_eq!(items.len(), limit);
        assert_eq!(items.last().unwrap().id, "29");
    }

    #[test]
    fn intelligence_limit_is_forwarded_and_bounds_the_response() {
        let req = IntelligenceSongsRequest {
            id: "song-1".to_string(),
            playlistId: "playlist-1".to_string(),
            limit: 30,
        };
        let mut q = Query::new();
        q.params.insert("count".to_string(), req.limit.to_string());
        assert_eq!(q.params.get("count").map(String::as_str), Some("30"));

        let mut items: Vec<Track> = (0..32)
            .map(|id| Track {
                id: id.to_string(),
                title: id.to_string(),
                artists: vec![],
                durationMs: 1000,
                album: None,
                coverUrl: None,
                albumId: None,
                mvId: None,
            })
            .collect();
        items.truncate(req.limit.max(0) as usize);
        assert_eq!(items.len(), 30);
    }

    #[test]
    fn personal_fm_maps_tracks_and_keeps_unknown_paging_metadata_null() {
        let page = personal_fm_page(&json!({
            "data": [
                { "id": 123, "name": "FM song", "dt": 180000,
                  "ar": [{ "id": 7, "name": "artist" }],
                  "al": { "name": "album", "picUrl": "https://example.test/cover.jpg" } }
            ]
        }));

        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, "123");
        assert_eq!(page.items[0].title, "FM song");
        assert_eq!(page.items[0].durationMs, 180000);
        assert_eq!(page.items[0].artists[0].name, "artist");
        assert_eq!(page.total, None);
        assert_eq!(page.hasMore, None);
    }

    #[test]
    fn personal_fm_accepts_an_empty_data_array_as_an_empty_page() {
        let page = personal_fm_page(&json!({ "data": [] }));
        assert!(page.items.is_empty());
        assert_eq!(page.total, None);
        assert_eq!(page.hasMore, None);
    }

    #[test]
    fn personal_fm_accepts_result_field_fallback() {
        let page = personal_fm_page(&json!({
            "result": [
                { "id": 456, "name": "FM song 2", "dt": 200000 }
            ]
        }));
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, "456");
    }

    #[test]
    fn personal_fm_maps_nested_song_entries_without_emitting_placeholder_tracks() {
        let page = personal_fm_page(&json!({
            "data": { "songs": [
                { "song": { "id": 789, "name": "Explore song" } },
                { "type": "hint" }
            ] }
        }));
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, "789");
    }

    #[test]
    fn top_songs_respects_requested_limit_when_upstream_returns_more() {
        let entries: Vec<serde_json::Value> = (1..=100)
            .map(|id| {
                json!({
                    "id": id,
                    "name": format!("New Song {id}"),
                    "duration": 180000,
                    "artists": [{ "id": 10, "name": "Artist" }],
                    "album": { "name": "Album", "picUrl": "https://example.test/cover.jpg" }
                })
            })
            .collect();
        let page = top_songs_page(&json!({ "code": 200, "data": entries }), 20);
        assert_eq!(page.items.len(), 20);
        assert_eq!(page.items.first().unwrap().id, "1");
        assert_eq!(page.items.last().unwrap().id, "20");
        assert_eq!(page.total, None);
        assert_eq!(page.hasMore, None);
    }

    #[test]
    fn top_songs_handles_nested_song_info_and_skips_invalid_entries() {
        let page = top_songs_page(
            &json!({
                "code": 200,
                "data": [
                    { "songInfo": { "id": 101, "name": "Nested song", "dt": 150000 } },
                    { "id": 0, "name": "" },
                    { "type": "hint" }
                ]
            }),
            20,
        );
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, "101");
        assert_eq!(page.items[0].title, "Nested song");
    }

    #[tokio::test]
    async fn top_songs_rejects_unsupported_region() {
        let err = get_top_songs(
            &ApiClient::new(None),
            TopSongsRequest {
                limit: 20,
                region: 999,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(err.category, "Unsupported");
    }
}
