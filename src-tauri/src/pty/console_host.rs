//! Keeps a console's host from outliving Termo when Termo dies while the
//! console is starting (Windows).
//!
//! portable-pty opens every pseudoconsole with PSEUDOCONSOLE_INHERIT_CURSOR:
//! its conhost.exe asks where the cursor is (ESC[6n) and reads its input
//! until the answer comes. If the process that opened it is gone by then,
//! Windows 10's conhost never gives up on the broken pipe: it stays, using a
//! whole core, until someone ends it.
//!
//! So until the answer arrives, the host is in a job that ends it when the
//! last handle to the job closes — which Windows does however this process
//! ends. After that the job lets go of it: a host that got its answer does
//! notice, and closes the programs in the console. Ending it outright would
//! leave them running. (It may stay itself, idle: a few MB, no CPU.)

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

/// Ends a console's host when dropped, or when this process ends, unless
/// `release`d before.
pub struct StartingHost {
    job: OwnedHandle,
}

impl StartingHost {
    /// Runs `open`, which opens a pseudoconsole, and takes hold of the host
    /// it started. None when it can't be found or held: the console works
    /// the same, without this protection.
    pub fn watch<T>(open: impl FnOnce() -> T) -> (T, Option<Self>) {
        // One at a time: the host is told apart by being new.
        static OPENING: Mutex<()> = Mutex::new(());
        let _opening = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);

        let own = std::process::id();
        let before = hosts_of(own);
        let opened = open();
        let started = hosts_of(own).into_iter().find(|pid| !before.contains(pid));
        (opened, started.and_then(Self::hold))
    }

    fn hold(pid: u32) -> Option<Self> {
        // SAFETY: both handles are checked before they're owned.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let held = Self { job: OwnedHandle::from_raw_handle(job) };
            let process = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if process.is_null() {
                return None;
            }
            let process = OwnedHandle::from_raw_handle(process);
            let ready = held.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)
                && AssignProcessToJobObject(job, process.as_raw_handle()) != 0;
            ready.then_some(held)
        }
    }

    /// The host got its answer: from here on it has to outlive this process
    /// long enough to close the programs in the console.
    pub fn release(self) {
        self.limit(0);
    }

    fn limit(&self, flags: u32) -> bool {
        // SAFETY: a plain struct, passed with its own size.
        unsafe {
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = flags;
            SetInformationJobObject(
                self.job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) != 0
        }
    }
}

/// The console hosts `parent` started: conhost.exe, or the OpenConsole.exe
/// that comes with a conpty.dll of the app's own.
fn hosts_of(parent: u32) -> Vec<u32> {
    children_of(parent)
        .into_iter()
        .filter(|(_, name)| name.eq_ignore_ascii_case("conhost.exe") || name.eq_ignore_ascii_case("OpenConsole.exe"))
        .map(|(pid, _)| pid)
        .collect()
}

fn children_of(parent: u32) -> Vec<(u32, String)> {
    let mut children = Vec::new();
    // SAFETY: the snapshot is checked before it's owned, and the entry
    // carries its size as the calls ask.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return children;
        }
        let snapshot = OwnedHandle::from_raw_handle(snapshot);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot.as_raw_handle(), &mut entry) != 0;
        while more {
            if entry.th32ParentProcessID == parent {
                let end = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
                children.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            }
            more = Process32NextW(snapshot.as_raw_handle(), &mut entry) != 0;
        }
    }
    children
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::pty::session::PtySession;
    use crate::pty::{ConsoleEvent, SpawnSpec};

    const ANSWERS: &str = "TERMO_TEST_CONSOLE_OWNER";
    // No console of its own, so the only host under it is the pseudoconsole's.
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    /// Not a test: the process the tests below start, and end while its
    /// console is open.
    #[test]
    #[ignore = "started by the other tests"]
    fn console_owner() {
        let Ok(answers) = std::env::var(ANSWERS) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let spec = SpawnSpec {
            path: "cmd.exe".into(),
            // Something under the shell that wouldn't end by itself.
            args: vec!["/c".into(), "ping -t 127.0.0.1".into()],
            env: Vec::new(),
            cwd: None,
            cols: 100,
            rows: 30,
            prompt_redraw: None,
            extra_path: Vec::new(),
        };
        let sink = Arc::new(move |event| tx.lock().unwrap().send(event).is_ok());
        let session = PtySession::spawn(uuid::Uuid::new_v4(), &spec, sink).unwrap();
        let until = Instant::now() + Duration::from_secs(40);
        while let Ok(event) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            if let ConsoleEvent::Output(bytes) = event {
                if answers == "yes" && bytes.windows(4).any(|window| window == b"\x1b[6n") {
                    session.write(b"\x1b[1;1R").unwrap();
                }
            }
        }
    }

    fn start_owner(answers: &str) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "pty::console_host::tests::console_owner"])
            .env(ANSWERS, answers)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS)
            .spawn()
            .unwrap()
    }

    fn wait_for<T>(mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let found = look();
            if found.is_some() || Instant::now() > until {
                return found;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn child_named(parent: u32, name: &str) -> Option<u32> {
        children_of(parent).into_iter().find(|(_, exe)| exe.eq_ignore_ascii_case(name)).map(|(pid, _)| pid)
    }

    fn end(pid: u32) {
        let _ = Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).output();
    }

    /// Which of these (parent, name) are still running a while after their
    /// owner was killed. They're ended here, so that a failing test doesn't
    /// leave behind what it's about.
    fn left_running(processes: &[(u32, &'static str)]) -> Vec<&'static str> {
        let running = || -> Vec<(u32, &'static str)> {
            processes.iter().filter_map(|(parent, name)| Some((child_named(*parent, name)?, *name))).collect()
        };
        wait_for(|| running().is_empty().then_some(()));
        let left = running();
        for (pid, _) in &left {
            end(*pid);
        }
        left.into_iter().map(|(_, name)| name).collect()
    }

    #[test]
    fn a_host_still_starting_ends_with_its_owner() {
        let mut owner = start_owner("no");
        let id = owner.id();
        let host = wait_for(|| child_named(id, "conhost.exe"));
        // Past the moment between the host starting and being held.
        std::thread::sleep(Duration::from_millis(500));
        owner.kill().unwrap();
        owner.wait().unwrap();

        assert!(host.is_some(), "the console never opened");
        let left = left_running(&[(id, "conhost.exe"), (id, "cmd.exe")]);
        assert!(left.is_empty(), "outlived their owner: {left:?}");
    }

    #[test]
    fn the_programs_in_a_console_end_with_its_owner() {
        let mut owner = start_owner("yes");
        let id = owner.id();
        let shell = wait_for(|| child_named(id, "cmd.exe"));
        let program = shell.and_then(|shell| wait_for(|| child_named(shell, "PING.EXE")));
        owner.kill().unwrap();
        owner.wait().unwrap();

        let shell = shell.expect("the console never opened");
        assert!(program.is_some(), "the shell never ran its command");
        let left = left_running(&[(id, "cmd.exe"), (shell, "PING.EXE")]);
        // The host may stay, idle (see the top of this file).
        if let Some(host) = child_named(id, "conhost.exe") {
            end(host);
        }
        assert!(left.is_empty(), "outlived their owner: {left:?}");
    }
}
