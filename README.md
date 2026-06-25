# LiteGuard

> 一个轻量级的 Windows 系统优化助手，专为延长老旧设备使用寿命而设计。

## 功能特性

- **系统监控仪表盘**：实时展示 CPU、内存、交换空间使用率，Top 5 内存占用进程，2 秒自动刷新
- **启动项管理**：读取注册表启动项（HKCU + HKLM），支持一键启用/禁用用户启动项
- **内存管理**：完整进程列表（搜索、排序），安全终止非关键进程（22 个系统进程保护名单）
- **智能建议**：后台每 60 秒采样一次进程数据，基于规则引擎生成个性化优化建议（内存大户检测、空闲后台进程识别、多重量级应用预警）

## 技术栈

| 层级 | 技术 |
|------|------|
| 后端 | Rust (Tauri v2) |
| 前端 | Svelte 5 + TypeScript |
| 数据库 | SQLite (rusqlite) |
| 系统信息 | sysinfo, winreg |
| 包管理 | pnpm |

## 项目结构

```
LiteGuard/
├── src/
│   └── routes/
│       └── +page.svelte      # 前端主页面（4 个 Tab）
├── src-tauri/
│   └── src/
│       ├── lib.rs            # Tauri 入口 + IPC 命令
│       ├── startup.rs        # 注册表启动项管理
│       ├── process.rs        # 进程安全终止
│       ├── database.rs       # SQLite 数据层
│       ├── collector.rs      # 后台数据采集线程
│       └── analyzer.rs       # 智能建议规则引擎
├── static/                   # 静态资源
├── tauri.conf.json           # Tauri 配置
├── package.json
└── pnpm-lock.yaml
```

## 开发环境

### 前置要求

- [Node.js](https://nodejs.org/) (v18+)
- [pnpm](https://pnpm.io/) (`npm install -g pnpm`)
- [Rust](https://www.rust-lang.org/tools/install) (stable, MSVC 工具链推荐)
- Windows 10/11

### 启动开发服务器

```bash
pnpm install
pnpm tauri dev
```

### 构建发布版本

```bash
pnpm tauri build
```

生成的安装包位于 `src-tauri/target/release/bundle/`。

## 推荐 IDE

[VS Code](https://code.visualstudio.com/) + [Svelte](https://marketplace.visualstudio.com/items?itemName=svelte.svelte-vscode) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## 许可证

MIT
