use crate::config::{AppConfig, USER_AGENT};
use crate::models::{
    AnimeCard, AnimeDetails, DownloadGroup, DownloadLink, EpisodeDetails, EpisodeItem, MirrorItem,
    SearchItem,
};
use reqwest::Client;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::time::Duration;

async fn fetch_json(client: &Client, config: &AppConfig, url: &str) -> Option<Value> {
    if !config.oploverz_enabled {
        return None;
    }
    let res = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    res.json::<Value>().await.ok()
}

pub async fn get_latest_oploverz(client: &Client, config: &AppConfig) -> Vec<AnimeCard> {
    if !config.oploverz_enabled {
        return Vec::new();
    }
    let url = format!("{}/episodes?limit=20", config.oploverz_api_url);
    let Some(json) = fetch_json(client, config, &url).await else {
        return Vec::new();
    };
    let Some(arr) = json.get("data").and_then(|d| d.as_array()) else {
        return Vec::new();
    };

    arr.iter()
        .map(|item| {
            let series = item.get("series").unwrap_or(&Value::Null);
            let poster = series
                .get("poster")
                .or_else(|| item.get("cover"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let thumb = if poster.is_empty() {
                "/placeholder.svg".to_string()
            } else if poster.starts_with("http") {
                poster.to_string()
            } else {
                format!("https://backapi.oploverz.ac{}", poster)
            };
            let title = series
                .get("title")
                .or_else(|| item.get("title"))
                .and_then(|v| v.as_str())
                .unwrap_or("Ongoing")
                .to_string();
            let series_slug = series
                .get("slug")
                .and_then(|v| v.as_str())
                .unwrap_or("anime");
            let ep_num = item
                .get("episodeNumber")
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    _ => v.to_string(),
                })
                .unwrap_or_else(|| "?".to_string());
            let date = item
                .get("releasedAt")
                .and_then(|v| v.as_str())
                .map(|s| s.chars().take(10).collect::<String>())
                .unwrap_or_else(|| "Ongoing".to_string());

            AnimeCard {
                title,
                slug: format!("{}-episode-{}", series_slug, ep_num),
                ep: Some(format!("Episode {}", ep_num)),
                date: Some(date),
                thumb: Some(thumb),
                day_or_rating: None,
                source: Some("Oploverz".to_string()),
                extra: Map::new(),
            }
        })
        .collect()
}

pub async fn search_oploverz(client: &Client, config: &AppConfig, query: &str) -> Vec<SearchItem> {
    if !config.oploverz_enabled {
        return Vec::new();
    }
    let url = format!(
        "{}/series?search={}&limit=15",
        config.oploverz_api_url,
        urlencoding::encode(query)
    );
    let Some(json) = fetch_json(client, config, &url).await else {
        return Vec::new();
    };
    let Some(arr) = json.get("data").and_then(|d| d.as_array()) else {
        return Vec::new();
    };

    arr.iter()
        .map(|item| {
            let cover = item.get("cover").and_then(|v| v.as_str()).unwrap_or("");
            let thumb = if cover.is_empty() {
                "/placeholder.svg".to_string()
            } else {
                format!("https://backapi.oploverz.ac{}", cover)
            };
            let genres = item
                .get("genres")
                .and_then(|g| g.as_array())
                .map(|gs| {
                    gs.iter()
                        .filter_map(|x| x.get("name").and_then(|n| n.as_str()).map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            SearchItem {
                title: item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                slug: item.get("slug").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                genres,
                status: item.get("status").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string(),
                rating: item
                    .get("rating")
                    .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
                    .unwrap_or_else(|| "?".to_string()),
                thumb: Some(thumb),
                source: Some("Oploverz".to_string()),
                redirect: None,
                extra: Map::new(),
            }
        })
        .collect()
}

pub async fn get_oploverz_details(
    client: &Client,
    config: &AppConfig,
    slug: &str,
) -> Option<AnimeDetails> {
    if !config.oploverz_enabled {
        return None;
    }
    let url = format!("{}/series/{}", config.oploverz_api_url, slug);
    let json = fetch_json(client, config, &url).await?;
    let item = json.get("data")?;

    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut info = HashMap::new();
    info.insert("Judul".to_string(), title.clone());
    info.insert(
        "Status".to_string(),
        item.get("status").and_then(|v| v.as_str()).unwrap_or("Ongoing").to_string(),
    );
    info.insert(
        "Rating".to_string(),
        item.get("rating")
            .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
            .unwrap_or_else(|| "?".to_string()),
    );
    info.insert(
        "Tipe".to_string(),
        item.get("type").and_then(|v| v.as_str()).unwrap_or("TV").to_string(),
    );

    let series_id = item.get("id").map(|v| v.to_string()).unwrap_or_default();
    let ep_url = format!("{}/episodes?seriesId={}&limit=500", config.oploverz_api_url, series_id);
    let ep_json = fetch_json(client, config, &ep_url).await;
    let episodes = ep_json
        .as_ref()
        .and_then(|j| j.get("data"))
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .map(|ep| {
                    let ep_num = ep
                        .get("episodeNumber")
                        .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
                        .unwrap_or_default();
                    let ep_title = ep
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Subtitle Indonesia");
                    let date = ep
                        .get("releasedAt")
                        .and_then(|v| v.as_str())
                        .map(|s| s.chars().take(10).collect::<String>())
                        .unwrap_or_default();
                    EpisodeItem {
                        title: format!("Episode {}: {}", ep_num, ep_title).trim().to_string(),
                        slug: format!("oploverz-{}-episode-{}", slug, ep_num),
                        date,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let cover = item.get("cover").and_then(|v| v.as_str()).unwrap_or("");
    let thumb = if cover.is_empty() {
        None
    } else {
        Some(format!("https://backapi.oploverz.ac{}", cover))
    };
    let genres = item
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|gs| {
            gs.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();

    Some(AnimeDetails {
        title,
        slug: None,
        thumb,
        info,
        sinopsis: item.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        batch_slug: None,
        genres,
        episodes,
        source: Some("Oploverz".to_string()),
    })
}

pub async fn get_oploverz_episode(
    client: &Client,
    config: &AppConfig,
    series_slug: &str,
    ep_number: &str,
) -> Option<EpisodeDetails> {
    if !config.oploverz_enabled {
        return None;
    }
    let s_url = format!("{}/series/{}", config.oploverz_api_url, series_slug);
    let series_json = fetch_json(client, config, &s_url).await?;
    let series_data = series_json.get("data")?;
    let series_id = series_data.get("id")?.to_string();

    let eps_url = format!("{}/episodes?seriesId={}&limit=500", config.oploverz_api_url, series_id);
    let eps_json = fetch_json(client, config, &eps_url).await?;
    let eps_arr = eps_json.get("data")?.as_array()?;

    let episode = eps_arr.iter().find(|ep| {
        let num = ep
            .get("episodeNumber")
            .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
            .unwrap_or_default();
        num == ep_number
    })?;

    let mirrors: Vec<MirrorItem> = episode
        .get("streamUrl")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(idx, st)| {
                    let server = st
                        .get("source")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_else(|| format!("Player {}", idx + 1));
                    let content = st.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let quality = if server.contains("720") {
                        "720p"
                    } else if server.contains("1080") {
                        "1080p"
                    } else {
                        "480p"
                    }
                    .to_string();
                    MirrorItem {
                        quality,
                        server,
                        content,
                        source: None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let mut downloads = Vec::new();
    if let Some(dl_arr) = episode.get("downloadUrl").and_then(|d| d.as_array()) {
        for dl in dl_arr {
            let format = dl.get("format").and_then(|v| v.as_str()).unwrap_or("Mp4");
            if let Some(res_arr) = dl.get("resolutions").and_then(|r| r.as_array()) {
                for res in res_arr {
                    let resolution = res.get("resolution").and_then(|v| v.as_str()).unwrap_or("480p");
                    let quality = format!("{} {}", format.to_uppercase(), resolution);
                    let links: Vec<DownloadLink> = res
                        .get("servers")
                        .and_then(|s| s.as_array())
                        .map(|srvs| {
                            srvs.iter()
                                .map(|srv| DownloadLink {
                                    server: srv.get("name").and_then(|v| v.as_str()).unwrap_or("Server").to_string(),
                                    href: srv.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if !links.is_empty() {
                        downloads.push(DownloadGroup {
                            quality,
                            links,
                            source: None,
                        });
                    }
                }
            }
        }
    }

    let current_num: f64 = ep_number.parse().unwrap_or(0.0);
    let prev_slug = eps_arr
        .iter()
        .find(|ep| {
            ep.get("episodeNumber")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
                .map(|n| (n - (current_num - 1.0)).abs() < 0.001)
                .unwrap_or(false)
        })
        .map(|_| format!("oploverz-{}-episode-{}", series_slug, current_num - 1.0));
    let next_slug = eps_arr
        .iter()
        .find(|ep| {
            ep.get("episodeNumber")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
                .map(|n| (n - (current_num + 1.0)).abs() < 0.001)
                .unwrap_or(false)
        })
        .map(|_| format!("oploverz-{}-episode-{}", series_slug, current_num + 1.0));

    let series_title = series_data.get("title").and_then(|v| v.as_str()).unwrap_or("");
    let default_stream_url = mirrors.first().map(|m| m.content.clone());

    Some(EpisodeDetails {
        title: format!("{} Episode {}", series_title, ep_number),
        default_stream_url,
        prev_slug,
        next_slug,
        anime_slug: Some(format!("oploverz-{}", series_slug)),
        downloads,
        mirrors,
        thumb: None,
        source: Some("Oploverz".to_string()),
    })
}
