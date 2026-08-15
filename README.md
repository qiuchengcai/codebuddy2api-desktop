# CodeBuddy2API

将 CodeBuddy 上游服务封装为 **OpenAI Chat Completions 兼容接口**，并提供多用户管理台、API Key、上游凭证隔离与自动轮换。本项目在 [IceeAn/codebuddy2api](https://github.com/IceeAn/codebuddy2api)（原 [xueyue33/codebuddy2api](https://github.com/xueyue33/codebuddy2api) 的活跃维护 fork）基础上进行二次开发。

## 本仓库新增内容

- 🐛 **Windows 兼容修复**：修复上游在 Windows 上无法启动的问题（`os.open` 目录 / `fchmod` / 目录 fsync 的平台守卫），见提交 `fix: 修复 Windows 上启动失败`；
- 🕐 **会话延长**：管理台登录会话有效期 7 天 → 365 天（滑动续期），一次登录长期有效；
- ⏰ **时区修复**：补充 `tzdata` 依赖，修复 Windows 上统计页 IANA 时区（如 `Asia/Shanghai`）解析失败；
- 🖥️ **Windows 桌面版**（`desktop/`）：Tauri 2 外壳 + 托盘常驻 + 内嵌管理台 + 后端进程托管 + 首次运行引导 + 系统浏览器 OAuth，后端以 PyInstaller 打包，产出便携版（见 `desktop/README.md`）；
- 📄 `DEV_GUIDE.md`：本机开发环境与踩坑记录。

## 快速开始（命令行方式）

```powershell
python -m venv venv
venv\Scripts\pip install -r requirements.txt
venv\Scripts\python scripts\hash_password.py admin --output secrets\users.txt   # 输入密码
venv\Scripts\python web.py
# 访问 http://127.0.0.1:8001
```

外部客户端接入 `http://127.0.0.1:8001/openai/v1`，使用管理台生成的 `sk-...` API Key。

## 桌面版

```powershell
desktop\build.ps1        # 构建便携版（需要 Rust GNU 工具链 + 完整 mingw 工具集，见 desktop/README.md）
```

产物：`desktop\release\CodeBuddy2API\`（整个文件夹拷走即用）。运行数据位于 `%APPDATA%\CodeBuddy2API\`。

## 自定义上游

默认上游为中国站 `https://copilot.tencent.com`。可通过 `.env` 配置：

```dotenv
CODEBUDDY_API_ENDPOINT=https://your.endpoint.example
CODEBUDDY_ALLOWED_API_ENDPOINTS=https://your.endpoint.example
CODEBUDDY_MODELS=model-a,model-b
```

## 许可与来源

本项目基于 [IceeAn/codebuddy2api](https://github.com/IceeAn/codebuddy2api)（MIT）二次开发，完整保留了上游 Git 提交历史。历史中移除的 `.github/workflows` 等上游 CI 配置仍可从上游仓库获取。
