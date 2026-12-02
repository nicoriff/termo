//! Where Ollama keeps its models, and moving them to another disk.
//!
//! Ollama reads the folder from `OLLAMA_MODELS`. Termo sets it where the
//! Ollama that starts with the computer will see it too (the user's
//! environment on Windows, launchd on macOS), not only for the Ollama Termo
//! itself starts. All models share that one folder: there's no putting one
//! on a disk and another elsewhere.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::Emitter;

use crate::i18n::{tr, Msg};

pub const EVENT: &str = "local-model-move";

fn configured_slot() -> &'static RwLock<String> {
    static DIR: RwLock<String> = RwLock::new(String::new());
    &DIR
}

/// Remembers the folder the user chose (AppConfig's `ollama_models_dir`).
pub fn set_configured(dir: &str) {
    *configured_slot().write().unwrap_or_else(|poisoned| poisoned.into_inner()) = dir.trim().to_string();
}

/// Ollama's own default: `~/.ollama/models`.
pub fn default_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".ollama").join("models")
}

/// The folder chosen for the models: the user's in Termo, else the one set
/// for the user's session, else none (Ollama's default).
pub fn configured() -> Option<String> {
    let chosen = configured_slot().read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    if !chosen.is_empty() {
        return Some(chosen);
    }
    user_variable().filter(|dir| !dir.trim().is_empty())
}

/// The folder in use: what the running server said it uses, when it logged
/// it (covers a location set in Ollama's own settings), else the
/// configured one, else the default.
pub fn current() -> PathBuf {
    if let Some(dir) = from_server_log() {
        return dir;
    }
    configured().map(PathBuf::from).unwrap_or_else(default_dir)
}

/// Ollama's server log, which starts with the configuration it runs with.
fn server_log() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Ollama").join("server.log"));
    #[cfg(not(windows))]
    return dirs::home_dir().map(|home| home.join(".ollama").join("logs").join("server.log"));
}

fn from_server_log() -> Option<PathBuf> {
    let mut text = String::new();
    fs::File::open(server_log()?).ok()?.take(256 * 1024).read_to_string(&mut text).ok()?;
    parse_server_log(&text)
}

/// The models folder in the last "server config" line of Ollama's log.
fn parse_server_log(text: &str) -> Option<PathBuf> {
    let line = text.lines().rev().find(|line| line.contains("server config"))?;
    let rest = &line[line.find("OLLAMA_MODELS:")? + "OLLAMA_MODELS:".len()..];
    let value = rest.split_whitespace().next()?.replace("\\\\", "\\");
    (!value.is_empty()).then(|| PathBuf::from(value))
}

/// The disk space a folder's files take, in bytes.
pub fn size_of(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size_of(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map(|meta| meta.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

// ---- The user's environment ----------------------------------------------

#[cfg(windows)]
mod env_var {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_EXPAND_SZ,
        RRF_RT_REG_SZ, RRF_NOEXPAND,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

    const KEY: &str = "Environment";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn get(name: &str) -> Option<String> {
        let (key, name) = (wide(KEY), wide(name));
        let mut buffer = vec![0u16; 1024];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: NUL-terminated strings; `buffer` holds `size` bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }

    pub fn set(name: &str, value: &str) -> Result<(), String> {
        let (key, name, data) = (wide(KEY), wide(name), wide(value));
        // SAFETY: NUL-terminated strings; `data` is `data.len() * 2` bytes.
        let status = unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
        };
        if status != ERROR_SUCCESS {
            return Err(format!("registry error {status}"));
        }
        broadcast();
        Ok(())
    }

    pub fn delete(name: &str) {
        let (key, name) = (wide(KEY), wide(name));
        // SAFETY: NUL-terminated strings. Not there is fine.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        broadcast();
    }

    /// Tells running programs (Explorer, so what it starts next) that the
    /// environment changed.
    fn broadcast() {
        let what = wide(KEY);
        let mut result = 0usize;
        // SAFETY: a NUL-terminated string as lParam; bounded wait.
        unsafe {
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 3000, &mut result);
        }
    }
}

fn user_variable() -> Option<String> {
    #[cfg(windows)]
    return env_var::get("OLLAMA_MODELS");
    #[cfg(target_os = "macos")]
    return std::process::Command::new("launchctl")
        .args(["getenv", "OLLAMA_MODELS"])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|dir| !dir.is_empty());
    #[cfg(not(any(windows, target_os = "macos")))]
    return std::env::var("OLLAMA_MODELS").ok();
}

/// The LaunchAgent that sets the variable again at each sign-in (launchctl
/// setenv alone lasts until the next restart).
#[cfg(target_os = "macos")]
fn launch_agent() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join("Library/LaunchAgents/com.termo.ollama-models.plist"))
}

/// Makes `dir` the models folder for the Ollama that starts with the
/// computer, and for the one Termo starts. On Linux only the latter: a
/// system service has its own environment, which needs `sudo` to change.
fn set_user_variable(dir: Option<&str>) -> Result<(), String> {
    #[cfg(windows)]
    {
        match dir {
            Some(dir) => env_var::set("OLLAMA_MODELS", dir)?,
            None => env_var::delete("OLLAMA_MODELS"),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let agent = launch_agent().ok_or("no home folder")?;
        match dir {
            Some(dir) => {
                let _ = std::process::Command::new("launchctl").args(["setenv", "OLLAMA_MODELS", dir]).output();
                let escaped = dir.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                let plist = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                     <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                     <plist version=\"1.0\"><dict>\n\
                     <key>Label</key><string>com.termo.ollama-models</string>\n\
                     <key>ProgramArguments</key><array><string>launchctl</string><string>setenv</string>\
                     <string>OLLAMA_MODELS</string><string>{escaped}</string></array>\n\
                     <key>RunAtLoad</key><true/>\n\
                     </dict></plist>\n"
                );
                if let Some(parent) = agent.parent() {
                    fs::create_dir_all(parent).map_err(|err| err.to_string())?;
                }
                fs::write(&agent, plist).map_err(|err| err.to_string())?;
            }
            None => {
                let _ = std::process::Command::new("launchctl").args(["unsetenv", "OLLAMA_MODELS"]).output();
                let _ = fs::remove_file(agent);
            }
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = dir;
    Ok(())
}

// ---- Moving ----------------------------------------------------------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// "stopping", "copying", "verifying", "starting", "cleaning" or "done".
    stage: &'static str,
    completed: u64,
    total: u64,
}

static CANCEL: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// Makes `to` the models folder. With `move_existing`, the models already
/// downloaded go along: copied and checked one by one, and only once Ollama
/// lists the same models from the new place are the old copies deleted. If
/// anything fails before that, everything is left as it was.
pub fn relocate(app: &tauri::AppHandle, to: &str, move_existing: bool) -> Result<String, String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err(tr(Msg::LocalMoveBusy));
    }
    CANCEL.store(false, Ordering::Relaxed);
    let result = run_relocate(app, to, move_existing);
    BUSY.store(false, Ordering::SeqCst);
    result
}

fn run_relocate(app: &tauri::AppHandle, to: &str, move_existing: bool) -> Result<String, String> {
    let report = |stage: &'static str, completed: u64, total: u64| {
        let _ = app.emit(EVENT, Progress { stage, completed, total });
    };
    if !super::host_is_local() {
        return Err(tr(Msg::LocalRemoteHost));
    }
    let to = PathBuf::from(to.trim());
    if !to.is_absolute() || fs::create_dir_all(&to).is_err() {
        return Err(tr(Msg::AgentInstallBadFolder(&to.display().to_string())));
    }
    let from = current();
    if same_dir(&from, &to) {
        return Ok(to.display().to_string());
    }
    // One inside the other: copying would walk into its own copies, and
    // cleaning up would delete what it just made.
    if to.starts_with(&from) || from.starts_with(&to) {
        return Err(tr(Msg::LocalMoveFailed(&to.display().to_string())));
    }
    let host = super::host();
    let was_running = super::ollama::version(&host).is_some();
    let before: Vec<String> = if was_running {
        super::ollama::models(&host)?.into_iter().map(|model| model.name).collect()
    } else {
        Vec::new()
    };
    let needed = if move_existing { size_of(&from) } else { 0 };
    if needed > 0 {
        if let Some(free) = super::hardware::free_space(&to) {
            if free < needed + 1024 * 1024 * 1024 {
                return Err(tr(Msg::LocalNotEnoughSpace(&super::gb(needed), &super::gb(free))));
            }
        }
    }
    let previous = configured();

    report("stopping", 0, 0);
    super::install::stop();

    let mut copied: Vec<PathBuf> = Vec::new();
    // Undoes the copy: only the files it made, whatever else `to` holds.
    let drop_copies = |copied: &[PathBuf]| {
        for relative in copied {
            let _ = fs::remove_file(to.join(relative));
        }
        remove_empty_dirs_below(&to);
    };
    if move_existing && needed > 0 {
        if let Err(err) = copy_models(&from, &to, &mut copied, &report) {
            drop_copies(&copied);
            if was_running {
                let _ = super::install::start();
            }
            return Err(err);
        }
    }

    report("starting", 0, 0);
    let to_text = to.display().to_string();
    if let Err(err) = set_user_variable(Some(&to_text)) {
        drop_copies(&copied);
        if was_running {
            let _ = super::install::start();
        }
        return Err(tr(Msg::LocalMoveFailed(&err)));
    }
    set_configured(&to_text);
    let restarted = super::install::start();
    let lost: Vec<String> = match &restarted {
        Ok(()) if move_existing => {
            let after: Vec<String> =
                super::ollama::models(&host).map(|models| models.into_iter().map(|m| m.name).collect()).unwrap_or_default();
            before.iter().filter(|name| !after.contains(name)).cloned().collect()
        }
        _ => Vec::new(),
    };
    if restarted.is_err() || !lost.is_empty() {
        // Back to how it was: the old folder is untouched.
        let _ = set_user_variable(previous.as_deref());
        set_configured(previous.as_deref().unwrap_or(""));
        super::install::stop();
        drop_copies(&copied);
        if was_running {
            let _ = super::install::start();
        }
        return Err(match restarted {
            Err(err) => err,
            Ok(()) => tr(Msg::LocalMoveLostModels(&lost.join(", "))),
        });
    }

    if move_existing {
        report("cleaning", 0, 0);
        for relative in &copied {
            let _ = fs::remove_file(from.join(relative));
        }
        remove_empty_dirs_below(&from);
        // The folder itself too, when nothing else was in it.
        let _ = fs::remove_dir(&from);
    }
    report("done", 0, 0);
    Ok(to_text)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Every file under `dir`, relative to `root`.
fn files_under(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => files_under(root, &path, out),
            Ok(kind) if kind.is_file() => {
                if let Ok(relative) = path.strip_prefix(root) {
                    out.push(relative.to_path_buf());
                }
            }
            _ => {}
        }
    }
}

/// Copies everything in the models folder (blobs, manifests and whatever
/// else this Ollama keeps there), checking each blob against the hash in
/// its own name. `copied` gets each file once it's written, relative to the
/// folder, so a failure can take back exactly those.
fn copy_models(
    from: &Path,
    to: &Path,
    copied: &mut Vec<PathBuf>,
    report: &dyn Fn(&'static str, u64, u64),
) -> Result<(), String> {
    let mut files = Vec::new();
    files_under(from, from, &mut files);
    let total: u64 = files.iter().map(|file| fs::metadata(from.join(file)).map(|m| m.len()).unwrap_or(0)).sum();
    let mut done: u64 = 0;
    for relative in &files {
        if CANCEL.load(Ordering::Relaxed) {
            return Err(tr(Msg::LocalMoveCancelled));
        }
        let (source, target) = (from.join(relative), to.join(relative));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|err| tr(Msg::LocalMoveFailed(&err.to_string())))?;
        }
        let expected = expected_hash(relative);
        copied.push(relative.clone());
        let hash = copy_file(&source, &target, expected.is_some(), &mut |bytes| {
            done += bytes;
            report("copying", done, total);
        })?;
        if let (Some(expected), Some(hash)) = (expected, hash) {
            if expected != hash {
                return Err(tr(Msg::LocalMoveCorrupt(&relative.display().to_string())));
            }
        }
    }
    report("verifying", total, total);
    Ok(())
}

/// The hash a blob's name promises ("sha256-<hex>"), if it's a blob.
fn expected_hash(relative: &Path) -> Option<String> {
    let name = relative.file_name()?.to_str()?;
    let hex = name.strip_prefix("sha256-").or_else(|| name.strip_prefix("sha256:"))?;
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_lowercase())
}

/// Copies one file, hashing it on the way when asked: the check costs no
/// second read.
fn copy_file(source: &Path, target: &Path, hash: bool, progress: &mut dyn FnMut(u64)) -> Result<Option<String>, String> {
    use std::io::Write;
    let fail = |err: std::io::Error| tr(Msg::LocalMoveFailed(&err.to_string()));
    let mut reader = fs::File::open(source).map_err(fail)?;
    let mut writer = std::io::BufWriter::new(fs::File::create(target).map_err(fail)?);
    let mut hasher = hash.then(Sha256::new);
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        if CANCEL.load(Ordering::Relaxed) {
            return Err(tr(Msg::LocalMoveCancelled));
        }
        let read = reader.read(&mut buffer).map_err(fail)?;
        if read == 0 {
            break;
        }
        writer.write_all(&buffer[..read]).map_err(fail)?;
        if let Some(hasher) = hasher.as_mut() {
            hasher.update(&buffer[..read]);
        }
        progress(read as u64);
    }
    writer.flush().map_err(fail)?;
    Ok(hasher.map(|hasher| hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()))
}

/// Removes the empty folders inside `dir` (never `dir` itself).
fn remove_empty_dirs_below(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                remove_empty_dirs_below(&entry.path());
                let _ = fs::remove_dir(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_log_names_the_folder() {
        let log = r#"time=x level=INFO source=routes.go:2484 msg="server config" env="map[CUDA_VISIBLE_DEVICES: OLLAMA_MODELS:D:\\Ollama\\models OLLAMA_NOHISTORY:false]""#;
        assert_eq!(parse_server_log(log), Some(PathBuf::from(r"D:\Ollama\models")));
        assert_eq!(parse_server_log("nothing here"), None);
    }

    #[test]
    fn blob_names_carry_their_hash() {
        let hex = "3e4cb14174460404e7a233e531675303b2fbf7749c02f91864fe311ab6344e4f";
        assert_eq!(expected_hash(Path::new(&format!("blobs/sha256-{hex}"))), Some(hex.to_string()));
        assert_eq!(expected_hash(Path::new("manifests/registry.ollama.ai/library/qwen3/4b")), None);
    }

    #[test]
    fn copying_checks_the_hash() {
        let dir = std::env::temp_dir().join(format!("termo-move-{}", std::process::id()));
        let (from, to) = (dir.join("from"), dir.join("to"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(from.join("blobs")).unwrap();
        fs::create_dir_all(from.join("manifests/registry.ollama.ai/library/m")).unwrap();
        // sha256("hola")
        let hex = "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79";
        fs::write(from.join("blobs").join(format!("sha256-{hex}")), "hola").unwrap();
        fs::write(from.join("manifests/registry.ollama.ai/library/m/latest"), "{}").unwrap();
        // Ollama 0.40 keeps more than blobs and manifests: all of it goes.
        fs::create_dir_all(from.join("metadata")).unwrap();
        fs::write(from.join("metadata/state.json"), "{}").unwrap();
        let mut copied = Vec::new();
        copy_models(&from, &to, &mut copied, &|_, _, _| {}).unwrap();
        assert_eq!(copied.len(), 3);
        assert_eq!(fs::read_to_string(to.join("blobs").join(format!("sha256-{hex}"))).unwrap(), "hola");
        assert!(to.join("metadata/state.json").is_file());

        fs::write(from.join("blobs").join(format!("sha256-{hex}")), "chau").unwrap();
        let mut copied = Vec::new();
        assert!(copy_models(&from, &dir.join("to2"), &mut copied, &|_, _, _| {}).is_err());
        assert!(!copied.is_empty(), "the failed copy is listed, to be taken back");
        let _ = fs::remove_dir_all(&dir);
    }
}
