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

/// Main desktop application state.
/// 客户端主应用状态。
struct ClientApp {
    settings: Settings,
    root: PathBuf,
    page: Page,
    selected: usize,
    name_edit: String,
    host_edit: String,
    port_edit: String,
    direct_addr_edit: String,
    game_dir_edit: String,
    chat_input: String,
    net: NetClient,
    tab_visible: bool,
    chat_visible: bool,
}

impl ClientApp {
    fn new() -> Self {
        let root = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let settings = config::load(&root);
        let game_dir_edit = settings.game_dir.clone();

        Self {
            settings,
            root,
            page: Page::Overview,
            selected: 0,
            name_edit: String::new(),
            host_edit: "127.0.0.1".into(),
            port_edit: "27015".into(),
            direct_addr_edit: "127.0.0.1:27015".into(),
            game_dir_edit,
            chat_input: String::new(),
            net: NetClient::default(),
            tab_visible: false,
            chat_visible: false,
        }
    }

    fn save_settings(&self) {
        config::save(&self.root, &self.settings);
    }

    fn connect_selected(&mut self) {
        if self.selected >= self.settings.servers.len() {
            return;
        }
        let entry = self.settings.servers[self.selected].clone();
        if self
            .net
            .connect(&entry.name, &entry.host, entry.port, &self.settings.nickname)
        {
            self.page = Page::Session;
            self.tab_visible = true;
        }
    }

    fn connect_direct(&mut self) {
        let Some((host, port)) = parse_host_port(&self.direct_addr_edit) else {
            self.net.status = "Invalid format. Use IP:PORT (e.g. 127.0.0.1:27015)".into();
            return;
        };
        let label = format!("{}:{}", host, port);
        if self
            .net
            .connect(&label, &host, port, &self.settings.nickname)
        {
            self.page = Page::Session;
            self.tab_visible = true;
        }
    }

    fn launch_game(&mut self) {
        self.settings.game_dir = self.game_dir_edit.trim().to_string();
        self.save_settings();
        match launcher::launch_ets2(&self.settings.game_dir) {
            Ok(msg) => self.net.status = msg,
            Err(err) => self.net.status = err,
        }
    }

    /// Render the multi-language in-game TAB nearby-drivers window (EN / 中文).
    /// 渲染支持中英文切换的游戏内 TAB 附近司机面板。
    fn draw_tab_window(&mut self, ctx: &egui::Context) {
        let strings = tab_strings(self.settings.tab_language);
        let drivers = self.net.sorted_drivers();
        let ping_display = self
            .net
            .ping_ms
            .map(|p| format!("{} ms", p))
            .unwrap_or_else(|| "--".into());

        egui::Window::new(strings.window_title)
            .collapsible(false)
            .resizable(true)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {}",
                        strings.server_label, self.net.server_name
                    ));
                    ui.separator();
                    ui.label(format!("{}: {}", strings.nearby_count, drivers.len()));
                    ui.separator();
                    ui.label(format!("{}: {}", strings.col_ping, ping_display));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Language toggle inside the TAB overlay (EN / 中文).
                        // TAB 面板内置语言切换（英文 / 中文）。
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
                        }
                    });
                });

                ui.separator();

                if drivers.is_empty() {
                    ui.label(strings.empty_list);
                } else {
                    egui::Grid::new("nearby_drivers_grid")
                        .num_columns(4)
                        .striped(true)
                        .min_col_width(60.0)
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

                ui.separator();
                ui.small(strings.footer_hint);
            });
    }
}

impl eframe::App for ClientApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.net.poll() {
            self.tab_visible = false;
            self.chat_visible = false;
        }

        // TAB is an edge-triggered global toggle for the nearby drivers overlay.
        // TAB 键为附近司机覆盖面板的边沿触发开关，按住不会反复闪烁。
        if self.page == Page::Session
            && self.net.is_connected()
            && ctx.input(|i| i.key_pressed(egui::Key::Tab))
        {
            self.tab_visible = !self.tab_visible;
            if !self.tab_visible {
                self.chat_visible = false;
            }
        }

        // Y toggles the in-game chat window.
        // Y 键用于打开或关闭聊天窗口。
        if self.page == Page::Session
            && self.net.is_connected()
            && ctx.input(|i| i.key_pressed(egui::Key::Y))
        {
            self.chat_visible = !self.chat_visible;
        }

        egui::SidePanel::left("navigation")
            .resizable(false)
            .default_width(200.0)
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

                ui.add_space(24.0);
                if ui.button("Launch ETS2").clicked() {
                    self.launch_game();
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.small("GNU GPL-3.0-or-later");
                    ui.small("Open Euro Truck Multiplayer");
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
                    ui.add_space(16.0);
                    ui.heading("OPEN ROAD. REAL DRIVERS.");
                    ui.label(
                        "Community multiplayer client for Euro Truck Simulator 2 inspired by TruckersMP.",
                    );
                    ui.add_space(16.0);
                    ui.label(format!("Saved servers: {}", self.settings.servers.len()));
                    ui.label(format!("Status: {}", self.net.status));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label("Direct IP:Port");
                        ui.text_edit_singleline(&mut self.direct_addr_edit);
                        if ui.button("Connect").clicked() {
                            self.connect_direct();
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
                    });
                }
                Page::Servers => {
                    ui.label("Connect directly using custom IP:PORT or manage your saved server list.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Direct IP:Port");
                        ui.text_edit_singleline(&mut self.direct_addr_edit);
                        if ui.button("Connect").clicked() {
                            self.connect_direct();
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
                        }
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save Settings").clicked() {
                            self.settings.game_dir = self.game_dir_edit.trim().to_string();
                            self.save_settings();
                            self.net.status = "Settings saved".into();
                        }
                        if ui.button("Launch ETS2").clicked() {
                            self.launch_game();
                        }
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
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Disconnect").clicked() {
                            self.net.disconnect();
                            self.tab_visible = false;
                            self.chat_visible = false;
                            self.page = Page::Servers;
                        }
                        if ui.button("Refresh List").clicked() {
                            self.net.send_line("LIST");
                        }
                        if ui.button("Toggle TAB").clicked() {
                            self.tab_visible = !self.tab_visible;
                        }
                        if ui.button("Toggle Chat").clicked() {
                            self.chat_visible = !self.chat_visible;
                        }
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

        // Poll quickly while connected, sleep longer when idle.
        // 连接状态下高频轮询网络，空闲时降低刷新频率以节省资源。
        let interval = if self.net.is_connected() {
            Duration::from_millis(100)
        } else {
            Duration::from_secs(1)
        };
        ctx.request_repaint_after(interval);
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
