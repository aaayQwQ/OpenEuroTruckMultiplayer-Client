//! Open Euro Truck Multiplayer desktop client.
//! OETM 桌面客户端：服务器管理、TCP 聊天、玩家列表与 ETS2 启动入口。

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

#[derive(Clone, Serialize, Deserialize)]
struct ServerEntry { name: String, host: String, port: u16 }

#[derive(Serialize, Deserialize, Default)]
struct Settings { nickname: String, game_dir: String, servers: Vec<ServerEntry> }

struct ClientApp {
    settings: Settings,
    root: PathBuf,
    page: usize,
    selected: usize,
    name_edit: String,
    host_edit: String,
    port_edit: String,
    chat_input: String,
    chat: Vec<String>,
    players: Vec<String>,
    stream: Option<TcpStream>,
    rx: Vec<u8>,
    status: String,
    tab_visible: bool,
    chat_visible: bool,
    last_ping: Instant,
    ping: String,
    game_dir_edit: String,
}

impl ClientApp {
    fn new() -> Self {
        let root = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
        let config = root.join("config/client.json");
        let settings = fs::read_to_string(config).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| Settings {
            nickname: "Driver".into(), game_dir: String::new(), servers: Vec::new()
        });
        let settings = Settings { nickname: if settings.nickname.trim().is_empty() { "Driver".into() } else { settings.nickname }, ..settings };
        let game_dir_edit = settings.game_dir.clone();
        Self { settings, root, page: 0, selected: 0, name_edit: String::new(), host_edit: "127.0.0.1".into(),
            port_edit: "27015".into(), chat_input: String::new(), chat: Vec::new(), players: Vec::new(),
            stream: None, rx: Vec::new(), status: "Ready".into(), tab_visible: false, chat_visible: false,
            last_ping: Instant::now(), ping: "--".into(), game_dir_edit }
    }

    fn save_settings(&self) {
        let dir = self.root.join("config");
        let _ = fs::create_dir_all(&dir);
        if let Ok(data) = serde_json::to_vec_pretty(&self.settings) { let _ = fs::write(dir.join("client.json"), data); }
    }

    fn send(&mut self, line: &str) {
        if let Some(stream) = self.stream.as_mut() {
            if stream.write_all(line.as_bytes()).and_then(|_| stream.write_all(b"\n")).is_err() {
                self.status = "Network write failed".into();
                self.stream = None;
            }
        }
    }

    fn connect(&mut self) {
        if self.selected >= self.settings.servers.len() { return; }
        let entry = self.settings.servers[self.selected].clone();
        let address = format!("{}:{}", entry.host, entry.port);
        let resolved = match address.to_socket_addrs() { Ok(mut a) => a.next(), Err(_) => None };
        let Some(address) = resolved else { self.status = "Invalid server address".into(); return; };
        match TcpStream::connect_timeout(&address, Duration::from_secs(5)) {
            Ok(mut stream) => {
                let _ = stream.set_nonblocking(true);
                let nickname: String = self.settings.nickname.chars().filter(|c| *c != '\t' && *c != '\n' && *c != '\r').take(32).collect();
                if stream.write_all(format!("HELLO\t1\t{}\n", nickname).as_bytes()).is_ok() {
                    self.stream = Some(stream);
                    self.rx.clear();
                    self.players.clear();
                    self.status = format!("Connected to {} · waiting for handshake", entry.name);
                    self.page = 3;
                } else { self.status = "Handshake write failed".into(); }
            }
            Err(e) => self.status = format!("Connection failed: {}", e),
        }
    }

    fn poll_network(&mut self) {
        let mut incoming = [0u8; 8192];
        let mut disconnected = false;
        if let Some(stream) = self.stream.as_mut() {
            loop {
                match stream.read(&mut incoming) {
                    Ok(0) => { disconnected = true; break; }
                    Ok(n) => { self.rx.extend_from_slice(&incoming[..n]); if n < incoming.len() { break; } }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => { disconnected = true; break; }
                }
            }
        }
        let mut lines = Vec::new();
        while let Some(pos) = self.rx.iter().position(|b| *b == b'\n') {
            let mut line = self.rx.drain(..=pos).collect::<Vec<_>>();
            line.pop();
            if line.last() == Some(&b'\r') { line.pop(); }
            if let Ok(text) = String::from_utf8(line) { lines.push(text); }
        }
        if self.rx.len() > 4096 { disconnected = true; }
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.first().copied().unwrap_or("") {
                "WELCOME" => self.status = format!("Connected · player #{}", fields.get(2).unwrap_or(&"?")),
                "PLAYERS_BEGIN" => self.players.clear(),
                "PLAYER" if fields.len() >= 3 => self.players.push(format!("{} · {}", fields[2], fields[1])),
                "JOIN" if fields.len() >= 3 => { self.players.push(format!("{} · {}", fields[2], fields[1])); self.chat.push(format!("* {} joined", fields[2])); }
                "LEAVE" => { self.chat.push("* A player left".into()); }
                "CHAT" if fields.len() >= 4 => self.chat.push(format!("{}: {}", fields[2], fields[3..].join("\t"))),
                "PONG" => self.ping = "measured".into(),
                "ERROR" => self.chat.push(format!("Server error: {}", fields.get(1).unwrap_or(&"unknown"))),
                _ => {}
            }
        }
        if disconnected {
            self.stream = None;
            self.status = "Disconnected".into();
            self.players.clear();
            self.tab_visible = false;
        }
        if self.stream.is_some() && self.last_ping.elapsed() >= Duration::from_secs(5) {
            self.send(&format!("PING\t{}", self.last_ping.elapsed().as_millis()));
            self.last_ping = Instant::now();
        }
    }

    fn launch_game(&mut self) {
        let dir = PathBuf::from(self.settings.game_dir.trim());
        let candidates = ["bin/win_x64/eurotrucks2.exe", "eurotrucks2.exe"];
        let exe = candidates.iter().map(|p| dir.join(p)).find(|p| p.is_file());
        if let Some(exe) = exe {
            match Command::new(exe).current_dir(&dir).spawn() {
                Ok(_) => self.status = "ETS2 launched".into(),
                Err(e) => self.status = format!("Launch failed: {}", e),
            }
        } else { self.status = "ETS2 executable not found in selected directory".into(); }
    }
}

impl eframe::App for ClientApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_network();
        // TAB is an edge-triggered global OETM UI toggle; holding it never repeats.
        // TAB 是 OETM 游戏内界面的总开关，按键边沿触发，按住不会反复切换。
        if self.page == 3 && self.stream.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            self.tab_visible = !self.tab_visible;
            if !self.tab_visible {
                self.chat_visible = false;
            }
        }
        // Y opens/closes chat. ESC is deliberately not the UI visibility toggle.
        if self.page == 3 && ctx.input(|i| i.key_pressed(egui::Key::Y)) {
            self.chat_visible = !self.chat_visible;
            if self.chat_visible {
                self.tab_visible = true;
            }
        }

        egui::SidePanel::left("navigation").resizable(false).default_width(190.0).show(ctx, |ui| {
            ui.add_space(18.0);
            ui.heading("OETM");
            ui.label("OPEN EURO TRUCK MULTIPLAYER");
            ui.add_space(24.0);
            for (index, label) in ["Overview", "Servers", "Settings", "Session"].iter().enumerate() {
                if ui.selectable_label(self.page == index, *label).clicked() { self.page = index; }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.small("COMMUNITY · SELF-HOSTED");
                ui.small("Open Euro Truck Multiplayer");
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(match self.page { 0 => "Welcome back", 1 => "Community servers", 2 => "Settings", _ => "Multiplayer session" });
            ui.separator();
            match self.page {
                0 => {
                    ui.add_space(24.0);
                    ui.heading("OPEN ROAD. REAL DRIVERS.");
                    ui.label("A community-built multiplayer foundation for Euro Truck Simulator 2.");
                    ui.add_space(18.0);
                    ui.label(format!("Saved servers: {}", self.settings.servers.len()));
                    ui.label(format!("Status: {}", self.status));
                    if ui.button("Browse servers").clicked() { self.page = 1; }
                }
                1 => {
                    ui.horizontal(|ui| {
                        ui.label("Name"); ui.text_edit_singleline(&mut self.name_edit);
                        ui.label("Host"); ui.text_edit_singleline(&mut self.host_edit);
                        ui.label("Port"); ui.add(egui::TextEdit::singleline(&mut self.port_edit).desired_width(65.0));
                        if ui.button("Add").clicked() {
                            if let Ok(port) = self.port_edit.parse::<u16>() {
                                if port > 0 && !self.host_edit.trim().is_empty() {
                                    self.settings.servers.push(ServerEntry { name: if self.name_edit.trim().is_empty() { self.host_edit.clone() } else { self.name_edit.clone() }, host: self.host_edit.trim().into(), port });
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
                            ui.selectable_value(&mut self.selected, i, format!("{}  {}:{}", server.name, server.host, server.port));
                            if ui.button("Connect").clicked() { self.selected = i; self.connect(); }
                            if ui.button("Remove").clicked() { remove_index = Some(i); }
                        });
                    }
                    if let Some(index) = remove_index {
                        self.settings.servers.remove(index);
                        self.selected = self.selected.min(self.settings.servers.len().saturating_sub(1));
                        self.save_settings();
                    }
                }
                2 => {
                    ui.horizontal(|ui| { ui.label("Nickname"); ui.text_edit_singleline(&mut self.settings.nickname); });
                    ui.horizontal(|ui| { ui.label("ETS2 directory"); ui.text_edit_singleline(&mut self.game_dir_edit); });
                    ui.horizontal(|ui| {
                        if ui.button("Use directory").clicked() { self.settings.game_dir = self.game_dir_edit.clone(); self.save_settings(); }
                        if ui.button("Launch ETS2").clicked() { self.settings.game_dir = self.game_dir_edit.clone(); self.launch_game(); }
                    });
                    ui.label("Configuration is stored beside the executable.");
                }
                _ => {
                    ui.label(&self.status);
                    ui.label(format!("Players: {}", self.players.len()));
                    for player in &self.players { ui.label(player); }
                    ui.horizontal(|ui| {
                        if ui.button("Disconnect").clicked() { self.send("BYE"); self.stream = None; self.page = 1; }
                        if ui.button("Show chat (Y)").clicked() { self.chat_visible = !self.chat_visible; }
                    });
                    if self.tab_visible {
                        egui::Window::new("Nearby players · TAB").collapsible(false).show(ctx, |ui| {
                            for player in &self.players { ui.label(player); }
                            ui.small("Right-click interaction is enabled only while this panel is visible.");
                        });
                    }
                    if self.chat_visible {
                        egui::Window::new("Chat · Y").show(ctx, |ui| {
                            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                                for line in &self.chat { ui.label(line); }
                            });
                            ui.horizontal(|ui| {
                                let response = ui.text_edit_singleline(&mut self.chat_input);
                                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) || ui.button("Send").clicked() {
                                    let msg = self.chat_input.trim().to_string();
                                    if !msg.is_empty() { self.send(&format!("CHAT\t{}", msg)); self.chat_input.clear(); }
                                }
                            });
                        });
                    }
                }
            }
        });
        // Idle launcher sleeps; network sessions retain responsive polling.
        // egui still wakes immediately for user input and window events.
        let interval = if self.stream.is_some() { Duration::from_millis(100) } else { Duration::from_secs(1) };
        ctx.request_repaint_after(interval);
    }
}

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1050.0, 700.0]).with_min_inner_size([780.0, 520.0]), ..Default::default() };
    eframe::run_native("Open Euro Truck Multiplayer", options, Box::new(|_cc| Ok(Box::new(ClientApp::new()))))
}
