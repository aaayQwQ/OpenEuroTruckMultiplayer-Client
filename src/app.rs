// Open Euro Truck Multiplayer - Desktop Launcher & In-Game TAB Overlay
// 开放欧洲卡车联机 - 桌面启动器与游戏内 TAB 覆盖面板
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use eframe::egui;
use std::{path::PathBuf, time::Duration};

use crate::{
    config::{self, ServerEntry, Settings},
    i18n::{tab_strings, TabLanguage},
    launcher,
    network::NetClient,
    overlay_bridge::{self, OverlayDriverSnapshot, OverlaySnapshot},
    protocol::parse_host_port,
};

/// Launcher pages (all navigation buttons are in English as specified).
/// 启动器页面索引（按要求启动器所有按钮均使用英文）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Servers,
    Settings,
    Session,
}

/// Active sub-tab inside the in-game TAB overlay.
/// 游戏内 TAB 面板内部的子标签页（附近司机 / 服务器列表）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum OverlayTab {
    Drivers,
    Servers,
}

/// Main desktop application state.
/// 客户端主应用状态。
struct ClientApp {
    settings: Settings,
    root: PathBuf,
    page: Page,
    overlay_tab: OverlayTab,
    selected: usize,
    name_edit: String,
    host_edit: String,
    port_edit: String,
    direct_addr_edit: String,
    overlay_addr_edit: String,
    game_dir_edit: String,
    chat_input: String,
    detected_mods: usize,
    net: NetClient,
    tab_visible: bool,
    chat_visible: bool,
    /// Dirty flag so we only write `overlay_state.json` when state actually changes.
    /// 脏标记：仅在状态实际变化时才写入游戏内桥接快照，降低 CPU 与磁盘占用。
    overlay_dirty: bool,
}

impl ClientApp {
    fn new() -> Self {
        let root = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let settings = config::load(&root);
        let game_dir_edit = settings.game_dir.clone();
        let detected_mods = launcher::count_local_mods();

        Self {
            settings,
            root,
            page: Page::Overview,
            overlay_tab: OverlayTab::Drivers,
            selected: 0,
            name_edit: String::new(),
            host_edit: "127.0.0.1".into(),
            port_edit: "27015".into(),
            direct_addr_edit: "127.0.0.1:27015".into(),
            overlay_addr_edit: "127.0.0.1:27015".into(),
            game_dir_edit,
            chat_input: String::new(),
            detected_mods,
            net: NetClient::default(),
            tab_visible: false,
            chat_visible: false,
            overlay_dirty: true,
        }
    }

    fn save_settings(&self) {
        config::save(&self.root, &self.settings);
    }

    fn sync_overlay_bridge(&mut self) {
        if !self.overlay_dirty {
            return;
        }
        self.overlay_dirty = false;
        let drivers = self
            .net
            .sorted_drivers()
            .into_iter()
            .map(|d| OverlayDriverSnapshot {
                id: d.id,
                name: d.name.clone(),
                distance_m: d.distance_m,
                ping_ms: d.ping_ms.or(self.net.ping_ms),
            })
            .collect();
        let snapshot = OverlaySnapshot::from_policy(
            self.net.is_connected(),
            self.net.server_name.clone(),
            self.net.connected_endpoint.clone(),
            self.tab_visible,
            self.chat_visible,
            self.settings.tab_language,
            self.net.policy,
            drivers,
        );
        overlay_bridge::write_snapshot(&self.root, &snapshot);
    }

    fn connect_entry(&mut self, entry: ServerEntry) {
        if self
            .net
            .connect(&entry.name, &entry.host, entry.port, &self.settings.nickname)
        {
            self.page = Page::Session;
            self.tab_visible = true;
            self.overlay_tab = OverlayTab::Drivers;
            self.overlay_dirty = true;
        }
    }

    fn connect_selected(&mut self) {
        if self.selected >= self.settings.servers.len() {
            return;
        }
        let entry = self.settings.servers[self.selected].clone();
        self.connect_entry(entry);
    }

    fn connect_direct_from(&mut self, addr_text: &str) {
        let Some((host, port)) = parse_host_port(addr_text) else {
            self.net.status = "Invalid format. Use IP:PORT (e.g. 127.0.0.1:27015)".into();
            return;
        };
        let label = format!("{}:{}", host, port);
        self.connect_entry(ServerEntry {
            name: label,
            host,
            port,
        });
    }

    fn launch_game(&mut self) {
        self.settings.game_dir = self.game_dir_edit.trim().to_string();
        self.save_settings();
        self.detected_mods = launcher::count_local_mods();
        match launcher::launch_ets2(&self.settings.game_dir) {
            Ok(msg) => self.net.status = msg,
            Err(err) => self.net.status = err,
        }
        self.overlay_dirty = true;
    }

    /// Render the multi-language in-game TAB overlay preview (EN / 中文).
    /// Supports both Nearby Drivers AND In-Game Server Selection / Switching.
    /// 渲染支持中英文切换的游戏内 TAB 面板，包含附近司机与游戏内服务器选择/切换。
    fn draw_tab_window(&mut self, ctx: &egui::Context) {
        let strings = tab_strings(self.settings.tab_language);
        let ping_display = self
            .net
            .ping_ms
            .map(|p| format!("{} ms", p))
            .unwrap_or_else(|| "--".into());

        let saved_servers = self.settings.servers.clone();
        let active_endpoint = self.net.connected_endpoint.clone();
        let mut pending_switch: Option<ServerEntry> = None;
        let mut pending_direct: Option<String> = None;

        egui::Window::new(strings.window_title)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {}",
                        strings.server_label, self.net.server_name
                    ));
                    ui.separator();
                    ui.label(format!("{}: {}", strings.nearby_count, self.net.drivers.len()));
                    ui.separator();
                    ui.label(format!("{}: {}", strings.col_ping, ping_display));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(format!(
                                "{}: {}",
                                strings.language_label,
                                self.settings.tab_language.label()
                            ))
                            .clicked()
                        {
                            self.settings.tab_language = self.settings.tab_language.toggle();
                            self.save_settings();
                            self.overlay_dirty = true;
                        }
                    });
                });

                ui.separator();

                // Policy bar: Mod Manager hidden & mods forbidden; SCS Convoy greyed out.
                // 策略栏：MOD 管理器已隐藏且线上禁 MOD；内置联运按钮置灰禁用。
                ui.horizontal(|ui| {
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 175, 70),
                        strings.mods_forbidden_badge,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled(false, egui::Button::new(strings.convoy_disabled_btn));
                    });
                });

                ui.separator();

                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            self.overlay_tab == OverlayTab::Drivers,
                            strings.tab_drivers,
                        )
                        .clicked()
                    {
                        self.overlay_tab = OverlayTab::Drivers;
                    }
                    if ui
                        .selectable_label(
                            self.overlay_tab == OverlayTab::Servers,
                            strings.tab_servers,
                        )
                        .clicked()
                    {
                        self.overlay_tab = OverlayTab::Servers;
                    }
                });

                ui.add_space(6.0);

                match self.overlay_tab {
                    OverlayTab::Drivers => {
                        let drivers = self.net.sorted_drivers();
                        if drivers.is_empty() {
                            ui.label(strings.empty_list);
                        } else {
                            egui::Grid::new("nearby_drivers_grid")
                                .num_columns(4)
                                .striped(true)
                                .min_col_width(68.0)
                                .show(ui, |ui| {
                                    ui.strong(strings.col_id);
                                    ui.strong(strings.col_driver);
                                    ui.strong(strings.col_distance);
                                    ui.strong(strings.col_ping);
                                    ui.end_row();

                                    for driver in drivers {
                                        ui.label(format!("#{}", driver.id));
                                        ui.label(&driver.name);
                                        let dist = driver
                                            .distance_m
                                            .map(|m| format!("{:.0} m", m))
                                            .unwrap_or_else(|| "--".into());
                                        ui.label(dist);
                                        let dping = driver
                                            .ping_ms
                                            .map(|p| format!("{} ms", p))
                                            .unwrap_or_else(|| ping_display.clone());
                                        ui.label(dping);
                                        ui.end_row();
                                    }
                                });
                        }
                    }
                    OverlayTab::Servers => {
                        if saved_servers.is_empty() {
                            ui.label(strings.empty_servers);
                        } else {
                            egui::ScrollArea::vertical()
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for server in &saved_servers {
                                        let ep = format!("{}:{}", server.host, server.port);
                                        let is_current = active_endpoint.as_deref() == Some(ep.as_str());
                                        ui.horizontal(|ui| {
                                            ui.label(format!("{} ({})", server.name, ep));
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if is_current {
                                                        ui.add_enabled(
                                                            false,
                                                            egui::Button::new(strings.current_badge),
                                                        );
                                                    } else if ui.button(strings.switch_btn).clicked()
                                                    {
                                                        pending_switch = Some(server.clone());
                                                    }
                                                },
                                            );
                                        });
                                    }
                                });
                        }

                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(strings.direct_label);
                            ui.text_edit_singleline(&mut self.overlay_addr_edit);
                            if ui.button(strings.connect_btn).clicked() {
                                pending_direct = Some(self.overlay_addr_edit.clone());
                            }
                        });
                    }
                }

                ui.separator();
                ui.small(strings.footer_hint);
            });

        if let Some(entry) = pending_switch {
            self.connect_entry(entry);
        } else if let Some(addr) = pending_direct {
            self.connect_direct_from(&addr);
        }
    }
}

impl eframe::App for ClientApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Only poll network when an active TCP session exists.
        // 仅在已连接状态下轮询网络，空闲启动器保持 0 轮询低功耗。
        if self.net.is_connected() {
            let disconnected = self.net.poll();
            if disconnected {
                self.tab_visible = false;
                self.chat_visible = false;
            }
            self.overlay_dirty = true;
        }

        // TAB is an edge-triggered global toggle for the overlay state.
        // TAB 键为覆盖面板的边沿触发开关，按住不会反复切换。
        if self.page == Page::Session && ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            self.tab_visible = !self.tab_visible;
            if !self.tab_visible {
                self.chat_visible = false;
            }
            self.overlay_dirty = true;
        }

        // Y toggles chat when connected.
        // 连接后按 Y 键打开或关闭聊天窗口。
        if self.page == Page::Session
            && self.net.is_connected()
            && ctx.input(|i| i.key_pressed(egui::Key::Y))
        {
            self.chat_visible = !self.chat_visible;
            self.overlay_dirty = true;
        }

        self.sync_overlay_bridge();

        // NOTE: Mod Manager entry is intentionally omitted/hidden in OETM online client.
        // 注意：按要求 OETM 联机客户端完全隐藏/关闭 MOD 管理器入口。
        egui::SidePanel::left("navigation")
            .resizable(false)
            .default_width(205.0)
            .show(ctx, |ui| {
                ui.add_space(18.0);
                ui.heading("OETM");
                ui.label("OPEN EURO TRUCK MULTIPLAYER");
                ui.add_space(24.0);

                for (page, label) in [
                    (Page::Overview, "Overview"),
                    (Page::Servers, "Servers"),
                    (Page::Settings, "Settings"),
                    (Page::Session, "Session"),
                ] {
                    if ui.selectable_label(self.page == page, label).clicked() {
                        self.page = page;
                    }
                }

                ui.add_space(12.0);
                // SCS Convoy built-in multiplayer is visibly greyed out & disabled.
                // 游戏内自带的联运功能（SCS Convoy）置灰禁用。
                ui.add_enabled(false, egui::Button::new("SCS Convoy (Disabled)"));

                ui.add_space(20.0);
                if ui.button("Launch ETS2").clicked() {
                    self.launch_game();
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.small("GNU GPL-3.0-or-later");
                    ui.small("Low-CPU Event Mode");
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(match self.page {
                Page::Overview => "Welcome back",
                Page::Servers => "Servers",
                Page::Settings => "Settings",
                Page::Session => "Multiplayer Session",
            });
            ui.separator();

            match self.page {
                Page::Overview => {
                    ui.add_space(14.0);
                    ui.heading("OPEN ROAD. REAL DRIVERS.");
                    ui.label(
                        "Community multiplayer client for Euro Truck Simulator 2 inspired by TruckersMP.",
                    );
                    ui.add_space(10.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 175, 70),
                        "Online Policy: Mods are forbidden (Mod Manager hidden) · SCS Convoy disabled.",
                    );
                    if self.detected_mods > 0 {
                        ui.small(format!(
                            "Warning: {} mod file(s) found in Documents/Euro Truck Simulator 2/mod. Do not enable them online.",
                            self.detected_mods
                        ));
                    }
                    ui.add_space(14.0);
                    ui.label(format!("Saved servers: {}", self.settings.servers.len()));
                    ui.label(format!("Status: {}", self.net.status));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label("Direct IP:Port");
                        ui.text_edit_singleline(&mut self.direct_addr_edit);
                        if ui.button("Connect").clicked() {
                            let addr = self.direct_addr_edit.clone();
                            self.connect_direct_from(&addr);
                        }
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Browse Servers").clicked() {
                            self.page = Page::Servers;
                        }
                        if ui.button("Open Settings").clicked() {
                            self.page = Page::Settings;
                        }
                        if ui.button("Launch ETS2").clicked() {
                            self.launch_game();
                        }
                        ui.add_enabled(false, egui::Button::new("SCS Convoy"));
                    });
                }
                Page::Servers => {
                    ui.label("Connect directly using custom IP:PORT or manage your saved server list.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Direct IP:Port");
                        ui.text_edit_singleline(&mut self.direct_addr_edit);
                        if ui.button("Connect").clicked() {
                            let addr = self.direct_addr_edit.clone();
                            self.connect_direct_from(&addr);
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut self.name_edit);
                        ui.label("IP / Host");
                        ui.text_edit_singleline(&mut self.host_edit);
                        ui.label("Port");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.port_edit).desired_width(68.0),
                        );
                        if ui.button("Add Server").clicked() {
                            if let Ok(port) = self.port_edit.trim().parse::<u16>() {
                                let host = self.host_edit.trim();
                                if port > 0 && !host.is_empty() {
                                    let name = if self.name_edit.trim().is_empty() {
                                        host.to_string()
                                    } else {
                                        self.name_edit.trim().to_string()
                                    };
                                    self.settings.servers.push(ServerEntry {
                                        name,
                                        host: host.to_string(),
                                        port,
                                    });
                                    self.name_edit.clear();
                                    self.save_settings();
                                }
                            }
                        }
                    });
                    ui.add_space(12.0);

                    let servers = self.settings.servers.clone();
                    let mut remove_index = None;
                    for (i, server) in servers.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.selectable_value(
                                &mut self.selected,
                                i,
                                format!("{}  ({}:{})", server.name, server.host, server.port),
                            );
                            if ui.button("Connect").clicked() {
                                self.selected = i;
                                self.connect_selected();
                            }
                            if ui.button("Remove").clicked() {
                                remove_index = Some(i);
                            }
                        });
                    }
                    if let Some(index) = remove_index {
                        self.settings.servers.remove(index);
                        self.selected =
                            self.selected.min(self.settings.servers.len().saturating_sub(1));
                        self.save_settings();
                    }
                }
                Page::Settings => {
                    ui.horizontal(|ui| {
                        ui.label("Nickname");
                        ui.text_edit_singleline(&mut self.settings.nickname);
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("ETS2 Directory");
                        ui.text_edit_singleline(&mut self.game_dir_edit);
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("TAB Language");
                        if ui
                            .selectable_label(
                                self.settings.tab_language == TabLanguage::En,
                                "English",
                            )
                            .clicked()
                        {
                            self.settings.tab_language = TabLanguage::En;
                            self.save_settings();
                            self.overlay_dirty = true;
                        }
                        if ui
                            .selectable_label(
                                self.settings.tab_language == TabLanguage::Zh,
                                "Chinese (中文)",
                            )
                            .clicked()
                        {
                            self.settings.tab_language = TabLanguage::Zh;
                            self.save_settings();
                            self.overlay_dirty = true;
                        }
                    });
                    ui.add_space(10.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 175, 70),
                        "Online Restrictions: Mod Manager is hidden & mods are forbidden online. SCS Convoy is disabled.",
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save Settings").clicked() {
                            self.settings.game_dir = self.game_dir_edit.trim().to_string();
                            self.save_settings();
                            self.detected_mods = launcher::count_local_mods();
                            self.net.status = "Settings saved".into();
                        }
                        if ui.button("Launch ETS2").clicked() {
                            self.launch_game();
                        }
                        ui.add_enabled(false, egui::Button::new("SCS Convoy"));
                    });
                    ui.add_space(8.0);
                    let dir_ok = launcher::find_ets2_executable(&self.game_dir_edit).is_some();
                    ui.label(if dir_ok {
                        "ETS2 executable detected."
                    } else {
                        "ETS2 executable not found yet."
                    });
                    ui.small("Configuration is stored beside the executable in config/client.json.");
                }
                Page::Session => {
                    ui.label(&self.net.status);
                    let ping_text = self
                        .net
                        .ping_ms
                        .map(|p| format!("{} ms", p))
                        .unwrap_or_else(|| "--".into());
                    ui.label(format!(
                        "Nearby drivers: {} · Ping: {}",
                        self.net.drivers.len(),
                        ping_text
                    ));
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 175, 70),
                        "Mod Manager: Hidden (Mods Forbidden Online) · Bridge snapshot: data/overlay_state.json",
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Disconnect").clicked() {
                            self.net.disconnect();
                            self.tab_visible = false;
                            self.chat_visible = false;
                            self.overlay_dirty = true;
                            self.page = Page::Servers;
                        }
                        if ui.button("Refresh List").clicked() {
                            self.net.send_line("LIST");
                        }
                        if ui.button("Toggle TAB").clicked() {
                            self.tab_visible = !self.tab_visible;
                            self.overlay_dirty = true;
                        }
                        if ui.button("Server List").clicked() {
                            self.tab_visible = true;
                            self.overlay_tab = OverlayTab::Servers;
                            self.overlay_dirty = true;
                        }
                        if ui.button("Toggle Chat").clicked() {
                            self.chat_visible = !self.chat_visible;
                            self.overlay_dirty = true;
                        }
                        ui.add_enabled(false, egui::Button::new("SCS Convoy"));
                    });

                    if self.tab_visible {
                        self.draw_tab_window(ctx);
                    }

                    if self.chat_visible {
                        egui::Window::new("Chat · Y").show(ctx, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(240.0)
                                .show(ui, |ui| {
                                    for line in &self.net.chat {
                                        ui.label(line);
                                    }
                                });
                            ui.horizontal(|ui| {
                                let response = ui.text_edit_singleline(&mut self.chat_input);
                                let pressed_enter = response.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                if pressed_enter || ui.button("Send").clicked() {
                                    let msg = self.chat_input.trim().to_string();
                                    if !msg.is_empty() {
                                        self.net.send_chat(&msg);
                                        self.chat_input.clear();
                                    }
                                }
                            });
                        });
                    }
                }
            }
        });

        // ULTRA-LOW CPU MODE / 超低 CPU 占用模式:
        // - Idle launcher (disconnected): do NOT schedule periodic repaints at all.
        //   egui sleeps at ~0.0% CPU until an actual mouse/keyboard/window event arrives.
        // - Connected session: low-frequency 250ms poll (4 Hz) instead of 10 Hz / busy loop,
        //   keeping CPU usage far below 1% on modern CPUs (e.g. i9-12900KF).
        // - 未连接（启动器空闲）：完全不触发定时重绘，仅响应键鼠/窗口事件，CPU 接近 0%。
        // - 已连接会话：使用 250ms 低频轮询（4 Hz），大幅降低 CPU 与 GPU 唤醒次数。
        if self.net.is_connected() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

/// Launch the native OETM client window.
/// 启动 OETM 桌面客户端主窗口。
pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([800.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Open Euro Truck Multiplayer",
        options,
        Box::new(|_cc| Ok(Box::new(ClientApp::new()))),
    )
}
