// Open Euro Truck Multiplayer - ETS2 Game Launcher & Online Mod Guard
// 开放欧洲卡车联机 - 欧卡2 启动器与线上禁 MOD 检查模块
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fs, path::PathBuf, process::Command};

/// Known relative executable paths inside an Euro Truck Simulator 2 directory.
/// 欧洲卡车模拟2安装目录下常见的可执行文件相对路径。
const CANDIDATE_EXECUTABLES: [&str; 2] = ["bin/win_x64/eurotrucks2.exe", "eurotrucks2.exe"];

/// Check whether the given directory contains a valid ETS2 executable.
/// 检查指定目录中是否存在有效的欧卡2可执行文件。
pub fn find_ets2_executable(game_dir: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(game_dir.trim());
    if dir.as_os_str().is_empty() {
        return None;
    }
    CANDIDATE_EXECUTABLES
        .iter()
        .map(|rel| dir.join(rel))
        .find(|path| path.is_file())
}

/// Count local `.scs` / `.zip` mod files inside the user's ETS2 Documents `mod/` directory.
/// 检测用户文档目录下欧卡2 `mod/` 文件夹中的 `.scs` / `.zip` 模组文件数量。
/// Used to warn drivers that mods are forbidden during OETM online sessions.
/// 用于在进入联机前提醒司机：线上模式禁止使用 MOD。
pub fn count_local_mods() -> usize {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    let Some(home_dir) = home.map(PathBuf::from) else {
        return 0;
    };
    let mod_dir = home_dir
        .join("Documents")
        .join("Euro Truck Simulator 2")
        .join("mod");
    let Ok(entries) = fs::read_dir(mod_dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("scs") || ext.eq_ignore_ascii_case("zip"))
                .unwrap_or(false)
        })
        .count()
}

/// Spawn Euro Truck Simulator 2 in strict OETM online mode:
/// - Third-party mods are forbidden and the Mod Manager is hidden in the OETM UI.
/// - Built-in SCS Convoy is marked disabled in the OETM UI.
/// 使用 OETM 联机策略启动欧洲卡车模拟2：
/// - 线上模式禁止使用 MOD，且客户端隐藏 MOD 管理器入口。
/// - 游戏内置 SCS 联运按钮在 OETM 界面中置灰禁用。
///
/// NOTE / 说明:
/// Hiding ETS2's *native* Mod Manager button and greying out the *native* Convoy button
/// inside `eurotrucks2.exe` itself requires an in-process runtime hook plugin (DLL).
/// This launcher sets environment flags (`OETM_NO_MODS=1`, `OETM_HIDE_MOD_MANAGER=1`,
/// `OETM_DISABLE_CONVOY=1`) for that hook layer to consume when attached.
pub fn launch_ets2(game_dir: &str) -> Result<String, String> {
    let trimmed = game_dir.trim();
    if trimmed.is_empty() {
        return Err("Please set your ETS2 directory first.".into());
    }
    let dir = PathBuf::from(trimmed);
    let Some(exe) = find_ets2_executable(trimmed) else {
        return Err("ETS2 executable not found in selected directory.".into());
    };

    let mod_count = count_local_mods();
    Command::new(&exe)
        .current_dir(&dir)
        // Strict online policy flags passed to ETS2 / future OETM hook DLL.
        // 传递给 ETS2 及后续 OETM 注入插件的严格联机策略环境变量。
        .env("OETM_ONLINE_MODE", "1")
        .env("OETM_NO_MODS", "1")
        .env("OETM_HIDE_MOD_MANAGER", "1")
        .env("OETM_DISABLE_CONVOY", "1")
        .spawn()
        .map(|_| {
            if mod_count > 0 {
                format!(
                    "Launched {} (Mods forbidden online: {} local mod file(s) detected in Documents/mod; do not enable them)",
                    exe.display(),
                    mod_count
                )
            } else {
                format!("Launched {} (Online policy: Mods & SCS Convoy disabled)", exe.display())
            }
        })
        .map_err(|err| format!("Launch failed: {}", err))
}
