use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

#[derive(Serialize, Deserialize)]
struct CacheEntry<T> {
    timestamp: u128,
    data: T,
}

#[derive(Clone)]
pub struct FileCache {
    dir: PathBuf,
    mem: Arc<RwLock<HashMap<String, (u128, String)>>>,
}

impl FileCache {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self {
            dir,
            mem: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    fn now_ms() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    }

    fn file_path(&self, key: &str) -> PathBuf {
        let safe: String = key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.dir.join(format!("{}.json", safe))
    }

    pub async fn get<T: DeserializeOwned>(&self, key: &str, ttl_ms: u128) -> Option<T> {
        let path = self.file_path(key);
        let content = tokio::fs::read_to_string(&path).await.ok()?;
        let entry: CacheEntry<T> = serde_json::from_str(&content).ok()?;
        if Self::now_ms().saturating_sub(entry.timestamp) > ttl_ms {
            return None;
        }
        Some(entry.data)
    }

    pub async fn set<T: Serialize>(&self, key: &str, data: &T) {
        let path = self.file_path(key);
        let entry = CacheEntry {
            timestamp: Self::now_ms(),
            data,
        };
        if let Ok(json) = serde_json::to_string(&entry) {
            let _ = tokio::fs::write(path, json).await;
        }
    }

    pub async fn get_mem(&self, key: &str, ttl_ms: u128) -> Option<String> {
        let guard = self.mem.read().await;
        if let Some((ts, val)) = guard.get(key) {
            if Self::now_ms().saturating_sub(*ts) < ttl_ms {
                return Some(val.clone());
            }
        }
        None
    }

    pub async fn set_mem(&self, key: &str, val: String) {
        let mut guard = self.mem.write().await;
        if guard.len() > 200 {
            guard.clear();
        }
        guard.insert(key.to_string(), (Self::now_ms(), val));
    }
}
