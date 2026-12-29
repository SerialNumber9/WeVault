<div align="center">

# 🛡️ WeVault · 微信文件归档管家

**专为微信 4.x / 3.x 与企业微信打造的本地桌面端聊天文件自动归档、正文全文检索、硬链接无损去重与空间体检工具**

[![License: MIT](https://img.shields.io/badge/License-MIT-10b981.svg)](LICENSE)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![SQLite FTS5](https://img.shields.io/badge/SQLite-FTS5%20Full--Text-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/fts5.html)
[![CI](https://github.com/SerialNumber9/WeVault/actions/workflows/ci.yml/badge.svg)](https://github.com/SerialNumber9/WeVault/actions/workflows/ci.yml)

**100% 本地离线运行 · 零隐私上传 · 零封号风险 · 仅 13 MB 单文件原生桌面应用**

</div>

---

## 为什么做 WeVault？

微信桌面端把不同群聊和私聊的文件按年月平铺塞进深层目录，同一份文件转发多次就会保存多份副本，日积月累占用几十 GB 空间，且很难找回历史文档。现有工具往往只解决单一痛点（要么只删缓存、要么只去重、要么无法搜索文档正文）。

**WeVault** 将**自动归档、正文全文检索、硬链接无损去重、智能打标、实时监听、安全缓存瘦身**整合在一个轻量原生桌面应用中：

| 核心痛点 | WeVault 解决方案 |
| :--- | :--- |
| **微信目录难找、多账号/企业微信分散** | 自动解析微信 4.x (`%APPDATA%\Tencent\xwechat\config\*.ini`)、微信 3.x 注册表、企业微信 (`WXWork`) 及 macOS 容器目录 |
| **旧文件长期撑爆 C 盘** | 按设定超期天数（7/30/90/180 天或自定义）将聊天文件安全移出微信目录，支持 **5 种目录模板** 与 **跨盘 SHA-256 校验安全移动**，随时**按批次一键回滚** |
| **记得文档内容但忘了文件名** | 内置纯 Rust 解析器 + **SQLite FTS5 `trigram` 全文索引**，原生提取 **PDF / Word / Excel / PPT / TXT(UTF-8 & GB18030)** 正文，中文任意子串秒搜并高亮命中片段 |
| **同一文件转发多次占 N 倍空间** | 支持 **NTFS/APFS 硬链接无损去重**（释放 100% 重复空间且微信聊天内仍可正常打开转发），内置**每组必留 1 份**强制安全锁 + 可还原安全隔离区 |
| **不想每次手动整理** | 原生 OS 文件系统**实时监听**新文件增量入库 + **后台定时自动归档** + **Windows 系统托盘常驻 & 开机静默自启** |
| **朋友圈/运行临时缓存冗余** | 独立**安全缓存瘦身**与 **Top 大文件猎手**，严格白名单机制，**绝不触碰数据库与聊天文字记录** |

---

## 界面预览

### 空间体检与总览面板（浅色 / 深色主题）

<table>
  <tr>
    <td><img src="docs/screenshots/dashboard-light.png" alt="WeVault Dashboard Light Mode" /></td>
    <td><img src="docs/screenshots/dashboard-dark.png" alt="WeVault Dashboard Dark Mode" /></td>
  </tr>
  <tr>
    <td align="center"><b>浅色模式</b> · 空间健康环、月度趋势、大文件猎手与安全缓存瘦身</td>
    <td align="center"><b>深色模式</b> · 自适应暗色主题与系统滚动条</td>
  </tr>
</table>

### 多维检索（FTS5 正文全文命中）与 `Ctrl+K` 全局命令面板

<table>
  <tr>
    <td><img src="docs/screenshots/explorer-fts5.png" alt="WeVault FTS5 Full-Text Search" /></td>
    <td><img src="docs/screenshots/command-palette.png" alt="WeVault Command Palette" /></td>
  </tr>
  <tr>
    <td align="center"><b>多维检索</b> · 文件名 / 正文全文 / 类型 / 来源 / 标签 / 时间组合筛选</td>
    <td align="center"><b>全局命令面板 (Ctrl+K)</b> · 任意页面秒搜文件正文或直达快捷操作</td>
  </tr>
</table>

---

## 核心功能一览

1. **全客户端自动识别**：支持 Windows 微信 4.x (`xwechat_files`)、微信 3.x (`WeChat Files`)、企业微信 (`WXWork`) 及 macOS 微信目录，自动处理迁移后的“文档”目录。
2. **安全超期归档引擎**：
   - 严格操作白名单：`msg\file` / `FileStorage\File` / `Cache\File` 及可选视频目录（自动跳过 `.jpg` 视频封面缩略图）。
   - 支持 5 种自定义归档模板：`类型/年月`、`年月/类型`、`账号/类型/年月`、`来源标签/年月`、`仅按年月`。
   - 归档后自动维护 `wevault_manifest.json` 可移植清单；支持 Dry-Run 预览、一键勾选非重复项、可选清理空月份目录、**按批次一键回滚**。
3. **纯 Rust 正文全文检索（SQLite FTS5）**：
   - 支持 `.pdf`、`.docx`、`.xlsx`、`.pptx`、`.txt`、`.md`、`.csv`、`.json`、`.xml` 等格式，自动兼容 UTF-8 / UTF-16 / GB18030 编码。
   - 右侧滑出式**文件详情与预览抽屉**，支持图片内联预览、文档正文预览、重复副本提醒及 CSV 导出。
4. **两阶段极速哈希 + 三模式去重**：
   - 小文件单次读取直出 SHA-256，大文件先做首/中/尾快速指纹再对碰撞组精确计算。
   - 支持 **硬链接无损去重**（通过 Windows `GetFileInformationByHandle` / Unix `inode` 自动识别已硬链接文件避免重复统计）、**安全隔离区**（可随时一键还原）与 **系统回收站**。
5. **智能来源规则 & 可扩展架构**：
   - 内置财务发票、法务合同、招聘人事、演示方案等自动打标规则，支持自定义关键词/扩展名规则。
   - 后端 Rust 抽象了 `SourceResolver` Trait（[source_resolver.rs](src-tauri/src/source_resolver.rs)）并在 SQLite 预留 `source_contact`、`source_chat_name`、`source_chat_type` 字段，方便未来按需挂载微信本地库好友/群聊解析扩展。
6. **自动化与桌面集成**：
   - 基于 `notify` 的原生文件系统**实时监听**（防抖增量建索引）。
   - 后台定时归档（每 6 小时 / 每天定时 / 每周定时）。
   - Windows 系统托盘常驻、开机静默自启（`--minimized`）、全局快捷键（`Ctrl+K` / `F5` / `Esc`）。

---

## 技术架构

```mermaid
flowchart LR
    UI["React 19 + TypeScript + Vite<br/>Command Palette · Inspector · Charts"] <-->|"Tauri v2 Async IPC & Events"| CORE["Rust Core Engine"]
    CORE --> DET["Detector<br/>WeChat 4.x / 3.x / WeCom / macOS"]
    CORE --> WATCH["Live Watcher (notify)<br/>& Tokio Auto-Archive Scheduler"]
    CORE --> SCAN["Two-Stage Hasher (Rayon)<br/>& Pure-Rust Doc Extractor"]
    CORE --> ARCH["Safe Archiver & Rollback<br/>Templates · Manifest · Empty-Dir Clean"]
    CORE --> DEDUP["3-Mode Dedup Engine<br/>Hard Link · Quarantine · Trash"]
    CORE --> DB["Embedded SQLite + FTS5 (trigram)<br/>Files · Batches · Rules · Settings"]
```

---

## 快速开始（开发者构建）

### 环境要求
- **Node.js** 20+ 与 **pnpm** 10+
- **Rust** 1.80+（Windows 需安装 Visual Studio Build Tools & WebView2）

### 本地开发与测试

```bash
# 1. 克隆仓库
git clone https://github.com/SerialNumber9/WeVault.git
cd WeVault

# 2. 安装前端依赖
pnpm install

# 3. 启动 Tauri 桌面端开发模式（热更新）
pnpm tauri dev

# 4. 运行全部 Rust 后端集成测试与严格 Clippy 检查
cd src-tauri
cargo test -- --nocapture
cargo clippy --all-targets -- -D warnings
```

### 构建生产版桌面应用

```bash
# 构建单文件 Release 可执行程序 (src-tauri/target/release/wevault.exe)
pnpm tauri build --no-bundle

# 构建完整 Windows 安装包 (NSIS / MSI)
pnpm tauri build
```

---

## 安全与隐私承诺

- **100% 本地运行**：WeVault 不包含任何遥测、联网上报或云端上传代码，所有索引与正文数据均存储在你本机的应用数据目录。
- **不破坏微信核心数据**：不修改、不解密、不删除微信数据库（`db_storage`）及聊天图片缓存（`msg\attach`），零封号风险。
- **可逆操作设计**：归档支持按批次一键回滚；去重默认推荐无损硬链接或可还原隔离区，所有删除操作均走系统回收站而非静默永久粉碎。

---

## License

本项目基于 [MIT License](LICENSE) 开源。欢迎提交 Issue 或 Pull Request！
