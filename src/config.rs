// Open Euro Truck Multiplayer - Portable Configuration (Pure Rust std)
// 开放欧洲卡车联机 - 便携式配置模块（纯 Rust 标准库，零第三方依赖）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fs, path::Path};

use crate::i18n::TabLanguage;

/// A saved multiplayer server entry (custom IP/host and port).
/// 保存的联机服务器条目（支持自定义 IP/域名 与端口号）。
#[derive(Clone, Debug)]
pub struct ServerEntry {
    pub name: String,
    pub host: String,
    pub port: u16,
}

/// Persistent client launcher settings stored beside the executable in `config/client.ini`.
/// 存储在可执行文件同目录 `config/client.ini` 中的客户端启动器配置。
#[derive(Clone, Debug)]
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

/// Load settings from `<root>/config/client.ini`, creating defaults if missing.
/// 从 `<root>/config/client.ini` 读取配置；若不存在则自动回退到默认值。
pub fn load(root: &Path) -> Settings {
    let path = root.join("config/client.ini");
    let mut settings = Settings::default();

    let Ok(content) = fs::read_to_string(path) else {
        return settings;
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let value = val.trim();
        match key.trim() {
            "nickname" if !value.is_empty() => settings.nickname = value.to_string(),
            "game_dir" => settings.game_dir = value.to_string(),
            "tab_language" => {
                settings.tab_language = if value.eq_ignore_ascii_case("zh") {
                    TabLanguage::Zh
                } else {
                    TabLanguage::En
                };
            }
            "server" => {
                // Format: server=Name|host|port
                // 格式：server=名称|地址|端口
                let mut parts = value.splitn(3, '|');
                if let (Some(name), Some(host), Some(port_str)) =
                    (parts.next(), parts.next(), parts.next())
                {
                    if let Ok(port) = port_str.trim().parse::<u16>() {
                        if !host.trim().is_empty() && port > 0 {
                            settings.servers.push(ServerEntry {
                                name: name.trim().to_string(),
                                host: host.trim().to_string(),
                                port,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if settings.nickname.trim().is_empty() {
        settings.nickname = "Driver".into();
    }
    settings
}

/// Persist settings to `<root>/config/client.ini` atomically.
/// 将配置以原子方式保存到 `<root>/config/client.ini`。
pub fn save(root: &Path, settings: &Settings) {
    let dir = root.join("config");
    let _ = fs::create_dir_all(&dir);

    let mut out = String::new();
    out.push_str("# Open Euro Truck Multiplayer client configuration\n");
    out.push_str(&format!("nickname={}\n", settings.nickname.trim()));
    out.push_str(&format!("game_dir={}\n", settings.game_dir.trim()));
    let lang = match settings.tab_language {
        TabLanguage::En => "en",
        TabLanguage::Zh => "zh",
    };
    out.push_str(&format!("tab_language={}\n", lang));

    for srv in &settings.servers {
        out.push_str(&format!(
            "server={}|{}|{}\n",
            srv.name.trim(),
            srv.host.trim(),
            srv.port
        ));
    }

    let tmp = dir.join("client.ini.tmp");
    let target = dir.join("client.ini");
    if fs::write(&tmp, out).is_ok() {
        let _ = fs::rename(tmp, target);
    }
}
