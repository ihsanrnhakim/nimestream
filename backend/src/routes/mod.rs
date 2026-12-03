pub mod anime;
pub mod kusonime;
pub mod lists;
pub mod proxy;

use crate::cache::FileCache;
use crate::config::AppConfig;
use reqwest::Client;

#[derive(Clone)]
pub struct AppState {
    pub client: Client,
    pub config: AppConfig,
    pub cache: FileCache,
}
