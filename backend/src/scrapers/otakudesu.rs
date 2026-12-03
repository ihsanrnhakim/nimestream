use crate::config::USER_AGENT;
use crate::models::{
    AnimeCard, AnimeDetails, DownloadGroup, DownloadLink, EpisodeDetails, EpisodeItem, MirrorItem,
    PaginationItem, SearchItem,
};
use crate::scrapers::{attr_of, extract_last_segment, extract_slug_after, sel, text_of};
use regex::Regex;
use reqwest::Client;
use scraper::Html;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

fn re_strip_dangerous_tags() -> &'static Vec<Regex> {
    static RE: OnceLock<Vec<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        ["script", "iframe", "style", "object", "embed", "form"]
            .iter()
            .map(|tag| Regex::new(&format!(r"(?is)<{}\b[^>]*>.*?</{}>", tag, tag)).unwrap())
            .collect()
    })
}

fn re_strip_void_tags() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?is)<(link|meta|input|button|img)\b[^>]*?/?>").unwrap()
    })
}

fn re_strip_on_events() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)"#).unwrap()
    })
}

fn re_js_href() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)href\s*=\s*["']\s*(?:javascript|data):[^"']*["']"#).unwrap()
    })
}

pub fn sanitize_html(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let mut s = html.to_string();
    for re in re_strip_dangerous_tags() {
        s = re.replace_all(&s, "").into_owned();
    }
    let s = re_strip_void_tags().replace_all(&s, "");
    let s = re_strip_on_events().replace_all(&s, "");
    let s = re_js_href().replace_all(&s, "");
    s.into_owned()
}

pub async fn fetch_html(client: &Client, base_url: &str, url: &str) -> Result<String, String> {
    let target_url = if url.starts_with('/') {
        format!("{}{}", base_url, url)
    } else if url.contains("otakudesu.blog") {
        url.replace("https://otakudesu.blog", base_url)
            .replace("http://otakudesu.blog", base_url)
    } else {
        url.to_string()
    };

    let res = client
        .get(&target_url)
        .header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Fetch error: {}", e))?;

    if !res.ok() {
        return Err(format!("HTTP error! status: {}", res.status()));
    }
    res.text().await.map_err(|e| format!("Read error: {}", e))
}

trait ResponseOkExt {
    fn ok(&self) -> bool;
}
impl ResponseOkExt for reqwest::Response {
    fn ok(&self) -> bool {
        self.status().is_success()
    }
}

pub fn parse_home_list(html: &str, list_type: &str) -> Vec<AnimeCard> {
    let doc = Html::parse_document(html);
    let rseries_sel = sel(".rseries");
    let detpost_sel = sel(".detpost");
    let h2_sel = sel(".thumb h2");
    let a_sel = sel("a");
    let epz_sel = sel(".epz");
    let newnime_sel = sel(".newnime");
    let img_sel = sel(".thumbz img");
    let epztipe_sel = sel(".epztipe");

    let idx = if list_type == "completed" { 1 } else { 0 };
    let Some(section) = doc.select(&rseries_sel).nth(idx) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for el in section.select(&detpost_sel) {
        let nested_rseries = el
            .ancestors()
            .filter_map(scraper::ElementRef::wrap)
            .filter(|anc| anc.value().classes().any(|c| c == "rseries"))
            .count();
        let is_inside_completed = nested_rseries == 2;
        if list_type == "completed" && !is_inside_completed {
            continue;
        }
        if list_type == "ongoing" && is_inside_completed {
            continue;
        }

        let title = el.select(&h2_sel).next().map(|e| text_of(&e)).unwrap_or_default();
        let href = el
            .select(&a_sel)
            .next()
            .and_then(|e| attr_of(&e, "href"))
            .unwrap_or_default();
        let slug = extract_slug_after(&href, "/anime/").unwrap_or_default();
        let ep = el.select(&epz_sel).next().map(|e| text_of(&e));
        let date = el.select(&newnime_sel).next().map(|e| text_of(&e));
        let thumb = el.select(&img_sel).next().and_then(|e| attr_of(&e, "src"));
        let day_or_rating = el.select(&epztipe_sel).next().map(|e| text_of(&e));

        items.push(AnimeCard {
            title,
            slug,
            ep,
            date,
            thumb,
            day_or_rating,
            source: None,
            extra: Map::new(),
        });
    }
    items
}

pub fn parse_search_list(html: &str) -> Vec<SearchItem> {
    let doc = Html::parse_document(html);
    let li_sel = sel(".chivsrc li");
    let h2_a_sel = sel("h2 a");
    let set_sel = sel(".set");
    let a_sel = sel("a");
    let img_sel = sel("img");

    let mut items = Vec::new();
    for el in doc.select(&li_sel) {
        let title = el.select(&h2_a_sel).next().map(|e| text_of(&e)).unwrap_or_default();
        let href = el
            .select(&h2_a_sel)
            .next()
            .and_then(|e| attr_of(&e, "href"))
            .unwrap_or_default();
        let slug = extract_slug_after(&href, "/anime/").unwrap_or_default();

        let mut sets = el.select(&set_sel);
        let genres = sets
            .next()
            .map(|s| s.select(&a_sel).map(|a| text_of(&a)).collect())
            .unwrap_or_default();
        let status = sets
            .next()
            .map(|s| text_of(&s).replace("Status :", "").trim().to_string())
            .unwrap_or_default();
        let rating = sets
            .next()
            .map(|s| text_of(&s).replace("Rating :", "").trim().to_string())
            .unwrap_or_default();
        let thumb = el.select(&img_sel).next().and_then(|e| attr_of(&e, "src"));

        items.push(SearchItem {
            title,
            slug,
            genres,
            status,
            rating,
            thumb,
            source: None,
            redirect: None,
            extra: Map::new(),
        });
    }
    items
}

pub fn parse_anime_details(html: &str, _slug: &str) -> AnimeDetails {
    let doc = Html::parse_document(html);
    let mut info = HashMap::new();
    for p in doc.select(&sel(".infozin p")) {
        let text = text_of(&p);
        if let Some((k, v)) = text.split_once(':') {
            info.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    let title = info
        .get("judul")
        .cloned()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            doc.select(&sel("h2"))
                .find(|h| text_of(h).contains("Streaming"))
                .map(|h| {
                    text_of(&h)
                        .replace("Streaming", "")
                        .replace("Sub Indo", "")
                        .trim()
                        .to_string()
                })
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            doc.select(&sel("title"))
                .next()
                .map(|t| {
                    text_of(&t)
                        .split('|')
                        .next()
                        .unwrap_or("")
                        .replace("Subtitle Indonesia", "")
                        .trim()
                        .to_string()
                })
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default();

    let thumb = doc
        .select(&sel(".fotoanime img, .cukder img"))
        .next()
        .and_then(|img| attr_of(&img, "src").or_else(|| attr_of(&img, "data-src")));

    let raw_sinopsis = doc
        .select(&sel(".sinopc"))
        .next()
        .or_else(|| doc.select(&sel(".sinopse")).next())
        .map(|el| el.inner_html())
        .unwrap_or_default();

    let sinopsis = if !raw_sinopsis.is_empty() {
        let mut s = sanitize_html(&raw_sinopsis);
        let re_anime = Regex::new(r#"(?i)href=["']https?://(?:www\.)?otakudesu\.[^"']+/anime/([^"']+)/?["']"#).unwrap();
        s = re_anime.replace_all(&s, r#"href="/anime/$1""#).into_owned();
        let re_ep = Regex::new(r#"(?i)href=["']https?://(?:www\.)?otakudesu\.[^"']+/episode/([^"']+)/?["']"#).unwrap();
        s = re_ep.replace_all(&s, r#"href="/episode/$1""#).into_owned();
        let re_pid = Regex::new(r#"(?i)href=["']https?://(?:www\.)?otakudesu\.[^"']+/(?:\?p=|p/)(\d+)/?["']"#).unwrap();
        s = re_pid.replace_all(&s, r#"href="/search?q=$1""#).into_owned();
        let re_rel = Regex::new(r#"(?i)href=["']/anime/([^"']+)/?["']"#).unwrap();
        s = re_rel.replace_all(&s, r#"href="/anime/$1""#).into_owned();
        s
    } else {
        String::new()
    };

    let batch_slug = doc
        .select(&sel(r#"a[href*="/batch/"]"#))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|href| extract_slug_after(&href, "/batch/"));

    let mut episodes = Vec::new();
    let a_sel = sel("a");
    let ei_date_sel = sel(".ei-date");
    for li in doc.select(&sel(".episodelist ul li, .episodelist li")) {
        if let Some(a) = li.select(&a_sel).next() {
            let ep_title = text_of(&a);
            let ep_href = attr_of(&a, "href").unwrap_or_default();
            if let Some(ep_slug) = extract_slug_after(&ep_href, "/episode/") {
                let date = li
                    .select(&ei_date_sel)
                    .next()
                    .map(|d| text_of(&d))
                    .unwrap_or_else(|| text_of(&li).replace(&ep_title, "").trim().to_string());
                episodes.push(EpisodeItem {
                    title: ep_title,
                    slug: ep_slug,
                    date,
                });
            }
        }
    }
    episodes.reverse();

    let genres = info
        .get("genre")
        .or_else(|| info.get("genres"))
        .map(|g| {
            g.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    AnimeDetails {
        title,
        slug: None,
        thumb,
        info,
        sinopsis,
        batch_slug,
        genres,
        episodes,
        source: None,
    }
}

pub fn parse_batch_details(html: &str) -> Value {
    let doc = Html::parse_document(html);
    let title = doc
        .select(&sel(".posttl"))
        .next()
        .map(|e| text_of(&e))
        .filter(|s| !s.is_empty())
        .or_else(|| {
            doc.select(&sel("title"))
                .next()
                .map(|e| text_of(&e).split('|').next().unwrap_or("").trim().to_string())
        })
        .unwrap_or_default();

    let mut downloads = Vec::new();
    let strong_sel = sel("strong");
    let a_sel = sel("a");
    for li in doc.select(&sel(".batchlink ul li, .download ul li, .download li")) {
        let quality = li.select(&strong_sel).next().map(|e| text_of(&e)).unwrap_or_default();
        let mut links = Vec::new();
        for a in li.select(&a_sel) {
            let server = text_of(&a);
            if let Some(href) = attr_of(&a, "href") {
                if !server.is_empty() && !href.is_empty() {
                    links.push(DownloadLink { server, href });
                }
            }
        }
        if !quality.is_empty() && !links.is_empty() {
            downloads.push(DownloadGroup {
                quality,
                links,
                source: None,
            });
        }
    }

    serde_json::json!({
        "title": title,
        "downloads": downloads
    })
}

pub fn parse_episode_details(html: &str) -> EpisodeDetails {
    let doc = Html::parse_document(html);
    let title = doc
        .select(&sel(".posttl"))
        .next()
        .map(|e| text_of(&e))
        .unwrap_or_default();
    let default_stream_url = doc
        .select(&sel(".responsive-embed-stream iframe"))
        .next()
        .and_then(|e| attr_of(&e, "src"));

    let flir_links: Vec<_> = doc.select(&sel(".flir a")).collect();
    let prev_url = flir_links
        .iter()
        .find(|a| {
            attr_of(a, "title").as_deref() == Some("Episode Sebelumnya")
                || text_of(a).contains("Previous")
        })
        .and_then(|a| attr_of(a, "href"));
    let next_url = flir_links
        .iter()
        .find(|a| {
            attr_of(a, "title").as_deref() == Some("Episode Selanjutnya")
                || text_of(a).contains("Next")
        })
        .and_then(|a| attr_of(a, "href"));
    let anime_url = flir_links
        .iter()
        .find(|a| {
            let t = text_of(a);
            t.contains("See All") || t.contains("Semua Episode")
        })
        .or_else(|| flir_links.get(1))
        .and_then(|a| attr_of(a, "href"));

    let prev_slug = prev_url.and_then(|u| extract_slug_after(&u, "/episode/"));
    let next_slug = next_url.and_then(|u| extract_slug_after(&u, "/episode/"));
    let anime_slug = anime_url.and_then(|u| extract_slug_after(&u, "/anime/"));

    let mut downloads = Vec::new();
    let strong_sel = sel("strong");
    let a_sel = sel("a");
    for li in doc.select(&sel(".download ul li, .download li")) {
        let quality = li.select(&strong_sel).next().map(|e| text_of(&e)).unwrap_or_default();
        let mut links = Vec::new();
        for a in li.select(&a_sel) {
            let server = text_of(&a);
            if let Some(href) = attr_of(&a, "href") {
                if !server.is_empty() && !href.is_empty() {
                    links.push(DownloadLink { server, href });
                }
            }
        }
        if !quality.is_empty() && !links.is_empty() {
            downloads.push(DownloadGroup {
                quality,
                links,
                source: None,
            });
        }
    }

    let mut mirrors = Vec::new();
    let li_a_sel = sel("li a");
    for ul in doc.select(&sel(".mirrorstream ul")) {
        let class_attr = attr_of(&ul, "class").unwrap_or_default();
        let quality = class_attr.replace('m', "").trim().to_string();
        for a in ul.select(&li_a_sel) {
            let server = text_of(&a);
            if let Some(content) = attr_of(&a, "data-content") {
                if !server.is_empty() && !content.is_empty() {
                    mirrors.push(MirrorItem {
                        quality: quality.clone(),
                        server,
                        content,
                        source: None,
                    });
                }
            }
        }
    }

    let thumb = doc
        .select(&sel(r#"meta[property="og:image"], meta[name="twitter:image"]"#))
        .next()
        .and_then(|m| attr_of(&m, "content"));

    EpisodeDetails {
        title,
        default_stream_url,
        prev_slug,
        next_slug,
        anime_slug,
        downloads,
        mirrors,
        thumb,
        source: None,
    }
}

pub fn parse_anime_list(html: &str) -> HashMap<String, Vec<Value>> {
    let doc = Html::parse_document(html);
    let mut result: HashMap<String, Vec<Value>> = HashMap::new();
    let letter_sel = sel(".barispenz a");
    let link_sel = sel(".penzbar .jdlbar ul li a");

    for el in doc.select(&sel(".bariskelom")) {
        let letter = el
            .select(&letter_sel)
            .next()
            .map(|a| text_of(&a))
            .unwrap_or_default();
        if letter.is_empty() {
            continue;
        }
        let mut items = Vec::new();
        for a in el.select(&link_sel) {
            let title = text_of(&a);
            let href = attr_of(&a, "href").unwrap_or_default();
            if let Some(slug) = extract_slug_after(&href, "/anime/") {
                if !title.is_empty() {
                    items.push(serde_json::json!({ "title": title, "slug": slug }));
                }
            }
        }
        if !items.is_empty() {
            result.insert(letter, items);
        }
    }
    result
}

pub fn parse_jadwal_rilis(html: &str) -> HashMap<String, Vec<Value>> {
    let doc = Html::parse_document(html);
    let mut result: HashMap<String, Vec<Value>> = HashMap::new();
    let a_sel = sel("li a");

    for h2 in doc.select(&sel(".kglist321 h2")) {
        let day = text_of(&h2);
        if day.is_empty() {
            continue;
        }
        let mut items = Vec::new();
        for sib in h2.next_siblings() {
            if let Some(el) = scraper::ElementRef::wrap(sib) {
                if el.value().name() == "ul" {
                    for a in el.select(&a_sel) {
                        let title = text_of(&a);
                        let href = attr_of(&a, "href").unwrap_or_default();
                        if let Some(slug) = extract_slug_after(&href, "/anime/") {
                            if !title.is_empty() {
                                items.push(serde_json::json!({ "title": title, "slug": slug }));
                            }
                        }
                    }
                    break;
                }
            }
        }
        if !items.is_empty() {
            result.insert(day, items);
        }
    }
    result
}

pub fn parse_genre_list(html: &str) -> Vec<Value> {
    let doc = Html::parse_document(html);
    let mut genres = Vec::new();
    for a in doc.select(&sel(".genres li a, .genres a")) {
        let title = text_of(&a);
        let href = attr_of(&a, "href").unwrap_or_default();
        if let Some(slug) = extract_slug_after(&href, "/genres/") {
            if !title.is_empty() {
                genres.push(serde_json::json!({ "title": title, "slug": slug }));
            }
        }
    }
    genres
}

pub fn parse_genre_anime_list(html: &str) -> Value {
    let doc = Html::parse_document(html);
    let mut items = Vec::new();

    for el in doc.select(&sel(".col-anime")) {
        let title = el
            .select(&sel(".col-anime-title a"))
            .next()
            .map(|a| text_of(&a))
            .unwrap_or_default();
        let href = el
            .select(&sel(".col-anime-title a"))
            .next()
            .and_then(|a| attr_of(&a, "href"))
            .unwrap_or_default();
        let slug = extract_slug_after(&href, "/anime/").unwrap_or_default();
        let rating = el
            .select(&sel(".col-anime-rating"))
            .next()
            .map(|e| text_of(&e))
            .unwrap_or_default();
        let studio = el
            .select(&sel(".col-anime-studio"))
            .next()
            .map(|e| text_of(&e))
            .unwrap_or_default();
        let thumb = el.select(&sel(".col-anime-cover img")).next().and_then(|img| {
            attr_of(&img, "src")
                .or_else(|| attr_of(&img, "data-src"))
                .or_else(|| attr_of(&img, "data-lazy-src"))
                .or_else(|| attr_of(&img, "data-original"))
        });

        items.push(serde_json::json!({
            "title": title,
            "slug": slug,
            "rating": rating,
            "studio": studio,
            "thumb": thumb
        }));
    }

    if items.is_empty() {
        for el in doc.select(&sel(".chivsrc li")) {
            let title = el.select(&sel("h2 a")).next().map(|a| text_of(&a)).unwrap_or_default();
            let href = el
                .select(&sel("h2 a"))
                .next()
                .and_then(|a| attr_of(&a, "href"))
                .unwrap_or_default();
            let slug = extract_slug_after(&href, "/anime/").unwrap_or_default();
            let rating = el
                .select(&sel(".set"))
                .nth(2)
                .map(|s| text_of(&s).replace("Rating :", "").trim().to_string())
                .unwrap_or_default();
            let thumb = el.select(&sel("img")).next().and_then(|img| {
                attr_of(&img, "src")
                    .or_else(|| attr_of(&img, "data-src"))
                    .or_else(|| attr_of(&img, "data-lazy-src"))
                    .or_else(|| attr_of(&img, "data-original"))
            });
            items.push(serde_json::json!({
                "title": title,
                "slug": slug,
                "rating": rating,
                "thumb": thumb
            }));
        }
    }

    let mut pagination = Vec::new();
    for el in doc.select(&sel(".pagination .page-numbers")) {
        let text = text_of(&el);
        let href = attr_of(&el, "href");
        let page = href.as_deref().and_then(|h| extract_slug_after(h, "/page/"));
        let active = el.value().classes().any(|c| c == "current");
        pagination.push(PaginationItem {
            text,
            page,
            active,
            is_extend: None,
        });
    }

    serde_json::json!({
        "items": items,
        "pagination": pagination
    })
}

pub fn parse_ongoing_anime_list(html: &str) -> Value {
    let doc = Html::parse_document(html);
    let mut items = Vec::new();

    for el in doc.select(&sel(".venutama .detpost")) {
        let title = el.select(&sel(".thumb h2")).next().map(|e| text_of(&e)).unwrap_or_default();
        let href = el
            .select(&sel("a"))
            .next()
            .and_then(|e| attr_of(&e, "href"))
            .unwrap_or_default();
        let slug = extract_slug_after(&href, "/anime/").unwrap_or_default();
        let ep = el.select(&sel(".epz")).next().map(|e| text_of(&e));
        let date = el.select(&sel(".newnime")).next().map(|e| text_of(&e));
        let thumb = el.select(&sel(".thumbz img")).next().and_then(|e| attr_of(&e, "src"));
        let day_or_rating = el.select(&sel(".epztipe")).next().map(|e| text_of(&e));

        items.push(AnimeCard {
            title,
            slug,
            ep,
            date,
            thumb,
            day_or_rating,
            source: None,
            extra: Map::new(),
        });
    }

    let mut pagination = Vec::new();
    for el in doc.select(&sel(
        ".pagination .page-numbers, .pagination a, .pagenavi .page-numbers, .pagenavi a",
    )) {
        let text = text_of(&el);
        let href = attr_of(&el, "href");
        let page = href.as_deref().and_then(|h| extract_slug_after(h, "/page/"));
        let active = el.value().classes().any(|c| c == "current");
        pagination.push(PaginationItem {
            text,
            page,
            active,
            is_extend: None,
        });
    }

    serde_json::json!({
        "items": items,
        "pagination": pagination
    })
}

pub fn extract_iframe_src(html: &str) -> String {
    let doc = Html::parse_document(html);
    doc.select(&sel("iframe"))
        .next()
        .and_then(|el| attr_of(&el, "src"))
        .unwrap_or_default()
}

pub fn extract_first_cover_from_anime(html: &str) -> Option<String> {
    let doc = Html::parse_document(html);
    doc.select(&sel(".fotoanime img"))
        .next()
        .and_then(|img| attr_of(&img, "src").or_else(|| attr_of(&img, "data-src")))
}

pub fn extract_redirect_from_post(html: &str) -> Option<(String, String)> {
    if !html.contains("sinopc") && !html.contains("infozin") {
        return None;
    }
    let doc = Html::parse_document(html);
    let canonical = doc
        .select(&sel(r#"link[rel="canonical"]"#))
        .next()
        .and_then(|l| attr_of(&l, "href"))
        .and_then(|h| extract_slug_after(&h, "/anime/"));
    let fallback = doc
        .select(&sel(r#"a[href*="/anime/"]"#))
        .next()
        .and_then(|a| attr_of(&a, "href"))
        .and_then(|h| extract_slug_after(&h, "/anime/"));
    let slug = canonical.or(fallback)?;
    let title = doc
        .select(&sel("h1.entry-title"))
        .next()
        .map(|h| text_of(&h))
        .or_else(|| doc.select(&sel("title")).next().map(|t| text_of(&t).split('|').next().unwrap_or("").to_string()))
        .map(|t| t.replace("Subtitle Indonesia", "").trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Redirecting...".to_string());
    let _ = extract_last_segment;
    Some((title, slug))
}
