# Contributing / 参与协作

Thank you for contributing to the Open Euro Truck Multiplayer Client.

感谢参与 Open Euro Truck Multiplayer 客户端开发。

## Project rules / 项目规则

1. Use C++17 and GNU Make. Do not add CMake files.
2. Use the open-source Qt 6 edition only. Keep dependencies to Qt Widgets and Qt Network unless a clear need is documented.
3. Keep configuration, logs, and generated runtime data beside the executable.
4. Public interfaces and non-obvious code paths require English and Simplified Chinese comments.
5. Keep UI geometry consistent. Images must preserve their aspect ratio.
6. Do not claim in-game ETS2 integration until it has been tested against the target ETS2 version.
7. Update `docs/PROTOCOL.md` when a network message changes and mirror the change in the Server repository.

## Build / 构建

```sh
make clean
make
make check
```

Required: GNU Make, a C++17 compiler, pkg-config, and Qt 6 Widgets/Network development files.

## UI input contract / UI 输入约定

- TAB is a hold key: show the player panel on press and hide it on release.
- Right-click is consumed only while the TAB panel is visible.
- Y toggles chat.
- ESC closes transient panels.

TAB 为按住显示、松开隐藏；只有 TAB 玩家面板可见时才接收鼠标右键；Y 切换聊天窗口；ESC 关闭临时面板。
