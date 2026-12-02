//! Finding, installing and starting Ollama on this computer.
//!
//! Installing is Ollama's own installer, into the folder the user picked:
//! Ollama then updates itself and starts with the computer, as it does when
//! installed by hand. On Linux the official script needs `sudo`, which Termo
//! never runs out of sight: the panel gives the user the command instead.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::Emitter;

use crate::i18n::{tr, Msg};

/// The event the install's steps go out on.
pub const EVENT: &str = "local-install";

#[cfg(windows)]
const INSTALLER_URL: &str = "https://ollama.com/download/OllamaSetup.exe";
#[cfg(target_os = "macos")]
const INSTALLER_URL: &str = "https://ollama.com/download/Ollama-darwin.zip";
/// What a Linux user runs in a console (it asks for their password).
pub const LINUX_INSTALL: &str = "curl -fsSL https://ollama.com/install.sh | sh";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// "downloading", "installing", "starting" or "done".
    stage: &'static str,
    completed: u64,
    total: u64,
}

static CANCEL: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// Where Ollama usually lands, besides the PATH and the folder the user
/// chose (remembered as `ollama_dir` and added to bin_search's folders).
fn usual_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        // Where its installer says it put it: covers a folder chosen
        // outside Termo, which isn't on Termo's PATH until it restarts.
        if let Some(dir) = installed_location() {
            dirs.push(dir);
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Programs").join("Ollama"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/Applications/Ollama.app/Contents/Resources"));
        if let Some(home) = dirs::home_dir() {
            dirs.push(home.join("Applications/Ollama.app/Contents/Resources"));
        }
    }
    dirs
}

/// The folder Ollama's installer (Inno Setup, per user) recorded.
#[cfg(windows)]
fn installed_location() -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    // Ollama's AppId, as its installer registers it.
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{44E83376-CE68-45EB-8FC1-393500EB558C}_is1";
    let wide = |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (key, value) = (wide(KEY), wide("InstallLocation"));
    let mut buffer = vec![0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: NUL-terminated strings; `buffer` holds `size` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let dir = String::from_utf16_lossy(&buffer[..len]);
    let dir = dir.trim().trim_end_matches('\\');
    (!dir.is_empty()).then(|| PathBuf::from(dir))
}

/// Ollama's command-line program, when this computer has it.
pub fn find() -> Option<PathBuf> {
    if let Some(path) = super::program_dir().and_then(|dir| find_in(&dir)) {
        return Some(path);
    }
    if let Some(path) = crate::pty::bin_search::find_binary("ollama") {
        return Some(path);
    }
    let exe = if cfg!(windows) { "ollama.exe" } else { "ollama" };
    usual_dirs().into_iter().map(|dir| dir.join(exe)).find(|path| path.is_file())
}

/// The tray app next to the program (Windows and macOS): what keeps the
/// server running and starts it with the computer.
fn tray_app(program: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let app = program.parent()?.join("ollama app.exe");
        return app.is_file().then_some(app);
    }
    #[cfg(target_os = "macos")]
    {
        // .../Ollama.app/Contents/Resources/ollama → .../Ollama.app
        let bundle = program.ancestors().find(|dir| dir.extension().is_some_and(|ext| ext == "app"))?;
        return Some(bundle.to_path_buf());
    }
    #[allow(unreachable_code)]
    {
        let _ = program;
        None
    }
}

/// Starts Ollama (its tray app where there is one, `ollama serve`
/// otherwise) outside Termo's process tree, so it outlives Termo, and waits
/// until it answers.
pub fn start() -> Result<(), String> {
    let host = super::host();
    if super::ollama::version(&host).is_some() {
        return Ok(());
    }
    let program = find().ok_or_else(|| tr(Msg::LocalOllamaNotInstalled))?;
    let models = super::models_dir::configured();
    let mut command = match tray_app(&program) {
        #[cfg(target_os = "macos")]
        Some(bundle) => {
            let mut command = Command::new("open");
            command.arg("-a").arg(bundle);
            command
        }
        #[cfg(not(target_os = "macos"))]
        Some(app) => Command::new(app),
        None => {
            let mut command = Command::new(&program);
            command.arg("serve");
            command
        }
    };
    // Termo's own environment is from when it started: the folder the user
    // chose since then goes along explicitly.
    if let Some(models) = &models {
        command.env("OLLAMA_MODELS", models);
    }
    if let Some(dir) = program.parent() {
        command.current_dir(dir);
        // The tray app starts its server as plain `ollama`, found on the
        // PATH. Termo's PATH is from before Ollama was installed (its own
        // installer prepends the folder the same way when it starts it).
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let dirs = std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&inherited));
        if let Ok(path) = std::env::join_paths(dirs) {
            command.env("PATH", path);
        }
    }
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::mux::detach(&mut command).map_err(|err| tr(Msg::LocalOllamaStartFailed(&err.to_string())))?;
    wait_until_up(&host, Duration::from_secs(30))
}

fn wait_until_up(host: &str, limit: Duration) -> Result<(), String> {
    let since = Instant::now();
    while since.elapsed() < limit {
        if super::ollama::version(host).is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(tr(Msg::LocalOllamaStartFailed(&tr(Msg::LocalOllamaNoAnswer))))
}

/// Stops Ollama: the tray app and its server.
pub fn stop() {
    #[cfg(windows)]
    for image in ["ollama app.exe", "ollama.exe"] {
        let mut command = Command::new("taskkill");
        command.args(["/IM", image, "/F", "/T"]);
        crate::git::no_window(&mut command);
        let _ = command.output();
    }
    #[cfg(unix)]
    for name in ["Ollama", "ollama"] {
        let _ = Command::new("pkill").args(["-x", name]).output();
    }
    // Gone once nothing answers (it may take a moment to let go of files).
    let host = super::host();
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(10) && super::ollama::version(&host).is_some() {
        std::thread::sleep(Duration::from_millis(300));
    }
    std::thread::sleep(Duration::from_millis(500));
}

pub fn restart() -> Result<(), String> {
    stop();
    start()
}

/// Installs Ollama into `dir` (Windows and macOS), reporting each step.
/// Blocking: run it off the main thread. Returns the program's path.
pub fn install(app: &tauri::AppHandle, dir: &str) -> Result<String, String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err(tr(Msg::LocalInstallBusy));
    }
    CANCEL.store(false, Ordering::Relaxed);
    let result = run_install(app, dir);
    BUSY.store(false, Ordering::SeqCst);
    result
}

#[cfg(not(any(windows, target_os = "macos")))]
fn run_install(_app: &tauri::AppHandle, _dir: &str) -> Result<String, String> {
    Err(tr(Msg::LocalInstallLinux))
}

#[cfg(any(windows, target_os = "macos"))]
fn run_install(app: &tauri::AppHandle, dir: &str) -> Result<String, String> {
    let report = |stage: &'static str, completed: u64, total: u64| {
        let _ = app.emit(EVENT, Progress { stage, completed, total });
    };
    let dir = PathBuf::from(dir.trim());
    if !dir.is_absolute() || std::fs::create_dir_all(&dir).is_err() {
        return Err(tr(Msg::AgentInstallBadFolder(&dir.display().to_string())));
    }
    // The download goes to the chosen disk too: the point of choosing one
    // is not to fill another.
    let file_name = INSTALLER_URL.rsplit('/').next().unwrap_or("ollama-installer");
    let installer = dir.join(file_name);
    report("downloading", 0, 0);
    crate::commands::download::download_with_progress(INSTALLER_URL, &installer, &CANCEL, |done, total| {
        report("downloading", done, total)
    })
    .map_err(|err| {
        if CANCEL.load(Ordering::Relaxed) {
            tr(Msg::LocalInstallCancelled)
        } else {
            tr(Msg::LocalInstallFailed(&err.to_string()))
        }
    })?;
    report("installing", 0, 0);
    let installed = run_installer(&installer, &dir);
    let _ = std::fs::remove_file(&installer);
    installed?;
    let program = find_in(&dir).or_else(find).ok_or_else(|| tr(Msg::LocalInstallFailed(&dir.display().to_string())))?;
    report("starting", 0, 0);
    // The installer starts it already on Windows; either way it's up after this.
    start()?;
    report("done", 0, 0);
    Ok(program.display().to_string())
}

/// Ollama's program inside the folder it was installed to.
pub fn find_in(dir: &Path) -> Option<PathBuf> {
    let candidates = if cfg!(windows) {
        vec![dir.join("ollama.exe")]
    } else {
        vec![dir.join("Ollama.app/Contents/Resources/ollama"), dir.join("ollama")]
    };
    candidates.into_iter().find(|path| path.is_file())
}

/// Ollama's Inno Setup installer, silent, into `dir`. Only the installer
/// itself is waited for: it leaves Ollama's tray app running when it ends.
#[cfg(windows)]
fn run_installer(installer: &Path, dir: &Path) -> Result<(), String> {
    let mut command = Command::new(installer);
    command.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).arg(format!("/DIR={}", dir.display()));
    crate::git::no_window(&mut command);
    let status = command.status().map_err(|err| tr(Msg::LocalInstallFailed(&err.to_string())))?;
    if status.success() {
        Ok(())
    } else {
        Err(tr(Msg::LocalInstallFailed(&format!("exit {}", status.code().unwrap_or(-1)))))
    }
}

/// The app's zip, unpacked into `dir` (`ditto` keeps the bundle's
/// signature and permissions, which a plain unzip can lose).
#[cfg(target_os = "macos")]
fn run_installer(installer: &Path, dir: &Path) -> Result<(), String> {
    let status = Command::new("ditto")
        .args(["-x", "-k"])
        .arg(installer)
        .arg(dir)
        .status()
        .map_err(|err| tr(Msg::LocalInstallFailed(&err.to_string())))?;
    if status.success() {
        Ok(())
    } else {
        Err(tr(Msg::LocalInstallFailed("ditto")))
    }
}
