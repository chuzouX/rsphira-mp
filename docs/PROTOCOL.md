# 协议规范

rsphira-mp 使用自定义的二进制协议进行通信。

---

## 📋 目录

- [帧格式](#帧格式)
- [ULEB128 编码](#uleb128-编码)
- [消息类型](#消息类型)
- [C2S 消息](#c2s-消息)
- [S2C 消息](#s2c-消息)
- [数据类型](#数据类型)

---

## 帧格式

每个消息使用以下帧格式：

```
+------------------+------------------+------------------+
| 长度 (ULEB128)   | 类型标签 (u8)    | 消息体 (可变)    |
+------------------+------------------+------------------+
```

- **长度**: 消息体的字节长度（不含长度字段本身），使用 ULEB128 编码
- **类型标签**: u8 类型，标识消息类型
- **消息体**: 根据消息类型编码的数据

### 示例

Ping 消息：
```
[0x01] [0x00]
 ^      ^
 |      +-- 类型标签 0 (Ping)
 +--------- 长度 1 字节
```

---

## ULEB128 编码

ULEB128（Unsigned Little Endian Base 128）是一种变长整数编码。

### 编码规则

- 每个字节使用低 7 位存储数据
- 最高位（bit 7）作为继续标志：
  - `1` = 后续还有字节
  - `0` = 最后一个字节

### 示例

| 值 | 编码（十六进制） | 说明 |
|----|------------------|------|
| 0 | `00` | 单字节 |
| 127 | `7F` | 单字节 |
| 128 | `80 01` | 两字节：0x80 = 0b10000000, 0x01 = 0b00000001 |
| 16383 | `FF 7F` | 两字节 |
| 16384 | `80 80 01` | 三字节 |

---

## 消息类型

### C2S 消息（客户端 → 服务器）

| 标签 | 消息名称 | 说明 |
|------|----------|------|
| 0 | Ping | 心跳请求 |
| 1 | Auth | 认证请求 |
| 2 | CreateRoom | 创建房间 |
| 3 | JoinRoom | 加入房间 |
| 4 | LeaveRoom | 离开房间 |
| 5 | SelectChart | 选择谱面 |
| 6 | Ready | 准备 |
| 7 | StartGame | 开始游戏 |
| 8 | Touch | Touch 事件 |
| 9 | Judge | Judge 事件 |
| 10 | Played | 完成游戏 |
| 11 | Abort | 中止游戏 |

### S2C 消息（服务器 → 客户端）

| 标签 | 消息名称 | 说明 |
|------|----------|------|
| 0 | Pong | 心跳响应 |
| 1 | AuthResult | 认证结果 |
| 2 | RoomCreated | 房间创建成功 |
| 3 | RoomJoined | 加入房间成功 |
| 4 | PlayerJoined | 玩家加入通知 |
| 5 | PlayerLeft | 玩家离开通知 |
| 6 | PlayerReady | 玩家准备通知 |
| 7 | StateChanged | 游戏状态变更 |
| 8 | ChartSelected | 谱面选择通知 |
| 9 | GameStarted | 游戏开始通知 |
| 10 | Touch | Touch 事件转发 |
| 11 | Judge | Judge 事件转发 |
| 12 | PlayerFinished | 玩家完成通知 |
| 13 | Error | 错误消息 |

---

## C2S 消息

### Ping (0)

心跳请求，用于保持连接活跃。

**格式:**
```
[标签: 0]
```

**示例:** `00`

---

### Auth (1)

认证请求，使用 Bearer token 验证用户身份。

**格式:**
```
[标签: 1] [token: String]
```

**字段:**
- `token` (String): 认证令牌

**示例:**
```
01 0D 74 65 73 74 2D 74 6F 6B 65 6E 2D 31 32 33
^  ^  ^-- "test-token-123" (UTF-8)
|  +-- 字符串长度 13 (ULEB128)
+-- 标签 1 (Auth)
```

---

### CreateRoom (2)

创建新房间。

**格式:**
```
[标签: 2] [config: RoomConfig]
```

**字段:**
- `config.name` (String): 房间名称
- `config.max_players` (u8): 最大玩家数
- `config.password` (Option<String>): 房间密码（可选）

---

### JoinRoom (3)

加入指定房间。

**格式:**
```
[标签: 3] [room_id: String]
```

**字段:**
- `room_id` (String): 房间 ID（6 位字符）

---

### LeaveRoom (4)

离开当前房间。

**格式:**
```
[标签: 4]
```

---

### SelectChart (5)

选择游戏谱面（仅房主）。

**格式:**
```
[标签: 5] [chart_id: String]
```

**字段:**
- `chart_id` (String): 谱面 ID

---

### Ready (6)

标记玩家准备状态。

**格式:**
```
[标签: 6]
```

---

### StartGame (7)

强制开始游戏（仅房主）。

**格式:**
```
[标签: 7]
```

---

### Touch (8)

Touch 事件（游戏中）。

**格式:**
```
[标签: 8] [event: TouchEvent]
```

**字段:**
- `event.time` (f64): 事件时间戳
- `event.x` (f32): X 坐标
- `event.y` (f32): Y 坐标

---

### Judge (9)

Judge 事件（游戏中）。

**格式:**
```
[标签: 9] [event: JudgeEvent]
```

**字段:**
- `event.accuracy` (f32): 准确度
- `event.offset` (f32): 偏移量

---

### Played (10)

标记玩家完成游戏。

**格式:**
```
[标签: 10]
```

---

### Abort (11)

中止游戏（仅房主）。

**格式:**
```
[标签: 11]
```

---

## S2C 消息

### Pong (0)

心跳响应。

**格式:**
```
[标签: 0]
```

---

### AuthResult (1)

认证结果。

**格式:**
```
[标签: 1] [success: bool] [user_id: Option<String>] [nickname: Option<String>]
```

**字段:**
- `success` (bool): 认证是否成功
- `user_id` (Option<String>): 用户 ID（成功时）
- `nickname` (Option<String>): 用户昵称（成功时）

---

### RoomCreated (2)

房间创建成功。

**格式:**
```
[标签: 2] [room_id: String]
```

**字段:**
- `room_id` (String): 新创建的房间 ID

---

### RoomJoined (3)

加入房间成功。

**格式:**
```
[标签: 3] [room_id: String]
```

**字段:**
- `room_id` (String): 加入的房间 ID

---

### PlayerJoined (4)

玩家加入房间通知。

**格式:**
```
[标签: 4] [user_id: String] [nickname: String]
```

**字段:**
- `user_id` (String): 加入玩家的用户 ID
- `nickname` (String): 加入玩家的昵称

---

### PlayerLeft (5)

玩家离开房间通知。

**格式:**
```
[标签: 5] [user_id: String]
```

**字段:**
- `user_id` (String): 离开玩家的用户 ID

---

### PlayerReady (6)

玩家准备状态通知。

**格式:**
```
[标签: 6] [user_id: String]
```

**字段:**
- `user_id` (String): 准备的玩家 ID

---

### StateChanged (7)

游戏状态变更通知。

**格式:**
```
[标签: 7] [new_state: GameState]
```

**字段:**
- `new_state` (GameState): 新的游戏状态（枚举）

---

### ChartSelected (8)

谱面选择通知。

**格式:**
```
[标签: 8] [chart_id: String]
```

**字段:**
- `chart_id` (String): 选择的谱面 ID

---

### GameStarted (9)

游戏开始通知。

**格式:**
```
[标签: 9] [start_time: u64]
```

**字段:**
- `start_time` (u64): 游戏开始时间（Unix 时间戳）

---

### Touch (10)

Touch 事件转发。

**格式:**
```
[标签: 10] [user_id: String] [event: TouchEvent]
```

**字段:**
- `user_id` (String): 发送事件的玩家 ID
- `event` (TouchEvent): Touch 事件数据

---

### Judge (11)

Judge 事件转发。

**格式:**
```
[标签: 11] [user_id: String] [event: JudgeEvent]
```

**字段:**
- `user_id` (String): 发送事件的玩家 ID
- `event` (JudgeEvent): Judge 事件数据

---

### PlayerFinished (12)

玩家完成游戏通知。

**格式:**
```
[标签: 12] [user_id: String]
```

**字段:**
- `user_id` (String): 完成游戏的玩家 ID

---

### Error (13)

错误消息。

**格式:**
```
[标签: 13] [message: String]
```

**字段:**
- `message` (String): 错误描述

---

## 数据类型

### GameState (枚举)

游戏状态。

| 值 | 名称 | 说明 |
|----|------|------|
| 0 | SelectChart | 选择谱面 |
| 1 | WaitForReady | 等待玩家准备 |
| 2 | Playing | 游戏中 |
| 3 | Finished | 游戏结束 |

**编码:** u8

---

### RoomConfig (结构体)

房间配置。

**字段:**
- `name` (String): 房间名称
- `max_players` (u8): 最大玩家数
- `password` (Option<String>): 房间密码

**编码顺序:**
1. name (String)
2. max_players (u8)
3. password (Option<String>)

---

### TouchEvent (结构体)

Touch 事件。

**字段:**
- `time` (f64): 事件时间
- `x` (f32): X 坐标
- `y` (f32): Y 坐标

---

### JudgeEvent (结构体)

Judge 事件。

**字段:**
- `accuracy` (f32): 准确度
- `offset` (f32): 偏移量

---

## 连接流程

### 1. 建立连接

```
客户端 → 服务器: TCP 连接
```

### 2. 认证

```
客户端 → 服务器: Auth { token: "..." }
服务器 → 客户端: AuthResult { success: true, ... }
```

### 3. 创建或加入房间

```
客户端 → 服务器: CreateRoom { config: {...} }
服务器 → 客户端: RoomCreated { room_id: "ABC123" }
服务器 → 客户端: RoomJoined { room_id: "ABC123" }

或

客户端 → 服务器: JoinRoom { room_id: "ABC123" }
服务器 → 客户端: RoomJoined { room_id: "ABC123" }
服务器 → 其他玩家: PlayerJoined { user_id: "...", nickname: "..." }
```

### 4. 选择谱面

```
房主 → 服务器: SelectChart { chart_id: "..." }
服务器 → 所有玩家: ChartSelected { chart_id: "..." }
服务器 → 所有玩家: StateChanged { new_state: WaitForReady }
```

### 5. 准备并开始

```
玩家 → 服务器: Ready
服务器 → 所有玩家: PlayerReady { user_id: "..." }

（所有玩家准备后自动开始）
服务器 → 所有玩家: GameStarted { start_time: ... }
服务器 → 所有玩家: StateChanged { new_state: Playing }
```

### 6. 游戏中

```
玩家 → 服务器: Touch { event: {...} }
服务器 → 其他玩家: Touch { user_id: "...", event: {...} }

玩家 → 服务器: Judge { event: {...} }
服务器 → 其他玩家: Judge { user_id: "...", event: {...} }
```

### 7. 完成

```
玩家 → 服务器: Played
服务器 → 所有玩家: PlayerFinished { user_id: "..." }

（所有玩家完成后）
服务器 → 所有玩家: StateChanged { new_state: Finished }
```

---

## 实现注意事项

1. **消息大小限制**: 单个消息最大 2MB
2. **TCP_NODELAY**: 启用以降低延迟
3. **心跳**: 客户端应每 3 秒发送一次 Ping
4. **超时**: 10 秒无消息则断开连接
5. **重连**: 游戏中断线可在 10 秒内重连
6. **字符编码**: 所有字符串使用 UTF-8

---

## 错误处理

服务器可能返回 `Error` 消息，客户端应妥善处理：

```rust
S2CMessage::Error { message } => {
    eprintln!("Server error: {}", message);
    // 处理错误...
}
```

常见错误：
- "Not authenticated" - 未认证
- "Room not found" - 房间不存在
- "Room is full" - 房间已满
- "Only room owner can ..." - 权限不足

---

## 版本兼容性

协议版本：**v0.1.0**

未来可能的扩展：
- 版本协商机制
- 压缩支持
- 加密支持
