// Open Euro Truck Multiplayer - TAB Overlay Localization (zh / en, Pure Rust std)
// 开放欧洲卡车联机 - 游戏内 TAB 面板多语言模块（中文 / 英文，纯 Rust 标准库）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

/// Supported languages for the in-game TAB overlay.
/// 游戏内 TAB 面板支持的语言。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabLanguage {
    #[default]
    En,
    Zh,
}

impl TabLanguage {
    /// Machine-readable language code used in config/snapshots.
    /// 用于配置文件与快照的语言代码。
    pub fn code(self) -> &'static str {
        match self {
            TabLanguage::En => "en",
            TabLanguage::Zh => "zh",
        }
    }

    /// Short display label used on the language switcher.
    /// 语言切换按钮上的简短标签。
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            TabLanguage::En => "EN",
            TabLanguage::Zh => "中文",
        }
    }

    /// Toggle between English and Simplified Chinese.
    /// 在英文与简体中文之间切换。
    #[allow(dead_code)]
    pub fn toggle(self) -> Self {
        match self {
            TabLanguage::En => TabLanguage::Zh,
            TabLanguage::Zh => TabLanguage::En,
        }
    }
}

/// Localized strings for the in-game TAB panel.
/// 游戏内 TAB 面板的本地化文案集合。
#[allow(dead_code)]
pub struct TabStrings {
    pub window_title: &'static str,
    pub tab_drivers: &'static str,
    pub tab_servers: &'static str,
    pub nearby_count: &'static str,
    pub col_id: &'static str,
    pub col_driver: &'static str,
    pub col_distance: &'static str,
    pub col_ping: &'static str,
    pub empty_list: &'static str,
    pub empty_servers: &'static str,
    pub server_label: &'static str,
    pub current_badge: &'static str,
    pub switch_btn: &'static str,
    pub direct_label: &'static str,
    pub connect_btn: &'static str,
    pub mods_forbidden_badge: &'static str,
    pub convoy_disabled_btn: &'static str,
    pub footer_hint: &'static str,
    pub language_label: &'static str,
}

/// Return localized strings for the selected TAB language.
/// 根据当前选择的语言返回 TAB 面板本地化文本。
#[allow(dead_code)]
pub fn tab_strings(lang: TabLanguage) -> TabStrings {
    match lang {
        TabLanguage::En => TabStrings {
            window_title: "OETM Overlay · TAB",
            tab_drivers: "Nearby Drivers",
            tab_servers: "Server List",
            nearby_count: "Nearby",
            col_id: "ID",
            col_driver: "Driver",
            col_distance: "Distance",
            col_ping: "Ping",
            empty_list: "No other drivers nearby.",
            empty_servers: "No saved servers yet. Use IP:Port below to connect.",
            server_label: "Server",
            current_badge: "Active",
            switch_btn: "Switch",
            direct_label: "IP:Port",
            connect_btn: "Connect",
            mods_forbidden_badge: "Mods: Forbidden Online (Mod Manager Hidden)",
            convoy_disabled_btn: "SCS Convoy (Disabled)",
            footer_hint: "TAB: toggle overlay · Y: chat · Mods & SCS Convoy disabled online",
            language_label: "Language",
        },
        TabLanguage::Zh => TabStrings {
            window_title: "OETM 游戏内面板 · TAB",
            tab_drivers: "附近司机",
            tab_servers: "服务器列表",
            nearby_count: "附近",
            col_id: "编号",
            col_driver: "司机",
            col_distance: "距离",
            col_ping: "延迟",
            empty_list: "附近暂时没有其他司机。",
            empty_servers: "暂无已保存的服务器，可在下方直接输入 IP:端口 连接。",
            server_label: "服务器",
            current_badge: "当前",
            switch_btn: "切换",
            direct_label: "IP:端口",
            connect_btn: "连接",
            mods_forbidden_badge: "模组：线上禁止使用 MOD（MOD管理器已关闭隐藏）",
            convoy_disabled_btn: "游戏内联运功能（已禁用）",
            footer_hint: "TAB 显示/隐藏面板 · Y 聊天 · 线上联机禁止 MOD 并禁用内置联运",
            language_label: "语言",
        },
    }
}
