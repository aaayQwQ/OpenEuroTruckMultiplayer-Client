// Open Euro Truck Multiplayer - Non-Blocking TCP Network Client
// 开放欧洲卡车联机 - 非阻塞 TCP 网络会话管理模块
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::protocol::{
    parse_server_line, sanitize, DriverInfo, OnlinePolicy, ServerEvent, MAX_LINE_BYTES,
    PROTOCOL_VERSION,
};

/// Active multiplayer connection state inspired by TruckersMP session handling.
/// 参照 TruckersMP 会话架构设计的客户端网络连接状态。
pub struct NetClient {
    stream: Option<TcpStream>,
    rx_buf: Vec<u8>,
    pub local_id: Option<u64>,
    pub local_pos: Option<[f64; 3]>,
    pub server_name: String,
    pub connected_endpoint: Option<String>,
    pub policy: OnlinePolicy,
    pub status: String,
    pub drivers: BTreeMap<u64, DriverInfo>,
    pub chat: Vec<String>,
    pub ping_ms: Option<u32>,
    last_ping_sent: Instant,
    pending_ping_token: Option<String>,
    pending_ping_at: Option<Instant>,
}

impl Default for NetClient {
    fn default() -> Self {
        Self {
            stream: None,
            rx_buf: Vec::new(),
            local_id: None,
            local_pos: None,
            server_name: String::new(),
            connected_endpoint: None,
            policy: OnlinePolicy::default(),
            status: "Ready".into(),
            drivers: BTreeMap::new(),
            chat: Vec::new(),
            ping_ms: None,
            last_ping_sent: Instant::now(),
            pending_ping_token: None,
            pending_ping_at: None,
        }
    }
}

impl NetClient {
    /// Whether the client currently holds an open TCP session.
    /// 判断客户端当前是否保持活跃的 TCP 连接。
    pub fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    /// Connect (or switch) to a custom `host:port` server and send `HELLO` handshake.
    /// 连接（或切换至）自定义 `host:port` 服务器并发送 `HELLO` 握手报文。
    pub fn connect(&mut self, label: &str, host: &str, port: u16, nickname: &str) -> bool {
        if self.stream.is_some() {
            self.disconnect();
        }
        let address = format!("{}:{}", host, port);
        let resolved = address
            .to_socket_addrs()
            .ok()
            .and_then(|mut addrs| addrs.next());
        let Some(socket_addr) = resolved else {
            self.status = format!("Invalid server address: {}", address);
            return false;
        };

        match TcpStream::connect_timeout(&socket_addr, Duration::from_secs(5)) {
            Ok(mut stream) => {
                let _ = stream.set_nonblocking(true);
                let _ = stream.set_nodelay(true);
                let clean_name = sanitize(nickname, 32);
                let final_name = if clean_name.is_empty() {
                    "Driver".to_string()
                } else {
                    clean_name
                };
                let hello = format!("HELLO\t{}\t{}\n", PROTOCOL_VERSION, final_name);
                if stream.write_all(hello.as_bytes()).is_ok() {
                    self.stream = Some(stream);
                    self.rx_buf.clear();
                    self.drivers.clear();
                    self.chat.clear();
                    self.local_id = None;
                    self.ping_ms = None;
                    self.policy = OnlinePolicy::default();
                    self.server_name = label.to_string();
                    self.connected_endpoint = Some(address.clone());
                    self.last_ping_sent = Instant::now();
                    self.pending_ping_token = None;
                    self.pending_ping_at = None;
                    self.status = format!("Connecting to {} ({})...", label, address);
                    true
                } else {
                    self.status = "Handshake write failed".into();
                    false
                }
            }
            Err(err) => {
                self.status = format!("Connection failed: {}", err);
                false
            }
        }
    }

    /// Gracefully disconnect from the current server.
    /// 主动断开当前服务器连接。
    pub fn disconnect(&mut self) {
        if self.stream.is_some() {
            self.send_line("BYE");
        }
        self.stream = None;
        self.rx_buf.clear();
        self.drivers.clear();
        self.local_id = None;
        self.connected_endpoint = None;
        self.ping_ms = None;
        self.pending_ping_token = None;
        self.pending_ping_at = None;
        self.status = "Disconnected".into();
    }

    /// Send a raw tab-delimited line terminated with `\n`.
    /// 发送一行以 `\n` 结尾的制表符分隔协议指令。
    pub fn send_line(&mut self, line: &str) {
        if let Some(stream) = self.stream.as_mut() {
            if stream
                .write_all(line.as_bytes())
                .and_then(|_| stream.write_all(b"\n"))
                .is_err()
            {
                self.stream = None;
                self.connected_endpoint = None;
                self.status = "Network write failed".into();
            }
        }
    }

    /// Send a sanitized chat message to the server.
    /// 向服务器发送经过清理的聊天消息。
    pub fn send_chat(&mut self, message: &str) {
        let body = sanitize(message, 512);
        if !body.is_empty() {
            self.send_line(&format!("CHAT\t{}", body));
        }
    }

    /// Poll incoming bytes, dispatch protocol events, and send periodic keep-alive pings.
    /// 轮询接收数据、分发协议事件，并定期发送心跳 PING 测量延迟。
    /// Returns `true` if a disconnect occurred during this poll.
    pub fn poll(&mut self) -> bool {
        let mut incoming = [0u8; 8192];
        let mut disconnected = false;

        if let Some(stream) = self.stream.as_mut() {
            loop {
                match stream.read(&mut incoming) {
                    Ok(0) => {
                        disconnected = true;
                        break;
                    }
                    Ok(n) => {
                        self.rx_buf.extend_from_slice(&incoming[..n]);
                        if n < incoming.len() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        let mut lines = Vec::new();
        while let Some(pos) = self.rx_buf.iter().position(|b| *b == b'\n') {
            let mut raw = self.rx_buf.drain(..=pos).collect::<Vec<_>>();
            raw.pop();
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
            if let Ok(text) = String::from_utf8(raw) {
                lines.push(text);
            }
        }

        if self.rx_buf.len() > MAX_LINE_BYTES {
            disconnected = true;
        }

        for line in lines {
            if let Some(event) = parse_server_line(&line) {
                self.handle_event(event);
            }
        }

        if disconnected {
            self.stream = None;
            self.drivers.clear();
            self.local_id = None;
            self.connected_endpoint = None;
            self.ping_ms = None;
            self.status = "Disconnected".into();
            return true;
        }

        // Send a keep-alive ping every 5 seconds to measure round-trip latency.
        // 每 5 秒发送一次 PING，用于计算真实的往返延迟（RTT）。
        if self.stream.is_some() && self.last_ping_sent.elapsed() >= Duration::from_secs(5) {
            let token = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis().to_string())
                .unwrap_or_else(|_| "0".into());
            self.pending_ping_token = Some(token.clone());
            self.pending_ping_at = Some(Instant::now());
            self.last_ping_sent = Instant::now();
            self.send_line(&format!("PING\t{}", token));
        }

        false
    }

    fn handle_event(&mut self, event: ServerEvent) {
        match event {
            ServerEvent::Welcome {
                player_id,
                server_name,
            } => {
                self.local_id = Some(player_id);
                self.server_name = server_name.clone();
                self.status = format!("Connected to {} · ID #{}", server_name, player_id);
                // Report clean mod status to server (0 = no mods active).
                // 向服务器报告纯净模组状态（0 = 未启用任何 MOD）。
                self.send_line("POLICY_CHECK\t0");
            }
            ServerEvent::Policy {
                mods_allowed,
                mod_manager_visible,
                convoy_enabled,
            } => {
                self.policy = OnlinePolicy {
                    mods_allowed,
                    mod_manager_visible,
                    convoy_enabled,
                };
            }
            ServerEvent::PlayersBegin => {
                self.drivers.clear();
            }
            ServerEvent::Player { id, name } => {
                let mut info = DriverInfo::new(id, name);
                info.update_distance(self.local_pos);
                self.drivers.insert(id, info);
            }
            ServerEvent::Join { id, name } => {
                let mut info = DriverInfo::new(id, name.clone());
                info.update_distance(self.local_pos);
                self.drivers.insert(id, info);
                self.chat.push(format!("* {} (#{} ) joined", name, id));
            }
            ServerEvent::Leave { id } => {
                if let Some(removed) = self.drivers.remove(&id) {
                    self.chat.push(format!("* {} (#{} ) left", removed.name, id));
                } else {
                    self.chat.push(format!("* Driver #{} left", id));
                }
            }
            ServerEvent::State {
                id,
                x,
                y,
                z,
                yaw,
                speed,
            } => {
                let entry = self
                    .drivers
                    .entry(id)
                    .or_insert_with(|| DriverInfo::new(id, format!("Driver #{}", id)));
                entry.x = x;
                entry.y = y;
                entry.z = z;
                entry.yaw = yaw;
                entry.speed = speed;
                entry.update_distance(self.local_pos);
            }
            ServerEvent::Chat { name, body } => {
                self.chat.push(format!("{}: {}", name, body));
            }
            ServerEvent::Pong { token } => {
                if self.pending_ping_token.as_deref() == Some(token.as_str()) {
                    if let Some(sent_at) = self.pending_ping_at.take() {
                        self.ping_ms = Some(sent_at.elapsed().as_millis() as u32);
                    }
                    self.pending_ping_token = None;
                }
            }
            ServerEvent::Error { code } => {
                self.chat.push(format!("Server error: {}", code));
            }
        }
    }

    /// Return drivers sorted by distance (nearest first) when positions are available,
    /// otherwise sorted by player ID.
    /// 返回按距离从近到远排序的司机列表（若暂无坐标则按玩家编号排序）。
    pub fn sorted_drivers(&self) -> Vec<&DriverInfo> {
        let mut list: Vec<&DriverInfo> = self.drivers.values().collect();
        list.sort_by(|a, b| match (a.distance_m, b.distance_m) {
            (Some(da), Some(db)) => da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.id.cmp(&b.id),
        });
        list
    }
}
