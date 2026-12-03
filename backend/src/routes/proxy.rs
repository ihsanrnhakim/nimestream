use crate::config::USER_AGENT;
use crate::routes::AppState;
use crate::scrapers::otakudesu::extract_iframe_src;
use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use url::Url;

#[derive(Deserialize)]
pub struct ImgQuery {
    pub url: Option<String>,
}

pub async fn proxy_img(Query(q): Query<ImgQuery>, State(state): State<AppState>) -> Response {
    let Some(image_url) = q.url.filter(|s| !s.is_empty()) else {
        return (StatusCode::BAD_REQUEST, "Missing url parameter").into_response();
    };

    let Ok(parsed) = Url::parse(&image_url) else {
        return (StatusCode::BAD_REQUEST, "Invalid URL").into_response();
    };

    let allowed = [
        "otakudesu.blog",
        "otakudesu.cloud",
        "otakudesu.ltd",
        "i3.wp.com",
        "i2.wp.com",
        "i1.wp.com",
        "i0.wp.com",
        "cdn.otakudesu",
        "kusonime.com",
        "wp-content",
        "oploverz.ac",
        "oploverz.site",
        "backapi.oploverz",
        "alqanime.net",
        "anichin.cafe",
        "samehadaku",
        "animasu",
        "zoronime",
        "anoboy",
        "nimegami",
        "animeindo",
        "animekuindo",
        "winbu",
        "kuramanime",
        "animekompi",
        "donghub",
        "dramabox",
    ];

    let hostname = parsed.host_str().unwrap_or("");
    let is_allowed = allowed
        .iter()
        .any(|d| hostname == *d || hostname.ends_with(&format!(".{}", d)));
    if !is_allowed {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }

    let referer = if image_url.contains("kusonime.com") {
        "https://kusonime.com/".to_string()
    } else if image_url.contains("oploverz.ac") || image_url.contains("oploverz.site") {
        "https://oploverz.site/".to_string()
    } else if image_url.contains("alqanime.net") {
        "https://alqanime.net/".to_string()
    } else if image_url.contains("anichin.cafe") {
        "https://anichin.cafe/".to_string()
    } else if image_url.contains("samehadaku") {
        "https://samehadaku.vip/".to_string()
    } else if image_url.contains("animasu") {
        "https://animasu.cc/".to_string()
    } else if image_url.contains("kuramanime") {
        "https://kuramanime.net/".to_string()
    } else {
        format!("{}/", state.config.otakudesu_url)
    };

    let res = state
        .client
        .get(&image_url)
        .header("User-Agent", USER_AGENT)
        .header("Referer", referer)
        .header("Accept", "image/avif,image/webp,image/apng,image/*,*/*;q=0.8")
        .timeout(Duration::from_secs(4))
        .send()
        .await;

    match res {
        Ok(r) if r.status().is_success() => {
            let content_type = r
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("image/jpeg")
                .to_string();
            let bytes = match r.bytes().await {
                Ok(b) => b,
                Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Error loading image").into_response(),
            };
            let mut headers = HeaderMap::new();
            if let Ok(ct) = HeaderValue::from_str(&content_type) {
                headers.insert(header::CONTENT_TYPE, ct);
            }
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=86400, stale-while-revalidate=43200"),
            );
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
            (StatusCode::OK, headers, Body::from(bytes)).into_response()
        }
        Ok(r) => {
            let status = StatusCode::from_u16(r.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
            (status, "Failed to fetch source image").into_response()
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error loading image").into_response(),
    }
}

#[derive(Deserialize)]
pub struct StreamPayload {
    pub content: Option<String>,
}

pub async fn resolve_stream(
    State(state): State<AppState>,
    Json(body): Json<StreamPayload>,
) -> Response {
    let Some(content) = body.content.filter(|s| !s.is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing content payload" })),
        )
            .into_response();
    };

    let Ok(decoded_bytes) = base64::engine::general_purpose::STANDARD.decode(content.trim()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Invalid base64 payload" })),
        )
            .into_response();
    };
    let Ok(payload): Result<Value, _> = serde_json::from_slice(&decoded_bytes) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Invalid JSON payload" })),
        )
            .into_response();
    };

    let ajax_url = format!("{}/wp-admin/admin-ajax.php", state.config.otakudesu_url);
    let referer = format!("{}/", state.config.otakudesu_url);

    let nonce_res = state
        .client
        .post(&ajax_url)
        .header("User-Agent", USER_AGENT)
        .header("Origin", &state.config.otakudesu_url)
        .header("Referer", &referer)
        .form(&[("action", "aa1208d27f29ca340c92c66d1926f13f")])
        .timeout(Duration::from_secs(8))
        .send()
        .await;

    let nonce = match nonce_res {
        Ok(r) => match r.json::<Value>().await {
            Ok(j) => j.get("data").and_then(|d| d.as_str()).map(String::from),
            Err(_) => None,
        },
        Err(_) => None,
    };

    let Some(nonce) = nonce else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to retrieve nonce" })),
        )
            .into_response();
    };

    let id = payload.get("id").map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_default();
    let i = payload.get("i").map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_default();
    let q = payload.get("q").map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_default();

    let stream_res = state
        .client
        .post(&ajax_url)
        .header("User-Agent", USER_AGENT)
        .header("Origin", &state.config.otakudesu_url)
        .header("Referer", &referer)
        .form(&[
            ("action", "2a3505c93b0035d3f455df82bf976b84"),
            ("nonce", nonce.as_str()),
            ("id", id.as_str()),
            ("i", i.as_str()),
            ("q", q.as_str()),
        ])
        .timeout(Duration::from_secs(8))
        .send()
        .await;

    let encoded_html = match stream_res {
        Ok(r) => match r.json::<Value>().await {
            Ok(j) => j.get("data").and_then(|d| d.as_str()).map(String::from),
            Err(_) => None,
        },
        Err(_) => None,
    };

    let Some(encoded_html) = encoded_html else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to retrieve resolved stream data" })),
        )
            .into_response();
    };

    let decoded_html = base64::engine::general_purpose::STANDARD
        .decode(encoded_html.trim())
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    let src = extract_iframe_src(&decoded_html);

    Json(json!({ "html": decoded_html, "src": src })).into_response()
}
