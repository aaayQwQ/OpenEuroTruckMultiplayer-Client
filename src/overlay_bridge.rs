// Open Euro Truck Multiplayer - In-Game Overlay IPC Bridge Contract
// 开放欧洲卡车联机 - 游戏内覆盖层 IPC 桥接契约模块
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// ARCHITECTURE NOTE / 架构说明:
// To render the TAB overlay *inside* `eurotrucks2.exe` (DirectX 11 / 12 swapchain),
// hide ETS2's native Mod Manager button, and grey out the native SCS Convoy button,
// a separate in-process Windows hook DLL (e.g., DX11 Present hook + SCS Telemetry SDK
// plugin) must be injected or loaded from `<ETS2>/bin/win_x64/plugins/`.
//
// 要把 TAB 面板真正渲染进 `eurotrucks2.exe` 游戏画面内部、隐藏游戏原生 MOD 管理器按钮
// 并置灰原生联运（SCS Convoy）按钮，需要一个加载到游戏进程内的 Windows Hook 插件 DLL
//（例如 DX11 Present Hook + SCS Telemetry SDK 插件）。
//
// This module defines the lightweight JSON snapshot written only when state changes,
// so CPU overhead stays near 0% and any future hook DLL can render directly inside ETS2.
// 本模块定义仅在状态变化时写入的轻量级快照接口，避免轮询浪费 CPU，
// 供后续进程内 Hook DLL 直接读取并在游戏内绘制。

use serde::Serialize;
use std::{fs, path::Path};

use crate::{i18n::TabLanguage, protocol::OnlinePolicy};

/// One nearby driver row exposed to the in-game hook DLL.
/// 暴露给游戏内 Hook DLL 的单条附近司机记录。
#[derive(Clone, Debug, Serialize)]
pub struct OverlayDriverSnapshot {
    pub id: u64,
    pub name: String,
    pub distance_m: Option<f64>,
    pub ping_ms: Option<u32>,
}

/// Complete state snapshot consumed by the in-game overlay plugin.
/// 供游戏内覆盖层插件读取的完整状态快照。
#[derive(Clone, Debug, Serialize)]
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

/// Write the snapshot atomically to `<root>/data/overlay_state.json`.
/// Only called when meaningful state changes (never on a busy timer).
/// 仅在状态实际变化时原子写入 `<root>/data/overlay_state.json`，绝不在高频定时器中空写。
pub fn write_snapshot(root: &Path, snapshot: &OverlaySnapshot) {
    let dir = root.join("data");
    let _ = fs::create_dir_all(&dir);
    let target = dir.join("overlay_state.json");
    let tmp = dir.join("overlay_state.json.tmp");
    if let Ok(bytes) = serde_json::to_vec(snapshot) {
        if fs::write(&tmp, bytes).is_ok() {
            let _ = fs::rename(tmp, target);
        }
    }
}
