use crate::config::{capitalize_first, SOURCE_KEYS};
use crate::models::{AnimeCard, AnimeDetails, EpisodeDetails, EpisodeItem};
use crate::routes::AppState;
use crate::scrapers::{
    alqanime::{get_alqanime_details, get_alqanime_episode, search_alqanime},
    multi::{get_details_from_source, get_episode_from_source, search_from_source},
    oploverz::{get_oploverz_details, get_oploverz_episode, search_oploverz},
    otakudesu::{
        extract_first_cover_from_anime, fetch_html, parse_anime_details, parse_batch_details,
        parse_episode_details, parse_search_list,
    },
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use futures::future::join_all;
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

const ANIME_CACHE_TTL_MS: u128 = 60 * 60 * 1000;
const EPISODE_CACHE_TTL_MS: u128 = 12 * 60 * 60 * 1000;
const MIRRORS_CACHE_TTL_MS: u128 = 3 * 60 * 60 * 1000;
const ONGOING_CACHE_TTL_MS: u128 = 24 * 60 * 60 * 1000;

#[derive(Deserialize)]
pub struct AnimeDetailQuery {
    pub refresh: Option<String>,
}

#[derive(Deserialize)]
pub struct MirrorTitleQuery {
    pub title: Option<String>,
}

fn extract_ep_number(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let re_ep = Regex::new(r"(?i)(?:episode|ep)\s*\.?\s*(\d+(?:\.\d+)?)").unwrap();
    if let Some(c) = re_ep.captures(s) {
        if let Ok(n) = c[1].parse() {
            return n;
        }
    }
    let re_num = Regex::new(r"(\d+(?:\.\d+)?)").unwrap();
    re_num
        .find_iter(s)
        .last()
        .and_then(|m| m.as_str().parse().ok())
        .unwrap_or(0.0)
}

fn find_ongoing_item<'a>(slug: &str, ongoing_list: &'a [AnimeCard]) -> Option<&'a AnimeCard> {
    if let Some(f) = ongoing_list.iter().find(|i| i.slug == slug) {
        return Some(f);
    }
    let re_prefix = Regex::new(r"^[a-z0-9]+-").unwrap();
    let re_sub = Regex::new(r"(?i)(?:-sub-indo|-subtitle-indonesia)$").unwrap();
    let clean = |s: &str| -> String {
        let a = re_prefix.replace(s, "");
        re_sub.replace(&a, "").to_string()
    };
    let target = clean(slug);
    ongoing_list.iter().find(|i| !i.slug.is_empty() && clean(&i.slug) == target)
}

fn detect_source_key(slug: &str) -> Option<&'static str> {
    SOURCE_KEYS
        .iter()
        .copied()
        .find(|&k| slug.starts_with(&format!("{}-", k)))
}

pub async fn anime_detail(
    Path(slug): Path<String>,
    Query(q): Query<AnimeDetailQuery>,
    State(state): State<AppState>,
) -> Response {
    let force_refresh = q.refresh.as_deref() == Some("true");
    let ongoing_list = state
        .cache
        .get::<Vec<AnimeCard>>("ongoing_list", ONGOING_CACHE_TTL_MS)
        .await
        .unwrap_or_default();
    let ongoing_ep_num = find_ongoing_item(&slug, &ongoing_list)
        .and_then(|m| m.ep.as_deref())
        .map(extract_ep_number)
        .unwrap_or(0.0);

    let cache_key = format!("anime_detail_{}", slug);
    let mut cached = if !force_refresh {
        state.cache.get::<AnimeDetails>(&cache_key, ANIME_CACHE_TTL_MS).await
    } else {
        None
    };

    if let Some(ref c) = cached {
        if ongoing_ep_num > 0.0 {
            let max_ep = c
                .episodes
                .iter()
                .map(|ep| extract_ep_number(&ep.title))
                .fold(0.0_f64, f64::max);
            if ongoing_ep_num > max_ep {
                cached = None;
            }
        }
    }

    if let Some(c) = cached {
        return Json(c).into_response();
    }

    let matched_key = detect_source_key(&slug);
    let data = if let Some(key) = matched_key {
        let real_slug = slug.replacen(&format!("{}-", key), "", 1);
        get_details_from_source(&state.client, &state.config, key, &real_slug).await
    } else if let Some(real_slug) = slug.strip_prefix("oploverz-") {
        get_oploverz_details(&state.client, &state.config, real_slug).await
    } else if let Some(real_slug) = slug.strip_prefix("alqanime-") {
        get_alqanime_details(&state.client, &state.config, real_slug).await
    } else {
        match fetch_html(
            &state.client,
            &state.config.otakudesu_url,
            &format!("/anime/{}/", slug),
        )
        .await
        {
            Ok(html) => Some(parse_anime_details(&html, &slug)),
            Err(_) => None,
        }
    };

    let Some(mut data) = data else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Anime not found" }))).into_response();
    };
    data.slug = Some(slug.clone());

    if ongoing_ep_num > 0.0 {
        let current_max = data
            .episodes
            .iter()
            .map(|ep| extract_ep_number(&ep.title))
            .fold(0.0_f64, f64::max);
        let cur_int = current_max as i64;
        let target_int = ongoing_ep_num as i64;
        if target_int > cur_int {
            let last_ep = data.episodes.last().or_else(|| data.episodes.first()).cloned();
            let re_ep_rep = Regex::new(r"(?i)(-episode-|-ep-)\d+").unwrap();
            for ep_num in (cur_int + 1)..=target_int {
                let mut synth_slug = String::new();
                if let Some(ref le) = last_ep {
                    let replaced = re_ep_rep
                        .replace(&le.slug, format!("$1{}", ep_num))
                        .to_string();
                    if replaced != le.slug {
                        synth_slug = replaced;
                    }
                }
                if synth_slug.is_empty() {
                    if let Some(key) = matched_key {
                        let base = slug.replacen(&format!("{}-", key), "", 1);
                        synth_slug = format!("{}-{}-episode-{}", key, base, ep_num);
                    } else if let Some(base) = slug.strip_prefix("oploverz-") {
                        synth_slug = format!("oploverz-{}-episode-{}", base, ep_num);
                    } else if let Some(base) = slug.strip_prefix("alqanime-") {
                        synth_slug = format!("alqanime-{}-episode-{}", base, ep_num);
                    } else {
                        synth_slug = format!("{}-episode-{}-sub-indo", slug, ep_num);
                    }
                }
                if !data.episodes.iter().any(|e| e.slug == synth_slug) {
                    data.episodes.push(EpisodeItem {
                        title: format!("{} Episode {} Subtitle Indonesia", data.title, ep_num),
                        slug: synth_slug,
                        date: "Baru Rilis".to_string(),
                    });
                }
            }
        }
    }

    state.cache.set(&cache_key, &data).await;
    Json(data).into_response()
}

pub async fn anime_mirrors(
    Path(slug): Path<String>,
    Query(q): Query<MirrorTitleQuery>,
    State(state): State<AppState>,
) -> Response {
    let Some(title) = q.title.filter(|s| !s.is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing slug or title" })),
        )
            .into_response();
    };

    let matched_key = detect_source_key(&slug);
    let origin_source = if let Some(k) = matched_key {
        capitalize_first(k)
    } else if slug.starts_with("oploverz-") {
        "Oploverz".to_string()
    } else if slug.starts_with("alqanime-") {
        "Alqanime".to_string()
    } else {
        "Otakudesu".to_string()
    };

    let active_keys = state.config.active_source_keys();
    let mut targets: Vec<String> = Vec::new();
    let mut futs = Vec::new();

    if origin_source != "Otakudesu" {
        targets.push("Otakudesu".to_string());
        let client = state.client.clone();
        let url = state.config.otakudesu_url.clone();
        let t = title.clone();
        futs.push(tokio::spawn(async move {
            match fetch_html(&client, &url, &format!("/?s={}&post_type=anime", urlencoding::encode(&t))).await {
                Ok(html) => parse_search_list(&html),
                Err(_) => Vec::new(),
            }
        }));
    }
    if origin_source != "Oploverz" {
        targets.push("Oploverz".to_string());
        let client = state.client.clone();
        let cfg = state.config.clone();
        let t = title.clone();
        futs.push(tokio::spawn(async move {
            search_oploverz(&client, &cfg, &t).await
        }));
    }
    if origin_source != "Alqanime" {
        targets.push("Alqanime".to_string());
        let client = state.client.clone();
        let cfg = state.config.clone();
        let t = title.clone();
        futs.push(tokio::spawn(async move {
            search_alqanime(&client, &cfg, &t).await
        }));
    }
    for key in active_keys {
        let disp = capitalize_first(key);
        if origin_source != disp {
            targets.push(disp);
            let client = state.client.clone();
            let cfg = state.config.clone();
            let t = title.clone();
            futs.push(tokio::spawn(async move {
                search_from_source(&client, &cfg, key, &t).await
            }));
        }
    }

    let results = join_all(futs).await;
    let mut data = serde_json::Map::new();

    for (idx, res) in results.into_iter().enumerate() {
        if let Ok(items) = res {
            let target_src = &targets[idx];
            if let Some(m) = items.into_iter().find(|it| is_mirror_title_match(&title, &it.title)) {
                if target_src == "Otakudesu" {
                    data.insert("mirrorSlugOtakudesu".to_string(), Value::String(m.slug));
                } else if target_src == "Oploverz" {
                    data.insert("mirrorSlug".to_string(), Value::String(format!("oploverz-{}", m.slug)));
                } else if target_src == "Alqanime" {
                    data.insert(
                        "mirrorSlugAlqanime".to_string(),
                        Value::String(format!("alqanime-{}", m.slug)),
                    );
                } else {
                    data.insert(
                        format!("mirrorSlug{}", target_src),
                        Value::String(format!("{}-{}", target_src.to_lowercase(), m.slug)),
                    );
                }
            }
        }
    }

    Json(Value::Object(data)).into_response()
}

fn is_mirror_title_match(t1: &str, t2: &str) -> bool {
    let clean = |t: &str| -> String {
        let main = t.split([':', '(']).next().unwrap_or(t).to_lowercase();
        let re_sub = Regex::new(r"(?i)subtitle indonesia|sub indo").unwrap();
        let re_sea = Regex::new(r"(?i)season\s*\d+|s\d+").unwrap();
        let re_non = Regex::new(r"[^a-z0-9]").unwrap();
        let s = re_sub.replace_all(&main, "");
        let s = re_sea.replace_all(&s, "");
        re_non.replace_all(&s, "").trim().to_string()
    };
    let n1 = clean(t1);
    let n2 = clean(t2);
    !n1.is_empty() && !n2.is_empty() && (n1.contains(&n2) || n2.contains(&n1))
}

async fn get_otakudesu_episode(
    state: &AppState,
    parent_slug: &str,
    ep_num: &str,
) -> Option<EpisodeDetails> {
    let u1 = format!("/episode/{}-episode-{}-sub-indo/", parent_slug, ep_num);
    let u2 = format!("/episode/{}-episode-{}-subtitle-indonesia/", parent_slug, ep_num);
    let html = match fetch_html(&state.client, &state.config.otakudesu_url, &u1).await {
        Ok(h) => h,
        Err(_) => fetch_html(&state.client, &state.config.otakudesu_url, &u2)
            .await
            .ok()?,
    };
    Some(parse_episode_details(&html))
}

pub async fn episode_detail(Path(slug): Path<String>, State(state): State<AppState>) -> Response {
    let cache_key = format!("episode_detail_{}", slug);
    if let Some(cached) = state.cache.get::<EpisodeDetails>(&cache_key, EPISODE_CACHE_TTL_MS).await {
        return Json(cached).into_response();
    }

    let matched_key = detect_source_key(&slug);
    let origin_source = if let Some(k) = matched_key {
        capitalize_first(k)
    } else if slug.starts_with("oploverz-") {
        "Oploverz".to_string()
    } else if slug.starts_with("alqanime-") {
        "Alqanime".to_string()
    } else {
        "Otakudesu".to_string()
    };

    let mut data = if let Some(key) = matched_key {
        let real_slug = slug.replacen(&format!("{}-", key), "", 1);
        get_episode_from_source(&state.client, &state.config, key, &real_slug).await
    } else if slug.starts_with("oploverz-") {
        let re = Regex::new(r"(?i)^oploverz-([a-z0-9-]+)-episode-([0-9.]+)$").unwrap();
        let Some(caps) = re.captures(&slug) else {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "Invalid Oploverz episode slug format" })),
            )
                .into_response();
        };
        get_oploverz_episode(&state.client, &state.config, &caps[1], &caps[2]).await
    } else if let Some(real_slug) = slug.strip_prefix("alqanime-") {
        get_alqanime_episode(&state.client, &state.config, real_slug).await
    } else {
        let u1 = format!("/episode/{}/", slug);
        let alt_slug = if slug.contains("-sub-indo") {
            slug.replace("-sub-indo", "-subtitle-indonesia")
        } else {
            slug.replace("-subtitle-indonesia", "-sub-indo")
        };
        let u2 = format!("/episode/{}/", alt_slug);
        let html = match fetch_html(&state.client, &state.config.otakudesu_url, &u1).await {
            Ok(h) => Some(h),
            Err(_) => fetch_html(&state.client, &state.config.otakudesu_url, &u2).await.ok(),
        };
        html.map(|h| parse_episode_details(&h))
    };

    let Some(ref mut ep) = data else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Episode not found" }))).into_response();
    };

    for m in &mut ep.mirrors {
        m.source = Some(origin_source.clone());
    }
    for dl in &mut ep.downloads {
        dl.source = Some(origin_source.clone());
    }

    if origin_source == "Otakudesu" {
        if let Some(ref anime_slug) = ep.anime_slug {
            if let Ok(parent_html) = fetch_html(
                &state.client,
                &state.config.otakudesu_url,
                &format!("/anime/{}/", anime_slug),
            )
            .await
            {
                if let Some(cover) = extract_first_cover_from_anime(&parent_html) {
                    ep.thumb = Some(cover);
                }
            }
        }
    }

    state.cache.set(&cache_key, ep).await;
    Json(ep).into_response()
}

pub async fn episode_mirrors(
    Path(slug): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    State(state): State<AppState>,
) -> Response {
    let cache_key = format!("mirrors_{}", slug);
    if let Some(cached) = state.cache.get::<Value>(&cache_key, MIRRORS_CACHE_TTL_MS).await {
        return Json(cached).into_response();
    }

    let matched_key = detect_source_key(&slug);
    let origin_source = if let Some(k) = matched_key {
        capitalize_first(k)
    } else if slug.starts_with("oploverz-") {
        "Oploverz".to_string()
    } else if slug.starts_with("alqanime-") {
        "Alqanime".to_string()
    } else {
        "Otakudesu".to_string()
    };

    let re_ep = Regex::new(r"(?i)(?:-episode-|-ep-|episode\s*|ep\s*)(\d+)").unwrap();
    let ep_number = re_ep.captures(&slug).map(|c| c[1].to_string());

    let mut clean_parent = slug
        .split("-episode-")
        .next()
        .unwrap_or(&slug)
        .split("-ep-")
        .next()
        .unwrap_or(&slug)
        .replace("oploverz-", "")
        .replace("alqanime-", "");
    for &key in SOURCE_KEYS {
        clean_parent = clean_parent.replace(&format!("{}-", key), "");
    }

    let mut mirrors = Vec::new();
    let mut downloads = Vec::new();

    if let Some(ep_num) = ep_number {
        let mut futs = Vec::new();

        if origin_source != "Otakudesu" {
            let parent = params.get("otakudesu").cloned().unwrap_or_else(|| clean_parent.clone());
            let st = state.clone();
            let ep = ep_num.clone();
            futs.push(tokio::spawn(async move {
                ("Otakudesu".to_string(), get_otakudesu_episode(&st, &parent, &ep).await)
            }));
        }
        if origin_source != "Oploverz" {
            let parent = params
                .get("oploverz")
                .map(|s| s.replace("oploverz-", ""))
                .unwrap_or_else(|| clean_parent.clone());
            let st = state.clone();
            let ep = ep_num.clone();
            futs.push(tokio::spawn(async move {
                (
                    "Oploverz".to_string(),
                    get_oploverz_episode(&st.client, &st.config, &parent, &ep).await,
                )
            }));
        }
        if origin_source != "Alqanime" {
            let parent = params
                .get("alqanime")
                .map(|s| s.replace("alqanime-", ""))
                .unwrap_or_else(|| clean_parent.clone());
            let st = state.clone();
            let ep = ep_num.clone();
            futs.push(tokio::spawn(async move {
                let res = get_alqanime_episode(
                    &st.client,
                    &st.config,
                    &format!("{}-episode-{}", parent, ep),
                )
                .await;
                ("Alqanime".to_string(), res)
            }));
        }
        for &key in &state.config.active_source_keys() {
            let disp = capitalize_first(key);
            if origin_source != disp {
                let parent = params
                    .get(key)
                    .map(|s| s.replace(&format!("{}-", key), ""))
                    .unwrap_or_else(|| clean_parent.clone());
                let st = state.clone();
                let ep = ep_num.clone();
                futs.push(tokio::spawn(async move {
                    let res = get_episode_from_source(
                        &st.client,
                        &st.config,
                        key,
                        &format!("{}-episode-{}", parent, ep),
                    )
                    .await;
                    (disp, res)
                }));
            }
        }

        for res in join_all(futs).await {
            if let Ok((src, Some(ep_data))) = res {
                for mut m in ep_data.mirrors {
                    m.source = Some(src.clone());
                    mirrors.push(m);
                }
                for mut dl in ep_data.downloads {
                    dl.source = Some(src.clone());
                    downloads.push(dl);
                }
            }
        }
    }

    let out = json!({
        "mirrors": mirrors,
        "downloads": downloads
    });
    state.cache.set(&cache_key, &out).await;
    Json(out).into_response()
}

pub async fn batch_detail(Path(slug): Path<String>, State(state): State<AppState>) -> Response {
    match fetch_html(
        &state.client,
        &state.config.otakudesu_url,
        &format!("/batch/{}/", slug),
    )
    .await
    {
        Ok(html) => Json(parse_batch_details(&html)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}
