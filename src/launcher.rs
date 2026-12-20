// Open Euro Truck Multiplayer - ETS2 Game Launcher & Plugin Auto-Installer
// 开放欧洲卡车联机 - 欧卡2 启动器与 SCS 插件自动安装模块（纯 Rust 标准库）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{env, fs, path::PathBuf, process::Command};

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

/// Copy `oetm_plugin.dll` sitting next to `oetm-client.exe` into `<ETS2>/bin/win_x64/plugins/`.
/// 若启动器同目录存在 `oetm_plugin.dll`，自动安装到欧卡2的 `bin/win_x64/plugins/` 目录。
pub fn install_scs_plugin(game_dir: &str) -> Option<String> {
    let exe_dir = env::current_exe().ok()?.parent()?.to_path_buf();
    let src_dll = exe_dir.join("oetm_plugin.dll");
    if !src_dll.is_file() {
        return None;
    }
    let plugins_dir = PathBuf::from(game_dir.trim())
        .join("bin")
        .join("win_x64")
        .join("plugins");
    if fs::create_dir_all(&plugins_dir).is_err() {
        return None;
    }
    let dst_dll = plugins_dir.join("oetm_plugin.dll");
    match fs::copy(&src_dll, &dst_dll) {
        Ok(_) => Some(format!("Installed SCS plugin to {}", dst_dll.display())),
        Err(_) => None,
    }
}

/// Count local `.scs` / `.zip` mod files inside the user's ETS2 Documents `mod/` directory.
/// 检测用户文档目录下欧卡2 `mod/` 文件夹中的 `.scs` / `.zip` 模组文件数量。
pub fn count_local_mods() -> usize {
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));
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

/// Spawn Euro Truck Simulator 2 in strict OETM online mode and auto-install the SCS plugin.
/// 自动安装 SCS 插件并使用 OETM 严格线上策略启动欧卡2。
pub fn launch_ets2(game_dir: &str) -> Result<String, String> {
    let trimmed = game_dir.trim();
    if trimmed.is_empty() {
        return Err("Please set your ETS2 directory first.".into());
    }
    let dir = PathBuf::from(trimmed);
    let Some(exe) = find_ets2_executable(trimmed) else {
        return Err("ETS2 executable not found in selected directory.".into());
    };

    let root = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let plugin_msg = install_scs_plugin(trimmed);
    let mod_count = count_local_mods();

    Command::new(&exe)
        .current_dir(&dir)
        .env("OETM_ROOT", &root)
        .env("OETM_ONLINE_MODE", "1")
        .env("OETM_NO_MODS", "1")
        .env("OETM_HIDE_MOD_MANAGER", "1")
        .env("OETM_DISABLE_CONVOY", "1")
        .spawn()
        .map(|_| {
            let mut summary = format!("Launched {}", exe.display());
            if let Some(p) = plugin_msg {
                summary.push_str(&format!("\n{}", p));
            }
            if mod_count > 0 {
                summary.push_str(&format!(
                    "\nWarning: {} local mod file(s) found in Documents/mod; mods are forbidden online.",
                    mod_count
                ));
            }
            summary
        })
        .map_err(|err| format!("Launch failed: {}", err))
}
