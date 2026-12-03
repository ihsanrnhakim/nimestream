use std::collections::HashMap;

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

pub const SOURCE_KEYS: &[&str] = &[
    "donghua",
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

#[derive(Clone, Debug)]
pub struct SourceConfig {
    pub enabled: bool,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub otakudesu_url: String,
    pub kusonime_enabled: bool,
    pub kusonime_url: String,
    pub oploverz_enabled: bool,
    pub oploverz_api_url: String,
    pub alqanime_enabled: bool,
    pub alqanime_url: String,
    pub multi_sources: HashMap<String, SourceConfig>,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let otakudesu_url = std::env::var("NEXT_PUBLIC_OTAKUDESU_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://otakudesu.blog".to_string());

        let kusonime_enabled = std::env::var("NEXT_PUBLIC_KUSONIME_ENABLED")
            .map(|v| v == "true")
            .unwrap_or(false);
        let kusonime_url = std::env::var("NEXT_PUBLIC_KUSONIME_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://kusonime.com".to_string());

        let oploverz_enabled = std::env::var("NEXT_PUBLIC_OPLOVERZ_ENABLED")
            .map(|v| v == "true")
            .unwrap_or(false);
        let oploverz_api_url = std::env::var("NEXT_PUBLIC_OPLOVERZ_API_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://backapi.oploverz.ac/api".to_string());

        let alqanime_enabled = std::env::var("NEXT_PUBLIC_ALQANIME_ENABLED")
            .map(|v| v == "true")
            .unwrap_or(false);
        let alqanime_url = std::env::var("NEXT_PUBLIC_ALQANIME_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://alqanime.net".to_string());

        let mut multi_sources = HashMap::new();
        for &key in SOURCE_KEYS {
            let upper = key.to_uppercase();
            let enabled = std::env::var(format!("NEXT_PUBLIC_{}_ENABLED", upper))
                .map(|v| v == "true")
                .unwrap_or(false);
            let url = std::env::var(format!("NEXT_PUBLIC_{}_URL", upper))
                .unwrap_or_default();
            multi_sources.insert(key.to_string(), SourceConfig { enabled, url });
        }

        Self {
            otakudesu_url: otakudesu_url.trim_end_matches('/').to_string(),
            kusonime_enabled,
            kusonime_url: kusonime_url.trim_end_matches('/').to_string(),
            oploverz_enabled,
            oploverz_api_url: oploverz_api_url.trim_end_matches('/').to_string(),
            alqanime_enabled,
            alqanime_url: alqanime_url.trim_end_matches('/').to_string(),
            multi_sources,
        }
    }

    pub fn get_source(&self, key: &str) -> Option<&SourceConfig> {
        self.multi_sources.get(key)
    }

    pub fn active_source_keys(&self) -> Vec<&'static str> {
        SOURCE_KEYS
            .iter()
            .copied()
            .filter(|&k| {
                self.multi_sources
                    .get(k)
                    .map(|c| c.enabled && !c.url.is_empty())
                    .unwrap_or(false)
            })
            .collect()
    }
}

pub fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}
