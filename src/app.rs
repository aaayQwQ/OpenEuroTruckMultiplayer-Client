// Open Euro Truck Multiplayer - Minimal Launcher (100% Pure Rust std)
// 开放欧洲卡车联机 - 极简启动器（100% 纯 Rust 标准库，零第三方依赖）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    env,
    io::{self, Write},
    path::PathBuf,
};

use crate::{
    config, launcher,
    network::NetClient,
    overlay_bridge::{self, OverlayDriverSnapshot, OverlaySnapshot},
};

/// Synchronize the in-game overlay bridge snapshot (`data/overlay_state.json`).
/// 同步写入供游戏内 SCS 插件读取的状态快照（`data/overlay_state.json`）。
fn sync_overlay_snapshot(root: &PathBuf, settings: &config::Settings, net: &NetClient) {
    let drivers = net
        .sorted_drivers()
        .into_iter()
        .map(|d| OverlayDriverSnapshot {
            id: d.id,
            name: d.name.clone(),
            distance_m: d.distance_m,
            ping_ms: d.ping_ms.or(net.ping_ms),
        })
        .collect();

    let snapshot = OverlaySnapshot::from_policy(
        net.is_connected(),
        net.server_name.clone(),
        net.connected_endpoint.clone(),
        false,
        false,
        settings.tab_language,
        net.policy,
        drivers,
    );
    overlay_bridge::write_snapshot(root, &snapshot);
}

/// Entry point for the pure-std minimal launcher.
/// 纯标准库极简启动器主循环：仅提供 Launcher 与 Exit，并支持首次自动引导填写 ETS2 路径。
pub fn run() {
    let root = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let mut settings = config::load(&root);
    config::save(&root, &settings);

    let mut net = NetClient::default();
    sync_overlay_snapshot(&root, &settings, &net);

    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Open Euro Truck Multiplayer Client (pure Rust std)\n\
             Usage: oetm-client [--launch] [--help]\n\
             \n\
             Config file: config/client.ini\n\
             Overlay state: data/overlay_state.json\n\
             SCS plugin: oetm_plugin.dll -> <ETS2>/bin/win_x64/plugins/"
        );
        return;
    }

    if args.iter().any(|a| a == "--launch") {
        match launcher::launch_ets2(&settings.game_dir) {
            Ok(msg) => println!("{}", msg),
            Err(err) => eprintln!("{}", err),
        }
        net.disconnect();
        return;
    }

    let mod_count = launcher::count_local_mods();
    let plugin_ready = root.join("oetm_plugin.dll").is_file();
    println!("=============================================================");
    println!("  OPEN EURO TRUCK MULTIPLAYER (Pure Rust std · Zero Deps)");
    println!("  21:9 Banner Slot · Official SCS Telemetry SDK ABI");
    println!("  Policy: Mods Forbidden · Mod Manager Hidden · SCS Convoy Off");
    println!(
        "  SCS Plugin DLL: {}",
        if plugin_ready {
            "Ready (auto-installs on launch)"
        } else {
            "Place oetm_plugin.dll beside oetm-client.exe"
        }
    );
    if mod_count > 0 {
        println!("  Warning: {} local mod file(s) found in Documents/mod", mod_count);
    }
    println!("=============================================================");
    println!("  [1] Launcher");
    println!("  [2] Exit");
    println!("-------------------------------------------------------------");

    let mut line = String::new();
    loop {
        print!("Select (1=Launcher, 2=Exit): ");
        let _ = io::stdout().flush();
        line.clear();
        // Blocking stdin read = 0.0% CPU while waiting for user input.
        // 阻塞等待标准输入，空闲 CPU 占用为 0.0%。
        match io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => match line.trim().to_ascii_lowercase().as_str() {
                "1" | "launcher" | "launch" => {
                    if settings.game_dir.trim().is_empty() {
                        print!("Enter ETS2 directory path: ");
                        let _ = io::stdout().flush();
                        let mut dir_input = String::new();
                        if io::stdin().read_line(&mut dir_input).is_ok() {
                            let cleaned = dir_input.trim().trim_matches('"').to_string();
                            if !cleaned.is_empty() {
                                settings.game_dir = cleaned;
                                config::save(&root, &settings);
                            }
                        }
                    }
                    sync_overlay_snapshot(&root, &settings, &net);
                    match launcher::launch_ets2(&settings.game_dir) {
                        Ok(msg) => {
                            println!("{}", msg);
                            break;
                        }
                        Err(err) => {
                            eprintln!("{}", err);
                            println!("Edit config/client.ini to update game_dir, then retry.");
                        }
                    }
                }
                "2" | "exit" | "quit" | "q" => break,
                _ => println!("Please enter 1 (Launcher) or 2 (Exit)."),
            },
        }
    }

    net.disconnect();
}
