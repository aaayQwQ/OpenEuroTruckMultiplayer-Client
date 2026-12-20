// Open Euro Truck Multiplayer - In-Game Overlay IPC Bridge (Pure Rust std)
// 开放欧洲卡车联机 - 游戏内覆盖层 IPC 桥接模块（纯 Rust 标准库，零第三方依赖）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fs, path::Path};

use crate::{i18n::TabLanguage, protocol::OnlinePolicy};

/// One nearby driver row exposed to the in-game overlay plugin.
/// 暴露给游戏内插件的单条附近司机记录。
#[derive(Clone, Debug)]
pub struct OverlayDriverSnapshot {
    pub id: u64,
    pub name: String,
    pub distance_m: Option<f64>,
    pub ping_ms: Option<u32>,
}

/// Complete state snapshot consumed by the in-game overlay plugin.
/// 供游戏内覆盖层插件读取的完整状态快照。
#[derive(Clone, Debug)]
pub struct OverlaySnapshot {
    pub connected: bool,
    pub server_name: String,
    pub endpoint: Option<String>,
    pub tab_visible: bool,
    pub chat_visible: bool,
    pub language: TabLanguage,
    pub mods_allowed: bool,
    pub mod_manager_visible: bool,
    pub convoy_enabled: bool,
    pub drivers: Vec<OverlayDriverSnapshot>,
}

impl OverlaySnapshot {
    /// Construct a snapshot using the enforced online policy.
    /// 使用当前强制联机策略构建覆盖层快照。
    #[allow(clippy::too_many_arguments)]
    pub fn from_policy(
        connected: bool,
        server_name: String,
        endpoint: Option<String>,
        tab_visible: bool,
        chat_visible: bool,
        language: TabLanguage,
        policy: OnlinePolicy,
        drivers: Vec<OverlayDriverSnapshot>,
    ) -> Self {
        Self {
            connected,
            server_name,
            endpoint,
            tab_visible,
            chat_visible,
            language,
            mods_allowed: policy.mods_allowed,
            mod_manager_visible: policy.mod_manager_visible,
            convoy_enabled: policy.convoy_enabled,
            drivers,
        }
    }
}

/// Escape a string for safe JSON emission using only `std`.
/// 仅使用标准库对字符串进行 JSON 安全转义。
fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Serialize and write the snapshot atomically to `<root>/data/overlay_state.json`.
/// Only called when meaningful state changes (never on a busy timer).
/// 仅在状态实际变化时原子写入 `<root>/data/overlay_state.json`，零第三方依赖。
pub fn write_snapshot(root: &Path, snapshot: &OverlaySnapshot) {
    let dir = root.join("data");
    let _ = fs::create_dir_all(&dir);

    let endpoint_json = match &snapshot.endpoint {
        Some(ep) => format!("\"{}\"", json_escape(ep)),
        None => "null".to_string(),
    };

    let mut drivers_json = String::from("[");
    for (idx, d) in snapshot.drivers.iter().enumerate() {
        if idx > 0 {
            drivers_json.push(',');
        }
        let dist = match d.distance_m {
            Some(m) if m.is_finite() => format!("{:.1}", m),
            _ => "null".to_string(),
        };
        let ping = match d.ping_ms {
            Some(p) => p.to_string(),
            None => "null".to_string(),
        };
        drivers_json.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"distance_m\":{},\"ping_ms\":{}}}",
            d.id,
            json_escape(&d.name),
            dist,
            ping
        ));
    }
    drivers_json.push(']');

    let payload = format!(
        "{{\"connected\":{},\"server_name\":\"{}\",\"endpoint\":{},\"tab_visible\":{},\"chat_visible\":{},\"language\":\"{}\",\"mods_allowed\":{},\"mod_manager_visible\":{},\"convoy_enabled\":{},\"drivers\":{}}}\n",
        snapshot.connected,
        json_escape(&snapshot.server_name),
        endpoint_json,
        snapshot.tab_visible,
        snapshot.chat_visible,
        snapshot.language.code(),
        snapshot.mods_allowed,
        snapshot.mod_manager_visible,
        snapshot.convoy_enabled,
        drivers_json
    );

    let tmp = dir.join("overlay_state.json.tmp");
    let target = dir.join("overlay_state.json");
    if fs::write(&tmp, payload).is_ok() {
        let _ = fs::rename(tmp, target);
    }
}
