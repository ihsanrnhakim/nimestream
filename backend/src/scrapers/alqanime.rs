use crate::config::{AppConfig, USER_AGENT};
use crate::models::{
    AnimeCard, AnimeDetails, DownloadGroup, DownloadLink, EpisodeDetails, EpisodeItem, MirrorItem,
    SearchItem,
};
use crate::scrapers::{attr_of, extract_last_segment, sel, text_of};
use base64::Engine;
use regex::Regex;
use reqwest::Client;
use scraper::Html;
use serde_json::Map;
use std::collections::HashMap;
use std::time::Duration;

async fn fetch_html(client: &Client, config: &AppConfig, url: &str) -> Option<String> {
    if !config.alqanime_enabled {
        return None;
    }
    let res = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,image/webp,*/*;q=0.8")
        .header("Accept-Language", "id-ID,id;q=0.9,en-US;q=0.8,en;q=0.7")
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    res.text().await.ok()
}

pub async fn get_latest_alqanime(client: &Client, config: &AppConfig) -> Vec<AnimeCard> {
    if !config.alqanime_enabled {
        return Vec::new();
    }
    let url = format!("{}/page/1/", config.alqanime_url);
    let Some(html) = fetch_html(client, config, &url).await else {
        return Vec::new();
    };
    let doc = Html::parse_document(&html);
    let mut items = Vec::new();
    for el in doc.select(&sel("div.listupd:not(.popularslider) article.bs")) {
        let title = el
            .select(&sel(".tt h2"))
            .next()
            .or_else(|| el.select(&sel("h2")).next())
            .map(|e| text_of(&e))
            .unwrap_or_default();
        let href = el.select(&sel("a")).next().and_then(|a| attr_of(&a, "href")).unwrap_or_default();
        let Some(slug) = extract_last_segment(&href) else { continue };
        let thumb = el.select(&sel("img")).next().and_then(|i| attr_of(&i, "src").or_else(|| attr_of(&i, "data-src")));
        let ep = el.select(&sel(".epxs")).next().map(|e| text_of(&e)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Episode ?".to_string());
        items.push(AnimeCard {
            title,
            slug,
            ep: Some(ep),
            date: Some("Update".to_string()),
            thumb,
            day_or_rating: None,
            source: Some("Alqanime".to_string()),
            extra: Map::new(),
        });
    }
    items
}

pub async fn search_alqanime(client: &Client, config: &AppConfig, query: &str) -> Vec<SearchItem> {
    if !config.alqanime_enabled {
        return Vec::new();
    }
    let url = format!("{}/?s={}", config.alqanime_url, urlencoding::encode(query));
    let Some(html) = fetch_html(client, config, &url).await else {
        return Vec::new();
    };
    let doc = Html::parse_document(&html);
    let mut items = Vec::new();
    for el in doc.select(&sel("div.listupd article.bs")) {
        let title = el
            .select(&sel(".tt h2"))
            .next()
            .or_else(|| el.select(&sel("h2")).next())
            .map(|e| text_of(&e))
            .unwrap_or_default();
        let href = el.select(&sel("a")).next().and_then(|a| attr_of(&a, "href")).unwrap_or_default();
        let Some(slug) = extract_last_segment(&href) else { continue };
        let thumb = el.select(&sel("img")).next().and_then(|i| attr_of(&i, "src").or_else(|| attr_of(&i, "data-src")));
        items.push(SearchItem {
            title,
            slug,
            genres: Vec::new(),
            status: "Unknown".to_string(),
            rating: "?".to_string(),
            thumb,
            source: Some("Alqanime".to_string()),
            redirect: None,
            extra: Map::new(),
        });
    }
    items
}

pub async fn get_alqanime_details(
    client: &Client,
    config: &AppConfig,
    slug: &str,
) -> Option<AnimeDetails> {
    if !config.alqanime_enabled {
        return None;
    }
    let url = format!("{}/anime/{}/", config.alqanime_url, slug);
    let html = fetch_html(client, config, &url).await?;
    let doc = Html::parse_document(&html);

    let title = doc
        .select(&sel(".entry-title, h1"))
        .next()
        .map(|e| text_of(&e))
        .unwrap_or_default();
    let thumb = doc
        .select(&sel(".thumb img"))
        .next()
        .and_then(|i| attr_of(&i, "src").or_else(|| attr_of(&i, "data-src")));
    let sinopsis = doc
        .select(&sel(".entry-content p"))
        .next()
        .map(|p| text_of(&p))
        .filter(|s| !s.is_empty())
        .or_else(|| doc.select(&sel(".entry-content")).next().map(|e| text_of(&e)))
        .unwrap_or_default();

    let mut info = HashMap::new();
    for sp in doc.select(&sel(".info-content span")) {
        let txt = text_of(&sp);
        if let Some((k, v)) = txt.split_once(':') {
            info.insert(k.trim().to_string(), v.trim().to_string());
        }
    }

    let genres = doc.select(&sel(".genxpage a")).map(|a| text_of(&a)).collect();
    let mut episodes = Vec::new();
    for li in doc.select(&sel(".eplister ul li")) {
        let href = li.select(&sel("a")).next().and_then(|a| attr_of(&a, "href")).unwrap_or_default();
        if let Some(ep_slug) = extract_last_segment(&href) {
            let num = li.select(&sel(".epl-num")).next().map(|e| text_of(&e)).unwrap_or_default();
            let t = li.select(&sel(".epl-title")).next().map(|e| text_of(&e)).unwrap_or_default();
            let ep_date = li.select(&sel(".epl-date")).next().map(|e| text_of(&e)).unwrap_or_default();
            episodes.push(EpisodeItem {
                title: format!("{} {}", num, t).trim().to_string(),
                slug: format!("alqanime-{}", ep_slug),
                date: ep_date,
            });
        }
    }

    Some(AnimeDetails {
        title,
        slug: None,
        thumb,
        info,
        sinopsis,
        batch_slug: None,
        genres,
        episodes,
        source: Some("Alqanime".to_string()),
    })
}

pub async fn get_alqanime_episode(
    client: &Client,
    config: &AppConfig,
    episode_slug: &str,
) -> Option<EpisodeDetails> {
    if !config.alqanime_enabled {
        return None;
    }
    let url = format!("{}/{}/", config.alqanime_url, episode_slug);
    let html = fetch_html(client, config, &url).await?;
    let doc = Html::parse_document(&html);

    let title = doc
        .select(&sel(".entry-title, h1"))
        .next()
        .map(|e| text_of(&e))
        .unwrap_or_default();

    let re_src = Regex::new(r#"src=["']([^"']+)["']"#).unwrap();
    let mut mirrors = Vec::new();
    for opt in doc.select(&sel("select.mirror option")) {
        if let Some(val) = attr_of(&opt, "value") {
            if val.is_empty() {
                continue;
            }
            let server_name = text_of(&opt);
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(val.trim())
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .unwrap_or(val);
            let content = if decoded.contains("iframe") {
                re_src
                    .captures(&decoded)
                    .and_then(|c| c.get(1))
                    .map(|m| m.as_str().to_string())
                    .unwrap_or(decoded)
            } else {
                decoded
            };
            mirrors.push(MirrorItem {
                quality: "720p".to_string(),
                server: server_name,
                content,
                source: None,
            });
        }
    }

    if mirrors.is_empty() {
        if let Some(src) = doc.select(&sel("iframe")).next().and_then(|i| attr_of(&i, "src")) {
            mirrors.push(MirrorItem {
                quality: "720p".to_string(),
                server: "Default Player".to_string(),
                content: src,
                source: None,
            });
        }
    }

    let mut downloads = Vec::new();
    for el in doc.select(&sel(".sorashare .soraurl")) {
        let quality = el
            .select(&sel("strong"))
            .next()
            .map(|e| text_of(&e))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Resolusi ?".to_string());
        let links: Vec<DownloadLink> = el
            .select(&sel("a"))
            .map(|a| DownloadLink {
                server: {
                    let t = text_of(&a);
                    if t.is_empty() { "Download".to_string() } else { t }
                },
                href: attr_of(&a, "href").unwrap_or_default(),
            })
            .collect();
        if !links.is_empty() {
            downloads.push(DownloadGroup {
                quality,
                links,
                source: None,
            });
        }
    }

    let prev_slug = doc
        .select(&sel(".naveko .prev a"))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_last_segment(&h))
        .map(|s| format!("alqanime-{}", s));
    let next_slug = doc
        .select(&sel(".naveko .next a"))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_last_segment(&h))
        .map(|s| format!("alqanime-{}", s));
    let anime_slug = doc
        .select(&sel(".naveko .all a"))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_last_segment(&h))
        .map(|s| format!("alqanime-{}", s));

    let default_stream_url = mirrors.first().map(|m| m.content.clone());

    Some(EpisodeDetails {
        title,
        default_stream_url,
        prev_slug,
        next_slug,
        anime_slug,
        downloads,
        mirrors,
        thumb: None,
        source: Some("Alqanime".to_string()),
    })
}
