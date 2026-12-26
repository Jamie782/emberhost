//! File operations confined to a server's directory.

use crate::error::{AppError, Result};
use serde::Serialize;
use std::{
    fs, io,
    io::Read,
    path::{Component, Path, PathBuf},
};

/// Largest file the built-in editor opens.
const MAX_EDIT: u64 = 4 * 1024 * 1024;
/// Limits that stop a hostile archive from filling the disk.
const MAX_UNPACKED: u64 = 64 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 500_000;

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub modified: Option<i64>,
}

pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    fs::write(&tmp, data)?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Reject names Windows or the server would misinterpret.
pub fn valid_name(name: &str) -> Result<&str> {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if name.is_empty()
        || name.len() > 200
        || name == "."
        || name == ".."
        || reserved
        || name.ends_with([' ', '.'])
        || name.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
    {
        return Err(AppError::invalid(format!("\"{name}\" is not a valid file name.")));
    }
    Ok(name)
}

/// Resolve a path from the interface to a real path inside `root`.
///
/// Traversal is rejected before touching the disk; then the deepest existing
/// ancestor is canonicalised so links and junctions cannot lead outside.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf> {
    let outside = || AppError::new("forbidden", "That path is outside the server's folder.");
    let root = root.canonicalize()?;
    let mut out = root.clone();
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
        let mut comps = Path::new(part).components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(c)), None) if !part.contains(':') && !part.contains('\0') => out.push(c),
            _ => return Err(outside()),
        }
    }
    let mut probe = out.as_path();
    loop {
        // symlink_metadata sees dangling links, which `exists` would miss.
        if fs::symlink_metadata(probe).is_ok() {
            let real = probe.canonicalize().map_err(|_| outside())?;
            if !real.starts_with(&root) {
                return Err(outside());
            }
            break;
        }
        probe = probe.parent().ok_or_else(outside)?;
    }
    Ok(out)
}

/// Like `resolve`, but refuses the server folder itself.
fn resolve_child(root: &Path, rel: &str) -> Result<PathBuf> {
    let p = resolve(root, rel)?;
    if p == root.canonicalize()? {
        return Err(AppError::new("forbidden", "The server folder itself cannot be changed here."));
    }
    Ok(p)
}

fn relative(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn entry(root: &Path, p: &Path) -> Option<Entry> {
    let m = fs::metadata(p).ok()?;
    Some(Entry {
        name: p.file_name()?.to_string_lossy().into_owned(),
        path: relative(root, p),
        dir: m.is_dir(),
        size: if m.is_dir() { 0 } else { m.len() },
        modified: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64),
    })
}

fn sort(v: &mut [Entry]) {
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
}

pub fn list(root: &Path, rel: &str) -> Result<Vec<Entry>> {
    let dir = resolve(root, rel)?;
    let croot = root.canonicalize()?;
    let mut out: Vec<Entry> = fs::read_dir(dir)?.flatten().filter_map(|e| entry(&croot, &e.path())).collect();
    sort(&mut out);
    Ok(out)
}

pub fn search(root: &Path, query: &str) -> Result<Vec<Entry>> {
    let croot = root.canonicalize()?;
    let q = query.to_lowercase();
    let mut out: Vec<Entry> = walkdir::WalkDir::new(&croot)
        .min_depth(1)
        .into_iter()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_lowercase().contains(&q))
        .take(300)
        .filter_map(|e| entry(&croot, e.path()))
        .collect();
    sort(&mut out);
    Ok(out)
}

pub fn read_text(root: &Path, rel: &str) -> Result<String> {
    let p = resolve(root, rel)?;
    if fs::metadata(&p)?.len() > MAX_EDIT {
        return Err(AppError::new("too_large", "This file is too large for the built-in editor (4 MB limit)."));
    }
    let bytes = fs::read(p)?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Err(AppError::new("binary", "This is not a text file."));
    }
    String::from_utf8(bytes).map_err(|_| AppError::new("binary", "This file is not UTF-8 text, so editing it here could damage it."))
}

pub fn write_text(root: &Path, rel: &str, text: &str) -> Result<()> {
    write_atomic(&resolve_child(root, rel)?, text.as_bytes())
}

pub fn mkdir(root: &Path, rel: &str) -> Result<()> {
    let p = resolve_child(root, rel)?;
    valid_name(&p.file_name().unwrap_or_default().to_string_lossy())?;
    Ok(fs::create_dir(p)?)
}

pub fn create_file(root: &Path, rel: &str) -> Result<()> {
    let p = resolve_child(root, rel)?;
    valid_name(&p.file_name().unwrap_or_default().to_string_lossy())?;
    fs::OpenOptions::new().write(true).create_new(true).open(p)?;
    Ok(())
}

pub fn rename(root: &Path, from: &str, to: &str) -> Result<()> {
    let (a, b) = (resolve_child(root, from)?, resolve_child(root, to)?);
    valid_name(&b.file_name().unwrap_or_default().to_string_lossy())?;
    // Allow changes of letter case only, which look like a clash on Windows.
    let same = a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy());
    if b.exists() && !same {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
    }
    if b.starts_with(&a) && a != b {
        return Err(AppError::invalid("A folder cannot be moved into itself."));
    }
    Ok(fs::rename(a, b)?)
}

pub fn delete(root: &Path, rels: &[String]) -> Result<()> {
    for rel in rels {
        let p = resolve_child(root, rel)?;
        if p.is_dir() { fs::remove_dir_all(p)? } else { fs::remove_file(p)? }
    }
    Ok(())
}

/// First free "name (2).ext" style variant of `path`.
pub fn free_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|i| path.with_file_name(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).unwrap()
}

pub fn duplicate(root: &Path, rel: &str) -> Result<()> {
    let p = resolve_child(root, rel)?;
    let to = free_path(&p);
    if p.is_dir() { copy_dir(&p, &to, &|_| true) } else { fs::copy(p, to).map(|_| ()).map_err(Into::into) }
}

/// Copy files or folders chosen by the user into the server.
pub fn upload(root: &Path, rel_dir: &str, sources: &[String]) -> Result<usize> {
    let dir = resolve(root, rel_dir)?;
    let mut n = 0;
    for s in sources {
        let src = Path::new(s);
        let name = src.file_name().ok_or_else(|| AppError::invalid("That item cannot be uploaded."))?;
        let to = free_path(&dir.join(name));
        if src.is_dir() {
            if dir.starts_with(src.canonicalize()?) {
                return Err(AppError::invalid("A folder cannot be copied into itself."));
            }
            copy_dir(src, &to, &|_| true)?
        } else {
            fs::copy(src, to)?;
        }
        n += 1;
    }
    Ok(n)
}

pub fn download(root: &Path, rel: &str, dest: &Path) -> Result<()> {
    let p = resolve(root, rel)?;
    if p.is_dir() {
        zip_dir(&p, dest, 6, &|_| true, &mut |_| Ok(()))?;
    } else {
        fs::copy(p, dest)?;
    }
    Ok(())
}

/// Recursive copy that does not follow links. `keep` receives relative paths.
pub fn copy_dir(from: &Path, to: &Path, keep: &dyn Fn(&str) -> bool) -> Result<()> {
    fs::create_dir_all(to)?;
    let mut it = walkdir::WalkDir::new(from).min_depth(1).into_iter();
    while let Some(e) = it.next() {
        let e = e?;
        let rel = relative(from, e.path());
        if !keep(&rel) {
            if e.file_type().is_dir() {
                it.skip_current_dir();
            }
            continue;
        }
        let target = to.join(&rel);
        if e.file_type().is_dir() {
            fs::create_dir_all(target)?;
        } else if e.file_type().is_file() {
            fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

pub fn dir_size(p: &Path) -> u64 {
    walkdir::WalkDir::new(p).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

/// Zip a directory. `tick` gets the bytes processed so far and may abort.
pub fn zip_dir(
    from: &Path,
    dest: &Path,
    level: u32,
    keep: &dyn Fn(&str) -> bool,
    tick: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<u64> {
    let opts = zip::write::SimpleFileOptions::default().large_file(true);
    let opts = if level == 0 {
        opts.compression_method(zip::CompressionMethod::Stored)
    } else {
        opts.compression_method(zip::CompressionMethod::Deflated).compression_level(Some(level as i64))
    };
    let mut w = zip::ZipWriter::new(io::BufWriter::new(fs::File::create(dest)?));
    let mut done = 0u64;
    let mut buf = vec![0u8; 256 * 1024];
    let mut it = walkdir::WalkDir::new(from).min_depth(1).into_iter();
    while let Some(e) = it.next() {
        let e = e?;
        let rel = relative(from, e.path());
        if !keep(&rel) || e.path() == dest {
            if e.file_type().is_dir() {
                it.skip_current_dir();
            }
            continue;
        }
        if e.file_type().is_dir() {
            w.add_directory(format!("{rel}/"), opts)?;
        } else if e.file_type().is_file() {
            let mut f = match fs::File::open(e.path()) {
                Ok(f) => f,
                // Servers rotate and delete logs while they run.
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(err) => return Err(AppError::from(err).context(&rel)),
            };
            w.start_file(rel.as_str(), opts)?;
            loop {
                let n = f.read(&mut buf).map_err(|err| AppError::from(err).context(&rel))?;
                if n == 0 {
                    break;
                }
                io::Write::write_all(&mut w, &buf[..n])?;
                done += n as u64;
                tick(done)?;
            }
        }
    }
    w.finish()?.into_inner().map_err(|e| AppError::from(e.into_error()))?.sync_all()?;
    Ok(done)
}

/// Extract an archive, refusing entries that point outside `dest`, links, and
/// archives that expand unreasonably.
pub fn unzip(archive: &Path, dest: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(io::BufReader::new(fs::File::open(archive)?))
        .map_err(|_| AppError::new("archive", "This is not a readable ZIP archive."))?;
    if z.len() > MAX_ENTRIES {
        return Err(AppError::new("archive", "This archive contains too many files."));
    }
    fs::create_dir_all(dest)?;
    let mut budget = MAX_UNPACKED;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let bad = || AppError::new("archive", "This archive contains unsafe paths, so it was not extracted.");
        if f.is_symlink() {
            return Err(bad());
        }
        // Some Windows tools write backslashes.
        let name = f.name().replace('\\', "/");
        if name.starts_with('/') || name.split('/').any(|p| p == ".." || p.contains(':') || p.contains('\0')) {
            return Err(bad());
        }
        let out = resolve(dest, &name)?;
        if name.ends_with('/') {
            fs::create_dir_all(out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            fs::create_dir_all(p)?;
        }
        let mut o = fs::File::create(&out)?;
        let n = io::copy(&mut (&mut f).take(budget + 1), &mut o)?;
        budget = budget.checked_sub(n).ok_or_else(|| AppError::new("archive", "This archive is too large to extract."))?;
    }
    Ok(())
}

pub fn extract_here(root: &Path, rel: &str) -> Result<()> {
    let p = resolve_child(root, rel)?;
    let to = free_path(&p.with_extension(""));
    unzip(&p, &to).inspect_err(|_| {
        let _ = fs::remove_dir_all(&to);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn traversal_is_rejected() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("srv");
        fs::create_dir(&root).unwrap();
        for bad in ["../x", "a/../../x", "..\\x", "C:\\Windows", "a/C:/x", "world/..", "x\0y"] {
            assert_eq!(resolve(&root, bad).unwrap_err().code, "forbidden", "{bad}");
        }
        assert!(resolve(&root, "/etc/passwd").unwrap().starts_with(root.canonicalize().unwrap()));
        assert!(resolve(&root, "plugins/new.txt").is_ok());
        assert!(delete(&root, &["".into()]).is_err());
        assert!(root.exists());
    }

    #[cfg(unix)]
    #[test]
    fn links_cannot_escape() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("srv");
        fs::create_dir(&root).unwrap();
        std::os::unix::fs::symlink(d.path(), root.join("out")).unwrap();
        std::os::unix::fs::symlink(d.path().join("nope"), root.join("dangling")).unwrap();
        assert!(resolve(&root, "out/secret").is_err());
        assert!(write_text(&root, "dangling", "x").is_err());
    }

    #[test]
    fn hostile_archives_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let zip = d.path().join("evil.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
        w.start_file("../evil.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
        assert_eq!(unzip(&zip, &d.path().join("out")).unwrap_err().code, "archive");
        assert!(!d.path().join("evil.txt").exists());
    }

    #[test]
    fn zip_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("a");
        fs::create_dir_all(src.join("world/region")).unwrap();
        fs::write(src.join("world/region/r.mca"), vec![7u8; 300_000]).unwrap();
        fs::write(src.join("session.lock"), "x").unwrap();
        let zip = d.path().join("b.zip");
        zip_dir(&src, &zip, 6, &|r| r != "session.lock", &mut |_| Ok(())).unwrap();
        unzip(&zip, &d.path().join("c")).unwrap();
        assert_eq!(fs::read(d.path().join("c/world/region/r.mca")).unwrap().len(), 300_000);
        assert!(!d.path().join("c/session.lock").exists());
    }

    #[test]
    fn names() {
        for bad in ["", "..", "a/b", "NUL", "com1.txt", "x.", "a:b"] {
            assert!(valid_name(bad).is_err(), "{bad}");
        }
        assert!(valid_name("My World").is_ok());
    }
}
