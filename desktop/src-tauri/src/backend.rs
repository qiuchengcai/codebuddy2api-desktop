//! 后端服务进程管理：探测启动命令、拉起进程、按树终止。
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};

/// 隐藏控制台窗口（CREATE_NO_WINDOW）。
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 启动后端所需的完整命令行。
pub struct BackendCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub current_dir: PathBuf,
}

pub struct BackendProcess {
    pub child: Child,
}

impl BackendProcess {
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// 终止后端进程树（Windows）。PyInstaller onefile 与 venv python
    /// 都会派生子进程，只杀父进程会留孤儿，因此用 taskkill /T。
    pub fn kill_tree(&mut self) {
        let pid = self.child.id();
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 探测后端启动方式：
/// - 发布模式（打包安装）：exe 同级存在 `backend\codebuddy2api-backend.exe` 时优先使用；
/// - 开发模式（从仓库内运行）：向上逐级查找 `web.py` + `venv\Scripts\python.exe`。
pub fn detect_backend_command(exe_dir: &PathBuf) -> BackendCommand {
    let release_program = exe_dir.join("backend").join("codebuddy2api-backend.exe");
    if release_program.exists() {
        return BackendCommand {
            program: release_program,
            args: vec![],
            current_dir: exe_dir.join("backend"),
        };
    }

    let mut root = exe_dir.clone();
    for _ in 0..6 {
        let dev_python = root.join("venv").join("Scripts").join("python.exe");
        if root.join("web.py").exists() && dev_python.exists() {
            return BackendCommand {
                program: dev_python,
                args: vec!["web.py".to_string()],
                current_dir: root,
            };
        }
        if !root.pop() {
            break;
        }
    }

    BackendCommand {
        program: exe_dir.join("backend").join("codebuddy2api-backend.exe"),
        args: vec![],
        current_dir: exe_dir.join("backend"),
    }
}
