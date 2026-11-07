//! libnx/newlib filesystem access, also exercised by host regression tests.
use horizon_switch::{
    bundle::{BundleFile, Integrity, MAX_MANIFEST, Manifest, valid_id, validate_nro},
    i18n::tr,
    ui::Entry,
};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
};

pub fn error(key: &str, context: impl std::fmt::Display) -> String {
    format!("{} : {context}", tr(key))
}
pub fn read_manifest(path: &Path) -> Result<Manifest, String> {
    let mut file =
        File::open(path).map_err(|e| error("file.io", format!("{}: {e}", path.display())))?;
    let size = file.metadata().map_err(|e| error("file.io", e))?.len();
    if size > MAX_MANIFEST as u64 {
        return Err(error(
            "manifest.size",
            format!("{}: {size} / {MAX_MANIFEST}", path.display()),
        ));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|e| error("file.io", e))?;
        if count == 0 {
            break;
        }
        if bytes.len() + count > MAX_MANIFEST {
            return Err(error("manifest.size", path.display()));
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
    if bytes.len() as u64 != size {
        return Err(error("file.size", path.display()));
    }
    Manifest::parse(&bytes).map_err(|e| error(&e, path.display()))
}
pub fn scan(root: &Path) -> (Vec<Entry>, Vec<String>) {
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    for (folder, staged) in [("versions", false), ("inbox", true)] {
        let directory = root.join(folder);
        let listing = match fs::read_dir(&directory) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(error("file.io", format!("{}: {e}", directory.display())));
                continue;
            }
        };
        for item in listing {
            let Ok(item) = item else {
                continue;
            };
            if !item.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if !valid_id(&name) || name.starts_with('.') {
                continue;
            }
            if entries.len() >= 128 {
                warnings.push(error("manifest.size", directory.display()));
                break;
            }
            let path = item.path().join("manifest.json");
            match read_manifest(&path) {
                Ok(manifest) if manifest.id == name => {
                    if !item.path().join("engine.nro").is_file() {
                        warnings.push(error(
                            "manifest.files",
                            item.path().join("engine.nro").display(),
                        ));
                        continue;
                    }
                    entries.push(Entry { manifest, staged });
                }
                Ok(_) => warnings.push(error("manifest.schema", path.display())),
                Err(e) => warnings.push(e),
            }
        }
    }
    entries.sort_by(|a, b| {
        a.manifest
            .id
            .cmp(&b.manifest.id)
            .then(a.staged.cmp(&b.staged))
    });
    (entries, warnings)
}
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub file: Mutex<String>,
    pub cancel: AtomicBool,
}
pub struct Job {
    pub total: u64,
    pub progress: Arc<Progress>,
    pub receiver: mpsc::Receiver<Result<Entry, String>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Job {
    pub fn start(root: &Path, entry: Entry, full: bool) -> Result<Self, String> {
        // Installation always validates every immutable package file. Saves and mods
        // belong to instances/, not to this package manifest, and are never sampled.
        let indices = selected_indices(&entry.manifest, full || entry.staged);
        let total = indices.iter().map(|&i| entry.manifest.files[i].size).sum();
        let root = root.to_path_buf();
        let progress = Arc::new(Progress::default());
        let p = progress.clone();
        let (tx, receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("Horizon integrity".into())
            .spawn(move || {
                let base = root
                    .join(if entry.staged { "inbox" } else { "versions" })
                    .join(&entry.manifest.id);
                let result =
                    verify_files(&base, indices.iter().map(|&i| &entry.manifest.files[i]), &p)
                        .map(|()| entry);
                let _ = tx.send(result);
            })
            .map_err(|e| error("file.io", e))?;
        Ok(Self {
            total,
            progress,
            receiver,
            worker: Some(worker),
        })
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.progress.cancel.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[allow(dead_code)] // Also used by the host's full-package diagnostic and regression tests.
pub fn verify(base: &Path, manifest: &Manifest, progress: &Progress) -> Result<(), String> {
    verify_files(base, manifest.files.iter(), progress)
}

fn selected_indices(manifest: &Manifest, full: bool) -> Vec<usize> {
    if full {
        return (0..manifest.files.len()).collect();
    }
    // RandomState is seeded by the runtime RNG. Sorting fresh random priorities
    // samples distinct resource files without adding another RNG dependency.
    use std::hash::BuildHasher;
    let random = std::collections::hash_map::RandomState::new();
    let mut resources: Vec<_> = manifest
        .files
        .iter()
        .enumerate()
        .filter(|(_, file)| file.path.starts_with("resources/"))
        .map(|(index, _)| (random.hash_one(index), index))
        .collect();
    resources.sort_unstable();
    let mut indices: Vec<_> = manifest
        .files
        .iter()
        .enumerate()
        .filter(|(_, file)| file.path == "engine.nro")
        .map(|(index, _)| index)
        .collect();
    indices.extend(resources.into_iter().take(3).map(|(_, index)| index));
    indices
}

fn verify_files<'a>(
    base: &Path,
    files: impl IntoIterator<Item = &'a BundleFile>,
    progress: &Progress,
) -> Result<(), String> {
    let mut buffer = [0; 65536];
    for expected in files {
        if progress.cancel.load(Ordering::Acquire) {
            return Err(tr("verify.cancelled").into());
        }
        *progress.file.lock().unwrap_or_else(|e| e.into_inner()) = expected.path.clone();
        let path = base.join(&expected.path);
        let mut file =
            File::open(&path).map_err(|e| error("file.io", format!("{}: {e}", path.display())))?;
        let size = file.metadata().map_err(|e| error("file.io", e))?.len();
        if size != expected.size {
            return Err(format!(
                "{} : {}\n{} {} / {} {}",
                tr("file.size"),
                path.display(),
                size,
                tr("bytes.actual"),
                expected.size,
                tr("bytes.expected")
            ));
        }
        if expected.path == "engine.nro" {
            let mut header = [0; 128];
            file.read_exact(&mut header)
                .map_err(|e| error("engine.format", e))?;
            validate_nro(&header, size).map_err(|e| error(&e, path.display()))?;
            let offset = u32::from_le_bytes(header[4..8].try_into().unwrap());
            file.seek(SeekFrom::Start(offset.into()))
                .map_err(|e| error("file.io", e))?;
            let mut magic = [0; 4];
            file.read_exact(&mut magic)
                .map_err(|e| error("engine.format", e))?;
            if &magic != b"MOD0" {
                return Err(error("engine.format", path.display()));
            }
            file.seek(SeekFrom::Start(0))
                .map_err(|e| error("file.io", e))?;
        }
        let mut hash = Integrity::default();
        loop {
            if progress.cancel.load(Ordering::Acquire) {
                return Err(tr("verify.cancelled").into());
            }
            let count = file
                .read(&mut buffer)
                .map_err(|e| error("file.io", format!("{}: {e}", path.display())))?;
            if count == 0 {
                break;
            }
            hash.push(&buffer[..count], expected.size)
                .map_err(|e| error(&e, path.display()))?;
            progress.done.fetch_add(count as u64, Ordering::Relaxed);
        }
        hash.finish(expected)
            .map_err(|e| error(&e, path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_switch::bundle::BundleFile;
    #[test]
    fn quick_selection_checks_engine_and_three_distinct_resources() {
        let mut manifest = Manifest {
            schema: 1,
            id: "test".into(),
            minecraft: "26.3".into(),
            protocol: 777,
            files: vec![BundleFile {
                path: "engine.nro".into(),
                size: 128,
                sha256: "0".repeat(64),
            }],
        };
        for i in 0..20 {
            manifest.files.push(BundleFile {
                path: format!("resources/{i}.json"),
                size: 1,
                sha256: "0".repeat(64),
            });
        }
        let quick = selected_indices(&manifest, false);
        assert_eq!(quick.len(), 4);
        assert!(quick.contains(&0));
        assert_eq!(
            quick
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            4
        );
        assert_eq!(
            selected_indices(&manifest, true),
            (0..21).collect::<Vec<_>>()
        );
        // Fewer than three resources still yields all the available files once.
        manifest.files.truncate(2);
        let mut quick = selected_indices(&manifest, false);
        quick.sort_unstable();
        assert_eq!(quick, vec![0, 1]);
    }

    #[test]
    fn selected_corrupt_resource_is_rejected_and_full_check_catches_unsampled_damage() {
        use sha2::{Digest, Sha256};
        let root =
            std::env::temp_dir().join(format!("horizon-sample-integrity-{}", std::process::id()));
        assert!(!root.exists());
        fs::create_dir_all(root.join("resources")).unwrap();
        let expected = BundleFile {
            path: "resources/a.json".into(),
            size: 3,
            sha256: format!("{:x}", Sha256::digest(b"abc")),
        };
        fs::write(root.join(&expected.path), b"abc").unwrap();
        verify_files(&root, [&expected], &Progress::default()).unwrap();
        fs::write(root.join(&expected.path), b"xyz").unwrap();
        assert!(
            verify_files(&root, [&expected], &Progress::default())
                .unwrap_err()
                .contains(tr("file.hash"))
        );
        let other = BundleFile {
            path: "resources/b.json".into(),
            ..expected.clone()
        };
        fs::write(root.join(&other.path), b"abc").unwrap();
        // A partial check intentionally cannot prove that unsampled files are intact.
        verify_files(&root, [&other], &Progress::default()).unwrap();
        let manifest = Manifest {
            schema: 1,
            id: "test".into(),
            minecraft: "26.3".into(),
            protocol: 777,
            files: vec![expected, other],
        };
        assert!(verify(&root, &manifest, &Progress::default()).is_err());
        assert!(
            root.canonicalize()
                .unwrap()
                .starts_with(std::env::temp_dir().canonicalize().unwrap())
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn large_manifest_and_invalid_legacy_folder_do_not_hide_valid_engine() {
        let root =
            std::env::temp_dir().join(format!("horizon-launcher-scan-{}", std::process::id()));
        assert!(!root.exists());
        fs::create_dir_all(root.join("inbox")).unwrap();
        let version = root.join("versions/26.3-switch");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("engine.nro"), [0u8; 128]).unwrap();
        let mut manifest = Manifest {
            schema: 1,
            id: "26.3-switch".into(),
            minecraft: "26.3".into(),
            protocol: 777,
            files: vec![BundleFile {
                path: "engine.nro".into(),
                size: 128,
                sha256: "0".repeat(64),
            }],
        };
        for i in 0..20000 {
            manifest.files.push(BundleFile {
                path: format!("resources/manifest_size_regression_fixture/entry_{i:05}.json"),
                size: 1,
                sha256: "0".repeat(64),
            });
        }
        let bytes = serde_json::to_vec_pretty(&manifest).unwrap();
        assert!(bytes.len() > 2 * 1024 * 1024);
        assert!(bytes.len() < MAX_MANIFEST);
        fs::write(version.join("manifest.json"), bytes).unwrap();
        fs::create_dir_all(root.join("versions/legacy")).unwrap();
        fs::write(root.join("versions/legacy/manifest.json"), b"not-json").unwrap();
        let (entries, warnings) = scan(&root);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].manifest.id, "26.3-switch");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("legacy"));
        // Only this test's newly created temporary directory is removed.
        assert!(
            root.canonicalize()
                .unwrap()
                .starts_with(std::env::temp_dir().canonicalize().unwrap())
        );
        fs::remove_dir_all(root).unwrap();
    }
}
