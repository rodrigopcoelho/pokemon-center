//! Crash-safe file replacement and hashing.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::{AppError, Context, Result};

/// Replace `path` with `bytes` atomically: write a sibling temp file, fsync it,
/// rename over the target, then fsync the directory. A crash at any point
/// leaves either the old or the new file, never a torn one.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_impl(path, bytes, false)
}

/// Like [`atomic_write`], but the file is created owner-only (0600 on Unix) from
/// the start, so secrets are never briefly readable by other users.
pub fn atomic_write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    write_impl(path, bytes, true)
}

fn write_impl(path: &Path, bytes: &[u8], private: bool) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| AppError::invalid(format!("{} has no parent directory", path.display())))?;
    fs::create_dir_all(dir).ctx(|| format!("creating {}", dir.display()))?;
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(
        ".{file_name}.tmp-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let result = (|| -> Result<()> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut f = opts
            .open(&tmp)
            .ctx(|| format!("creating {}", tmp.display()))?;
        f.write_all(bytes)
            .ctx(|| format!("writing {}", tmp.display()))?;
        f.sync_all().ctx(|| format!("syncing {}", tmp.display()))?;
        drop(f);
        fs::rename(&tmp, path).ctx(|| format!("replacing {}", path.display()))?;
        sync_dir(dir);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Copy a file and verify the copy's SHA-256 matches. Returns the hash.
pub fn verified_copy(src: &Path, dst: &Path) -> Result<String> {
    let bytes = fs::read(src).ctx(|| format!("reading {}", src.display()))?;
    let expected = sha256_hex(&bytes);
    atomic_write(dst, &bytes)?;
    let actual = sha256_file(dst)?;
    if actual != expected {
        return Err(AppError::corrupt(format!(
            "Backup verification failed for {}",
            dst.display()
        )));
    }
    Ok(expected)
}

#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
}
#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).ctx(|| format!("opening {}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f
            .read(&mut buf)
            .ctx(|| format!("reading {}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_and_leaves_no_temp_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a.sav");
        atomic_write(&p, b"one").unwrap();
        atomic_write(&p, b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    #[test]
    fn verified_copy_hashes() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        fs::write(&a, b"hello").unwrap();
        let h = verified_copy(&a, &tmp.path().join("sub/b")).unwrap();
        assert_eq!(h, sha256_hex(b"hello"));
    }
}
