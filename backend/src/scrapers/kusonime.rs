use crate::cache::FileCache;
use crate::config::{AppConfig, USER_AGENT};
use crate::models::PaginationItem;
use crate::scrapers::{attr_of, extract_last_segment, extract_slug_after, sel, text_of};
use reqwest::Client;
use scraper::Html;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

const MEM_TTL_MS: u128 = 5 * 60 * 1000;

async fn fetch_kusonime_html(
    client: &Client,
    config: &AppConfig,
    cache: &FileCache,
    url: &str,
) -> Option<String> {
    if !config.kusonime_enabled {
        return None;
    }
    let mut target = if url.starts_with('/') {
        format!("{}{}", config.kusonime_url, url)
    } else {
        url.to_string()
    };
    if target.contains("kusonime.com") {
        target = target
            .replace("https://kusonime.com", &config.kusonime_url)
            .replace("http://kusonime.com", &config.kusonime_url);
    }

    if let Some(cached) = cache.get_mem(&target, MEM_TTL_MS).await {
        return Some(cached);
    }

    let res = client
        .get(&target)
        .header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let text = res.text().await.ok()?;
    cache.set_mem(&target, text.clone()).await;
    Some(text)
}

fn parse_kover_cards(html: &str) -> Vec<Value> {
    let doc = Html::parse_document(html);
    let mut items = Vec::new();
    let title_sel = sel(".content h2 a");
    let img_sel = sel(".thumb img");
    let p_sel = sel(".content p");
    let genre_sel = sel(".content .genre a");

    for el in doc.select(&sel(".venz .kover")) {
        let title = el.select(&title_sel).next().map(|a| text_of(&a)).unwrap_or_default();
        let href = el
            .select(&title_sel)
            .next()
            .and_then(|a| attr_of(&a, "href"))
            .unwrap_or_default();
        let slug = extract_last_segment(&href).unwrap_or_default();
        let thumb = el.select(&img_sel).next().and_then(|img| {
            attr_of(&img, "src")
                .or_else(|| attr_of(&img, "data-src"))
                .or_else(|| attr_of(&img, "data-lazy-src"))
                .or_else(|| attr_of(&img, "data-original"))
        });

        let mut date: Option<String> = None;
        for p in el.select(&p_sel) {
            let txt = text_of(&p);
            if txt.contains("Released on") {
                date = Some(txt.replace("Released on", "").trim().to_string());
            }
        }

        let genres: Vec<String> = el.select(&genre_sel).map(|a| text_of(&a)).collect();
        if !title.is_empty() && !slug.is_empty() {
            items.push(json!({
                "title": title,
                "slug": slug,
                "thumb": thumb,
                "genres": genres,
                "date": date,
                "status": "Batch",
                "source": "Kusonime"
            }));
        }
    }
    items
}

pub async fn get_latest_kusonime(
    client: &Client,
    config: &AppConfig,
    cache: &FileCache,
    page: u32,
) -> Value {
    if !config.kusonime_enabled {
        return json!({ "items": [], "pagination": [] });
    }
    let url = if page > 1 {
        format!("{}/page/{}/", config.kusonime_url, page)
    } else {
        format!("{}/", config.kusonime_url)
    };
    let Some(html) = fetch_kusonime_html(client, config, cache, &url).await else {
        return json!({ "items": [], "pagination": [] });
    };

    let items = parse_kover_cards(&html);
    let doc = Html::parse_document(&html);
    let mut pagination = Vec::new();
    for el in doc.select(&sel(".wp-pagenavi a, .wp-pagenavi span")) {
        let text = text_of(&el);
        let href = attr_of(&el, "href");
        let page_num = href
            .as_deref()
            .and_then(|h| extract_slug_after(h, "/page/"))
            .filter(|s| s.chars().all(|c| c.is_ascii_digit()));
        let active = el.value().classes().any(|c| c == "current")
            || attr_of(&el, "aria-current").as_deref() == Some("page");
        let is_extend = el.value().classes().any(|c| c == "extend");
        pagination.push(PaginationItem {
            text,
            page: page_num,
            active,
            is_extend: Some(is_extend),
        });
    }

    json!({
        "items": items,
        "pagination": pagination
    })
}

pub async fn search_kusonime(
    client: &Client,
    config: &AppConfig,
    cache: &FileCache,
    query: &str,
) -> Vec<Value> {
    if !config.kusonime_enabled || query.is_empty() {
        return Vec::new();
    }
    let url = format!(
        "{}/?s={}&post_type=post",
        config.kusonime_url,
        urlencoding::encode(query)
    );
    let Some(html) = fetch_kusonime_html(client, config, cache, &url).await else {
        return Vec::new();
    };
    parse_kover_cards(&html)
}

pub async fn get_kusonime_details(
    client: &Client,
    config: &AppConfig,
    cache: &FileCache,
    slug: &str,
) -> Option<Value> {
    if !config.kusonime_enabled || slug.is_empty() {
        return None;
    }
    let url = format!("{}/{}/", config.kusonime_url, slug);
    let html = fetch_kusonime_html(client, config, cache, &url).await?;
    let doc = Html::parse_document(&html);

    let title = doc
        .select(&sel(".post-thumb img"))
        .next()
        .and_then(|i| attr_of(&i, "title"))
        .filter(|s| !s.is_empty())
        .or_else(|| doc.select(&sel(".jdlz")).next().map(|e| text_of(&e)))
        .unwrap_or_default();
    let thumb = doc
        .select(&sel(".post-thumb img"))
        .next()
        .and_then(|i| attr_of(&i, "src"));
    let sinopsis = doc
        .select(&sel(".lexot p"))
        .next()
        .map(|p| text_of(&p))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let full = doc.select(&sel(".lexot")).next().map(|e| text_of(&e)).unwrap_or_default();
            let truncated: String = full.chars().take(300).collect();
            if truncated.is_empty() { String::new() } else { format!("{}...", truncated) }
        });

    let mut info = HashMap::new();
    for p in doc.select(&sel(".info p")) {
        let txt = text_of(&p);
        if let Some((k, v)) = txt.split_once(':') {
            info.insert(k.trim().to_string(), v.trim().to_string());
        }
    }

    let mut downloads = Vec::new();
    let ttl_sel = sel(".smokettlrh");
    let url_sel = sel(".smokeurlrh");
    let strong_sel = sel("strong");
    let a_sel = sel("a");

    for block in doc.select(&sel(".dlbodz .smokeddlrh")) {
        let header_title = block
            .select(&ttl_sel)
            .next()
            .map(|e| text_of(&e))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Download Links".to_string());
        let mut links = Vec::new();
        for row in block.select(&url_sel) {
            let quality = row.select(&strong_sel).next().map(|e| text_of(&e)).unwrap_or_default();
            let mut server_links = Vec::new();
            for a in row.select(&a_sel) {
                let server_name = text_of(&a);
                if let Some(href) = attr_of(&a, "href") {
                    if !server_name.is_empty() && !href.is_empty() {
                        server_links.push(json!({ "server": server_name, "url": href }));
                    }
                }
            }
            if !quality.is_empty() && !server_links.is_empty() {
                links.push(json!({ "quality": quality, "servers": server_links }));
            }
        }
        if !links.is_empty() {
            downloads.push(json!({ "title": header_title, "links": links }));
        }
    }

    if downloads.is_empty() {
        for a in doc.select(&sel(".lexot a")) {
            if let Some(href) = attr_of(&a, "href") {
                if href.contains("drive.google") || href.contains("mega.nz") || href.contains("mediafire") {
                    let text = text_of(&a);
                    downloads.push(json!({
                        "title": if text.is_empty() { "Download Link" } else { &text },
                        "links": [{ "quality": "Batch", "servers": [{ "server": "Mirror", "url": href }] }]
                    }));
                }
            }
        }
    }

    Some(json!({
        "title": title,
        "slug": slug,
        "thumb": thumb,
        "sinopsis": sinopsis,
        "info": info,
        "downloads": downloads,
        "source": "Kusonime"
    }))
}

pub async fn get_kusonime_anime_list(
    client: &Client,
    config: &AppConfig,
    cache: &FileCache,
) -> HashMap<String, Vec<Value>> {
    if !config.kusonime_enabled {
        return HashMap::new();
    }
    let u1 = format!("{}/list-anime-batch-sub-indo/", config.kusonime_url);
    let u2 = format!("{}/list-anime-batch-sub-indo/page/2/", config.kusonime_url);
    let (h1, h2) = tokio::join!(
        fetch_kusonime_html(client, config, cache, &u1),
        fetch_kusonime_html(client, config, cache, &u2)
    );

    let mut result: HashMap<String, Vec<Value>> = HashMap::new();
    for html_opt in [h1, h2] {
        let Some(html) = html_opt else { continue };
        let doc = Html::parse_document(&html);
        for el in doc.select(&sel(".bariskelom")) {
            let letter = el
                .select(&sel(".barispenz a"))
                .next()
                .map(|a| text_of(&a).to_uppercase())
                .unwrap_or_default();
            if letter.is_empty() {
                continue;
            }
            let entry = result.entry(letter).or_default();
            for a in el.select(&sel(".penzbar .jdlbar ul li a")) {
                let title = text_of(&a);
                let href = attr_of(&a, "href").unwrap_or_default();
                if let Some(slug) = extract_last_segment(&href) {
                    if !title.is_empty() {
                        entry.push(json!({
                            "title": title,
                            "slug": format!("kuso-{}", slug),
                            "source": "Kusonime"
                        }));
                    }
                }
            }
        }
    }
    result
}
