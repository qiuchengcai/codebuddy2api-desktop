#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod password;

use std::{
    fs::{self, File},
    net::{TcpListener, TcpStream},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State,
};

use backend::{detect_backend_command, BackendCommand, BackendProcess, CREATE_NO_WINDOW};

const UPSTREAM_ENDPOINT: &str = "https://unvcoding.copilot.qq.com";
const UPSTREAM_ALLOWED: &str = "https://unvcoding.copilot.qq.com,https://copilot.tencent.com,https://www.codebuddy.ai";
const DEFAULT_MODELS: &str = "deepseek-v4-flash,glm-5.1,kimi-k2.6,minimax-m2.7";

struct AppState {
    backend: Mutex<Option<BackendProcess>>,
    port: u16,
    data_dir: PathBuf,
    backend_cmd: BackendCommand,
}

fn find_free_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .ok()
        .and_then(|listener| listener.local_addr().ok())
        .map(|addr| addr.port())
        .unwrap_or(8001)
}

fn app_data_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("CodeBuddy2API")
}

fn users_file(data_dir: &PathBuf) -> PathBuf {
    data_dir.join("secrets").join("users.txt")
}

/// 仅当用户进程环境未显式设置时才注入默认上游配置，便于高级用户覆盖。
fn set_env_if_absent(cmd: &mut Command, key: &str, value: &str) {
    if std::env::var(key).is_err() {
        cmd.env(key, value);
    }
}

#[tauri::command]
fn get_startup_state(state: State<'_, AppState>) -> serde_json::Value {
    app_log(&state.data_dir, &format!("get_startup_state called, port={}", state.port));
    serde_json::json!({
        "needs_setup": !users_file(&state.data_dir).exists(),
        "port": state.port,
    })
}

#[tauri::command]
fn setup_admin(password: String, state: State<'_, AppState>) -> Result<(), String> {
    let file = users_file(&state.data_dir);
    if file.exists() {
        return Err("管理员用户已存在".to_string());
    }
    if password.chars().count() < 6 {
        return Err("密码至少需要 6 个字符".to_string());
    }
    let hash = password::hash_password(&password);
    let parent = file.parent().ok_or("用户目录解析失败")?;
    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    let tmp = file.with_extension("txt.tmp");
    fs::write(&tmp, format!("admin:{hash}\n")).map_err(|e| format!("写入失败：{e}"))?;
    fs::rename(&tmp, &file).map_err(|e| format!("保存失败：{e}"))?;
    Ok(())
}

fn app_log(data_dir: &PathBuf, message: &str) {
    let path = data_dir.join("logs").join("app.log");
    let _ = fs::create_dir_all(path.parent().unwrap_or(&PathBuf::from(".")));
    let line = format!("{}\n", message);
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[tauri::command]
fn start_backend(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    {
        let mut guard = state
            .backend
            .lock()
            .map_err(|_| "后端状态锁异常".to_string())?;
        if guard.is_none() {
            app_log(
                &state.data_dir,
                &format!(
                    "start_backend: program={:?} args={:?} cwd={:?} port={}",
                    state.backend_cmd.program,
                    state.backend_cmd.args,
                    state.backend_cmd.current_dir,
                    state.port
                ),
            );
            let log_dir = state.data_dir.join("logs");
            let _ = fs::create_dir_all(&log_dir);
            let log_file = File::create(log_dir.join("backend.log")).map_err(|e| {
                app_log(&state.data_dir, &format!("log file error: {e}"));
                e.to_string()
            })?;

            let mut cmd = Command::new(&state.backend_cmd.program);
            cmd.args(&state.backend_cmd.args)
                .current_dir(&state.backend_cmd.current_dir)
                .env("CODEBUDDY_HOST", "127.0.0.1")
                .env("CODEBUDDY_PORT", state.port.to_string())
                .env("CODEBUDDY_USERS_FILE", users_file(&state.data_dir))
                .env("CODEBUDDY_DATA_DIR", state.data_dir.join("data"))
                .env("CODEBUDDY_LOG_LEVEL", "INFO")
                .stdout(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?))
                .stderr(Stdio::from(log_file))
                .creation_flags(CREATE_NO_WINDOW);
            set_env_if_absent(&mut cmd, "CODEBUDDY_API_ENDPOINT", UPSTREAM_ENDPOINT);
            set_env_if_absent(&mut cmd, "CODEBUDDY_ALLOWED_API_ENDPOINTS", UPSTREAM_ALLOWED);
            set_env_if_absent(&mut cmd, "CODEBUDDY_MODELS", DEFAULT_MODELS);

            match cmd.spawn() {
                Ok(child) => {
                    app_log(&state.data_dir, &format!("backend spawned pid={}", child.id()));
                    *guard = Some(BackendProcess { child });
                }
                Err(e) => {
                    app_log(&state.data_dir, &format!("backend spawn error: {e}"));
                    return Err(format!("后端启动失败：{e}"));
                }
            }
        }
    }

    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        if TcpStream::connect(("127.0.0.1", state.port)).is_ok() {
            return Ok(serde_json::json!({ "ok": true, "port": state.port }));
        }
        {
            let mut guard = state
                .backend
                .lock()
                .map_err(|_| "后端状态锁异常".to_string())?;
            if let Some(process) = guard.as_mut() {
                if let Ok(Some(status)) = process.child.try_wait() {
                    return Err(format!(
                        "后端进程已退出（code: {status}），请查看日志：{}",
                        state.data_dir.join("logs").join("backend.log").display()
                    ));
                }
            }
        }
        if Instant::now() > deadline {
            return Err("后端启动超时，请查看日志".to_string());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn quit_app(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut guard) = state.backend.lock() {
            if let Some(mut process) = guard.take() {
                process.kill_tree();
            }
        }
    }
    app.exit(0);
}

/// 解码内置 ICO 为托盘图标（tauri 2.11 的 Image 只接受原始 RGBA）。
fn load_tray_icon() -> tauri::image::Image<'static> {
    let bytes = include_bytes!("../icons/icon.ico");
    let img = image::load_from_memory(bytes).expect("内置图标解码失败");
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    tauri::image::Image::new_owned(rgba.into_raw(), width, height)
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("仅允许打开 HTTP(S) 链接".to_string());
    }
    // 加引号保护 & 等 cmd 元字符；URL 已由前端 normalizeExternalHttpUrl 校验。
    let quoted = format!("\"{}\"", trimmed.replace('"', ""));
    Command::new("cmd")
        .args(["/C", "start", "", &quoted])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("打开浏览器失败：{e}"))?;
    Ok(())
}

fn main() {
    let port = find_free_port();
    let data_dir = app_data_dir();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let backend_cmd = detect_backend_command(&exe_dir);

    let state = AppState {
        backend: Mutex::new(None),
        port,
        data_dir,
        backend_cmd,
    };
    app_log(
        &state.data_dir,
        &format!(
            "app starting, port={}, backend={:?} {:?}, cwd={:?}",
            state.port, state.backend_cmd.program, state.backend_cmd.args, state.backend_cmd.current_dir
        ),
    );

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_startup_state,
            setup_admin,
            start_backend,
            open_external
        ])
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "显示主界面", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出（停止服务）", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let icon = load_tray_icon();

            TrayIconBuilder::with_id("main-tray")
                .icon(icon)
                .tooltip("CodeBuddy2API")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => quit_app(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // 点关闭按钮 → 最小化到托盘，保持后端运行；彻底退出请用托盘菜单。
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
