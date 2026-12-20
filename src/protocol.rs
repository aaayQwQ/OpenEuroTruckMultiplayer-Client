// Open Euro Truck Multiplayer - Wire Protocol & Driver Models
// 开放欧洲卡车联机 - 网络协议与司机状态模型
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

/// Protocol version agreed between OETM client and server.
/// 客户端与服务端约定的协议版本号。
pub const PROTOCOL_VERSION: &str = "1";

/// Maximum accepted length of a single incoming line buffer (bytes).
/// 接收缓冲区单行最大允许字节数。
pub const MAX_LINE_BYTES: usize = 4096;

/// Information about a remote driver shown in the TAB overlay.
/// 在游戏内 TAB 面板中展示的远端司机信息。
#[derive(Clone, Debug)]
pub struct DriverInfo {
    pub id: u64,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub speed: f64,
    pub distance_m: Option<f64>,
    pub ping_ms: Option<u32>,
}

impl DriverInfo {
    pub fn new(id: u64, name: String) -> Self {
        Self {
            id,
            name,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            speed: 0.0,
            distance_m: None,
            ping_ms: None,
        }
    }

    /// Compute 3D Euclidean distance to local coordinates.
    /// 计算与本地坐标之间的三维欧氏距离（米）。
    pub fn update_distance(&mut self, local_pos: Option<[f64; 3]>) {
        self.distance_m = local_pos.map(|[lx, ly, lz]| {
            let dx = self.x - lx;
            let dy = self.y - ly;
            let dz = self.z - lz;
            (dx * dx + dy * dy + dz * dz).sqrt()
        });
    }
}

/// Sanitize outgoing single-line fields so tabs/newlines cannot break framing.
/// 清理发送字段中的制表符与换行符，防止破坏协议帧结构。
pub fn sanitize(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|c| *c != '\t' && *c != '\n' && *c != '\r' && !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Parse an `IP:PORT` or `HOST:PORT` string entered by the user.
/// 解析用户输入的 `IP:端口` 或 `域名:端口` 字符串。
pub fn parse_host_port(input: &str) -> Option<(String, u16)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (host, port_str) = trimmed.rsplit_once(':')?;
    let host = host.trim().trim_matches(|c| c == '[' || c == ']');
    let port = port_str.trim().parse::<u16>().ok()?;
    if host.is_empty() || port == 0 {
        return None;
    }
    Some((host.to_string(), port))
}

/// Parsed server-to-client protocol events.
/// 解析后的服务端到客户端协议事件。
#[derive(Debug)]
pub enum ServerEvent {
    Welcome {
        player_id: u64,
        server_name: String,
    },
    PlayersBegin,
    Player {
        id: u64,
        name: String,
    },
    Join {
        id: u64,
        name: String,
    },
    Leave {
        id: u64,
    },
    State {
        id: u64,
        x: f64,
        y: f64,
        z: f64,
        yaw: f64,
        speed: f64,
    },
    Chat {
        name: String,
        body: String,
    },
    Pong {
        token: String,
    },
    Error {
        code: String,
    },
}

/// Parse one UTF-8 protocol line from the server.
/// 解析服务端发送的一行 UTF-8 协议消息。
pub fn parse_server_line(line: &str) -> Option<ServerEvent> {
    let fields: Vec<&str> = line.split('\t').collect();
    match fields.first().copied().unwrap_or("") {
        "WELCOME" => {
            let player_id = fields.get(2)?.parse::<u64>().ok()?;
            let server_name = fields.get(3).copied().unwrap_or("OETM Server").to_string();
            Some(ServerEvent::Welcome {
                player_id,
                server_name,
            })
        }
        "PLAYERS_BEGIN" => Some(ServerEvent::PlayersBegin),
        "PLAYER" if fields.len() >= 3 => {
            let id = fields[1].parse::<u64>().ok()?;
            Some(ServerEvent::Player {
                id,
                name: fields[2].to_string(),
            })
        }
        "JOIN" if fields.len() >= 3 => {
            let id = fields[1].parse::<u64>().ok()?;
            Some(ServerEvent::Join {
                id,
                name: fields[2].to_string(),
            })
        }
        "LEAVE" if fields.len() >= 2 => {
            let id = fields[1].parse::<u64>().ok()?;
            Some(ServerEvent::Leave { id })
        }
        "STATE" if fields.len() >= 7 => {
            let id = fields[1].parse::<u64>().ok()?;
            let x = fields[2].parse::<f64>().ok()?;
            let y = fields[3].parse::<f64>().ok()?;
            let z = fields[4].parse::<f64>().ok()?;
            let yaw = fields[5].parse::<f64>().ok()?;
            let speed = fields[6].parse::<f64>().ok()?;
            Some(ServerEvent::State {
                id,
                x,
                y,
                z,
                yaw,
                speed,
            })
        }
        "CHAT" if fields.len() >= 4 => Some(ServerEvent::Chat {
            name: fields[2].to_string(),
            body: fields[3..].join("\t"),
        }),
        "PONG" => Some(ServerEvent::Pong {
            token: fields.get(1).copied().unwrap_or("").to_string(),
        }),
        "ERROR" => Some(ServerEvent::Error {
            code: fields.get(1).copied().unwrap_or("unknown").to_string(),
        }),
        _ => None,
    }
}
