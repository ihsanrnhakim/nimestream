use crate::config::{AppConfig, USER_AGENT};
use crate::models::{
    AnimeCard, AnimeDetails, DownloadGroup, DownloadLink, EpisodeDetails, EpisodeItem, MirrorItem,
    SearchItem,
};
use crate::scrapers::{attr_of, extract_last_segment, sel, text_of};
use base64::Engine;
use chrono::NaiveDate;
use regex::Regex;
use reqwest::Client;
use scraper::Html;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::Duration;
use tokio::process::Command;

async fn fetch_html_with_curl(url: &str) -> Option<String> {
    let output = tokio::time::timeout(
        Duration::from_secs(5),
        Command::new("curl")
            .args([
                "-H",
                &format!("User-Agent: {}", USER_AGENT),
                "-s",
                "-L",
                "-m",
                "4",
                url,
            ])
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

async fn fetch_html(client: &Client, config: &AppConfig, source_key: &str, url: &str) -> Option<String> {
    let conf = config.get_source(source_key)?;
    if !conf.enabled || conf.url.is_empty() {
        return None;
    }
    let res = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,image/webp,*/*;q=0.8")
        .header("Accept-Language", "id-ID,id;q=0.9,en-US;q=0.8,en;q=0.7")
        .timeout(Duration::from_secs(3))
        .send()
        .await;

    match res {
        Ok(r) if r.status().is_success() => r.text().await.ok(),
        _ => fetch_html_with_curl(url).await,
    }
}

pub fn clean_series_slug(slug: &str) -> String {
    let re = Regex::new(r"(?i)(-episode-\d+.*|-ep-\d+.*|-sub-indo.*|-subtitle-indonesia.*)$").unwrap();
    re.replace(slug, "").to_string()
}

fn format_date_str(raw: &str) -> String {
    if raw.is_empty() || raw == "Update" {
        return "Update".to_string();
    }
    let months = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
    for fmt in ["%B %d, %Y", "%b %d, %Y", "%Y-%m-%d", "%d %B %Y", "%d %b %Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(raw.trim(), fmt) {
            let m = d.format("%m").to_string().parse::<usize>().unwrap_or(1);
            let day = d.format("%d").to_string();
            return format!("{} {}", day, months[m.saturating_sub(1).min(11)]);
        }
    }
    raw.to_string()
}

pub async fn get_latest_from_source(
    client: &Client,
    config: &AppConfig,
    source_key: &str,
) -> Vec<AnimeCard> {
    let Some(conf) = config.get_source(source_key) else {
        return Vec::new();
    };
    if !conf.enabled {
        return Vec::new();
    }
    let url = format!("{}/page/1/", conf.url.trim_end_matches('/'));
    let Some(html) = fetch_html(client, config, source_key, &url).await else {
        return Vec::new();
    };

    let doc = Html::parse_document(&html);
    let mut items = Vec::new();
    let selectors = [
        "div.listupd article.bs",
        "div.listupd div.utxt",
        "div.listupd div.excstla li",
    ];
    let re_ep_split = Regex::new(r"(?i)(.*?)\s+(episode\s+\d+|ep\s*\.?\s*\d+|\b\d+\b\s*$)").unwrap();
    let re_digits = Regex::new(r"\d+").unwrap();
    let re_sub_tag = Regex::new(r"(?i)\s*(subtitle indonesia|sub indo)\s*$").unwrap();
    let re_slug_ep = Regex::new(r"(?i)(?:-episode-|-ep-|-)(\d+)(?:-|$)").unwrap();

    let mut found = false;
    for sel_str in selectors {
        let s = sel(sel_str);
        let elems: Vec<_> = doc.select(&s).collect();
        if !elems.is_empty() {
            found = true;
            for el in elems {
                let raw_title = el
                    .select(&sel("h2, h3, .title"))
                    .next()
                    .map(|e| text_of(&e))
                    .unwrap_or_default();
                let href = el
                    .select(&sel("a"))
                    .next()
                    .and_then(|a| attr_of(&a, "href"))
                    .unwrap_or_default();
                let slug = extract_last_segment(&href).unwrap_or_default();
                let thumb = el
                    .select(&sel("img"))
                    .next()
                    .and_then(|i| attr_of(&i, "src").or_else(|| attr_of(&i, "data-src")));
                let mut ep_text = el
                    .select(&sel(".epxs, .ep, .epnum"))
                    .next()
                    .map(|e| text_of(&e))
                    .unwrap_or_default();
                let raw_date = el
                    .select(&sel(".date, .time, .released, .post-date"))
                    .next()
                    .map(|e| text_of(&e))
                    .unwrap_or_default();
                let date_text = format_date_str(&raw_date);

                let mut title = raw_title.clone();
                if let Some(caps) = re_ep_split.captures(&raw_title) {
                    title = caps
                        .get(1)
                        .map(|m| m.as_str().trim().to_string())
                        .unwrap_or_else(|| raw_title.clone());
                    if ep_text.is_empty() || ep_text == "Episode ?" || ep_text.contains("isode") {
                        let part = caps.get(2).map(|m| m.as_str()).unwrap_or("");
                        ep_text = re_digits
                            .find(part)
                            .map(|m| format!("Episode {}", m.as_str()))
                            .unwrap_or_else(|| part.trim().to_string());
                    }
                }
                title = re_sub_tag.replace_all(&title, "").trim().to_string();

                if !ep_text.is_empty() {
                    if let Some(m) = re_digits.find(&ep_text) {
                        ep_text = format!("Episode {}", m.as_str());
                    }
                }
                if ep_text.is_empty() || ep_text == "Episode ?" {
                    if let Some(caps) = re_slug_ep.captures(&slug) {
                        if let Some(m) = caps.get(1) {
                            ep_text = format!("Episode {}", m.as_str());
                        }
                    }
                }

                if !slug.is_empty() && !title.is_empty() {
                    items.push(AnimeCard {
                        title,
                        slug,
                        ep: Some(if ep_text.is_empty() { "Episode ?".to_string() } else { ep_text }),
                        date: Some(date_text),
                        thumb,
                        day_or_rating: None,
                        source: Some(source_key.to_string()),
                        extra: Map::new(),
                    });
                }
            }
            break;
        }
    }

    if !found {
        for el in doc.select(&sel("article, .post-item")) {
            let title = el
                .select(&sel("h2, h3, .entry-title"))
                .next()
                .map(|e| text_of(&e))
                .unwrap_or_default();
            let href = el
                .select(&sel("a"))
                .next()
                .and_then(|a| attr_of(&a, "href"))
                .unwrap_or_default();
            let slug = extract_last_segment(&href).unwrap_or_default();
            let thumb = el.select(&sel("img")).next().and_then(|i| attr_of(&i, "src"));
            if !slug.is_empty() && !title.is_empty() {
                items.push(AnimeCard {
                    title,
                    slug,
                    ep: Some("Episode ?".to_string()),
                    date: Some("Update".to_string()),
                    thumb,
                    day_or_rating: None,
                    source: Some(source_key.to_string()),
                    extra: Map::new(),
                });
            }
        }
    }

    items
}

pub async fn search_from_source(
    client: &Client,
    config: &AppConfig,
    source_key: &str,
    query: &str,
) -> Vec<SearchItem> {
    let Some(conf) = config.get_source(source_key) else {
        return Vec::new();
    };
    if !conf.enabled {
        return Vec::new();
    }
    let url = format!("{}/?s={}", conf.url.trim_end_matches('/'), urlencoding::encode(query));
    let Some(html) = fetch_html(client, config, source_key, &url).await else {
        return Vec::new();
    };

    let doc = Html::parse_document(&html);
    let mut items = Vec::new();
    for el in doc.select(&sel("div.listupd article.bs, div.listupd div.utxt, article, .post-item")) {
        let title = el
            .select(&sel("h2, h3, .title, .entry-title"))
            .next()
            .map(|e| text_of(&e))
            .unwrap_or_default();
        let href = el
            .select(&sel("a"))
            .next()
            .and_then(|a| attr_of(&a, "href"))
            .unwrap_or_default();
        let slug = extract_last_segment(&href).unwrap_or_default();
        let thumb = el
            .select(&sel("img"))
            .next()
            .and_then(|i| attr_of(&i, "src").or_else(|| attr_of(&i, "data-src")));

        if !slug.is_empty() && !title.is_empty() {
            items.push(SearchItem {
                title,
                slug,
                genres: Vec::new(),
                status: "Unknown".to_string(),
                rating: "?".to_string(),
                thumb,
                source: Some(source_key.to_string()),
                redirect: None,
                extra: Map::new(),
            });
        }
    }
    items
}

pub async fn get_details_from_source(
    client: &Client,
    config: &AppConfig,
    source_key: &str,
    slug: &str,
) -> Option<AnimeDetails> {
    let conf = config.get_source(source_key)?;
    if !conf.enabled {
        return None;
    }
    let base = conf.url.trim_end_matches('/');
    let clean_slug = clean_series_slug(slug);

    let mut html = fetch_html(client, config, source_key, &format!("{}/anime/{}/", base, clean_slug)).await;
    if html.is_none() {
        html = fetch_html(client, config, source_key, &format!("{}/{}/", base, clean_slug)).await;
    }
    if html.is_none() && clean_slug != slug {
        html = fetch_html(client, config, source_key, &format!("{}/anime/{}/", base, slug)).await;
        if html.is_none() {
            html = fetch_html(client, config, source_key, &format!("{}/{}/", base, slug)).await;
        }
    }
    let html = html?;
    let doc = Html::parse_document(&html);

    let title = doc
        .select(&sel(".entry-title, h1.title, h1"))
        .next()
        .map(|e| text_of(&e))
        .unwrap_or_default();

    let slug_words: Vec<&str> = clean_slug.split('-').filter(|w| w.len() > 2).collect();
    let title_lower = title.to_lowercase();
    if !slug_words.is_empty() && !slug_words.iter().any(|w| title_lower.contains(w)) {
        return None;
    }

    let thumb = doc
        .select(&sel(".thumb img, img.wp-post-image, .cover img"))
        .next()
        .and_then(|i| attr_of(&i, "src"));
    let sinopsis = doc
        .select(&sel(".entry-content p, .sinopsis p, .description p"))
        .next()
        .map(|p| text_of(&p))
        .filter(|s| !s.is_empty())
        .or_else(|| doc.select(&sel(".entry-content")).next().map(|e| text_of(&e)))
        .unwrap_or_default();

    let mut info = HashMap::new();
    for sp in doc.select(&sel(".info-content span, .info span, .details span")) {
        let txt = text_of(&sp);
        if let Some((k, v)) = txt.split_once(':') {
            info.insert(k.trim().to_string(), v.trim().to_string());
        }
    }

    let genres = doc
        .select(&sel(".genxpage a, .genres a, .genre a"))
        .map(|a| text_of(&a))
        .collect();

    let mut episodes = Vec::new();
    if source_key == "nimegami" {
        let re_ep = Regex::new(r"(?i)(?:episode|ep)\s*(\d+)").unwrap();
        let re_num = Regex::new(r"(\d+)").unwrap();
        for (i, li) in doc.select(&sel(".list_eps_stream li.select-eps")).enumerate() {
            let ep_title = attr_of(&li, "title").unwrap_or_else(|| text_of(&li));
            let li_txt = text_of(&li);
            let ep_num = re_ep
                .captures(&ep_title)
                .and_then(|c| c.get(1))
                .or_else(|| re_num.captures(&li_txt).and_then(|c| c.get(1)))
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| (i + 1).to_string());
            episodes.push(EpisodeItem {
                title: if ep_title.starts_with("Episode") {
                    ep_title
                } else {
                    format!("Episode {}", ep_title)
                },
                slug: format!("{}-{}-episode-{}", source_key, clean_slug, ep_num),
                date: String::new(),
            });
        }
    } else {
        for (i, li) in doc
            .select(&sel(".eplister ul li, .episode-list ul li, .list-episodes ul li"))
            .enumerate()
        {
            let href = li
                .select(&sel("a"))
                .next()
                .and_then(|a| attr_of(&a, "href"))
                .unwrap_or_default();
            if let Some(ep_slug) = extract_last_segment(&href) {
                let ep_num = li
                    .select(&sel(".epl-num, .ep-num"))
                    .next()
                    .map(|e| text_of(&e))
                    .unwrap_or_default();
                let mut ep_title = li
                    .select(&sel(".epl-title, .ep-title"))
                    .next()
                    .map(|e| text_of(&e))
                    .unwrap_or_default();
                if ep_title.is_empty() {
                    ep_title = if !ep_num.is_empty() {
                        format!("Episode {}", ep_num)
                    } else {
                        format!("Episode {}", i + 1)
                    };
                } else if !ep_num.is_empty()
                    && !ep_title.starts_with(&ep_num)
                    && !ep_title.to_lowercase().contains(&format!("episode {}", ep_num.to_lowercase()))
                {
                    ep_title = format!("{} {}", ep_num, ep_title);
                }
                let ep_date = li
                    .select(&sel(".epl-date, .ep-date"))
                    .next()
                    .map(|e| text_of(&e))
                    .unwrap_or_default();
                episodes.push(EpisodeItem {
                    title: if ep_title.trim().is_empty() {
                        format!("Episode {}", i + 1)
                    } else {
                        ep_title.trim().to_string()
                    },
                    slug: format!("{}-{}", source_key, ep_slug),
                    date: ep_date,
                });
            }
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
        source: Some(source_key.to_string()),
    })
}

pub async fn get_episode_from_source(
    client: &Client,
    config: &AppConfig,
    source_key: &str,
    episode_slug: &str,
) -> Option<EpisodeDetails> {
    let conf = config.get_source(source_key)?;
    if !conf.enabled {
        return None;
    }
    let base = conf.url.trim_end_matches('/');

    if source_key == "nimegami" {
        let re_ep = Regex::new(r"(?i)(?:-episode-|-ep-)(\d+)").unwrap();
        let ep_number = re_ep
            .captures(episode_slug)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "1".to_string());
        let parent_slug = episode_slug
            .split("-episode-")
            .next()
            .unwrap_or(episode_slug)
            .split("-ep-")
            .next()
            .unwrap_or(episode_slug);

        let html = fetch_html(client, config, source_key, &format!("{}/{}/", base, parent_slug)).await?;
        let doc = Html::parse_document(&html);
        let title = format!(
            "{} Episode {}",
            doc.select(&sel(".entry-title, h1.title, h1"))
                .next()
                .map(|e| text_of(&e))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Nimegami Anime".to_string()),
            ep_number
        );

        let mut mirrors = Vec::new();
        let re_num = Regex::new(r"(\d+)").unwrap();
        let target_num: f64 = ep_number.parse().unwrap_or(1.0);

        for (i, li) in doc.select(&sel(".list_eps_stream li.select-eps")).enumerate() {
            let ep_title = attr_of(&li, "title").unwrap_or_else(|| text_of(&li));
            let li_txt = text_of(&li);
            let this_ep: f64 = re_ep
                .captures(&ep_title)
                .and_then(|c| c.get(1))
                .or_else(|| re_num.captures(&li_txt).and_then(|c| c.get(1)))
                .and_then(|m| m.as_str().parse().ok())
                .unwrap_or((i + 1) as f64);

            if (this_ep - target_num).abs() < 0.001 {
                if let Some(raw_data) = attr_of(&li, "data") {
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw_data.trim()) {
                        if let Ok(arr) = serde_json::from_slice::<Vec<Value>>(&bytes) {
                            for item in arr {
                                let quality = item
                                    .get("format")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("720p")
                                    .to_string();
                                if let Some(urls) = item.get("url").and_then(|u| u.as_array()) {
                                    for (idx, u) in urls.iter().enumerate() {
                                        if let Some(stream_url) = u.as_str() {
                                            let server = if urls.len() > 1 {
                                                format!("Server {} ({})", idx + 1, quality)
                                            } else {
                                                format!("Nimegami Stream ({})", quality)
                                            };
                                            mirrors.push(MirrorItem {
                                                quality: quality.clone(),
                                                server,
                                                content: stream_url.to_string(),
                                                source: None,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let thumb = doc
            .select(&sel(".thumb img, img.wp-post-image, .cover img, .poster img"))
            .next()
            .and_then(|i| attr_of(&i, "src"));
        let default_stream_url = mirrors.first().map(|m| m.content.clone());
        let ep_int = target_num as i64;

        return Some(EpisodeDetails {
            title,
            default_stream_url,
            prev_slug: if ep_int > 1 {
                Some(format!("{}-{}-episode-{}", source_key, parent_slug, ep_int - 1))
            } else {
                None
            },
            next_slug: Some(format!("{}-{}-episode-{}", source_key, parent_slug, ep_int + 1)),
            anime_slug: Some(format!("{}-{}", source_key, parent_slug)),
            downloads: Vec::new(),
            mirrors,
            thumb,
            source: Some(source_key.to_string()),
        });
    }

    let html = fetch_html(client, config, source_key, &format!("{}/{}/", base, episode_slug)).await?;
    let doc = Html::parse_document(&html);
    let title = doc
        .select(&sel(".entry-title, h1"))
        .next()
        .map(|e| text_of(&e))
        .unwrap_or_default();

    let re_src = Regex::new(r#"src=["']([^"']+)["']"#).unwrap();
    let re_href = Regex::new(r#"href=["']([^"']+)["']"#).unwrap();
    let mut mirrors = Vec::new();

    for opt in doc.select(&sel("select.mirror option, select.player-select option")) {
        if let Some(val) = attr_of(&opt, "value") {
            if val.is_empty() {
                continue;
            }
            let name = text_of(&opt);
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
            } else if decoded.contains("href=") {
                re_href
                    .captures(&decoded)
                    .and_then(|c| c.get(1))
                    .map(|m| m.as_str().to_string())
                    .unwrap_or(decoded)
            } else {
                decoded
            };
            mirrors.push(MirrorItem {
                quality: "720p".to_string(),
                server: name,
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
    for el in doc.select(&sel(".sorashare .soraurl, .download-links, .dl-links")) {
        let quality = el
            .select(&sel("strong, span, .quality"))
            .next()
            .map(|e| text_of(&e))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Resolusi ?".to_string());
        let links: Vec<DownloadLink> = el
            .select(&sel("a"))
            .map(|a| DownloadLink {
                server: {
                    let t = text_of(&a);
                    if t.is_empty() { "Server".to_string() } else { t }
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

    let thumb = doc
        .select(&sel(".thumb img, img.wp-post-image, .cover img, .poster img"))
        .next()
        .and_then(|i| attr_of(&i, "src").or_else(|| attr_of(&i, "data-src")));

    let prev_slug = doc
        .select(&sel(r#".nvs a[rel="prev"], .npage .prev a, .npv .prev a, .npvprev a, .naveko .prev a, .navigation-links .prev a"#))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_last_segment(&h))
        .map(|s| format!("{}-{}", source_key, s));
    let next_slug = doc
        .select(&sel(r#".nvs a[rel="next"], .npage .next a, .npv .next a, .npvnext a, .naveko .next a, .navigation-links .next a"#))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_last_segment(&h))
        .map(|s| format!("{}-{}", source_key, s));
    let anime_slug = doc
        .select(&sel(".nvs.nvsc a, .npage .all a, .npv .all a, .npage a.all, .naveko .all a, .naveko .back a, .navigation-links .all a"))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_last_segment(&h))
        .map(|s| format!("{}-{}", source_key, clean_series_slug(&s)));

    let default_stream_url = mirrors.first().map(|m| m.content.clone());

    Some(EpisodeDetails {
        title,
        default_stream_url,
        prev_slug,
        next_slug,
        anime_slug,
        downloads,
        mirrors,
        thumb,
        source: Some(source_key.to_string()),
    })
}

pub async fn get_anime_list_from_source(
    client: &Client,
    config: &AppConfig,
    source_key: &str,
) -> HashMap<String, Vec<Value>> {
    let Some(conf) = config.get_source(source_key) else {
        return HashMap::new();
    };
    if !conf.enabled {
        return HashMap::new();
    }
    let base = conf.url.trim_end_matches('/');
    let html = match fetch_html(client, config, source_key, &format!("{}/anime-list/", base)).await {
        Some(h) => h,
        None => match fetch_html(client, config, source_key, &format!("{}/anime/", base)).await {
            Some(h) => h,
            None => return HashMap::new(),
        },
    };

    let doc = Html::parse_document(&html);
    let mut result: HashMap<String, Vec<Value>> = HashMap::new();
    let re_sub = Regex::new(r"(?i)\s*(subtitle indonesia|sub indo)\s*$").unwrap();

    for block in doc.select(&sel(".letter-section, .listp, .list-anime, .list-index")) {
        let mut letter = block
            .select(&sel(".letter, h4, h3, .idx"))
            .next()
            .map(|e| text_of(&e).to_uppercase())
            .unwrap_or_default();
        if letter.is_empty() {
            let first = block.select(&sel("a")).next().map(|a| text_of(&a)).unwrap_or_default();
            letter = first
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "#".to_string());
        }
        let entry = result.entry(letter).or_default();
        for a in block.select(&sel("a.series, a.series-link, .soralist a, ul li a")) {
            let title = re_sub.replace_all(&text_of(&a), "").trim().to_string();
            let href = attr_of(&a, "href").unwrap_or_default();
            if let Some(slug) = extract_last_segment(&href) {
                if !title.is_empty() && !title.contains("Episode") && !title.contains("Movie") {
                    let full_slug = format!("{}-{}", source_key, slug);
                    if !entry.iter().any(|it| it.get("slug").and_then(|s| s.as_str()) == Some(&full_slug)) {
                        entry.push(json!({
                            "title": title,
                            "slug": full_slug,
                            "source": source_key
                        }));
                    }
                }
            }
        }
    }

    if result.is_empty() {
        for a in doc.select(&sel("a")) {
            let href = attr_of(&a, "href").unwrap_or_default();
            if href.contains("/anime/") || href.contains("/manga/") {
                let title = re_sub.replace_all(&text_of(&a), "").trim().to_string();
                if let Some(slug) = extract_last_segment(&href) {
                    if title.len() > 2 && !title.contains("Episode") && !title.contains("Home") && !title.contains("List") {
                        let letter = title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "#".to_string());
                        let entry = result.entry(letter).or_default();
                        let full_slug = format!("{}-{}", source_key, slug);
                        if !entry.iter().any(|it| it.get("slug").and_then(|s| s.as_str()) == Some(&full_slug)) {
                            entry.push(json!({
                                "title": title,
                                "slug": full_slug,
                                "source": source_key
                            }));
                        }
                    }
                }
            }
        }
    }

    result
}
