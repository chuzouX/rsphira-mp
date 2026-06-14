# 验证服务器快速启动指南

## 🎯 目的

验证新实现的 Phira 官方协议 v1 是否正确。

---

## 🚀 启动验证服务器

### 方法 1：使用 cargo run

```bash
cargo run --bin validation-server
```

### 方法 2：使用已构建的二进制

```bash
./target/debug/validation-server
```

### 预期输出

```
Starting rsphira-mp validation server...
Protocol: Phira Official v1
Validation server listening on 0.0.0.0:12345
```

---

## 🧪 测试步骤

### 1. 启动服务器

在第一个终端运行：

```bash
# 启用调试日志
RUST_LOG=debug cargo run --bin validation-server
```

### 2. 连接 Phira 客户端

在 Phira 客户端中：
1. 打开多人模式
2. 设置服务器地址：`127.0.0.1:12345`
3. 尝试连接

### 3. 观察日志

服务器应该显示：

```
New connection from 127.0.0.1:xxxxx
Session created: xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
Handling connection for session xxxxxxxx
Client protocol version: 1
Received X bytes: [...]
Received command: Authenticate { token: "..." }
Authentication successful for xxxxxxxx
```

---

## ✅ 验证成功标志

如果看到以下日志，说明协议正确：

1. ✅ **协议版本读取成功**
   ```
   Client protocol version: 1
   ```

2. ✅ **命令解码成功**
   ```
   Received command: Authenticate { token: "..." }
   ```
   而不是：
   ```
   ❌ Unknown C2S message tag: 22
   ```

3. ✅ **认证响应发送成功**
   ```
   Authentication successful for xxxxxxxx
   ```

4. ✅ **客户端不断开连接**
   - 如果客户端立即断开，说明协议不兼容
   - 如果客户端保持连接，说明协议正确

---

## 🔍 调试信息

### 已实现的功能

- ✅ **Ping/Pong** - 心跳机制
- ✅ **Authenticate** - 认证（Mock 实现）
  - 返回固定用户：id=12345, name="TestUser"
- ✅ **CreateRoom** - 创建房间（Mock 成功）
- ✅ **JoinRoom** - 加入房间（Mock 成功）
- ✅ **Chat** - 聊天消息（Mock 成功）

### 未实现的功能

这些命令会被记录但不会处理：
- SelectChart
- Ready / CancelReady
- RequestStart
- Played
- Abort
- LockRoom / CycleRoom
- Touches / Judges
- GameResult

**这是正常的！** 验证服务器只验证协议格式，不实现完整逻辑。

---

## 📊 预期测试结果

### 成功场景

```
✅ 客户端连接成功
✅ 协议版本匹配 (1)
✅ Authenticate 命令正确解码
✅ 认证响应正确发送
✅ 客户端显示登录成功
✅ 可以尝试创建/加入房间
```

### 失败场景及原因

**场景 1：立即断开连接**
```
❌ Failed to decode ClientCommand
```
**原因：** 协议格式不匹配

**场景 2：命令解码错误**
```
❌ Invalid ClientCommand tag: XX
```
**原因：** 消息标签映射错误

**场景 3：客户端报错**
```
客户端显示：连接失败
```
**原因：** 服务器响应格式错误

---

## 🎯 下一步

### 如果验证成功 ✅

说明协议实现正确！可以继续：
1. 实现完整的业务逻辑
2. 适配房间管理
3. 实现所有功能

**预计时间：** 10-12 小时

### 如果验证失败 ❌

需要调整协议实现：
1. 检查日志中的具体错误
2. 对比 Node.js 版本
3. 修正协议细节

**预计时间：** 2-4 小时

---

## 📝 调试技巧

### 1. 启用详细日志

```bash
RUST_LOG=trace cargo run --bin validation-server
```

### 2. 查看原始字节

日志会显示接收到的原始字节：
```
Received 22 bytes: [01, 14, 42, 69, ...]
```

### 3. 对比 Node.js 版本

如果有问题，可以同时运行 Node.js 版本服务器，对比日志。

---

## 🆘 常见问题

**Q: 客户端连不上？**
A: 检查防火墙，确保端口 12345 开放

**Q: 认证一直失败？**
A: 当前是 Mock 认证，总是成功。如果失败，说明响应格式有问题

**Q: 如何停止服务器？**
A: Ctrl+C

---

## 📞 需要帮助？

如果遇到问题，请提供：
1. 完整的服务器日志
2. 客户端显示的错误信息
3. 网络抓包（如有）

---

**准备好了吗？运行验证服务器并连接 Phira 客户端！** 🚀
