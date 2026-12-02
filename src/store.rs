//! Project-local durable state and path safety.
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);
pub const MAX_STATE_BYTES: u64 = 16 * 1024 * 1024;

pub fn unique_id() -> String {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{time:x}-{:x}-{:x}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

pub fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn safe_dir(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !crate::path_policy::is_reparse_or_symlink(&meta) => Ok(()),
        Ok(_) => Err(invalid("runtime directory is not a regular directory")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(path),
        Err(error) => Err(error),
    }
}

fn check_file(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !crate::path_policy::is_reparse_or_symlink(&meta) => Ok(()),
        Ok(_) => Err(invalid("runtime file must be a regular non-symlink file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    check_file(path)?;
    if fs::metadata(path)?.len() > MAX_STATE_BYTES {
        return Err(invalid("runtime file too large"));
    }
    fs::read(path)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = read(path)?;
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    serde_json::from_slice(slice).map_err(|error| invalid(&error.to_string()))
}

pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    check_file(path)?;
    if data.len() as u64 > MAX_STATE_BYTES {
        return Err(invalid("runtime file too large"));
    }
    let parent = path.parent().ok_or_else(|| invalid("missing parent"))?;
    let temp = parent.join(format!(".tmp-{}", unique_id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)?;
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut data = serde_json::to_vec_pretty(value).map_err(|error| invalid(&error.to_string()))?;
    data.push(b'\n');
    write(path, &data)
}

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub struct Layout {
    pub project: PathBuf,
    pub base: PathBuf,
    pub local: PathBuf,
    pub runs: PathBuf,
}

impl Layout {
    pub fn open(project: &Path) -> io::Result<Self> {
        let project = project.canonicalize()?;
        if !project.is_dir() {
            return Err(invalid("project must be a directory"));
        }
        let base = project.join(".crewweave");
        safe_dir(&base)?;
        let local = base.join("local");
        let runs = base.join("runs");
        safe_dir(&local)?;
        safe_dir(&runs)?;
        let ignore = base.join(".gitignore");
        if !ignore.exists() {
            write(&ignore, b"/local/\n/runs/\n")?;
        }
        Ok(Self {
            project,
            base,
            local,
            runs,
        })
    }

    pub fn config(&self) -> PathBuf {
        self.base.join("project.json")
    }
    pub fn inventory(&self) -> PathBuf {
        self.local.join("inventory.json")
    }

    pub fn run_dir(&self, id: &str, create: bool) -> io::Result<PathBuf> {
        if id.is_empty()
            || id.len() > 100
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(invalid("invalid run ID"));
        }
        let path = self.runs.join(id);
        if create {
            fs::create_dir(&path)?;
        } else if !fs::symlink_metadata(&path)?.is_dir()
            || fs::symlink_metadata(&path)?.file_type().is_symlink()
        {
            return Err(invalid("invalid run directory"));
        }
        Ok(path)
    }
}

pub struct RunLock(PathBuf);

impl RunLock {
    pub fn acquire(dir: &Path, recover: bool) -> io::Result<Self> {
        let path = dir.join("run.lock");
        check_file(&path)?;
        if recover && path.exists() {
            // Only a human who has confirmed no runner is active may request recovery.
            fs::remove_file(&path)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        writeln!(file, "{}", std::process::id())?;
        Ok(Self(path))
    }
}

impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
