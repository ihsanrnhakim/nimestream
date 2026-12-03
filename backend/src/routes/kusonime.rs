use crate::routes::AppState;
use crate::scrapers::kusonime::{get_kusonime_details, get_latest_kusonime, search_kusonime};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

const ONE_DAY_MS: u128 = 24 * 60 * 60 * 1000;

#[derive(Deserialize)]
pub struct PageQuery {
    pub page: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

pub async fn latest(Query(q): Query<PageQuery>, State(state): State<AppState>) -> Response {
    let page_str = q.page.unwrap_or_else(|| "1".to_string());
    let page_num: u32 = page_str.parse().unwrap_or(1).max(1);
    let cache_key = format!("kuso_latest_page_{}", page_num);

    if let Some(cached) = state.cache.get::<Value>(&cache_key, ONE_DAY_MS).await {
        return Json(cached).into_response();
    }

    let data = get_latest_kusonime(&state.client, &state.config, &state.cache, page_num).await;
    state.cache.set(&cache_key, &data).await;
    Json(data).into_response()
}

pub async fn search(Query(q): Query<SearchQuery>, State(state): State<AppState>) -> Response {
    let query = q.q.unwrap_or_default();
    if query.is_empty() {
        return Json(json!([])).into_response();
    }
    let data = search_kusonime(&state.client, &state.config, &state.cache, &query).await;
    Json(data).into_response()
}

pub async fn detail(Path(slug): Path<String>, State(state): State<AppState>) -> Response {
    match get_kusonime_details(&state.client, &state.config, &state.cache, &slug).await {
        Some(data) => Json(data).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Anime not found on Kusonime or service disabled" })),
        )
            .into_response(),
    }
}
