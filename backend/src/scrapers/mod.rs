pub mod alqanime;
pub mod kusonime;
pub mod multi;
pub mod oploverz;
pub mod otakudesu;

use scraper::{ElementRef, Selector};

pub fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid css selector")
}

pub fn text_of(el: &ElementRef) -> String {
    el.text().collect::<Vec<_>>().join("").trim().to_string()
}

pub fn attr_of(el: &ElementRef, name: &str) -> Option<String> {
    el.value().attr(name).map(|s| s.trim().to_string())
}

pub fn extract_slug_after(href: &str, marker: &str) -> Option<String> {
    let idx = href.find(marker)?;
    let rest = &href[idx + marker.len()..];
    let slug = rest.trim_matches('/').split('/').next()?.trim();
    if slug.is_empty() {
        None
    } else {
        Some(slug.to_string())
    }
}

pub fn extract_last_segment(href: &str) -> Option<String> {
    let trimmed = href.trim_end_matches('/');
    let seg = trimmed.rsplit('/').next()?.trim();
    if seg.is_empty() {
        None
    } else {
        Some(seg.to_string())
    }
}
