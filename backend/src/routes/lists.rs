use crate::config::{capitalize_first, SOURCE_KEYS};
use crate::models::{AnimeCard, SearchItem};
use crate::routes::AppState;
use crate::scrapers::{
    alqanime::{get_latest_alqanime, search_alqanime},
    kusonime::get_kusonime_anime_list,
    multi::{clean_series_slug, get_anime_list_from_source, get_latest_from_source, search_from_source},
    oploverz::{get_latest_oploverz, search_oploverz},
    otakudesu::{
        extract_redirect_from_post, fetch_html, parse_anime_list, parse_genre_anime_list,
        parse_genre_list, parse_home_list, parse_jadwal_rilis, parse_ongoing_anime_list,
        parse_search_list,
    },
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Datelike, Duration as ChronoDuration, FixedOffset, Local, NaiveDate, TimeZone};
use futures::future::join_all;
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::Duration;

const ONE_HOUR_MS: u128 = 60 * 60 * 1000;
const THREE_DAYS_MS: u128 = 3 * 24 * 60 * 60 * 1000;
const ONE_MONTH_MS: u128 = 30 * 24 * 60 * 60 * 1000;

#[derive(Deserialize)]
pub struct PageQuery {
    pub page: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

fn today_indonesian_weekday() -> &'static str {
    let wib = FixedOffset::east_opt(7 * 3600).unwrap();
    let now = chrono::Utc::now().with_timezone(&wib);
    match now.weekday() {
        chrono::Weekday::Sun => "Minggu",
        chrono::Weekday::Mon => "Senin",
        chrono::Weekday::Tue => "Selasa",
        chrono::Weekday::Wed => "Rabu",
        chrono::Weekday::Thu => "Kamis",
        chrono::Weekday::Fri => "Jumat",
        chrono::Weekday::Sat => "Sabtu",
    }
}

fn get_core_keywords(title: &str) -> String {
    let re_parens = Regex::new(r"\([^)]*\)").unwrap();
    let re_sub = Regex::new(r"(?i)subtitle indonesia|sub indo").unwrap();
    let re_non_alnum = Regex::new(r"[^a-z0-9\s]").unwrap();
    let re_spaces = Regex::new(r"\s+").unwrap();
    let re_season = Regex::new(r"(?i)season\s*(\d+)|s\s*(\d+)").unwrap();

    let t = title.to_lowercase();
    let t = re_parens.replace_all(&t, "");
    let t = re_sub.replace_all(&t, "");
    let t = re_non_alnum.replace_all(&t, "");
    let clean = re_spaces.replace_all(&t, " ").trim().to_string();

    let words: Vec<&str> = clean.split(' ').filter(|w| w.len() > 1).collect();
    let base = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
    if let Some(caps) = re_season.captures(&clean) {
        let s_num = caps.get(1).or_else(|| caps.get(2)).map(|m| m.as_str()).unwrap_or("");
        return format!("{} s{}", base, s_num);
    }
    base
}

fn is_title_similar_ongoing(title_a: &str, title_b: &str) -> bool {
    let core_a = get_core_keywords(title_a);
    let core_b = get_core_keywords(title_b);
    if core_a.is_empty() || core_b.is_empty() {
        return false;
    }
    if core_a.len() < 5 || core_b.len() < 5 {
        return core_a == core_b;
    }
    let words_a: Vec<&str> = core_a.split(' ').collect();
    let words_b: Vec<&str> = core_b.split(' ').collect();
    let intersection = words_a.iter().filter(|w| words_b.contains(w)).count();
    let min_len = words_a.len().min(words_b.len()).max(1);
    (intersection as f64 / min_len as f64) >= 0.6
}

fn parse_to_timestamp(date_str: Option<&str>) -> i64 {
    let Some(ds) = date_str else { return 0 };
    if ds.is_empty() || ds == "Update" || ds == "Ongoing" {
        return 0;
    }
    if ds.chars().all(|c| c.is_ascii_alphabetic()) {
        return chrono::Utc::now().timestamp_millis() - 3_600_000;
    }
    let re = Regex::new(r"(\d+)\s+([a-zA-Z]+)").unwrap();
    if let Some(caps) = re.captures(ds) {
        let day: u32 = caps.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        let month_name = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let month = match month_name {
            "Jan" => 1,
            "Feb" => 2,
            "Mar" => 3,
            "Apr" => 4,
            "Mei" => 5,
            "Jun" => 6,
            "Jul" => 7,
            "Agu" => 8,
            "Sep" => 9,
            "Okt" => 10,
            "Nov" => 11,
            "Des" => 12,
            _ => 1,
        };
        let year = Local::now().year();
        if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
            return d.and_hms_opt(0, 0, 0).map(|dt| dt.and_utc().timestamp_millis()).unwrap_or(0);
        }
    }
    0
}

pub async fn ongoing(State(state): State<AppState>) -> Response {
    let cache_key = "ongoing_list";
    if let Some(mut cached) = state.cache.get::<Vec<AnimeCard>>(cache_key, ONE_HOUR_MS).await {
        if !state.config.oploverz_enabled {
            cached.retain(|i| i.source.as_deref() != Some("Oploverz"));
        }
        if !state.config.alqanime_enabled {
            cached.retain(|i| i.source.as_deref() != Some("Alqanime"));
        }
        for &key in SOURCE_KEYS {
            let enabled = state.config.get_source(key).map(|c| c.enabled).unwrap_or(false);
            if !enabled {
                let disp = capitalize_first(key);
                cached.retain(|i| i.source.as_deref() != Some(disp.as_str()));
            }
        }
        return Json(cached).into_response();
    }

    let active_keys = state.config.active_source_keys();
    let otaku_fut = fetch_html(&state.client, &state.config.otakudesu_url, "/");
    let enrich_fut = tokio::time::timeout(Duration::from_secs(5), async {
        let oplo_fut = get_latest_oploverz(&state.client, &state.config);
        let alqa_fut = get_latest_alqanime(&state.client, &state.config);
        let dyn_futs = join_all(
            active_keys
                .iter()
                .map(|&k| get_latest_from_source(&state.client, &state.config, k)),
        );
        tokio::join!(oplo_fut, alqa_fut, dyn_futs)
    });

    let (otaku_res, enrich_res) = tokio::join!(otaku_fut, enrich_fut);
    let (oplo_data, alqa_data, dyn_results) = match enrich_res {
        Ok(v) => v,
        Err(_) => (Vec::new(), Vec::new(), Vec::new()),
    };

    let otaku_data = match otaku_res {
        Ok(html) => parse_home_list(&html, "ongoing"),
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e })),
            )
                .into_response();
        }
    };

    let today_name = today_indonesian_weekday();

    let mut dynamic_data_list: Vec<(String, String, Vec<AnimeCard>)> = Vec::new();
    for (idx, &key) in active_keys.iter().enumerate() {
        let disp = capitalize_first(key);
        let data = dyn_results.get(idx).cloned().unwrap_or_default();
        let normalized = data
            .into_iter()
            .map(|mut item| {
                item.slug = format!("{}-{}", key, clean_series_slug(&item.slug));
                item.source = Some(disp.clone());
                item.day_or_rating = Some(today_name.to_string());
                let d = item.date.clone().unwrap_or_default();
                item.date = Some(if !d.is_empty() && d != "Update" { d } else { "Update".to_string() });
                item
            })
            .collect();
        dynamic_data_list.push((key.to_string(), disp, normalized));
    }

    let normalized_oplo: Vec<AnimeCard> = oplo_data
        .into_iter()
        .map(|mut item| {
            item.slug = format!("oploverz-{}", clean_series_slug(&item.slug));
            item.source = Some("Oploverz".to_string());
            item.day_or_rating = Some(today_name.to_string());
            let d = item.date.clone().unwrap_or_default();
            item.date = Some(if !d.is_empty() && d != "Ongoing" { d } else { "Ongoing".to_string() });
            item
        })
        .collect();

    let normalized_alqa: Vec<AnimeCard> = alqa_data
        .into_iter()
        .map(|mut item| {
            item.slug = format!("alqanime-{}", clean_series_slug(&item.slug));
            item.source = Some("Alqanime".to_string());
            item.day_or_rating = Some(today_name.to_string());
            let d = item.date.clone().unwrap_or_default();
            item.date = Some(if !d.is_empty() && d != "Update" { d } else { "Update".to_string() });
            item
        })
        .collect();

    let mut seen_otaku = HashSet::new();
    let unique_otaku: Vec<AnimeCard> = otaku_data
        .into_iter()
        .filter(|i| seen_otaku.insert(i.slug.clone()))
        .collect();

    let mut matched_oplo = HashSet::new();
    let mut matched_alqa = HashSet::new();
    let mut matched_dyn: HashMap<String, HashSet<String>> = HashMap::new();

    let mut merged = Vec::new();
    for mut item in unique_otaku {
        if let Some(op) = normalized_oplo
            .iter()
            .find(|op| !matched_oplo.contains(&op.slug) && is_title_similar_ongoing(&item.title, &op.title))
        {
            matched_oplo.insert(op.slug.clone());
            item.extra.insert("mirrorSlug".to_string(), Value::String(op.slug.clone()));
        }

        if let Some(al) = normalized_alqa
            .iter()
            .find(|al| !matched_alqa.contains(&al.slug) && is_title_similar_ongoing(&item.title, &al.title))
        {
            matched_alqa.insert(al.slug.clone());
            item.extra
                .insert("mirrorSlugAlqanime".to_string(), Value::String(al.slug.clone()));
        }

        for (key, disp, data) in &dynamic_data_list {
            let set = matched_dyn.entry(key.clone()).or_default();
            if let Some(m) = data
                .iter()
                .find(|d| !set.contains(&d.slug) && is_title_similar_ongoing(&item.title, &d.title))
            {
                set.insert(m.slug.clone());
                item.extra
                    .insert(format!("mirrorSlug{}", disp), Value::String(m.slug.clone()));
            }
        }
        merged.push(item);
    }

    merged.sort_by(|a, b| {
        let tb = parse_to_timestamp(b.date.as_deref());
        let ta = parse_to_timestamp(a.date.as_deref());
        tb.cmp(&ta)
    });

    state.cache.set(cache_key, &merged).await;
    Json(merged).into_response()
}

pub async fn ongoing_list(Query(q): Query<PageQuery>, State(state): State<AppState>) -> Response {
    let page = q.page.and_then(|p| p.parse::<u32>().ok()).unwrap_or(1);
    let path = if page > 1 {
        format!("/ongoing-anime/page/{}/", page)
    } else {
        "/ongoing-anime/".to_string()
    };
    match fetch_html(&state.client, &state.config.otakudesu_url, &path).await {
        Ok(html) => Json(parse_ongoing_anime_list(&html)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn completed(State(state): State<AppState>) -> Response {
    match fetch_html(&state.client, &state.config.otakudesu_url, "/").await {
        Ok(html) => Json(parse_home_list(&html, "completed")).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn complete_anime(Query(q): Query<PageQuery>, State(state): State<AppState>) -> Response {
    let page = q.page.and_then(|p| p.parse::<u32>().ok()).unwrap_or(1);
    let path = if page > 1 {
        format!("/complete-anime/page/{}/", page)
    } else {
        "/complete-anime/".to_string()
    };
    match fetch_html(&state.client, &state.config.otakudesu_url, &path).await {
        Ok(html) => Json(parse_ongoing_anime_list(&html)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn genres(State(state): State<AppState>) -> Response {
    let cache_key = "genre_list";
    if let Some(cached) = state.cache.get::<Value>(cache_key, ONE_MONTH_MS).await {
        return Json(cached).into_response();
    }
    match fetch_html(&state.client, &state.config.otakudesu_url, "/genre-list/").await {
        Ok(html) => {
            let data = Value::Array(parse_genre_list(&html));
            state.cache.set(cache_key, &data).await;
            Json(data).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn genre_detail(
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
    State(state): State<AppState>,
) -> Response {
    let page = q.page.and_then(|p| p.parse::<u32>().ok()).unwrap_or(1);
    let path = if page > 1 {
        format!("/genres/{}/page/{}/", slug, page)
    } else {
        format!("/genres/{}/", slug)
    };
    match fetch_html(&state.client, &state.config.otakudesu_url, &path).await {
        Ok(html) => Json(parse_genre_anime_list(&html)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn jadwal(State(state): State<AppState>) -> Response {
    match fetch_html(&state.client, &state.config.otakudesu_url, "/jadwal-rilis/").await {
        Ok(html) => Json(parse_jadwal_rilis(&html)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn jadwal_waktu(State(state): State<AppState>) -> Response {
    let mut results: HashMap<&'static str, Vec<Value>> = HashMap::from([
        ("Senin", Vec::new()),
        ("Selasa", Vec::new()),
        ("Rabu", Vec::new()),
        ("Kamis", Vec::new()),
        ("Jumat", Vec::new()),
        ("Sabtu", Vec::new()),
        ("Minggu", Vec::new()),
    ]);

    let wib = FixedOffset::east_opt(7 * 3600).unwrap();
    let now = chrono::Utc::now().with_timezone(&wib);
    let days_from_mon = now.weekday().num_days_from_monday() as i64;
    let monday_date = now.date_naive() - ChronoDuration::days(days_from_mon);
    let start_dt = wib
        .from_local_datetime(&monday_date.and_hms_opt(0, 0, 0).unwrap())
        .unwrap();
    let start_ts = start_dt.timestamp();
    let end_ts = start_ts + 7 * 24 * 3600;

    let gql_query = r#"
query ($start: Int, $end: Int) {
  Page(page: 1, perPage: 50) {
    airingSchedules(airingAt_greater: $start, airingAt_lesser: $end, sort: TIME) {
      id
      episode
      airingAt
      media {
        id
        idMal
        title { romaji english native }
        coverImage { large }
        averageScore
        episodes
      }
    }
  }
}
"#;

    let res = state
        .client
        .post("https://graphql.anilist.co")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&json!({
            "query": gql_query,
            "variables": { "start": start_ts, "end": end_ts }
        }))
        .timeout(Duration::from_secs(8))
        .send()
        .await;

    if let Ok(r) = res {
        if r.status().is_success() {
            if let Ok(json_body) = r.json::<Value>().await {
                if let Some(schedules) = json_body
                    .pointer("/data/Page/airingSchedules")
                    .and_then(|v| v.as_array())
                {
                    let mut seen_per_day: HashMap<&'static str, HashSet<i64>> = HashMap::new();
                    for sched in schedules {
                        let Some(media) = sched.get("media") else { continue };
                        let airing_at = sched.get("airingAt").and_then(|v| v.as_i64()).unwrap_or(0);
                        let dt = chrono::DateTime::from_timestamp(airing_at, 0)
                            .map(|d| d.with_timezone(&wib))
                            .unwrap_or(now);
                        let day_name = match dt.weekday() {
                            chrono::Weekday::Mon => "Senin",
                            chrono::Weekday::Tue => "Selasa",
                            chrono::Weekday::Wed => "Rabu",
                            chrono::Weekday::Thu => "Kamis",
                            chrono::Weekday::Fri => "Jumat",
                            chrono::Weekday::Sat => "Sabtu",
                            chrono::Weekday::Sun => "Minggu",
                        };
                        let mal_id = media
                            .get("idMal")
                            .and_then(|v| v.as_i64())
                            .or_else(|| media.get("id").and_then(|v| v.as_i64()))
                            .unwrap_or(0);
                        let seen = seen_per_day.entry(day_name).or_default();
                        if !seen.insert(mal_id) {
                            continue;
                        }

                        let title = media
                            .pointer("/title/english")
                            .and_then(|v| v.as_str())
                            .or_else(|| media.pointer("/title/romaji").and_then(|v| v.as_str()))
                            .unwrap_or("");
                        let title_id = media.pointer("/title/native").and_then(|v| v.as_str());
                        let time_str = dt.format("%H:%M").to_string();
                        let episodes = media
                            .get("episodes")
                            .and_then(|v| v.as_i64())
                            .or_else(|| sched.get("episode").and_then(|v| v.as_i64()));
                        let score = media
                            .get("averageScore")
                            .and_then(|v| v.as_f64())
                            .map(|s| format!("{:.1}", s / 10.0));
                        let thumb = media.pointer("/coverImage/large").and_then(|v| v.as_str());
                        let media_id = media.get("id").and_then(|v| v.as_i64()).unwrap_or(0);

                        if let Some(list) = results.get_mut(day_name) {
                            list.push(json!({
                                "malId": mal_id,
                                "title": title,
                                "titleId": title_id,
                                "time": time_str,
                                "timezone": "Asia/Jakarta",
                                "episodes": episodes,
                                "score": score,
                                "thumb": thumb,
                                "url": format!("https://anilist.co/anime/{}", media_id)
                            }));
                        }
                    }
                }
            }
        }
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, s-maxage=1800, stale-while-revalidate=900"),
    );
    (StatusCode::OK, headers, Json(results)).into_response()
}

fn re_sub() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)subtitle indonesia|sub indo").unwrap())
}

fn re_sea_all() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)season\s*\d+|s\d+").unwrap())
}

fn re_non_alnum_space() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[^a-z0-9\s]").unwrap())
}

fn get_season_num(title: &str) -> i32 {
    static RE_ORD: OnceLock<Regex> = OnceLock::new();
    static RE_SEA: OnceLock<Regex> = OnceLock::new();
    static RE_S: OnceLock<Regex> = OnceLock::new();
    let t = title.to_lowercase();
    if let Some(c) = RE_ORD.get_or_init(|| Regex::new(r"(\d+)(?:st|nd|rd|th)\s+season").unwrap()).captures(&t) {
        if let Ok(n) = c[1].parse() {
            return n;
        }
    }
    if let Some(c) = RE_SEA.get_or_init(|| Regex::new(r"season\s+(\d+)").unwrap()).captures(&t) {
        if let Ok(n) = c[1].parse() {
            return n;
        }
    }
    if let Some(c) = RE_S.get_or_init(|| Regex::new(r"\bs(\d+)\b").unwrap()).captures(&t) {
        if let Ok(n) = c[1].parse() {
            return n;
        }
    }
    1
}

fn clean_search_title(t: &str) -> String {
    static RE_NON: OnceLock<Regex> = OnceLock::new();
    let main_part = t.split([':', '(']).next().unwrap_or(t).to_lowercase();
    let s = re_sub().replace_all(&main_part, "");
    let s = re_sea_all().replace_all(&s, "");
    RE_NON.get_or_init(|| Regex::new(r"[^a-z0-9]").unwrap()).replace_all(&s, "").trim().to_string()
}

fn is_search_match(t1: &str, t2: &str) -> bool {
    if get_season_num(t1) != get_season_num(t2) {
        return false;
    }
    let n1 = clean_search_title(t1);
    let n2 = clean_search_title(t2);
    !n1.is_empty() && !n2.is_empty() && (n1.contains(&n2) || n2.contains(&n1))
}

pub async fn search(Query(q): Query<SearchQuery>, State(state): State<AppState>) -> Response {
    let query = q.q.unwrap_or_default();
    if query.is_empty() {
        return Json(json!([])).into_response();
    }

    let is_post_id = query.chars().all(|c| c.is_ascii_digit());
    let target_url = if is_post_id {
        format!("/?p={}", query)
    } else {
        format!("/?s={}&post_type=anime", urlencoding::encode(&query))
    };

    let active_keys = state.config.active_source_keys();
    let otaku_fut = fetch_html(&state.client, &state.config.otakudesu_url, &target_url);
    let oplo_fut = search_oploverz(&state.client, &state.config, &query);
    let alqa_fut = search_alqanime(&state.client, &state.config, &query);
    let dyn_futs = join_all(
        active_keys
            .iter()
            .map(|&k| search_from_source(&state.client, &state.config, k, &query)),
    );

    let (otaku_res, oplo_data, alqa_data, dyn_results) =
        tokio::join!(otaku_fut, oplo_fut, alqa_fut, dyn_futs);

    let otaku_data: Vec<SearchItem> = match otaku_res {
        Ok(html) => {
            if is_post_id {
                if let Some((title, slug)) = extract_redirect_from_post(&html) {
                    vec![SearchItem {
                        title,
                        slug,
                        genres: Vec::new(),
                        status: "Redirect".to_string(),
                        rating: String::new(),
                        thumb: None,
                        source: None,
                        redirect: Some(true),
                        extra: Default::default(),
                    }]
                } else {
                    parse_search_list(&html)
                }
            } else {
                parse_search_list(&html)
            }
        }
        Err(_) => Vec::new(),
    };

    let mut all_items: Vec<(String, SearchItem)> = Vec::new();
    for item in otaku_data {
        all_items.push(("Otakudesu".to_string(), item));
    }
    for mut item in oplo_data {
        item.slug = format!("oploverz-{}", item.slug);
        all_items.push(("Oploverz".to_string(), item));
    }
    for mut item in alqa_data {
        item.slug = format!("alqanime-{}", item.slug);
        all_items.push(("Alqanime".to_string(), item));
    }
    for (idx, &key) in active_keys.iter().enumerate() {
        let disp = capitalize_first(key);
        for mut item in dyn_results.get(idx).cloned().unwrap_or_default() {
            item.slug = format!("{}-{}", key, item.slug);
            all_items.push((disp.clone(), item));
        }
    }

    let mut final_merged: Vec<Value> = Vec::new();
    for (src, item) in all_items {
        let existing_idx = final_merged.iter().position(|f| {
            f.get("title")
                .and_then(|t| t.as_str())
                .map(|t| is_search_match(t, &item.title))
                .unwrap_or(false)
        });

        if let Some(idx) = existing_idx {
            let obj = final_merged[idx].as_object_mut().unwrap();
            if src == "Oploverz" {
                obj.insert("mirrorSlug".to_string(), Value::String(item.slug.clone()));
            } else if src == "Alqanime" {
                obj.insert("mirrorSlugAlqanime".to_string(), Value::String(item.slug.clone()));
            } else if src != "Otakudesu" {
                obj.insert(format!("mirrorSlug{}", src), Value::String(item.slug.clone()));
            }

            let cur_thumb = obj.get("thumb").and_then(|v| v.as_str()).unwrap_or("");
            if (cur_thumb.is_empty() || cur_thumb.contains("placeholder"))
                && item.thumb.as_deref().map(|t| !t.contains("placeholder")).unwrap_or(false)
            {
                obj.insert("thumb".to_string(), json!(item.thumb));
            }
        } else {
            let mut obj = serde_json::Map::new();
            obj.insert("title".to_string(), Value::String(item.title));
            obj.insert("slug".to_string(), Value::String(item.slug.clone()));
            obj.insert("thumb".to_string(), json!(item.thumb));
            obj.insert("status".to_string(), Value::String(item.status));
            obj.insert("source".to_string(), Value::String(src.clone()));
            if let Some(r) = item.redirect {
                obj.insert("redirect".to_string(), Value::Bool(r));
            }
            if src == "Oploverz" {
                obj.insert("mirrorSlug".to_string(), Value::String(item.slug));
            } else if src == "Alqanime" {
                obj.insert("mirrorSlugAlqanime".to_string(), Value::String(item.slug));
            } else if src != "Otakudesu" {
                obj.insert(format!("mirrorSlug{}", src), Value::String(item.slug));
            }
            final_merged.push(Value::Object(obj));
        }
    }

    Json(final_merged).into_response()
}

struct PreCleaned {
    words: Vec<String>,
    season: i32,
}

fn preclean_title(t: &str) -> PreCleaned {
    let s = t.to_lowercase();
    let s = re_sub().replace_all(&s, "");
    let s = re_sea_all().replace_all(&s, "");
    let s = re_non_alnum_space().replace_all(&s, "");
    let words: Vec<String> = s.split_whitespace().map(String::from).collect();
    PreCleaned {
        words,
        season: get_season_num(t),
    }
}

fn is_precleaned_similar(a: &PreCleaned, b: &PreCleaned) -> bool {
    if a.words.is_empty() || b.words.is_empty() || a.season != b.season {
        return false;
    }
    let inter = a.words.iter().filter(|w| b.words.contains(w)).count();
    let min_len = a.words.len().min(b.words.len());
    (inter as f64 / min_len as f64) >= 0.7
}

pub async fn animelist(State(state): State<AppState>) -> Response {
    let cache_key = "merged_animelist";
    if let Some(cached) = state.cache.get::<Value>(cache_key, THREE_DAYS_MS).await {
        return Json(cached).into_response();
    }

    let otaku_html = match fetch_html(&state.client, &state.config.otakudesu_url, "/anime-list/").await {
        Ok(h) => h,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    };
    let mut merged = parse_anime_list(&otaku_html);

    let active_keys = state.config.active_source_keys();
    let (kuso_list, dyn_lists) = match tokio::time::timeout(Duration::from_secs(6), async {
        let kuso_fut = get_kusonime_anime_list(&state.client, &state.config, &state.cache);
        let dyn_futs = join_all(
            active_keys
                .iter()
                .map(|&k| get_anime_list_from_source(&state.client, &state.config, k)),
        );
        tokio::join!(kuso_fut, dyn_futs)
    })
    .await
    {
        Ok(v) => v,
        Err(_) => (HashMap::new(), Vec::new()),
    };

    let mut added: Vec<PreCleaned> = merged
        .values()
        .flat_map(|v| {
            v.iter()
                .filter_map(|i| i.get("title").and_then(|t| t.as_str()).map(preclean_title))
        })
        .collect();

    for (letter, items) in kuso_list {
        let entry = merged.entry(letter).or_default();
        for item in items {
            let t = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let pc = preclean_title(t);
            if !added.iter().any(|a| is_precleaned_similar(a, &pc)) {
                added.push(pc);
                entry.push(item);
            }
        }
    }

    for dyn_map in dyn_lists {
        for (letter, items) in dyn_map {
            let entry = merged.entry(letter.to_uppercase()).or_default();
            for item in items {
                let t = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let pc = preclean_title(t);
                if !added.iter().any(|a| is_precleaned_similar(a, &pc)) {
                    added.push(pc);
                    entry.push(item);
                }
            }
        }
    }

    merged.retain(|_, v| !v.is_empty());
    for list in merged.values_mut() {
        list.sort_by(|a, b| {
            let ta = a.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let tb = b.get("title").and_then(|v| v.as_str()).unwrap_or("");
            ta.cmp(tb)
        });
    }

    state.cache.set(cache_key, &merged).await;
    Json(merged).into_response()
}
