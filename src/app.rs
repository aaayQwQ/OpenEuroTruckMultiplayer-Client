// Open Euro Truck Multiplayer - Minimal Launcher (100% Pure Rust std)
// 开放欧洲卡车联机 - 极简启动器（100% 纯 Rust 标准库，零第三方依赖）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// ZERO-DEPENDENCY DESIGN / 零依赖设计:
// - Uses ONLY Rust's official standard library (`std`).
// - No `eframe`, no `egui`, no `serde`, no `serde_json`, no third-party crates.
// - Near 0.0% CPU usage: blocks on stdin events with zero polling loops.
// - Cleanly writes `config/client.ini` and `data/overlay_state.json` for the
//   in-game overlay plugin and launches ETS2 with strict online policy flags.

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
/// 同步写入供游戏内覆盖层读取的状态快照（`data/overlay_state.json`）。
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
/// 纯标准库极简启动器主循环：仅提供 Launcher 与 Exit 操作。
pub fn run() {
    let root = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let settings = config::load(&root);
    // Ensure `config/client.ini` exists beside the executable on first run.
    config::save(&root, &settings);

    let mut net = NetClient::default();
    sync_overlay_snapshot(&root, &settings, &net);

    // Support direct CLI flags (`--launch`, `--help`) for automation & shortcuts.
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Open Euro Truck Multiplayer Client (pure Rust std)\n\
             Usage: oetm-client [--launch] [--help]\n\
             \n\
             Config file: config/client.ini\n\
             Overlay state: data/overlay_state.json"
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
    println!("=============================================================");
    println!("  OPEN EURO TRUCK MULTIPLAYER (Pure Rust std · Zero Deps)");
    println!("  21:9 Banner Slot · SCS Artwork API");
    println!("  Policy: Mods Forbidden · Mod Manager Hidden · SCS Convoy Off");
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
                    sync_overlay_snapshot(&root, &settings, &net);
                    match launcher::launch_ets2(&settings.game_dir) {
                        Ok(msg) => {
                            println!("{}", msg);
                            break;
                        }
                        Err(err) => {
                            eprintln!("{}", err);
                            println!("Edit config/client.ini to set game_dir, then retry.");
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
