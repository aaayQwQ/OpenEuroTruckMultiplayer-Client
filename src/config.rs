// Open Euro Truck Multiplayer - Portable Configuration
// 开放欧洲卡车联机 - 便携式配置模块
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

use crate::i18n::TabLanguage;

/// A saved multiplayer server entry (custom IP/host and port).
/// 保存的联机服务器条目（支持自定义 IP/域名 与端口号）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServerEntry {
    pub name: String,
    pub host: String,
    pub port: u16,
}

/// Persistent client launcher settings stored beside the executable.
/// 存储在可执行文件同目录 config/client.json 中的客户端启动器配置。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Driver display nickname / 司机显示昵称
    pub nickname: String,
    /// Custom Euro Truck Simulator 2 installation directory / 自定义欧卡2安装目录
    pub game_dir: String,
    /// Language used by the in-game TAB overlay / 游戏内 TAB 面板语言
    pub tab_language: TabLanguage,
    /// Saved custom servers / 保存的自定义服务器列表
    pub servers: Vec<ServerEntry>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            nickname: "Driver".into(),
            game_dir: String::new(),
            tab_language: TabLanguage::En,
            servers: Vec::new(),
        }
    }
}

/// Load settings from `<root>/config/client.json`, falling back to defaults.
/// 从 `<root>/config/client.json` 读取配置，读取失败时回退到默认值。
pub fn load(root: &Path) -> Settings {
    let path = root.join("config/client.json");
    let mut settings = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default();
    if settings.nickname.trim().is_empty() {
        settings.nickname = "Driver".into();
    }
    settings
}

/// Persist settings to `<root>/config/client.json`.
/// 将配置保存到 `<root>/config/client.json`。
pub fn save(root: &Path, settings: &Settings) {
    let dir = root.join("config");
    let _ = fs::create_dir_all(&dir);
    if let Ok(data) = serde_json::to_vec_pretty(settings) {
        let _ = fs::write(dir.join("client.json"), data);
    }
}
