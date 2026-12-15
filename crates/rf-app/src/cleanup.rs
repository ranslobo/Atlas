//! Review individual files only. Never follow links, touch cloud placeholders,
//! The UI uses the bin. Only an approved agent report can request permanent deletion.
use std::{fs, path::{Path, PathBuf}, os::windows::fs::MetadataExt, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::SystemTime};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Temp, Cache, Downloads }

#[derive(Clone)]
pub struct Item {
    pub path: PathBuf,
    pub bytes: u64,
    modified: SystemTime,
    created: SystemTime,
}

#[derive(Default)]
pub struct Report {
    pub items: Vec<Item>,
    pub skipped: usize,
}

fn ordinary(m: &fs::Metadata) -> bool {
    m.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) == 0
        && (m.is_dir() || m.file_attributes() & 4 == 0)
}

fn safe_path(path: &Path) -> bool {
    path.is_absolute() && path.ancestors().all(|p| fs::symlink_metadata(p).is_ok_and(|m| ordinary(&m)))
}

fn roots(kind: Kind) -> Vec<PathBuf> {
    let Some(local) = dirs::data_local_dir() else { return vec![] };
    match kind {
        Kind::Downloads => dirs::download_dir().into_iter().collect(),
        Kind::Temp => vec![local.join("Temp")],
        Kind::Cache => {
            let mut roots = Vec::new();
            for vendor in [r"Google\Chrome", r"Microsoft\Edge", r"BraveSoftware\Brave-Browser"] {
                let base = local.join(vendor).join("User Data");
                if !safe_path(&base) { continue; }
                for entry in fs::read_dir(base).into_iter().flatten().flatten() {
                    let name = entry.file_name();
                    if name == "Default" || name.to_string_lossy().starts_with("Profile ") {
                        for cache in ["Cache", "Code Cache", "GPUCache"] {
                            let dir = entry.path().join(cache);
                            if dir.is_dir() { roots.push(dir); }
                        }
                    }
                }
            }
            roots
        }
    }
}

pub fn scan(kind: Kind, cancel: &AtomicBool) -> Report {
    let mut result = Report::default();
    let days = match kind { Kind::Downloads => 30, Kind::Temp => 7, Kind::Cache => 1 };
    for root in roots(kind) {
        if safe_path(&root) && root.parent().is_some() && Some(&root) != dirs::home_dir().as_ref() {
            walk(root, days, kind != Kind::Downloads, cancel, &mut result);
        } else {
            result.skipped += 1;
        }
    }
    result.items.sort_unstable_by_key(|i| std::cmp::Reverse(i.bytes));
    result
}

fn walk(root: PathBuf, days: u64, recursive: bool, cancel: &AtomicBool, report: &mut Report) {
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else { report.skipped += 1; continue };
        for entry in entries {
            if cancel.load(Ordering::Relaxed) { return; }
            let Ok(e) = entry else { report.skipped += 1; continue };
            let Ok(m) = e.metadata() else { report.skipped += 1; continue };
            if !ordinary(&m) { report.skipped += 1; continue; }
            // WSL swap disks and source checkouts can live inside Temp.
            if m.is_dir() && recursive {
                if e.file_name() == ".git" || e.path().join(".git").exists() {
                    report.skipped += 1;
                } else {
                    stack.push(e.path());
                }
            }
            if m.is_file() && e.path().extension().is_some_and(|ext| ["vhd", "vhdx", "vmdk", "vdi"].iter().any(|s| ext.eq_ignore_ascii_case(s))) {
                report.skipped += 1;
                continue;
            }
            if !m.is_file() || m.len() == 0 { continue; }
            let (Ok(modified), Ok(created)) = (m.modified(), m.created()) else { continue };
            if modified.max(created).elapsed().is_ok_and(|age| age.as_secs() >= days * 86400) {
                report.items.push(Item { path: e.path(), bytes: m.len(), modified, created });
            }
        }
    }
}

fn unchanged(i: &Item) -> bool {
    safe_path(&i.path) && fs::symlink_metadata(&i.path).is_ok_and(|m|
        m.is_file() && m.len() == i.bytes && m.modified().ok() == Some(i.modified) && m.created().ok() == Some(i.created))
}

/// A report binds deletion to the same physical file, not just the path.
pub struct Snapshot {
    item: Item,
    identity: (u32, u32, u32),
}

fn identity(file: &fs::File) -> Option<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.ok()?;
    if info.nNumberOfLinks != 1 { return None; }
    Some((info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow))
}

impl Snapshot {
    fn open(item: &Item, delete: bool) -> Option<fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, DELETE};
        if !safe_path(&item.path) { return None; }
        let mut opts = fs::OpenOptions::new();
        opts.access_mode(FILE_READ_ATTRIBUTES.0 | if delete { DELETE.0 } else { 0 })
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
        if delete { opts.share_mode(0); }
        let file = opts.open(&item.path).ok()?;
        let m = file.metadata().ok()?;
        (ordinary(&m) && m.is_file() && !m.permissions().readonly() && m.len() == item.bytes &&
            m.created().ok()? == item.created && m.modified().ok()? == item.modified).then_some(file)
    }

    pub fn capture(item: &Item) -> Option<Self> {
        let file = Self::open(item, false)?;
        Some(Self { item: item.clone(), identity: identity(&file)? })
    }

    pub fn delete(self) -> Option<u64> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
        let file = Self::open(&self.item, true)?;
        if identity(&file)? != self.identity { return None; }
        // Delete by the verified, exclusive handle. Never retry against a replacement by name.
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        unsafe {
            SetFileInformationByHandle(HANDLE(file.as_raw_handle()), FileDispositionInfo,
                std::ptr::from_ref(&info).cast(), std::mem::size_of_val(&info) as u32)
        }.ok()?;
        drop(file);
        matches!(self.item.path.try_exists(), Ok(false)).then_some(self.item.bytes)
    }
}

pub fn recycle(items: Vec<Item>) -> usize {
    let paths: Vec<_> = items.iter().filter(|i| unchanged(i)).map(|i| i.path.clone()).collect();
    if paths.is_empty() || rf_win::fastrecycle::bin_refuses_any(&paths) { return 0; }
    let tracker = Arc::new(rf_win::fileops::Tracker::new(Box::new(|_,_,_| {}), Default::default()));
    paths.len() - rf_win::fastrecycle::recycle(&paths, &tracker).len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_age_and_changes() {
        let dir = std::env::temp_dir().join(format!("rf-cleanup-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("sample.tmp");
        fs::write(&file, b"sample").unwrap();
        let disk = dir.join("swap.vhdx");
        fs::write(&disk, b"disk").unwrap();
        let mut report = Report::default();
        walk(dir.clone(), 7, true, &AtomicBool::new(false), &mut report);
        assert!(report.items.is_empty());
        walk(dir.clone(), 0, true, &AtomicBool::new(false), &mut report);
        assert_eq!(report.items.len(), 1);
        assert!(unchanged(&report.items[0]));
        let before = Snapshot::capture(&report.items[0]).unwrap();
        fs::write(&file, b"changed").unwrap();
        assert!(before.delete().is_none());
        assert!(file.exists());
        assert!(!unchanged(&report.items[0]));
        fs::remove_file(disk).unwrap();
        report.items.clear();
        walk(dir.clone(), 0, true, &AtomicBool::new(false), &mut report);
        assert_eq!(Snapshot::capture(&report.items[0]).unwrap().delete(), Some(7));
        assert!(!file.exists());
        fs::remove_dir(dir).unwrap();
    }
}
