# CodeBuddy2API Desktop（Windows 桌面版）

基于当前项目（CodeBuddy2API fork）的 Windows 桌面外壳：

- **托盘常驻**：启动后系统托盘出现图标，单击显示主界面，右键菜单可退出；
- **内嵌管理台**：主窗口直接加载本服务的管理台（Vue 界面），无需浏览器；
- **后端托管**：Python 后端作为子进程随应用启动、随应用退出（进程树整体终止）；
- **首次运行引导**：第一次启动在窗口内设置 admin 密码（PBKDF2 哈希写入 `%APPDATA%\CodeBuddy2API\secrets\users.txt`，与后端格式一致）；
- **自动端口**：每次启动自动挑选空闲端口（也可由用户环境变量覆盖上游配置）。

## 目录结构

```
desktop/
├── splash/                        # Tauri 内置启动页（首次设置密码 / 启动等待）
├── src-tauri/
│   ├── icons/                     # 应用与托盘图标
│   ├── capabilities/default.json
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── main.rs                # 托盘/窗口/IPC/健康探测
│       ├── backend.rs             # 后端进程探测与树终止
│       └── password.rs            # PBKDF2-SHA256（与 src/password_hashing.py 一致）
├── codebuddy2api-backend.spec     # PyInstaller 后端打包配置
├── build.ps1                      # 一键构建便携版
└── README.md
```

## 运行数据位置

桌面版不写仓库目录，全部数据在 `%APPDATA%\CodeBuddy2API\`：

```
data\codebuddy2api.sqlite3   # API Key / 设置 / 统计
data\credentials\...         # CodeBuddy 凭证（按用户隔离）
secrets\users.txt            # 管理台用户（PBKDF2）
logs\backend.log             # 后端日志
```

> 这与命令行方式（`venv\Scripts\python.exe web.py`，数据在仓库 `data/`）**互不共享**，
> 登录凭证需要分别在两处添加。想用同一套数据，可在用户环境变量里设置
> `CODEBUDDY_DATA_DIR` 与 `CODEBUDDY_USERS_FILE` 指向同一位置（桌面版会尊重已存在的环境变量）。

## 上游配置

桌面版默认注入：`CODEBUDDY_API_ENDPOINT=https://unvcoding.copilot.qq.com`、
模型列表 `deepseek-v4-flash,glm-5.1,kimi-k2.6,minimax-m2.7`。
如需覆盖，在**用户环境变量**中设置同名变量（已设置的环境变量不会被桌面版覆盖）。

## 构建

前置：Rust（GNU 工具链即可，无需 MSVC）、Node/pnpm 非必需（tauri-cli 走 npm 全局）、
Python venv（含 pyinstaller）。中国网络：cargo 用 TUNA sparse 镜像（`~/.cargo/config.toml`），
rustup 用 `RUSTUP_DIST_SERVER=https://mirrors.tuna.tsinghua.edu.cn/rustup`。

```powershell
desktop\build.ps1
```

产物：`desktop\release\CodeBuddy2API\`（CodeBuddy2API.exe + backend\codebuddy2api-backend.exe），
整个目录拷贝到任意机器即可运行。

## 开发调试

```powershell
cd desktop\src-tauri
cargo run   # 开发模式：自动探测仓库内 venv\Scripts\python.exe web.py
```

后端日志：`%APPDATA%\CodeBuddy2API\logs\backend.log`。

## 已知限制（MVP）

- 未做单实例保护：请勿同时开启两个桌面版（会各占一个端口、各自挂一个后端）；
- 关闭主窗口 = 隐藏到托盘，后端保持运行；彻底退出请用托盘右键菜单「退出（停止服务）」；
- NSIS 安装包待网络条件允许时再接入（当前为便携版）。
