// Open Euro Truck Multiplayer - TAB Overlay Localization (zh / en)
// 开放欧洲卡车联机 - 游戏内 TAB 面板多语言模块（中文 / 英文）
//
// Copyright (C) 2026 Open Euro Truck Multiplayer Contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

/// Supported languages for the in-game TAB nearby-drivers panel.
/// 游戏内 TAB 附近司机面板支持的语言。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabLanguage {
    #[default]
    En,
    Zh,
}

impl TabLanguage {
    /// Short display label used on the language switcher button.
    /// 语言切换按钮上的简短标签。
    pub fn label(self) -> &'static str {
        match self {
            TabLanguage::En => "EN",
            TabLanguage::Zh => "中文",
        }
    }

    /// Toggle between English and Simplified Chinese.
    /// 在英文与简体中文之间切换。
    pub fn toggle(self) -> Self {
        match self {
            TabLanguage::En => TabLanguage::Zh,
            TabLanguage::Zh => TabLanguage::En,
        }
    }
}

/// Localized strings for the in-game TAB panel.
/// 游戏内 TAB 面板的本地化文案集合。
pub struct TabStrings {
    pub window_title: &'static str,
    pub nearby_count: &'static str,
    pub col_id: &'static str,
    pub col_driver: &'static str,
    pub col_distance: &'static str,
    pub col_ping: &'static str,
    pub empty_list: &'static str,
    pub footer_hint: &'static str,
    pub language_label: &'static str,
    pub server_label: &'static str,
    pub status_connected: &'static str,
}

/// Return localized strings for the selected TAB language.
/// 根据当前选择的语言返回 TAB 面板本地化文本。
pub fn tab_strings(lang: TabLanguage) -> TabStrings {
    match lang {
        TabLanguage::En => TabStrings {
            window_title: "Nearby Drivers · TAB",
            nearby_count: "Nearby drivers",
            col_id: "ID",
            col_driver: "Driver",
            col_distance: "Distance",
            col_ping: "Ping",
            empty_list: "No other drivers nearby.",
            footer_hint: "Press TAB to hide/show · Press Y for chat",
            language_label: "Language",
            server_label: "Server",
            status_connected: "Connected",
        },
        TabLanguage::Zh => TabStrings {
            window_title: "附近司机 · TAB",
            nearby_count: "附近司机",
            col_id: "编号",
            col_driver: "司机",
            col_distance: "距离",
            col_ping: "延迟",
            empty_list: "附近暂时没有其他司机。",
            footer_hint: "按 TAB 显示/隐藏面板 · 按 Y 打开聊天",
            language_label: "语言",
            server_label: "服务器",
            status_connected: "已连接",
        },
    }
}
