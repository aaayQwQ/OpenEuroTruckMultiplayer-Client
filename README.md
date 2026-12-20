# Open Euro Truck Multiplayer — Client

**Language / 语言:** English | [简体中文](#简体中文)

The cross-platform Qt 6 desktop client for Open Euro Truck Multiplayer.

Open Euro Truck Multiplayer 的跨平台 Qt 6 桌面客户端。

## Goals / 目标

- C++17 and GNU Make. **CMake is not used.**
- Qt 6 open-source edition only (LGPL/GPL-compatible deployment).
- Cross-platform desktop UI; no Qt WebEngine and no heavy UI framework.
- Add and store multiple community servers.
- Configure the local ETS2 installation directory in Settings.
- TAB shows the server player list while held; releasing TAB hides it.
- Right-click interaction is accepted only while the TAB player panel is visible.
- Y toggles the chat panel; basic slash commands are built in.
- Portable configuration and logs stay beside the executable. Remote artwork is streamed into a bounded in-memory buffer and is not cached to disk.

## Dependencies / 依赖

- C++17 compiler
- GNU Make
- Qt 6.x open-source edition: Qt Widgets and Qt Network
- `pkg-config` exposing `Qt6Widgets` and `Qt6Network`

The client uses Qt's LGPL/GPL open-source offering. Follow the Qt license obligations for the exact Qt build and libraries you distribute. Do not mix Qt MSVC binaries with MinGW builds.

## Build / 编译

```sh
make
make check
```

The binary is written to `build/oetm-client` (Windows: `build/oetm-client.exe`).

On Windows, use a MinGW-w64 Qt 6 kit and GNU Make. On Linux, install the Qt 6 Widgets/Network development packages and their pkg-config files.

## Run / 运行

```sh
./build/oetm-client
```

On first launch the application creates `config/client.ini`, `config/media.ini`, and `data/client.log` next to the executable. All user data remains inside that portable application directory.

Run `make package` to stage a portable folder. Windows uses `windeployqt` (including the MinGW compiler runtime), and macOS uses `macdeployqt`. On Linux, `linuxdeployqt` is used when installed; otherwise the staged client requires Qt 6 Widgets/Network to be installed on the target system.

## First playable foundation / 第一阶段基础功能

- Multiple saved server entries and direct IP/port connection.
- Player join/leave list and server-wide text chat.
- TAB (hold): show the player list; release: hide it.
- Right mouse button: handled only while the TAB panel is active.
- Y: show/hide chat.
- Commands: `/help`, `/who`, `/ping`, `/server`, `/me <text>`, `/clear`.
- Select the ETS2 installation directory and launch the detected game executable.

**Game integration status:** the desktop client currently provides the UI, server connection, roster, and chat foundation. It does not yet inject remote trucks into the ETS2 1.30.x 3D world or capture game-window hotkeys while ETS2 has focus. That requires a separate, version-specific game bridge and must be validated before claiming in-game multiplayer support.

**游戏集成状态：** 当前桌面客户端提供界面、服务器连接、玩家列表和聊天基础功能。它还不能将远端卡车注入 ETS2 1.30.x 三维世界，也不能在 ETS2 窗口处于前台时捕获游戏热键。后续需要独立的特定版本游戏桥接层，完成验证后才能称为真正的游戏内多人联机。

## Artwork / 图片

The hero banner accepts a remote image URL from `config/media.ini` and preserves the image aspect ratio. The default artwork URL points to the official ETS2 product artwork distributed through Steam's CDN. A validated direct SCS-hosted image URL can be placed in the same setting without changing the code.

主页面横幅从 `config/media.ini` 读取远程图片 URL，并保持图片比例。默认图片是通过 Steam CDN 分发的 ETS2 官方商品图；确认可用的 SCS 官网直链后，也可以直接填入该配置项。

## Collaboration / 协作

Read [CONTRIBUTING.md](CONTRIBUTING.md). Keep the client lightweight, document protocol changes, and add English plus Simplified Chinese comments to public interfaces and non-obvious behavior.

提交前请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。保持客户端轻量；协议有变更时同步更新文档；公共接口和不直观的逻辑应同时提供英文和简体中文注释。

## License / 许可证

GNU General Public License version 3 or later. See [COPYING](COPYING).

## Related repository / 关联仓库

- Server: [OpenEuroTruckMultiplayer-Server](https://github.com/aaayQwQ/OpenEuroTruckMultiplayer-Server)
