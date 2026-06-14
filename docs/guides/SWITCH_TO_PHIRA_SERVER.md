# 快速切换到新服务器

## ⚠️ 重要提示

你刚才运行的是 **validation-server**（验证服务器），它只实现了基础功能。

要使用完整功能，需要运行 **phira-server**（完整服务器）。

---

## 🔄 切换步骤

### 1. 停止当前服务器

按 `Ctrl+C` 停止 validation-server

### 2. 运行新服务器

```bash
# 方法 1：使用 cargo run
cargo run --bin phira-server

# 方法 2：使用构建好的二进制
./target/debug/phira-server
```

### 3. 重新连接客户端

Phira 客户端重新连接到 `127.0.0.1:12345`

---

## 📋 服务器对比

| 功能 | validation-server | phira-server |
|------|------------------|-------------|
| Ping/Pong | ✅ | ✅ |
| Authenticate | ✅ Mock | ✅ Mock |
| CreateRoom | ✅ Mock | ✅ 完整 |
| JoinRoom | ✅ Mock | ✅ 完整 |
| SelectChart | ❌ | ✅ |
| Ready | ❌ | ✅ |
| RequestStart | ❌ | ✅ |
| Played | ❌ | ✅ |
| Abort | ❌ | ✅ |
| Chat | ✅ Mock | ✅ 完整 |
| 房间管理 | ❌ | ✅ |
| 游戏流程 | ❌ | ✅ |
| 消息广播 | ❌ | ✅ |

---

## ✅ 预期输出

运行 `phira-server` 后应该看到：

```
Starting Phira MP Server (Phase 1)...
Protocol: Official Phira v1
Server listening on 0.0.0.0:12345
Waiting for Phira client connections...
```

当客户端发送 SelectChart 时应该看到：

```
SelectChart: 52548 in room XXXXX
Chart 52548 selected in room XXXXX
```

而不是：
```
❌ Unhandled command: SelectChart { id: 52548 }
```

---

## 🚀 现在就切换！

```bash
# 停止旧服务器（Ctrl+C）
# 然后运行：
cargo run --bin phira-server
```
