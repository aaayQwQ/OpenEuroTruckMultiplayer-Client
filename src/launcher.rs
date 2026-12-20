// Open Euro Truck Multiplayer - ETS2 Game Launcher
// 开放欧洲卡车联机 - 欧卡2 启动器模块
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{path::PathBuf, process::Command};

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

/// Spawn Euro Truck Simulator 2 using the configured installation directory.
/// 使用已配置的安装目录启动欧洲卡车模拟2。
pub fn launch_ets2(game_dir: &str) -> Result<String, String> {
    let trimmed = game_dir.trim();
    if trimmed.is_empty() {
        return Err("Please set your ETS2 directory first.".into());
    }
    let dir = PathBuf::from(trimmed);
    let Some(exe) = find_ets2_executable(trimmed) else {
        return Err("ETS2 executable not found in selected directory.".into());
    };
    Command::new(&exe)
        .current_dir(&dir)
        .spawn()
        .map(|_| format!("Launched {}", exe.display()))
        .map_err(|err| format!("Launch failed: {}", err))
}
