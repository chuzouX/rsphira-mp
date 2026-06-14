# CLAUDE.md - AI 助手开发指南

本文档为 AI 助手（Claude、GPT 等）提供项目架构和开发上下文。

---

## 📋 项目概览

**项目名称:** rsphira-mp  
**类型:** Rust 多人游戏服务器  
**版本:** 0.1.0 (Phase 1 完成)  
**主要功能:** 为 Phira 节奏游戏提供在线多人对战服务

---

## 🏗️ 项目架构

### Cargo Workspace 结构

```
rsphira-mp/
├── Cargo.toml                    # Workspace 根配置
├── rsphira-mp-common/            # 共享库 crate
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs                # 模块导出
│       ├── binary.rs             # ULEB128 编解码
│       ├── protocol.rs           # C2S/S2C 协议消息
│       ├── connection.rs         # TCP 连接封装
│       └── types.rs              # 共享数据类型
└── rsphira-mp-server/            # 服务器 crate
    ├── Cargo.toml
    ├── src/
    │   └── main.rs               # 服务器入口
    └── examples/
        └── test_client.rs        # 测试客户端
```

### 技术栈

| 组件 | 库/框架 | 用途 |
|------|---------|------|
| 异步运行时 | Tokio 1.42 | 异步 I/O、任务调度 |
| 日志系统 | Tracing 0.1 + tracing-subscriber | 结构化日志 |
| 并发容器 | DashMap 6.1 | 无锁并发哈希表 |
| 错误处理 | Anyhow 1.0 + Thiserror 2.0 | 错误传播和自定义错误 |
| 序列化 | Serde 1.0 + serde_json | 配置和 API 数据 |
| HTTP 客户端 | Reqwest 0.12 | 外部认证 API |
| 其他 | uuid, chrono, bytes | ID 生成、时间处理、字节操作 |

---

## 🔑 核心概念

### 1. 二进制协议 (rsphira-mp-common/src/binary.rs)

**ULEB128 编码:**
- 变长整数编码，节省小整数传输开销
- 7 位数据 + 1 位继续标志
- 示例：0 → `[0x00]`, 128 → `[0x80, 0x01]`

**BinaryData Trait:**
```rust
pub trait BinaryData: Sized {
    fn encode(&self, writer: &mut dyn Write) -> Result<()>;
    fn decode(reader: &mut dyn Read) -> Result<Self>;
}
```

**已实现类型:**
- 原始类型: u8, u16, u32, u64, i32, f32, f64, bool
- 集合: String, Vec<T>, Option<T>

### 2. 协议消息 (rsphira-mp-common/src/protocol.rs)

**C2S 消息（客户端→服务器）:**
```rust
pub enum C2SMessage {
    Ping,
    Auth { token: String },
    CreateRoom { config: RoomConfig },
    JoinRoom { room_id: String },
    LeaveRoom,
    SelectChart { chart_id: String },
    Ready,
    StartGame,
    Touch { event: TouchEvent },
    Judge { event: JudgeEvent },
    Played,
    Abort,
}
```

**S2C 消息（服务器→客户端）:**
```rust
pub enum S2CMessage {
    Pong,
    AuthResult { success: bool, user_id: Option<String>, nickname: Option<String> },
    RoomCreated { room_id: String },
    PlayerJoined { user_id: String, nickname: String },
    StateChanged { new_state: GameState },
    // ... 等
}
```

**消息格式:** `[ULEB128 长度] + [u8 消息类型标签] + [消息体]`

### 3. TCP 连接 (rsphira-mp-common/src/connection.rs)

**Connection 结构体:**
```rust
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    // 服务器端方法
    pub async fn read_c2s(&mut self) -> Result<C2SMessage>;
    pub async fn write_s2c(&mut self, msg: &S2CMessage) -> Result<()>;
    
    // 客户端方法
    pub async fn write_c2s(&mut self, msg: &C2SMessage) -> Result<()>;
    pub async fn read_s2c(&mut self) -> Result<S2CMessage>;
    
    // 分离读写
    pub fn into_split(self) -> (ConnectionReader, ConnectionWriter);
}
```

**优化:**
- TCP_NODELAY 禁用 Nagle 算法
- 2MB 消息大小限制
- 异步帧读写

### 4. 服务器主循环 (rsphira-mp-server/src/main.rs)

**架构:**
```
main() 
  ↓
TcpListener::bind("0.0.0.0:12345")
  ↓
loop {
    accept() → tokio::spawn(handle_connection)
}

handle_connection(socket, addr)
  ↓
loop {
    read_c2s() → handle_message() → write_s2c()
}
```

**当前实现状态:**
- ✅ Ping → Pong
- ✅ Auth → AuthResult (临时，无真实验证)
- 🚧 其他消息 → Error (待实现)

---

## 📚 关键文件说明

### rsphira-mp-common/src/binary.rs
**用途:** ULEB128 编解码核心  
**关键函数:**
- `write_uleb128(writer, value)` - 写入 ULEB128 编码的 u64
- `read_uleb128(reader)` - 读取 ULEB128 编码的 u64
- `BinaryData::encode()` / `decode()` - 类型安全的编解码

**测试:** 10 个单元测试覆盖所有编解码路径

### rsphira-mp-common/src/protocol.rs
**用途:** 协议消息定义  
**关键类型:**
- `C2SMessage` - 12 种客户端消息
- `S2CMessage` - 14 种服务器消息

**扩展方式:** 添加新变体 → 实现 `encode()` / `decode()` → 分配 u8 标签

### rsphira-mp-common/src/connection.rs
**用途:** TCP 连接封装  
**关键方法:**
- `read_frame()` / `write_frame()` - 帧读写（ULEB128 长度前缀）
- `read_uleb128_async()` - 异步 ULEB128 读取

**注意:** 使用 `AsyncReadExt` / `AsyncWriteExt` 进行异步 I/O

### rsphira-mp-server/src/main.rs
**用途:** 服务器入口和消息路由  
**关键函数:**
- `main()` - 启动日志、绑定端口、接受连接
- `handle_connection()` - 连接生命周期管理
- `handle_message()` - 消息路由和处理

**扩展方式:** 在 `handle_message()` 的 match 分支中添加逻辑

---

## 🛠️ 常用开发命令

```bash
# 构建项目
cargo build --workspace

# 运行服务器
cargo run --bin rsphira-mp-server

# 运行测试
cargo test --workspace

# 运行测试客户端
cargo run --example test_client

# 自动重新编译（需要 cargo-watch）
cargo watch -x 'run --bin rsphira-mp-server'

# 检查代码（不生成二进制）
cargo check --workspace

# 格式化代码
cargo fmt --all

# 运行 Clippy（代码检查）
cargo clippy --workspace -- -D warnings
```

---

## 🐛 常见问题与解决方案

### 1. 编译错误：trait 未实现

**问题:** `the trait BinaryData is not implemented for ...`

**解决:** 为新类型实现 `BinaryData` trait：
```rust
impl BinaryData for MyType {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        // 实现编码逻辑
    }
    
    fn decode(reader: &mut dyn Read) -> Result<Self> {
        // 实现解码逻辑
    }
}
```

### 2. 连接立即断开

**问题:** 客户端连接后立即断开，服务器报错

**可能原因:**
- 帧格式不匹配（长度前缀错误）
- 消息类型标签未识别
- 解码过程中 EOF

**调试方法:**
```rust
// 在 handle_connection() 中添加详细日志
match conn.read_c2s().await {
    Ok(msg) => tracing::debug!("Received: {:?}", msg),
    Err(e) => tracing::error!("Read error: {:#}", e),
}
```

### 3. 测试失败：EOF 错误

**问题:** 单元测试中 `decode()` 返回 EOF 错误

**可能原因:**
- 编码后的数据不完整
- 解码时读取位置错误

**解决:** 使用 `Cursor` 包装数据并检查位置：
```rust
let mut buf = Vec::new();
msg.encode(&mut buf)?;
let mut cursor = Cursor::new(buf);
let decoded = C2SMessage::decode(&mut cursor)?;
```

### 4. Tokio 运行时错误

**问题:** `there is no reactor running`

**解决:** 确保在 `#[tokio::main]` 或 `Runtime::new()` 内调用异步函数

---

## 📝 开发阶段计划

### Phase 1: 基础框架与协议层 ✅ (已完成)
- ✅ ULEB128 编解码
- ✅ 协议消息定义
- ✅ TCP 连接封装
- ✅ 基础服务器

**验证:** 10 个单元测试通过 + Ping-Pong 集成测试通过

### Phase 2: 认证与会话管理 🚧 (当前)
- [ ] Session 数据结构
- [ ] SessionManager (DashMap)
- [ ] 外部认证 API 集成
- [ ] 心跳机制（Ping-Pong + 超时检测）
- [ ] 虚吊状态（10 秒重连窗口）

**目标:** 完整的认证流程 + 会话管理

### Phase 3: 房间管理与游戏状态机 ⏳
- [ ] Room 数据结构
- [ ] RoomManager
- [ ] 游戏状态机（SelectChart → WaitForReady → Playing → Finished）
- [ ] 消息广播
- [ ] 房主转移

**目标:** 多玩家房间创建、加入、准备、开始游戏

### Phase 4: 数据转发与优化 ⏳
- [ ] Touch/Judge 事件转发
- [ ] 性能优化（字节复用、批量发送）
- [ ] 结构化日志埋点
- [ ] 错误处理统一
- [ ] 压力测试（100+ 连接）

**目标:** 实时游戏数据转发 + 生产级性能

---

## 🔧 代码风格指南

### Rust 惯例
- 使用 `snake_case` 命名函数和变量
- 使用 `PascalCase` 命名类型和 trait
- 使用 `SCREAMING_SNAKE_CASE` 命名常量
- 优先使用 `?` 操作符传播错误
- 优先使用 `Result<T>` 而非 `panic!()`

### 异步代码
```rust
// 好的做法
pub async fn read_message(&mut self) -> Result<C2SMessage> {
    let data = self.read_frame().await?;
    C2SMessage::decode(&mut &data[..])
}

// 避免阻塞调用
// ❌ std::thread::sleep(Duration::from_secs(1));
// ✅ tokio::time::sleep(Duration::from_secs(1)).await;
```

### 错误处理
```rust
// 库代码：使用 thiserror
#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    #[error("Invalid message type: {0}")]
    InvalidType(u8),
}

// 应用代码：使用 anyhow
pub async fn handle_connection() -> anyhow::Result<()> {
    let conn = Connection::new(socket)?;
    // ...
    Ok(())
}
```

---

## 📊 性能注意事项

1. **避免频繁分配:** 使用 `bytes::BytesMut` 复用缓冲区
2. **避免锁竞争:** 使用 `DashMap` 或 Actor 模式
3. **TCP_NODELAY:** 已启用，降低延迟
4. **批量操作:** 考虑批量发送小消息
5. **异步优先:** 使用 `tokio::spawn` 而非线程

---

## 📖 参考资源

- [Tokio 文档](https://tokio.rs)
- [Tracing 文档](https://docs.rs/tracing)
- [Rust 异步编程](https://rust-lang.github.io/async-book/)
- [phira-mp 原始实现](https://github.com/TeamFlos/phira-mp)
- [ULEB128 编码规范](https://en.wikipedia.org/wiki/LEB128)

---

## 💡 提示：向 AI 助手提问

当你向 AI 助手（如 Claude）提问时，建议包含：
- 具体的文件路径
- 相关的错误信息
- 你已经尝试的方案
- 期望的行为

**示例提问:**
> "在 rsphira-mp-server/src/main.rs 中，我想实现 CreateRoom 消息的处理逻辑。应该如何设计 Room 数据结构？需要使用 DashMap 来存储房间吗？"

---

**最后更新:** 2026-06-14  
**维护者:** AI 助手 + 开发者
