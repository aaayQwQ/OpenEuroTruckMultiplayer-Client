//! Portable client configuration.
//! 客户端便携配置读写。

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct ServerEntry {
    pub(crate) name: String,
    pub(crate) host: String,
    pub(crate) port: u16,
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Settings {
    pub(crate) nickname: String,
    pub(crate) game_dir: String,
    pub(crate) servers: Vec<ServerEntry>,
}

pub(crate) fn load(root: &Path) -> Settings {
    let path = root.join("config/client.json");
    let loaded = fs::read_to_string(path)
        .ok()
        .and_then(|data| serde_json::from_str::<Settings>(&data).ok())
        .unwrap_or_else(|| Settings {
            nickname: "Driver".into(),
            game_dir: String::new(),
            servers: Vec::new(),
        });
    Settings {
        nickname: if loaded.nickname.trim().is_empty() { "Driver".into() } else { loaded.nickname },
        ..loaded
    }
}

pub(crate) fn save(root: &Path, settings: &Settings) {
    let directory = root.join("config");
    if fs::create_dir_all(&directory).is_ok() {
        if let Ok(data) = serde_json::to_vec_pretty(settings) {
            let _ = fs::write(directory.join("client.json"), data);
        }
    }
}
