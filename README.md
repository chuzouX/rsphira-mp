# rsphira-mp

🎮 Rust 实现的 Phira 多人游戏服务器 - 高性能、类型安全、异步架构

[English](README.md) | [简体中文](README-CN.md)

---

## ⚠️ 项目状态

**当前版本：0.1.0 - Alpha 阶段**

- ✅ 协议层完整实现（100%）
- ✅ 基础游戏流程（90%）
- ⏳ 正在调试客户端兼容性
- ⏳ 功能持续完善中

**建议用于：**学习、测试、开发  
**不建议用于：**生产环境

如需立即可用的服务器，请使用：
- [Node.js 版本](https://github.com/chuzouX/phira-mp-nodejsver)
- [Go 版本](https://github.com/Pimeng/gphira-mp-next)

---

## ✨ Features

- ⚡ **高性能异步架构** - 基于 Tokio 异步运行时
- 🔒 **内存安全保证** - Rust 编译器保证零成本抽象和线程安全
- 🎯 **类型安全协议** - 自定义二进制协议，编译期类型检查
- 📦 **模块化设计** - 清晰的 workspace 划分
- 📊 **结构化日志** - 基于 Tracing 的高性能日志系统
- 🌐 **跨平台支持** - Windows / Linux / macOS

## 📦 项目结构

```
rsphira-mp/
├── rsphira-mp-common/         # 协议和网络层
│   ├── protocol_v1.rs         # 官方 Phira 协议实现
│   ├── connection.rs          # TCP 连接封装
│   └── binary.rs              # 二进制编解码
├── rsphira-mp-server/         # 服务器核心
│   ├── main.rs                # 原始实现
│   └── bin/
│       ├── phira_server.rs    # 最新完整实现
│       ├── validation_server.rs # 协议验证服务器
│       └── room_v1.rs         # 房间管理 v1
├── docs/                      # 文档
│   ├── guides/                # 用户指南
│   └── REPOSITORY_DESCRIPTION.md
├── README.md                  # 本文件
└── Cargo.toml                 # Workspace 配置
```

## 🚀 快速开始

### 前置要求

- Rust 1.96.0 或更高版本
- Cargo 包管理器

### 安装

```bash
# 克隆仓库
git clone git@github.com:chuzouX/rsphira-mp.git
cd rsphira-mp

# 构建项目
cargo build --release
```

### 运行服务器

```bash
# 开发模式（带调试日志）
RUST_LOG=debug cargo run --bin phira-server

# 或使用编译好的二进制
./target/release/phira-server
```

### 配置

服务器配置（当前硬编码）：
- 监听地址：`0.0.0.0:12345`
- 协议版本：1
- 最大房间人数：8

### 连接测试

1. 打开 Phira 客户端
2. 进入多人模式
3. 服务器地址：`127.0.0.1:12345`
4. 使用你的 Phira 账号登录

---

## 📚 文档

- [用户指南](docs/guides/) - 使用说明和故障排除
- [仓库描述](docs/REPOSITORY_DESCRIPTION.md) - 项目详细信息

---

## 🎯 功能状态

| 功能 | 状态 | 说明 |
|------|------|------|
| 协议层 | ✅ 100% | 完整的官方协议实现 |
| 用户认证 | ✅ 95% | 集成 Phira API |
| 房间管理 | ✅ 90% | 创建/加入/离开 |
| 游戏流程 | ⏳ 85% | 选谱/准备/开始/完成 |
| 聊天功能 | ✅ 100% | 房间内聊天 |
| 消息广播 | ✅ 100% | 实时状态同步 |
| 断线重连 | ❌ 0% | 未实现 |
| 房主转移 | ⚠️ 60% | 部分实现 |

---

## 🐛 已知问题

1. **客户端兼容性** - 正在调试中
2. **房主转移** - 功能不完整
3. **断线重连** - 未实现
4. **状态边界** - 部分边界情况未处理

详见：[Issues](https://github.com/chuzouX/rsphira-mp/issues)

---

## 🛠️ 开发

### 构建

```bash
# 完整构建
cargo build --workspace

# 运行测试
cargo test --workspace

# 检查代码
cargo clippy --workspace
```

### 架构

```
客户端 <-> TCP Connection <-> Protocol Handler <-> Room Manager
                                      ↓
                            Session Manager
                                      ↓
                              Global State
```

核心组件：
- **protocol_v1.rs** - 二进制协议编解码
- **connection.rs** - TCP 连接和帧处理
- **phira_server.rs** - 主服务器逻辑
- **room_v1.rs** - 房间和玩家管理

---

## 🤝 贡献

欢迎贡献！当前最需要的：

1. **协议调试** - 修复客户端兼容性问题
2. **功能完善** - 实现缺失的功能
3. **测试用例** - 增加单元测试和集成测试
4. **文档改进** - 完善文档和示例

---

## 📄 License

MIT License

---

## 🙏 致谢

- [Phira](https://github.com/TeamFlos/phira) - 官方 Phira 游戏客户端
- [phira-mp-nodejsver](https://github.com/chuzouX/phira-mp-nodejsver) - Node.js 参考实现
- [gphira-mp-next](https://github.com/Pimeng/gphira-mp-next) - Go 参考实现

---

## 📞 联系

- Issues: [GitHub Issues](https://github.com/chuzouX/rsphira-mp/issues)
- Discussions: [GitHub Discussions](https://github.com/chuzouX/rsphira-mp/discussions)

---

**⚠️ 注意：本项目处于早期开发阶段，API 可能随时变更**
