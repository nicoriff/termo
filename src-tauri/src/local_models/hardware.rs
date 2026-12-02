//! What this computer can run: its memory, its graphics cards' memory, and
//! the space left on each disk (where Ollama and its models can go).

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    /// Its own memory, in bytes (0 when unknown).
    pub vram: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub ram_total: u64,
    pub ram_available: u64,
    pub gpus: Vec<Gpu>,
    /// The graphics share the computer's memory (Apple silicon): a model
    /// that fits in it runs on the GPU.
    pub unified_memory: bool,
}

pub fn detect() -> Hardware {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    let unified_memory = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    let mut gpus = nvidia_smi();
    #[cfg(windows)]
    if gpus.is_empty() {
        gpus = windows_adapters();
    }
    gpus.retain(|gpu| !gpu.name.is_empty());
    Hardware { ram_total: system.total_memory(), ram_available: system.available_memory(), gpus, unified_memory }
}

/// NVIDIA's own tool, where it's installed: the only reliable count of
/// a card's memory on every system.
fn nvidia_smi() -> Vec<Gpu> {
    let Some(bin) = crate::pty::bin_search::find_binary("nvidia-smi") else { return Vec::new() };
    let Ok(out) = crate::marketplace::agent_cli::run(
        &bin,
        &["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"],
    ) else {
        return Vec::new();
    };
    parse_nvidia_smi(&out)
}

fn parse_nvidia_smi(out: &str) -> Vec<Gpu> {
    out.lines()
        .filter_map(|line| {
            let (name, mib) = line.rsplit_once(',')?;
            let mib: u64 = mib.trim().parse().ok()?;
            Some(Gpu { name: name.trim().to_string(), vram: mib * 1024 * 1024 })
        })
        .collect()
}

/// The display adapters Windows knows, with the memory their drivers
/// report. Read from the registry (a 64-bit value) because WMI's
/// `AdapterRAM` stops at 4 GB.
#[cfg(windows)]
fn windows_adapters() -> Vec<Gpu> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RRF_RT_REG_QWORD, RRF_RT_REG_SZ,
    };

    const CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let mut gpus = Vec::new();
    for index in 0..10 {
        let key = wide(&format!(r"{CLASS}\{index:04}"));
        let mut name = [0u16; 256];
        let mut size = (name.len() * 2) as u32;
        let value = wide("DriverDesc");
        // SAFETY: NUL-terminated strings; `name` holds `size` bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                name.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS {
            continue;
        }
        let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        let name = String::from_utf16_lossy(&name[..len]);
        let mut memory: u64 = 0;
        let mut size = 8u32;
        let value = wide("HardwareInformation.qwMemorySize");
        // SAFETY: as above; an 8-byte value.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_QWORD | RRF_RT_REG_BINARY,
                std::ptr::null_mut(),
                (&mut memory as *mut u64).cast(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS {
            memory = 0;
        }
        // Remote-desktop and virtual adapters have no memory of their own.
        if memory > 0 {
            gpus.push(Gpu { name, vram: memory });
        }
    }
    gpus
}

/// A disk, as the location picker lists it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    /// Where it's mounted: "D:\" on Windows, "/" or "/Volumes/Datos" elsewhere.
    pub mount: String,
    /// Its label, when it has one.
    pub name: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
}

pub fn disks() -> Vec<Disk> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut list: Vec<Disk> = disks
        .list()
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| Disk {
            mount: disk.mount_point().display().to_string(),
            name: disk.name().to_string_lossy().into_owned(),
            total: disk.total_space(),
            available: disk.available_space(),
            removable: disk.is_removable(),
        })
        // macOS lists the system volume's helpers (/System/Volumes/VM…):
        // nobody installs there.
        .filter(|disk| !disk.mount.starts_with("/System/Volumes/") && !disk.mount.starts_with("/private/"))
        .collect();
    list.sort_by(|a, b| a.mount.cmp(&b.mount));
    list.dedup_by(|a, b| a.mount == b.mount);
    list
}

/// The disk `path` is on: the one mounted at its longest prefix.
pub fn disk_of<'a>(path: &Path, disks: &'a [Disk]) -> Option<&'a Disk> {
    let path = normalized(path);
    disks
        .iter()
        .filter(|disk| path.starts_with(&normalized(Path::new(&disk.mount))))
        .max_by_key(|disk| disk.mount.len())
}

/// Free space where `path` would be written (bytes), when its disk is known.
pub fn free_space(path: &Path) -> Option<u64> {
    disk_of(path, &disks()).map(|disk| disk.available)
}

fn normalized(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().replace('/', "\\").to_lowercase())
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test --lib local_models::hardware -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this computer"]
    fn live_detection() {
        let hardware = detect();
        println!("{hardware:#?}");
        println!("{:#?}", disks());
        #[cfg(windows)]
        println!("registry: {:#?}", windows_adapters());
        assert!(hardware.ram_total > 0);
    }

    #[test]
    fn nvidia_smi_output_is_read() {
        let gpus = parse_nvidia_smi("NVIDIA GeForce GTX 1050, 2048\nNVIDIA RTX 4090, 24564\n");
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0], Gpu { name: "NVIDIA GeForce GTX 1050".into(), vram: 2048 * 1024 * 1024 });
        assert!(parse_nvidia_smi("No devices were found").is_empty());
    }

    #[test]
    fn a_path_belongs_to_its_longest_mount() {
        let disk = |mount: &str| Disk { mount: mount.into(), name: String::new(), total: 1, available: 1, removable: false };
        let disks = if cfg!(windows) {
            vec![disk("C:\\"), disk("D:\\")]
        } else {
            vec![disk("/"), disk("/Volumes/Datos")]
        };
        let (path, expected) = if cfg!(windows) { ("d:/Ollama/models", "D:\\") } else { ("/Volumes/Datos/ollama", "/Volumes/Datos") };
        assert_eq!(disk_of(Path::new(path), &disks).map(|d| d.mount.as_str()), Some(expected));
    }
}
