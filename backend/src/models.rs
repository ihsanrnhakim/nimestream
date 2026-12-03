use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimeCard {
    pub title: String,
    pub slug: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ep: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    #[serde(rename = "dayOrRating", skip_serializing_if = "Option::is_none")]
    pub day_or_rating: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchItem {
    pub title: String,
    pub slug: String,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub rating: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeItem {
    pub title: String,
    pub slug: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimeDetails {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    pub info: HashMap<String, String>,
    pub sinopsis: String,
    #[serde(rename = "batchSlug", skip_serializing_if = "Option::is_none")]
    pub batch_slug: Option<String>,
    pub genres: Vec<String>,
    pub episodes: Vec<EpisodeItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadLink {
    pub server: String,
    pub href: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadGroup {
    pub quality: String,
    pub links: Vec<DownloadLink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorItem {
    pub quality: String,
    pub server: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeDetails {
    pub title: String,
    #[serde(rename = "defaultStreamUrl", skip_serializing_if = "Option::is_none")]
    pub default_stream_url: Option<String>,
    #[serde(rename = "prevSlug")]
    pub prev_slug: Option<String>,
    #[serde(rename = "nextSlug")]
    pub next_slug: Option<String>,
    #[serde(rename = "animeSlug")]
    pub anime_slug: Option<String>,
    pub downloads: Vec<DownloadGroup>,
    pub mirrors: Vec<MirrorItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaginationItem {
    pub text: String,
    pub page: Option<String>,
    pub active: bool,
    #[serde(rename = "isExtend", skip_serializing_if = "Option::is_none")]
    pub is_extend: Option<bool>,
}
