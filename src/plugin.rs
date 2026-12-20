// Open Euro Truck Multiplayer - Official SCS Telemetry SDK Plugin (Pure Rust std)
// 开放欧洲卡车联机 - 官方 SCS 遥测 SDK 游戏内插件（纯 Rust 标准库，零第三方依赖）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// INSTALLATION / 安装路径:
// Place `oetm_plugin.dll` in `<ETS2>/bin/win_x64/plugins/oetm_plugin.dll`.
// `oetm-client.exe` copies it there automatically when clicking Launcher.
//
// ZERO-DEPENDENCY DESIGN / 零依赖设计:
// - Uses ONLY Rust's official standard library (`std`).
// - Exports the official SCS Telemetry SDK C ABI (`scs_telemetry_init`, `scs_telemetry_shutdown`).
// - Runs networking & TAB state handling on a low-CPU background thread so the
//   ETS2 game loop is never blocked.
// - Releases all memory, sockets, and threads cleanly on shutdown (zero leaks).

use std::{
    ffi::{c_char, c_void, CString},
    fs,
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Official SCS SDK return codes / 官方 SCS SDK 返回码。
const SCS_RESULT_OK: i32 = 0;
const SCS_RESULT_UNSUPPORTED: i32 = -1;

/// Official SCS log severity levels / 官方 SCS 日志级别。
const SCS_LOG_TYPE_MESSAGE: i32 = 0;

/// SCS Telemetry API major version mask (1.xx = 0x0001_xxxx).
/// SCS 遥测 API 主版本号掩码（1.xx = 0x0001_xxxx）。
const SCS_TELEMETRY_VERSION_MAJOR_1: u32 = 0x0001_0000;

/// Protocol version matched with `oetm-server`.
/// 与 `oetm-server` 匹配的协议版本号。
const PROTOCOL_VERSION: &str = "1";

/// Maximum retained receive buffer size (prevents unbounded growth).
/// 接收缓冲区硬上限，防止内存无限增长。
const MAX_RX_BYTES: usize = 8192;

/// Maximum tracked remote drivers in plugin memory.
/// 插件内存中最多跟踪的远端司机数上限。
const MAX_DRIVERS: usize = 512;

/// Official `scs_sdk_init_params_v100_t` C ABI layout.
/// 官方 `scs_sdk_init_params_v100_t` 结构体内存布局。
#[repr(C)]
pub struct ScsSdkInitParamsCommon {
    pub game_name: *const c_char,
    pub game_id: *const c_char,
    pub game_version: u32,
    pub padding: u32,
    pub log: Option<unsafe extern "C" fn(log_type: i32, message: *const c_char)>,
}

/// Official `scs_telemetry_init_params_v100_t` C ABI layout.
/// 官方 `scs_telemetry_init_params_v100_t` 结构体内存布局。
#[repr(C)]
pub struct ScsTelemetryInitParamsV100 {
    pub common: ScsSdkInitParamsCommon,
    pub register_for_event: *const c_void,
    pub unregister_from_event: *const c_void,
    pub register_for_channel: *const c_void,
    pub unregister_from_channel: *const c_void,
}

/// Minimal plugin configuration read from `config/client.ini`.
/// 从 `config/client.ini` 读取的插件精简配置。
struct PluginConfig {
    nickname: String,
    host: String,
    port: u16,
    language: String,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            nickname: "Driver".into(),
            host: "127.0.0.1".into(),
            port: 27015,
            language: "en".into(),
        }
    }
}

/// Simple remote driver record held in plugin memory.
/// 插件内存中维护的远端司机记录。
struct RemoteDriver {
    id: u64,
    name: String,
    x: f64,
    y: f64,
    z: f64,
    has_pos: bool,
}

static RUNNING: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

#[cfg(windows)]
extern "system" {
    fn GetAsyncKeyState(v_key: i32) -> i16;
}

/// Check edge-triggered TAB press on Windows without any third-party crate.
/// 在 Windows 上通过纯系统 FFI 检测 TAB 键边沿触发（零第三方依赖）。
#[cfg(windows)]
fn poll_tab_pressed(was_down: &mut bool) -> bool {
    const VK_TAB: i32 = 0x09;
    let is_down = unsafe { (GetAsyncKeyState(VK_TAB) as u16) & 0x8000 != 0 };
    let pressed = is_down && !*was_down;
    *was_down = is_down;
    pressed
}

#[cfg(not(windows))]
fn poll_tab_pressed(_was_down: &mut bool) -> bool {
    false
}

/// Sanitize a single-line protocol field.
/// 清理单行协议字段中的控制字符。
fn sanitize(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|c| *c != '\t' && *c != '\n' && *c != '\r' && !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Escape strings for JSON snapshot output using only `std`.
/// 仅使用标准库进行 JSON 安全转义。
fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Resolve the plugin's working root directory (`oetm_data` beside ETS2 binary or current dir).
/// 解析插件运行数据目录（优先使用游戏 `bin/win_x64/plugins` 上层或当前目录）。
fn resolve_root() -> PathBuf {
    std::env::var_os("OETM_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Load `config/client.ini` if present beside the root directory.
/// 读取 `config/client.ini` 中的服务器地址、昵称和语言设置。
fn load_plugin_config(root: &Path) -> PluginConfig {
    let mut cfg = PluginConfig::default();
    let path = root.join("config/client.ini");
    let Ok(content) = fs::read_to_string(path) else {
        return cfg;
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let value = val.trim();
        match key.trim() {
            "nickname" if !value.is_empty() => cfg.nickname = sanitize(value, 32),
            "tab_language" if value.eq_ignore_ascii_case("zh") => cfg.language = "zh".into(),
            "server" => {
                // Use the first saved server entry: Name|host|port
                let mut parts = value.splitn(3, '|');
                if let (Some(_name), Some(host), Some(port_str)) =
                    (parts.next(), parts.next(), parts.next())
                {
                    if let Ok(port) = port_str.trim().parse::<u16>() {
                        if !host.trim().is_empty() && port > 0 {
                            cfg.host = host.trim().to_string();
                            cfg.port = port;
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    cfg
}

/// Write an atomic `data/overlay_state.json` snapshot.
/// 原子写入 `data/overlay_state.json` 供游戏内 UI/调试器读取。
fn write_state(
    root: &Path,
    connected: bool,
    server_name: &str,
    endpoint: &str,
    tab_visible: bool,
    language: &str,
    drivers: &[RemoteDriver],
) {
    let dir = root.join("data");
    let _ = fs::create_dir_all(&dir);

    let mut drivers_json = String::from("[");
    for (idx, d) in drivers.iter().enumerate() {
        if idx > 0 {
            drivers_json.push(',');
        }
        let dist = if d.has_pos {
            format!("{:.1}", (d.x * d.x + d.y * d.y + d.z * d.z).sqrt())
        } else {
            "null".to_string()
        };
        drivers_json.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"distance_m\":{},\"ping_ms\":null}}",
            d.id,
            json_escape(&d.name),
            dist
        ));
    }
    drivers_json.push(']');

    let payload = format!(
        "{{\"connected\":{},\"server_name\":\"{}\",\"endpoint\":\"{}\",\"tab_visible\":{},\"chat_visible\":false,\"language\":\"{}\",\"mods_allowed\":false,\"mod_manager_visible\":false,\"convoy_enabled\":false,\"drivers\":{}}}\n",
        connected,
        json_escape(server_name),
        json_escape(endpoint),
        tab_visible,
        json_escape(language),
        drivers_json
    );

    let tmp = dir.join("overlay_state.json.tmp");
    let target = dir.join("overlay_state.json");
    if fs::write(&tmp, payload).is_ok() {
        let _ = fs::rename(tmp, target);
    }
}

/// Background worker loop: low-CPU TAB key polling + TCP session with `oetm-server`.
/// 后台工作线程：低占用检测 TAB 按键并维护与 `oetm-server` 的 TCP 联机会话。
fn plugin_worker() {
    let root = resolve_root();
    let cfg = load_plugin_config(&root);
    let endpoint = format!("{}:{}", cfg.host, cfg.port);

    let mut stream: Option<TcpStream> = None;
    let mut rx_buf: Vec<u8> = Vec::new();
    let mut drivers: Vec<RemoteDriver> = Vec::new();
    let mut server_name = cfg.host.clone();
    let mut tab_visible = false;
    let mut tab_was_down = false;
    let mut dirty = true;
    let mut last_connect_try = Instant::now() - Duration::from_secs(10);
    let mut last_ping = Instant::now();

    while RUNNING.load(Ordering::Relaxed) {
        if poll_tab_pressed(&mut tab_was_down) {
            tab_visible = !tab_visible;
            dirty = true;
        }

        // Lazy reconnect attempt at most once every 5 seconds to save CPU.
        // 最多每 5 秒尝试一次重连，避免空转占用 CPU。
        if stream.is_none() && last_connect_try.elapsed() >= Duration::from_secs(5) {
            last_connect_try = Instant::now();
            if let Ok(mut addrs) = endpoint.to_socket_addrs() {
                if let Some(addr) = addrs.next() {
                    if let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                        let _ = s.set_nonblocking(true);
                        let _ = s.set_nodelay(true);
                        let hello = format!("HELLO\t{}\t{}\n", PROTOCOL_VERSION, cfg.nickname);
                        if s.write_all(hello.as_bytes()).is_ok() {
                            stream = Some(s);
                            rx_buf.clear();
                            drivers.clear();
                            last_ping = Instant::now();
                            dirty = true;
                        }
                    }
                }
            }
        }

        if let Some(s) = stream.as_mut() {
            let mut buf = [0u8; 2048];
            let mut disconnected = false;
            loop {
                match s.read(&mut buf) {
                    Ok(0) => {
                        disconnected = true;
                        break;
                    }
                    Ok(n) => {
                        if rx_buf.len() + n > MAX_RX_BYTES {
                            disconnected = true;
                            break;
                        }
                        rx_buf.extend_from_slice(&buf[..n]);
                        if n < buf.len() {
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

            while let Some(pos) = rx_buf.iter().position(|b| *b == b'\n') {
                let mut raw = rx_buf.drain(..=pos).collect::<Vec<_>>();
                raw.pop();
                if raw.last() == Some(&b'\r') {
                    raw.pop();
                }
                if let Ok(line) = String::from_utf8(raw) {
                    let f: Vec<&str> = line.split('\t').collect();
                    match f.first().copied().unwrap_or("") {
                        "WELCOME" => {
                            if let Some(name) = f.get(3) {
                                server_name = name.to_string();
                            }
                            let _ = s.write_all(b"POLICY_CHECK\t0\n");
                            dirty = true;
                        }
                        "PLAYERS_BEGIN" => {
                            drivers.clear();
                            dirty = true;
                        }
                        "PLAYER" if f.len() >= 3 => {
                            if let Ok(id) = f[1].parse::<u64>() {
                                if drivers.len() < MAX_DRIVERS {
                                    drivers.push(RemoteDriver {
                                        id,
                                        name: f[2].to_string(),
                                        x: 0.0,
                                        y: 0.0,
                                        z: 0.0,
                                        has_pos: false,
                                    });
                                    dirty = true;
                                }
                            }
                        }
                        "JOIN" if f.len() >= 3 => {
                            if let Ok(id) = f[1].parse::<u64>() {
                                if drivers.len() < MAX_DRIVERS
                                    && !drivers.iter().any(|d| d.id == id)
                                {
                                    drivers.push(RemoteDriver {
                                        id,
                                        name: f[2].to_string(),
                                        x: 0.0,
                                        y: 0.0,
                                        z: 0.0,
                                        has_pos: false,
                                    });
                                    dirty = true;
                                }
                            }
                        }
                        "LEAVE" if f.len() >= 2 => {
                            if let Ok(id) = f[1].parse::<u64>() {
                                drivers.retain(|d| d.id != id);
                                dirty = true;
                            }
                        }
                        "STATE" if f.len() >= 5 => {
                            if let (Ok(id), Ok(x), Ok(y), Ok(z)) = (
                                f[1].parse::<u64>(),
                                f[2].parse::<f64>(),
                                f[3].parse::<f64>(),
                                f[4].parse::<f64>(),
                            ) {
                                if let Some(d) = drivers.iter_mut().find(|d| d.id == id) {
                                    d.x = x;
                                    d.y = y;
                                    d.z = z;
                                    d.has_pos = true;
                                    dirty = true;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }

            if last_ping.elapsed() >= Duration::from_secs(5) {
                let token = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                if s.write_all(format!("PING\t{}\n", token).as_bytes()).is_err() {
                    disconnected = true;
                }
                last_ping = Instant::now();
            }

            if disconnected {
                stream = None;
                rx_buf.clear();
                rx_buf.shrink_to_fit();
                drivers.clear();
                dirty = true;
            }
        }

        if dirty {
            dirty = false;
            write_state(
                &root,
                stream.is_some(),
                &server_name,
                &endpoint,
                tab_visible,
                &cfg.language,
                &drivers,
            );
        }

        // Sleep 50ms (20 Hz) for ultra-low CPU usage (< 0.1% on modern CPUs).
        // 休眠 50ms（20 Hz），确保游戏内后台插件 CPU 占用极低。
        thread::sleep(Duration::from_millis(50));
    }

    if let Some(mut s) = stream {
        let _ = s.write_all(b"BYE\n");
    }
    rx_buf.clear();
    rx_buf.shrink_to_fit();
    drivers.clear();
    drivers.shrink_to_fit();
}

/// Official SCS Telemetry SDK entry point called by `eurotrucks2.exe`.
/// 欧卡2 (`eurotrucks2.exe`) 加载插件时调用的官方入口函数。
///
/// # Safety
/// `params` must be a valid pointer provided by the SCS Telemetry SDK runtime.
#[no_mangle]
pub unsafe extern "C" fn scs_telemetry_init(
    version: u32,
    params: *const ScsTelemetryInitParamsV100,
) -> i32 {
    if (version & 0xFFFF_0000) != SCS_TELEMETRY_VERSION_MAJOR_1 || params.is_null() {
        return SCS_RESULT_UNSUPPORTED;
    }

    let p = &*params;
    if let Some(log_fn) = p.common.log {
        if let Ok(msg) = CString::new(
            "[OETM] Pure Rust std SCS Telemetry plugin initialized (mods forbidden, convoy disabled)",
        ) {
            log_fn(SCS_LOG_TYPE_MESSAGE, msg.as_ptr());
        }
    }

    if !RUNNING.swap(true, Ordering::SeqCst) {
        if let Ok(mut guard) = WORKER.lock() {
            *guard = Some(thread::spawn(plugin_worker));
        }
    }

    SCS_RESULT_OK
}

/// Official SCS Telemetry SDK shutdown entry point called when ETS2 exits.
/// 欧卡2 退出时调用的官方卸载函数，确保线程与内存完全回收。
#[no_mangle]
pub extern "C" fn scs_telemetry_shutdown() {
    RUNNING.store(false, Ordering::SeqCst);
    if let Ok(mut guard) = WORKER.lock() {
        if let Some(handle) = guard.take() {
            let _ = handle.join();
        }
    }
}
