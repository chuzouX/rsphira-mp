# 架构设计

rsphira-mp 是一个高性能、类型安全的 Rust 多人游戏服务器。

---

## 📋 目录

- [系统架构](#系统架构)
- [核心模块](#核心模块)
- [数据流](#数据流)
- [并发模型](#并发模型)
- [状态管理](#状态管理)
- [设计决策](#设计决策)

---

## 系统架构

### 整体架构

```
┌─────────────────────────────────────────────────────────┐
│                      rsphira-mp                         │
├─────────────────────────────────────────────────────────┤
│                                                          │
│  ┌──────────────┐        ┌─────────────────────────┐   │
│  │   TCP 层     │───────▶│   连接处理（Tokio）     │   │
│  │  (0.0.0.0)   │        │   - 异步 I/O            │   │
│  └──────────────┘        │   - tokio::select!      │   │
│                          └─────────────────────────┘   │
│                                     │                    │
│                                     ▼                    │
│                          ┌─────────────────────────┐   │
│                          │   消息路由               │   │
│                          │   (handle_message)       │   │
│                          └─────────────────────────┘   │
│                                     │                    │
│                ┌────────────────────┼─────────────────┐ │
│                ▼                    ▼                 ▼ │
│   ┌────────────────┐   ┌────────────────┐  ┌──────────┐│
│   │ SessionManager │   │  RoomManager   │  │ AuthSvc  ││
│   │  (DashMap)     │   │   (DashMap)    │  │ (Reqwest)││
│   └────────────────┘   └────────────────┘  └──────────┘│
│            │                     │                       │
│            ▼                     ▼                       │
│   ┌────────────────┐   ┌────────────────┐              │
│   │    Session     │   │     Room       │              │
│   │  - 状态        │   │  - 玩家列表    │              │
│   │  - 消息通道    │   │  - 游戏状态    │              │
│   └────────────────┘   └────────────────┘              │
│                                                          │
└─────────────────────────────────────────────────────────┘
```

### 分层架构

```
┌────────────────────────────────────────┐
│        应用层（main.rs）               │
│  - 连接管理                            │
│  - 消息路由                            │
│  - 业务逻辑                            │
├────────────────────────────────────────┤
│        业务层（session, room, auth）   │
│  - 会话管理                            │
│  - 房间管理                            │
│  - 认证服务                            │
├────────────────────────────────────────┤
│        协议层（rsphira-mp-common）     │
│  - 消息定义                            │
│  - 编解码                              │
│  - TCP 封装                            │
├────────────────────────────────────────┤
│        传输层（Tokio）                 │
│  - 异步 I/O                            │
│  - 网络通信                            │
└────────────────────────────────────────┘
```

---

## 核心模块

### 1. rsphira-mp-common（协议库）

**职责:** 提供协议定义和网络通信基础设施

**组件:**
- `binary.rs` - ULEB128 编解码
- `protocol.rs` - 消息定义（C2S/S2C）
- `connection.rs` - TCP 连接封装
- `types.rs` - 共享数据类型

**关键设计:**
- 零成本抽象（trait-based）
- 类型安全的编解码
- 帧格式：`[长度][类型][数据]`

### 2. Session 模块（session.rs）

**职责:** 管理客户端会话

**数据结构:**
```rust
pub struct Session {
    id: Uuid,
    addr: SocketAddr,
    user: RwLock<Option<UserInfo>>,
    state: RwLock<SessionState>,
    last_ping: RwLock<Instant>,
    message_tx: Option<mpsc::UnboundedSender<S2CMessage>>,
}
```

**状态机:**
```
Connected → Authenticated → InRoom → Suspended
     ↓                ↓         ↓
     └────────────────┴─────────┴─→ Removed
```

**SessionManager:**
- 使用 `DashMap` 存储所有会话
- 支持按 ID 和 user_id 查询
- 自动清理超时和虚吊会话

### 3. Room 模块（room/）

**职责:** 管理游戏房间和游戏状态

**数据结构:**
```rust
pub struct Room {
    id: String,
    config: RwLock<RoomConfig>,
    owner_id: RwLock<String>,
    state: RwLock<GameState>,
    players: DashMap<String, PlayerState>,
    chart_id: RwLock<Option<String>>,
    // ...
}
```

**游戏状态机:**
```
SelectChart → WaitForReady → Playing → Finished
     ↑            ↑              ↓
     └────────────┴──────────────┘
```

**RoomManager:**
- 使用 `DashMap` 存储所有房间
- 生成唯一房间 ID（6 位防混淆字符）
- 自动清理空房间和闲置房间

### 4. 认证模块（auth.rs）

**职责:** 与外部 API 集成，验证用户身份

**流程:**
```
Client → Auth {token} → AuthService
                            ↓
                     GET /me (Bearer token)
                            ↓
                       Phira API
                            ↓
                     PhiraUser {id, name}
                            ↓
                     AuthResult → Client
```

**实现细节:**
- 使用 `reqwest` 发送 HTTP 请求
- 10 秒超时
- Bearer token 认证

---

## 数据流

### 连接建立流程

```
1. TCP 连接
   Client → Server: TCP handshake
   ↓
2. 创建会话
   Server: 
     - 创建 Session
     - 创建消息通道 (mpsc)
     - 添加到 SessionManager
   ↓
3. 启动连接处理任务
   tokio::spawn(handle_connection)
     ├─ 读取客户端消息
     └─ 接收广播消息
```

### 消息处理流程

```
1. 接收消息
   Connection::read_c2s() → C2SMessage
   ↓
2. 路由消息
   handle_message(msg) 
   ↓
3. 业务处理
   match msg {
     Ping → update_ping() → send Pong
     Auth → verify_token() → send AuthResult
     CreateRoom → create_room() → send RoomCreated
     // ...
   }
   ↓
4. 广播（如需要）
   room.broadcast(msg) 
     → session.send_message(msg)
       → mpsc channel
         → tokio::select! 接收
           → Connection::write_s2c()
```

### 断线处理流程

```
1. 检测断线
   Connection::read_c2s() → Err (EOF/Connection reset)
   ↓
2. 判断虚吊
   if in_room && is_in_game {
       session.suspend()  // 保留 10 秒
   } else {
       cleanup_session()  // 立即清理
   }
   ↓
3. 清理房间
   if not suspended {
       room.remove_player()
       broadcast PlayerLeft
       if owner_leaving {
           transfer_ownership() or remove_room()
       }
   }
   ↓
4. 移除会话
   if not suspended {
       sessions.remove(session_id)
   }
```

---

## 并发模型

### Tokio 异步运行时

```
┌─────────────────────────────────────────┐
│         Tokio Runtime                   │
├─────────────────────────────────────────┤
│                                          │
│  ┌──────────┐  ┌──────────┐  ┌────────┐│
│  │ Task 1   │  │ Task 2   │  │ Task N ││
│  │ (Client) │  │ (Client) │  │ (...)  ││
│  └──────────┘  └──────────┘  └────────┘│
│                                          │
│  ┌──────────────────────────────────┐  │
│  │  Heartbeat Monitor Task          │  │
│  │  (每 5 秒检查一次)                │  │
│  └──────────────────────────────────┘  │
│                                          │
└─────────────────────────────────────────┘
```

### 并发安全

**无锁数据结构:**
- `DashMap` - SessionManager、RoomManager
- `mpsc::unbounded_channel` - 消息发送

**锁保护:**
- `RwLock` - Session 状态、Room 状态
- 读多写少场景优化

**消息通道:**
```rust
// 每个连接独立通道
let (tx, rx) = mpsc::unbounded_channel();

// 发送端存储在 Session
session.message_tx = Some(tx);

// 接收端在连接处理循环
tokio::select! {
    msg = conn.read_c2s() => { /* 处理客户端消息 */ }
    Some(msg) = rx.recv() => { /* 发送广播消息 */ }
}
```

### 任务隔离

每个连接独立任务：
```rust
tokio::spawn(async move {
    handle_connection(socket, session_id, ...).await
});
```

优势：
- 独立失败域（一个连接崩溃不影响其他）
- 自动负载均衡（Tokio 调度器）
- 简化错误处理

---

## 状态管理

### 全局状态

```rust
pub struct ServerState {
    pub sessions: Arc<SessionManager>,
    pub rooms: Arc<RoomManager>,
}
```

**共享方式:** `Arc` 引用计数

**访问模式:**
- 多读少写（DashMap 内部优化）
- 跨任务安全共享

### 会话状态

```rust
pub enum SessionState {
    Connected,
    Authenticated,
    InRoom { room_id: String },
    Suspended { since: Instant },
}
```

**转换规则:**
- Connected → Authenticated（认证成功）
- Authenticated → InRoom（加入房间）
- InRoom → Authenticated（离开房间）
- InRoom → Suspended（游戏中断线）

### 房间状态

```rust
pub enum GameState {
    SelectChart,
    WaitForReady,
    Playing,
    Finished,
}
```

**转换规则:**
- SelectChart → WaitForReady（选择谱面）
- WaitForReady → Playing（所有玩家准备/房主开始）
- Playing → Finished（所有玩家完成）
- Playing/WaitForReady → SelectChart（中止）
- Finished → SelectChart（重新开始）

---

## 设计决策

### 1. 为什么选择自定义二进制协议？

**原因:**
- 性能：二进制比 JSON/Text 更紧凑
- 延迟：无需解析文本
- 类型安全：编译期验证

**权衡:**
- 调试：需要专门工具
- 兼容性：需要维护协议版本

### 2. 为什么使用 ULEB128？

**原因:**
- 小整数更紧凑（0-127 仅 1 字节）
- 变长编码节省空间
- 标准编码，易于实现

**权衡:**
- 大整数略有开销
- 需要额外编解码逻辑

### 3. 为什么使用 DashMap？

**原因:**
- 无锁并发访问
- 读写性能优秀
- API 简洁

**权衡:**
- 比标准 HashMap 略大
- 不保证顺序

### 4. 为什么使用消息通道？

**原因:**
- 解耦发送和接收
- 自动背压控制
- 简化广播实现

**权衡:**
- 内存开销（每个连接一个通道）
- 消息复制开销

### 5. 为什么使用虚吊状态？

**原因:**
- 游戏中断线可恢复
- 提升用户体验
- 避免游戏中断

**权衡:**
- 占用服务器资源
- 复杂度增加

---

## 性能优化

### 已实现

1. **TCP_NODELAY** - 禁用 Nagle 算法，降低延迟
2. **异步 I/O** - 高并发支持
3. **无锁数据结构** - DashMap
4. **零拷贝消息** - Arc 引用
5. **帧协议** - 明确边界，避免粘包

### 可优化

1. **缓冲区复用** - 使用 `bytes::BytesMut`
2. **批量发送** - 合并小消息
3. **压缩** - LZ4/Zstd 压缩大消息
4. **连接池** - 复用 HTTP 连接（认证）
5. **内存池** - 复用对象

---

## 扩展性

### 水平扩展

**多进程部署:**
```
Client → Load Balancer → Server 1
                      → Server 2
                      → Server N
```

**挑战:**
- 房间分布（需要房间路由）
- 会话粘性（需要会话迁移）

**解决方案:**
- Redis 共享状态
- 一致性哈希路由

### 垂直扩展

**单机优化:**
- 增加 Tokio 工作线程
- 优化内存使用
- 使用更快的硬件

**瓶颈:**
- CPU（加解密、压缩）
- 网络（带宽、延迟）
- 内存（会话数、房间数）

---

## 监控与可观测性

### 日志

使用 `tracing` 框架：
```rust
info!("New connection from {}", addr);
warn!("Session {} timed out", session_id);
error!("Failed to send message: {}", error);
```

**日志级别:**
- TRACE: 详细调试信息
- DEBUG: 调试信息
- INFO: 一般信息
- WARN: 警告
- ERROR: 错误

### 指标（规划中）

建议收集：
- 活跃连接数
- 活跃房间数
- 消息吞吐量
- 平均延迟
- 错误率

**工具:** Prometheus + Grafana

---

## 安全考虑

### 已实现

1. **认证** - Bearer token 验证
2. **权限控制** - 房主操作限制
3. **超时** - 10 秒无活动断开
4. **消息大小限制** - 2MB

### 待加强

1. **速率限制** - 防止滥用
2. **IP 封禁** - 封禁恶意 IP
3. **输入验证** - 严格验证所有输入
4. **加密** - TLS 支持
5. **审计日志** - 记录敏感操作

---

## 参考资料

- [Tokio 文档](https://tokio.rs)
- [Rust 异步编程书](https://rust-lang.github.io/async-book/)
- [DashMap 文档](https://docs.rs/dashmap)
- [Tracing 文档](https://docs.rs/tracing)
