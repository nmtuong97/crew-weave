//! Unified Windows-aware relative path validation, reparse-point checks, and contained I/O.
use crate::store;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[cfg(windows)]
pub fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    meta.file_type().is_symlink() || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
pub fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Strictly validate a relative path for Windows and cross-platform safety.
pub fn validate_rel_path(rel: &str) -> io::Result<PathBuf> {
    if rel.is_empty()
        || rel.len() > 240
        || rel.contains('\0')
        || rel.chars().any(|c| c.is_ascii_control())
        || rel.contains(':')
        || rel.starts_with('/')
        || rel.starts_with('\\')
    {
        return Err(store::invalid("unsafe relative path"));
    }
    let normalized = rel.replace('\\', "/");
    if normalized.starts_with("//") {
        return Err(store::invalid("UNC or network path rejected"));
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(store::invalid("path traversal or empty component rejected"));
        }
        if part.ends_with(' ') || part.ends_with('.') {
            return Err(store::invalid("trailing space or dot in filename rejected"));
        }
        let stem = part.split('.').next().unwrap_or(part).trim_end();
        if WINDOWS_RESERVED
            .iter()
            .any(|res| stem.eq_ignore_ascii_case(res))
        {
            return Err(store::invalid("Windows reserved filename rejected"));
        }
        if part.eq_ignore_ascii_case(".git") || part.eq_ignore_ascii_case(".crewweave") {
            return Err(store::invalid(
                "protected directory .git or .crewweave rejected",
            ));
        }
        out.push(part);
    }
    for comp in out.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(store::invalid("non-normal path component rejected"));
        }
    }
    Ok(out)
}

/// Verify that `root` + `rel` contains no symlinks/junctions/reparse points and stays inside `root`.
pub fn verify_containment(root: &Path, rel: &Path) -> io::Result<PathBuf> {
    let root_canon = root.canonicalize()?;
    let root_meta = fs::symlink_metadata(root)?;
    if !root_meta.is_dir() || is_reparse_or_symlink(&root_meta) {
        return Err(store::invalid("project root is a symlink or reparse point"));
    }
    let mut cur = root.to_path_buf();
    let mut deepest_existing = root.to_path_buf();
    for comp in rel.components() {
        let Component::Normal(seg) = comp else {
            return Err(store::invalid("non-normal path component"));
        };
        cur.push(seg);
        match fs::symlink_metadata(&cur) {
            Ok(meta) => {
                if is_reparse_or_symlink(&meta) {
                    return Err(store::invalid(
                        "symlink, junction, or reparse point rejected",
                    ));
                }
                deepest_existing = cur.clone();
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) => return Err(e),
        }
    }
    let deepest_canon = deepest_existing.canonicalize()?;
    if !deepest_canon.starts_with(&root_canon) {
        return Err(store::invalid("path escapes contained root"));
    }
    Ok(root.join(rel))
}

/// Check for case-insensitive collision when creating a new file in an existing directory.
pub fn check_case_collision_for_create(root: &Path, rel: &Path) -> io::Result<()> {
    let mut cur = root.to_path_buf();
    for comp in rel.components() {
        let Component::Normal(seg) = comp else {
            return Err(store::invalid("non-normal path component"));
        };
        let seg_str = seg.to_string_lossy();
        if cur.is_dir() {
            for entry in fs::read_dir(&cur)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case(&seg_str) && name != seg_str {
                    return Err(store::invalid(
                        "case-insensitive filename collision rejected",
                    ));
                }
            }
        }
        cur.push(seg);
    }
    Ok(())
}

pub fn read_contained(root: &Path, rel: &Path) -> io::Result<Vec<u8>> {
    let target = verify_containment(root, rel)?;
    let meta = fs::symlink_metadata(&target)?;
    if !meta.is_file() || is_reparse_or_symlink(&meta) {
        return Err(store::invalid("target is not a regular non-reparse file"));
    }
    store::read(&target)
}

pub fn write_contained(root: &Path, rel: &Path, data: &[u8]) -> io::Result<()> {
    let _ = verify_containment(root, rel)?;
    if let Some(parent) = rel.parent() {
        if !parent.as_os_str().is_empty() {
            let parent_abs = root.join(parent);
            fs::create_dir_all(&parent_abs)?;
            let _ = verify_containment(root, parent)?;
        }
    }
    let target = verify_containment(root, rel)?;
    let parent = target
        .parent()
        .ok_or_else(|| store::invalid("missing parent"))?;
    let temp = parent.join(format!(".tmp-{}", store::unique_id()));
    let res = (|| {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, &target)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&temp);
    }
    res
}

pub fn remove_contained(root: &Path, rel: &Path) -> io::Result<()> {
    let target = verify_containment(root, rel)?;
    let meta = fs::symlink_metadata(&target)?;
    if !meta.is_file() || is_reparse_or_symlink(&meta) {
        return Err(store::invalid("target is not a regular non-reparse file"));
    }
    fs::remove_file(&target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_and_reserved_paths() {
        for bad in [
            "",
            "../escape.txt",
            "a\\..\\b.txt",
            "/etc/passwd",
            "\\Windows\\System32",
            "C:\\Windows\\win.ini",
            "\\\\?\\C:\\foo",
            "//server/share/file",
            "foo.txt:ads",
            "CON",
            "dir/nul.txt",
            "COM1.log",
            "file. ",
            "file.",
            ".git/config",
            ".GIT/HEAD",
            "sub/.crewweave/local/key.json",
        ] {
            assert!(validate_rel_path(bad).is_err(), "expected reject for {bad}");
        }
        assert!(validate_rel_path("src/lib.rs").is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn rejects_windows_junction_reparse_point() {
        use std::process::Command;
        let base = std::env::temp_dir().join(format!("crewweave-junc-{}", store::unique_id()));
        let proj = base.join("proj");
        let outside = base.join("outside");
        fs::create_dir_all(&proj).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "secret").unwrap();

        let link = proj.join("link");
        let status = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &link.to_string_lossy(),
                &outside.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());

        let rel = validate_rel_path("link/secret.txt").unwrap();
        assert!(verify_containment(&proj, &rel).is_err());
        assert!(write_contained(&proj, &rel, b"pwn").is_err());

        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&base);
    }
}
