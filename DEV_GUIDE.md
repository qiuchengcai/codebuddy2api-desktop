# CodeBuddy2API 二次开发指南（IceeAn fork 版）

> 本机开发环境搭建于 2026-08-15。代码基线为 [IceeAn/codebuddy2api](https://github.com/IceeAn/codebuddy2api)（活跃维护 fork，v0.2.0+）。
> 原版 xueyue33 的代码保留在 git tag `legacy-xueyue33`，可随时对比。

## 1. 本机环境

| 组件 | 位置/版本 | 说明 |
| --- | --- | --- |
| Python | 3.12.10（用户级，已入 PATH） | `%LOCALAPPDATA%\Programs\Python\Python312` |
| Git | 2.55.0 Portable | `%LOCALAPPDATA%\Programs\Git\cmd` |
| Node.js | v24.19.0 | 前端要求 ≥24.11 ✅ |
| pnpm | 10.29.2（全局） | 项目要求 10.29+ ✅；**不要用 pnpm 11**（不再读 package.json 的 `pnpm.onlyBuiltDependencies`） |
| venv | `venv\` | fastapi 0.141.1 / pydantic 2.13.4 / coverage（含 dev 依赖） |
| 前端产物 | `frontend\dist\` | 已构建；源码在 `frontend\src\`（Vue 3 + Vite 8 + Tailwind 4） |
| 管理台账号 | `admin` / `7d57d9c8bc4432e63041158ca61b78ef` | 存于 `secrets\users.txt`（PBKDF2，已被 gitignore） |
| 运行数据 | `data\` | SQLite + 按用户隔离的凭证目录（gitignore） |
| 上游端点 | **`https://unvcoding.copilot.qq.com`**（自定义代理） | 见 `.env`。已实测该网关全部可用模型：**`deepseek-v4-flash`、`glm-5.1`、`kimi-k2.6`、`minimax-m2.7`**（注意 API 名是 `kimi-k2.6`/`minimax-m2.7`，不是 UI 显示名 K2.6/minimax2.7）；额度接口 404（额度探测显示失败，不影响聊天）；`/v3/config` 不返回模型列表（服务回退用 `CODEBUDDY_MODELS`，此配置为用户级设置，可在管理台「设置」页热更新） |

## 2. 常用命令（项目根目录）

```powershell
# 启动后端（生产构建的前端直接可用）
venv\Scripts\python.exe web.py
# 访问 http://127.0.0.1:8001

# ⚠️ 停止服务：不要在任务管理器里只杀 venv 包装进程！
# venv\Scripts\python.exe 会派生基础解释器子进程（真正的服务进程），
# 只杀包装进程会留下孤儿进程继续占用 8001 端口。
# 正确做法：Ctrl+C（前台运行时），或按进程树结束：
#   taskkill /PID <包装进程PID> /T /F
#   或按端口查：Get-NetTCPConnection -LocalPort 8001 -State Listen

# 前端开发服务器（代理后端 8001，改前端用它）
cd frontend; pnpm run dev

# 前端构建（产物 frontend/dist，后端缺少它会快速失败）
cd frontend; pnpm run build

# 后端测试（TDD：行/分支覆盖率 100% 硬门槛）
$env:CODEBUDDY_LOG_LEVEL='CRITICAL'
venv\Scripts\python.exe -m coverage run -m unittest discover -s tests
venv\Scripts\python.exe -m coverage report

# 前端验证（依次执行）
cd frontend; pnpm run format:check; pnpm run lint; pnpm run build; pnpm run test:coverage

# 新增/改密系统用户
venv\Scripts\python.exe scripts\hash_password.py <用户名> --password <密码> --output secrets\users.txt

# 装依赖（清华镜像）
venv\Scripts\pip.exe install -r requirements-dev.txt -i https://pypi.tuna.tsinghua.edu.cn/simple
```

## 3. Git 工作流

```powershell
# remotes：
#   github      → https://github.com/qiuchengcai/codebuddy2api-desktop.git（本仓库，推送目标）
#   fork-mirror → ghproxy 代理的 IceeAn 仓库（拉取上游更新用）
#   origin/mirror → 原版 xueyue33（仅参考）
git fetch fork-mirror main          # 拉上游更新
git diff main fork-mirror/main      # 查看上游变化

# 推送到 GitHub（注意：GitHub 上 main 的历史已重写去除了 .github/workflows，
# 与本地 feat/desktop-app 同一谱系，直接推送即可）
git push github feat/desktop-app:main
```

> 本机 GitHub 访问必须走系统代理：git 已配置全局代理（`http.proxy = http://127.0.0.1:7897`），
> gh CLI 需要 `HTTPS_PROXY=http://127.0.0.1:7897` 环境变量。
> 登录信息：GitHub 账号 qiuchengcai（gh 设备流登录，凭据存于 Windows 凭据管理器/gh 配置），
> 另有 SSH 密钥 `~/.ssh/id_ed25519`（尚未上传到账号，如需 SSH 推送先 `gh ssh-key add`）。

当前本地分支：`fix/windows-startup`（本机 Windows 兼容修复，见 §5）。

## 4. 架构速览

```
web.py (FastAPI 入口, Uvicorn)
├── /health                      健康检查（无鉴权）
├── frontend_router      /       管理台（要求 frontend/dist 存在，否则快速失败）
├── auth_router          /auth/* 登录/会话（HttpOnly Cookie，滑动续期）
├── codebuddy_auth_router /codebuddy/auth/*  CodeBuddy OAuth 设备流
├── external_openai_router  /openai/v1/*     外部客户端（sk-... API Key）
├── playground_openai_router /api/admin/playground/openai/v1/*  管理台测试（Cookie）
├── admin_router        /api/admin/*        管理 API（凭证/密钥/设置/状态）
├── stats_router        /api/admin/stats/*  持久化统计
└── /docs /redoc /openapi.json              仅管理台会话可访问
```

核心模块（`src/`，共 40 个，均按单一职责拆分）：

| 模块 | 职责 |
| --- | --- |
| `openai_router.py` | 协议入口；`create_openai_compatible_router()` 用同一套逻辑生成「外部/管理台」两个隔离路由 |
| `openai_compat.py` | OpenAI 响应兼容转换（reasoning/content 拆分、tool_call index 补齐） |
| `request_processor.py` | 请求校验与预处理（强制 stream、推理模型/温度覆盖、模型命名空间剥离） |
| `stream_service.py` / `sse.py` | 上游流式请求、SSE 解析、非流式聚合 |
| `codebuddy_api_client.py` | 上游消息格式转换与请求头生成 |
| `codebuddy_oauth.py` | OAuth state 管理、token 解析/保存（与路由分离） |
| `credential_store.py` | 凭证文件安全读写（O_NOFOLLOW、原子写、路径穿越防护） |
| `credential_rotation.py` / `codebuddy_token_manager.py` | 凭证轮换策略与每用户 Token 管理器 |
| `credential_refresh.py` / `credential_quota.py` / `credential_checkin.py` | 后台任务：自动刷新、额度探测、签到 |
| `models_manager.py` | 模型动态发现 + 按用户/凭证隔离的缓存 |
| `sqlite_database.py` | WAL 模式 SQLite、schema 迁移（同一事务） |
| `usage_stats_*.py` / `stats_router.py` | 脱敏统计采集与持久化（90 天明细 + 永久小时汇总） |
| `login_security.py` / `request_limits.py` / `uvicorn_limits.py` | 登录限流、请求体上限、并发容量 |
| `password_hashing.py` / `users_store.py` / `session_store.py` / `api_key_store.py` | 用户/会话/API Key |

一次外部请求的路径：`/openai/v1/chat/completions`（Bearer sk-...）→ `require_api_key_user`（SHA-256 摘要查 API Key）→ `chat_completions`（统计上下文）→ 凭证选择（轮换/手动/过期过滤）→ 请求预处理 → 上游流式（强制 stream=True）→ SSE 归一化 → 流式透传或聚合返回。

## 5. 本机已做的修改（重要）

分支 `fix/windows-startup`（commit 4f42d41）修复了上游在 Windows 上**无法启动**的问题，共 3 处平台守卫，POSIX 行为完全不变：

1. `src/sqlite_database.py` `_prepare_data_directory`：Windows 上跳过 `os.open(directory)`（Windows 不支持打开目录）。
2. `src/sqlite_database.py` `_prepare_database_file` / `_tighten_existing_sidecar_permissions`：Windows 上跳过 `os.fchmod`（无此函数；且 `chmod 0600` 会设置只读属性破坏 SQLite 写入）。
3. `src/credential_store.py` `replace_credential`：Windows 上跳过目录 fsync。

> ⚠️ 上游 CI 只跑 Linux，README 的 Windows 说明从未被验证；其测试套件在 Windows 上无法全绿（本机实测 test_sqlite_database 32 个用例 24 个 error，多与文件句柄/目录打开语义相关）。
> 若将来把这个修复提 PR 给上游，需按 TDD 补测试（如 `mock.patch("src.sqlite_database.os.name", "nt")` 覆盖新分支，保证 100% 覆盖率门槛）；并在 PR 描述中说明 Windows 语义。

## 6. 开发铁律（摘要，全文见 AGENTS.md）

- **TDD + 100% 覆盖率**（后端行/分支、前端 4 项全 100%），改完必须跑对应验证命令。
- **快速失败**：不兜底错误数据；外部接口行为可适当兼容。
- **需求不明就问**：重要选择停下来说明，不要自行推测意图。
- **bug 修复最小修改**；breaking change 后无需兼容旧表/旧字段/旧接口。
- 统计绝不落盘提示词/回答/token/请求头/会话 ID。
- 上游只支持流式：必须 `client.stream()` 增量消费，禁止缓冲完整响应。
- 全局上游 httpx 客户端保持 `trust_env=False`（防止系统代理破坏启动）。
- 凭证操作按 `credential_id` 跟踪，不依赖列表下标。
- 修改前端后依次跑 format:check → lint → build → test:coverage；涉及 chunk 恢复流程必须跑 `pnpm run e2e`。

## 7. Windows 开发坑位备忘

- `os.open()` 打不开目录、没有 `os.fchmod`；写 POSIX 安全代码时先想平台分支（本项目已踩坑，见 §5）。
- `os.chmod(path, 0o600)` 在 Windows 上会设置「只读」文件属性——不是权限语义，别用。
- PowerShell 5.1 写文件默认 ANSI；本项目 Python 源码全部 UTF-8，用 VS Code 等编辑器或显式指定编码。
- 直连 GitHub 被墙：拉代码用 `fork-mirror`（ghproxy），GitHub API（api.github.com）可直连，npm/pip 走 npmmirror/清华镜像。

## 8. Windows 桌面版（feat/desktop-app 分支）

`desktop/` 目录是一个 **Tauri 2 桌面外壳**：托盘常驻、原生窗口内嵌本管理台、自动托管后端进程（随应用启动/退出）、首次运行引导设置 admin 密码、自动分配空闲端口。详见 `desktop/README.md`。

- 构建：`desktop\build.ps1` → 便携版产物 `desktop\release\CodeBuddy2API\`（exe + WebView2Loader.dll + libgcc/libwinpthread + backend\codebuddy2api-backend.exe）。
- 运行数据在 `%APPDATA%\CodeBuddy2API\`（与命令行模式的数据互不共享）。
- 开发调试：`cd desktop\src-tauri; cargo run`（自动探测仓库 venv）。
- **本机工具链坑**：Rust 用 GNU 工具链（免 MSVC）；rustup 的 minimal mingw 组件缺 `dlltool/as/cpp/cc1`，已从清华 MSYS2 镜像补齐到 `%USERPROFILE%\.cargo\bin`（as/dlltool/gcc/cc1 + DLL），gcc 的 cc1 布局在 `%USERPROFILE%\.cargo\lib\gcc\...`；cargo 构建必须保证 `%USERPROFILE%\.cargo\bin` 在 PATH。换机器开发时按 desktop/README.md 重新配。



## 9. Codex 桌面版接入（已配置）

本机 Codex 桌面版（OpenAI Codex 26.810）已接入本服务：

- `C:\Users\31174\.codex\config.toml` 末尾追加了 `[model_providers.codebuddy2api]`（`base_url = http://127.0.0.1:8001/openai/v1`，`env_key = CODEBUDDY2API_KEY`），其余原有配置未动。
- 用户环境变量 `CODEBUDDY2API_KEY` 已设置（管理台 API Key `codex-desktop`）。
- 修改后需**重启 Codex 桌面版**，在模型选择器中切换到 CodeBuddy2API 的模型（deepseek-v4-flash / glm-5.1 / kimi-k2.6 / minimax-m2.7）。
- 已实测 4 个模型均支持流式 + `tools`（函数调用）+ `reasoning_effort`，Codex 智能体可用。
- 注意：① 使用前必须先启动本服务（`venv\Scripts\python.exe web.py`）；② Codex 桌面版偶尔会重写 config.toml，若服务商消失请重新追加上述配置块；③ 若桌面版模型选择器不显示自定义服务商，可用其内置 CLI（与桌面版共用 config.toml）：`C:\Users\31174\AppData\Local\OpenAI\Codex\bin\*\codex.exe`。
