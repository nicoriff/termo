//! Downloads for the prompt integrations (Oh My Posh, Starship, Nerd Font).

use std::fs;
use std::io::Read;
use std::path::Path;

/// Downloads are several MB; running them off the async runtime's blocking
/// pool keeps the webview's IPC responsive meanwhile.
pub async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())
}

pub fn fetch(url: &str) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    ureq::get(url).call()?.into_reader().read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn download_to(url: &str, target: &Path) -> anyhow::Result<()> {
    write_atomically(target, &fetch(url)?)
}

/// Streams `url` into `target`, calling `progress(received, total)` along the
/// way (total is 0 when the server doesn't say), until done or `cancel` is
/// set. Through a sibling `.download` file, like `write_atomically`, and
/// without holding the whole file in memory: installers are gigabytes.
pub fn download_with_progress(
    url: &str,
    target: &Path,
    cancel: &std::sync::atomic::AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> anyhow::Result<()> {
    use std::io::Write;
    use std::sync::atomic::Ordering;
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(120))
        .build();
    let response = agent.get(url).call()?;
    let total: u64 = response.header("Content-Length").and_then(|len| len.parse().ok()).unwrap_or(0);
    let partial = target.with_extension("download");
    let result = (|| -> anyhow::Result<()> {
        let mut reader = response.into_reader();
        let mut file = std::io::BufWriter::new(fs::File::create(&partial)?);
        let mut buffer = vec![0u8; 256 * 1024];
        let mut received: u64 = 0;
        let mut reported = std::time::Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                anyhow::bail!("cancelled");
            }
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            received += read as u64;
            if reported.elapsed() >= std::time::Duration::from_millis(200) {
                progress(received, total);
                reported = std::time::Instant::now();
            }
        }
        file.flush()?;
        if total > 0 && received != total {
            anyhow::bail!("incomplete download ({received} of {total} bytes)");
        }
        progress(received, total);
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&partial);
        return Err(err);
    }
    fs::rename(&partial, target)?;
    Ok(())
}

/// Writes to a sibling temp file first so an interrupted download never
/// leaves a truncated binary where `find` would pick it up.
pub fn write_atomically(target: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = target.with_extension("download");
    fs::write(&partial, bytes)?;
    fs::rename(&partial, target)?;
    Ok(())
}
