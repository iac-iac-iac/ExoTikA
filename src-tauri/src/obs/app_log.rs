use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(true);

const APP_LOG: &str = "app.log";
const APP_LOG_ROTATED: &str = "app.log.1";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

pub fn init(log_dir: PathBuf) {
    let _ = LOG_DIR.set(log_dir);
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn log_line(component: &str, message: &str) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Some(dir) = LOG_DIR.get() else {
        return;
    };
    let path = dir.join(APP_LOG);
    if let Err(e) = rotate_if_needed(&path) {
        let _ = writeln!(
            std::io::stderr(),
            "app_log rotate error: {e}"
        );
    }
    let ts = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f");
    let line = format!("[{ts}] [{component}] {message}\n");
    if let Err(e) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| f.write_all(line.as_bytes()))
    {
        let _ = writeln!(std::io::stderr(), "app_log write error: {e}");
    }
}

fn rotate_if_needed(path: &Path) -> std::io::Result<()> {
    if let Ok(m) = fs::metadata(path) {
        if m.len() > MAX_BYTES {
            let rot = path.with_file_name(APP_LOG_ROTATED);
            let _ = fs::remove_file(&rot);
            fs::rename(path, rot)?;
        }
    }
    Ok(())
}
