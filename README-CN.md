# rsphira-mp

🎮 Rust 实现的 Phira 多人游戏服务器 - 高性能、类型安全、异步架构

[English](README.md) | [简体中文](README-CN.md)

---

## ✨ 特性

- ⚡ **高性能异步架构** - 基于 Tokio 异步运行时，支持数千并发连接
- 🔒 **内存安全保证** - Rust 编译器保证零成本抽象和线程安全
- 🎯 **类型安全协议** - 自定义二进制协议，编译期类型检查
- 📦 **模块化设计** - 清晰的 crate 划分，易于维护和扩展
- 🔌 **插件系统** - (规划中) 支持动态插件加载
- 📊 **结构化日志** - 基于 Tracing 的高性能日志系统
- 🌐 **跨平台支持** - Windows / Linux / macOS

## 📦 项目结构

```
rsphira-mp/
├── rsphira-mp-common/        # 协议和网络层
│   ├── src/
│   │   ├── binary.rs         # ULEB128 编解码
│   │   ├── protocol.rs       # 协议消息定义
│   │   ├── connection.rs     # TCP 连接封装
│   │   └── types.rs          # 共享数据类型
│   └── Cargo.toml
├── rsphira-mp-server/        # 服务器核心
│   ├── src/
│   │   └── main.rs           # 服务器入口
│   ├── examples/             # 示例代码
│   │   └── test_client.rs    # 测试客户端
│   └── Cargo.toml
├── docs/                     # 文档 (规划中)
├── config/                   # 配置模板 (规划中)
├── data/                     # 数据目录 (规划中)
└── Cargo.toml               # Workspace 配置
```

## 🚀 快速开始

### 前置要求

- Rust 1.96.0 或更高版本
- Cargo 包管理器

### 安装

```bash
# 克隆仓库
git clone https://github.com/yourusername/rsphira-mp.git
cd rsphira-mp

# 构建项目
cargo build --release

# 运行服务器
cargo run --release --bin rsphira-mp-server
```

### 开发模式

```bash
# 安装开发工具
cargo install cargo-watch

# 自动重新编译和运行
cargo watch -x 'run --bin rsphira-mp-server'

# 运行测试
cargo test --workspace

# 运行测试客户端
cargo run --example test_client
```

## 📝 配置

创建 `.env` 文件（参考 `.env.example`）：

```env
# 服务器配置
SERVER_HOST=0.0.0.0
SERVER_PORT=12345

# 认证配置
PHIRA_API_URL=https://phira.5wyxi.com

# 日志级别
RUST_LOG=rsphira_mp_server=debug,info
```

## 🏗️ 架构

### 核心模块

- **rsphira-mp-common** - 协议定义、ULEB128 编解码、TCP 连接封装
- **rsphira-mp-server** - 服务器主逻辑、会话管理、房间系统

### 技术栈

- **Tokio** - 异步运行时
- **Tracing** - 结构化日志
- **DashMap** - 并发哈希表
- **Serde** - 序列化框架
- **Anyhow/Thiserror** - 错误处理

## 📖 文档

- [架构设计](docs/ARCHITECTURE.md) (规划中)
- [开发指南](docs/DEVELOPMENT.md) (规划中)
- [协议规范](docs/PROTOCOL.md) (规划中)
- [API 文档](docs/API.md) (规划中)
- [AI 助手指南](CLAUDE.md)

## 🧪 测试

```bash
# 运行所有测试
cargo test --workspace

# 运行特定测试
cargo test --package rsphira-mp-common

# 查看测试覆盖率 (需要安装 cargo-tarpaulin)
cargo install cargo-tarpaulin
cargo tarpaulin --workspace
```

## 🔄 开发状态

当前版本：**0.1.0 - Phase 1 完成**

- ✅ Phase 1: 基础框架与协议层 ([总结](PHASE1_SUMMARY.md))
- 🚧 Phase 2: 认证与会话管理 (即将开始)
- ⏳ Phase 3: 房间管理与游戏状态机
- ⏳ Phase 4: 数据转发与优化

详见 [实施计划](.claude/plans/velvety-tinkering-hoare.md)

## 🤝 贡献

欢迎贡献！请遵循以下步骤：

1. Fork 本仓库
2. 创建特性分支 (`git checkout -b feature/AmazingFeature`)
3. 提交更改 (`git commit -m 'Add some AmazingFeature'`)
4. 推送到分支 (`git push origin feature/AmazingFeature`)
5. 开启 Pull Request

## 📄 许可证

本项目采用 MIT 许可证 - 详见 [LICENSE](LICENSE) 文件

## 🙏 致谢

本项目参考了以下开源项目：
- [phira-mp](https://github.com/TeamFlos/phira-mp) - 原始 Rust 实现
- [phira-mp-nodejsver](https://github.com/chuzouX/phira-mp-nodejsver) - Node.js 版本

## 📬 联系方式

- 提交 Issue: [GitHub Issues](https://github.com/yourusername/rsphira-mp/issues)
- 讨论区: [GitHub Discussions](https://github.com/yourusername/rsphira-mp/discussions)

---

**注意**: 本项目目前处于早期开发阶段，API 可能会发生变化。不建议在生产环境使用。
