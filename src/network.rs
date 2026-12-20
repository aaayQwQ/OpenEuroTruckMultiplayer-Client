// Open Euro Truck Multiplayer - Non-Blocking TCP Network Client (Memory-Leak Safe)
// 开放欧洲卡车联机 - 非阻塞 TCP 网络会话管理模块（防内存泄漏强化版）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::{BTreeMap, VecDeque},
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::protocol::{
    parse_server_line, sanitize, DriverInfo, OnlinePolicy, ServerEvent, MAX_LINE_BYTES,
    PROTOCOL_VERSION,
};

/// Hard upper bound for retained chat lines to prevent unbounded memory growth.
/// 聊天记录最大保留条数，防止长时间联机导致内存无限增长。
const MAX_CHAT_HISTORY: usize = 200;

/// Hard upper bound for tracked remote drivers in client memory.
/// 客户端内存中最多跟踪的远端司机数上限。
const MAX_TRACKED_DRIVERS: usize = 512;

/// Hard upper bound for the receive byte buffer.
/// TCP 接收字节缓冲区硬上限（防止恶意超长数据帧耗尽内存）。
const MAX_RX_BUFFER_BYTES: usize = MAX_LINE_BYTES * 2;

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
    pub chat: VecDeque<String>,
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
            chat: VecDeque::new(),
            ping_ms: None,
            last_ping_sent: Instant::now(),
            pending_ping_token: None,
            pending_ping_at: None,
        }
    }
}

impl Drop for NetClient {
    fn drop(&mut self) {
        self.clear_session_memory();
    }
}

impl NetClient {
    /// Whether the client currently holds an open TCP session.
    /// 判断客户端当前是否保持活跃的 TCP 连接。
    pub fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    /// Push a chat line while enforcing the fixed ring limit.
    /// 写入聊天记录并严格限制上限，避免内存泄漏。
    fn push_chat(&mut self, line: String) {
        while self.chat.len() >= MAX_CHAT_HISTORY {
            self.chat.pop_front();
        }
        self.chat.push_back(line);
    }

    /// Clear and shrink all dynamic buffers when disconnecting or dropping.
    /// 断开或销毁时清空并收缩所有动态容器，及时归还内存。
    fn clear_session_memory(&mut self) {
        self.stream = None;
        self.rx_buf.clear();
        self.rx_buf.shrink_to_fit();
        self.drivers.clear();
        self.chat.clear();
        self.chat.shrink_to_fit();
        self.local_id = None;
        self.connected_endpoint = None;
        self.ping_ms = None;
        self.pending_ping_token = None;
        self.pending_ping_at = None;
    }

    /// Connect (or switch) to a custom `host:port` server and send `HELLO` handshake.
    /// 连接（或切换至）自定义 `host:port` 服务器并发送 `HELLO` 握手报文。
    #[allow(dead_code)]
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
                    self.clear_session_memory();
                    self.stream = Some(stream);
                    self.policy = OnlinePolicy::default();
                    self.server_name = label.to_string();
                    self.connected_endpoint = Some(address.clone());
                    self.last_ping_sent = Instant::now();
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

    /// Gracefully disconnect from the current server and release buffers.
    /// 主动断开当前服务器连接并释放缓冲区内存。
    pub fn disconnect(&mut self) {
        if self.stream.is_some() {
            self.send_line("BYE");
        }
        self.clear_session_memory();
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
                self.clear_session_memory();
                self.status = "Network write failed".into();
            }
        }
    }

    /// Send a sanitized chat message to the server.
    /// 向服务器发送经过清理的聊天消息。
    #[allow(dead_code)]
    pub fn send_chat(&mut self, message: &str) {
        let body = sanitize(message, 512);
        if !body.is_empty() {
            self.send_line(&format!("CHAT\t{}", body));
        }
    }

    /// Poll incoming bytes, dispatch protocol events, and send periodic keep-alive pings.
    /// 轮询接收数据、分发协议事件，并定期发送心跳 PING 测量延迟。
    #[allow(dead_code)]
    pub fn poll(&mut self) -> bool {
        let mut incoming = [0u8; 4096];
        let mut disconnected = false;

        if let Some(stream) = self.stream.as_mut() {
            loop {
                match stream.read(&mut incoming) {
                    Ok(0) => {
                        disconnected = true;
                        break;
                    }
                    Ok(n) => {
                        if self.rx_buf.len() + n > MAX_RX_BUFFER_BYTES {
                            disconnected = true;
                            break;
                        }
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
            if raw.len() <= MAX_LINE_BYTES {
                if let Ok(text) = String::from_utf8(raw) {
                    lines.push(text);
                }
            }
        }

        // Prevent rx_buf from retaining oversized capacity after burst traffic.
        // 突发流量后主动收缩接收缓冲区容量。
        if self.rx_buf.capacity() > MAX_RX_BUFFER_BYTES && self.rx_buf.len() < 1024 {
            self.rx_buf.shrink_to(1024);
        }

        for line in lines {
            if let Some(event) = parse_server_line(&line) {
                self.handle_event(event);
            }
        }

        if disconnected {
            self.clear_session_memory();
            self.status = "Disconnected".into();
            return true;
        }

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
                if self.drivers.len() < MAX_TRACKED_DRIVERS {
                    let mut info = DriverInfo::new(id, name);
                    info.update_distance(self.local_pos);
                    self.drivers.insert(id, info);
                }
            }
            ServerEvent::Join { id, name } => {
                if self.drivers.len() < MAX_TRACKED_DRIVERS {
                    let mut info = DriverInfo::new(id, name.clone());
                    info.update_distance(self.local_pos);
                    self.drivers.insert(id, info);
                }
                self.push_chat(format!("* {} (#{} ) joined", name, id));
            }
            ServerEvent::Leave { id } => {
                if let Some(removed) = self.drivers.remove(&id) {
                    self.push_chat(format!("* {} (#{} ) left", removed.name, id));
                } else {
                    self.push_chat(format!("* Driver #{} left", id));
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
                if !self.drivers.contains_key(&id) && self.drivers.len() >= MAX_TRACKED_DRIVERS {
                    return;
                }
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
                self.push_chat(format!("{}: {}", name, body));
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
                self.push_chat(format!("Server error: {}", code));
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
