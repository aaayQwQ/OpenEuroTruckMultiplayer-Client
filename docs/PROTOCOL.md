# OETM TCP Protocol v1 / TCP 协议 v1

This document must stay compatible with the Server repository.
本文档必须与服务端仓库保持一致。

## Transport / 传输层

- TCP stream, UTF-8 text, one message per line.
- Messages end with LF (\n); CRLF is also accepted by receivers.
- Fields are separated by TAB (\t).
- Protocol version: `1`.
- Maximum line length: 4096 bytes.
- Fields cannot contain TAB, CR, or LF.

TCP 字节流，UTF-8 编码，每行一条消息；字段使用制表符分隔。协议版本为 1，单行最大 4096 字节。

## Client to server / 客户端到服务端

| Message | Meaning |
|---|---|
| `HELLO<TAB>1<TAB>nickname` | First message; join / 首条消息，加入服务器 |
| `LIST` | Request player list / 请求玩家列表 |
| `CHAT<TAB>message` | Send chat / 发送聊天 |
| `PING<TAB>token` | Latency probe / 延迟探测 |
| `POS<TAB>x<TAB>y<TAB>z<TAB>yaw<TAB>speed` | Relay vehicle state / 转发车辆状态 |
| `BYE` | Leave / 离开 |

## Server to client / 服务端到客户端

| Message | Meaning |
|---|---|
| `WELCOME<TAB>1<TAB>player_id<TAB>server_name` | Accepted connection / 连接成功 |
| `PLAYERS_BEGIN` | Player-list start / 列表开始 |
| `PLAYER<TAB>id<TAB>nickname` | One player / 玩家 |
| `PLAYERS_END` | Player-list end / 列表结束 |
| `JOIN<TAB>id<TAB>nickname` | Player joined / 玩家加入 |
| `LEAVE<TAB>id` | Player left / 玩家离开 |
| `CHAT<TAB>id<TAB>nickname<TAB>message` | Chat broadcast / 聊天广播 |
| `PONG<TAB>token` | Ping response / 延迟响应 |
| `STATE<TAB>id<TAB>x<TAB>y<TAB>z<TAB>yaw<TAB>speed` | Relayed state / 转发车辆状态 |
| `ERROR<TAB>code` | Rejection or error / 拒绝或错误 |

## Commands / 聊天指令

The desktop client currently supports these local commands:

| Command | Action |
|---|---|
| `/help` | Show command help / 显示帮助 |
| `/who` | List connected players / 列出在线玩家 |
| `/ping` | Measure TCP round-trip time / 测量往返延迟 |
| `/server` | Show current endpoint / 显示当前服务器 |
| `/me <text>` | Send an action-style chat line / 发送动作式聊天 |
| `/clear` | Clear local chat view / 清空本地聊天窗口 |

## Current limitations / 当前限制

The roster currently contains all connected players because the game bridge does not yet provide reliable world positions. It will become a distance-filtered nearby list only after ETS2 position telemetry is integrated and tested.

当前列表显示服务器内全部在线玩家，因为游戏桥接层尚未提供可靠的世界坐标。只有在 ETS2 位置遥测接入并完成测试后，才能按距离过滤为真正的附近玩家列表。
