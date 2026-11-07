use alloc::{format, string::String, vec, vec::Vec};
use horizon_switch::{
    bundle::{Integrity, MAX_MANIFEST, Manifest, ROOT, valid_id, validate_nro},
    status::ServerConfig,
    ui::Entry,
};
use nx::fs::{self, DirectoryEntryType, DirectoryOpenMode, FileAccessor, FileOpenOption};

fn io<T>(result: nx::result::Result<T>) -> Result<T, String> {
    result.map_err(|_| "file.io".into())
}

pub fn directory(path: &str) -> Result<(), String> {
    match fs::get_entry_type(path) {
        Ok(DirectoryEntryType::Directory) => Ok(()),
        Ok(_) => Err("file.io".into()),
        Err(_) => io(fs::create_directory(path)),
    }
}

pub fn initialize() -> Result<(), String> {
    io(fs::initialize_fspsrv_session())?;
    io(fs::mount_sd_card("sdmc"))?;
    for path in [
        "sdmc:/switch",
        ROOT,
        &format!("{ROOT}/versions"),
        &format!("{ROOT}/inbox"),
        &format!("{ROOT}/instances"),
    ] {
        directory(path)?;
    }
    Ok(())
}

pub fn read(path: &str, max: usize) -> Result<Vec<u8>, String> {
    let mut file = io(fs::open_file(path, FileOpenOption::Read()))?;
    let size = io(file.get_size())?;
    if size > max {
        return Err("manifest.size".into());
    }
    let mut data = vec![0; size];
    let mut offset = 0;
    while offset < size {
        let count = io(file.read_array(&mut data[offset..]))?;
        if count == 0 {
            return Err("file.io".into());
        }
        offset += count;
    }
    Ok(data)
}

pub fn scan() -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for (folder, staged) in [("versions", false), ("inbox", true)] {
        let mut dir = io(fs::open_directory(
            &format!("{ROOT}/{folder}"),
            DirectoryOpenMode::ReadDirectories(),
        ))?;
        while let Some(entry) = io(dir.read_next())? {
            let name = io(entry.name.get_string())?;
            if !valid_id(&name) || name.starts_with('.') {
                continue;
            }
            if entries.len() >= 128 {
                return Err("manifest.size".into());
            }
            let manifest = Manifest::parse(&read(
                &format!("{ROOT}/{folder}/{name}/manifest.json"),
                MAX_MANIFEST,
            )?)?;
            if manifest.id != name {
                return Err("manifest.schema".into());
            }
            entries.push(Entry { manifest, staged });
        }
    }
    entries.sort_by(|a, b| {
        a.manifest
            .id
            .cmp(&b.manifest.id)
            .then(a.staged.cmp(&b.staged))
    });
    Ok(entries)
}

pub fn server() -> Result<ServerConfig, String> {
    let path = format!("{ROOT}/server.json");
    if fs::get_entry_type(&path).is_err() {
        let data =
            serde_json::to_vec_pretty(&ServerConfig::default()).map_err(|_| "network.config")?;
        let mut file = io(fs::open_file(
            &path,
            FileOpenOption::Write() | FileOpenOption::Create(),
        ))?;
        io(file.write_array::<u8, true>(&data))?;
    }
    let config: ServerConfig =
        serde_json::from_slice(&read(&path, 8192)?).map_err(|_| "network.config")?;
    config.validate()?;
    Ok(config)
}

/// Reads at most 64 KiB each frame. Progress measures real bytes hashed.
pub struct Verification {
    pub entry: Entry,
    pub done: u64,
    index: usize,
    base: String,
    file: Option<FileAccessor>,
    file_read: u64,
    hash: Integrity,
    buffer: Vec<u8>,
}
impl Verification {
    pub fn new(entry: Entry) -> Self {
        let folder = if entry.staged { "inbox" } else { "versions" };
        Self {
            base: format!("{ROOT}/{folder}/{}", entry.manifest.id),
            entry,
            done: 0,
            index: 0,
            file: None,
            file_read: 0,
            hash: Integrity::default(),
            buffer: vec![0; 65536],
        }
    }
    pub fn current_file(&self) -> &str {
        self.entry
            .manifest
            .files
            .get(self.index)
            .map_or("", |f| f.path.as_str())
    }
    pub fn tick(&mut self) -> Result<bool, String> {
        let Some(item) = self.entry.manifest.files.get(self.index) else {
            return Ok(true);
        };
        if self.file.is_none() {
            let mut file = io(fs::open_file(
                &format!("{}/{}", self.base, item.path),
                FileOpenOption::Read(),
            ))?;
            if io(file.get_size())? as u64 != item.size {
                return Err("manifest.size".into());
            }
            if item.path == "engine.nro" {
                let mut header = [0; 0x80];
                if io(file.read_array(&mut header))? != header.len() {
                    return Err("engine.format".into());
                }
                validate_nro(&header, item.size)?;
                let module = u32::from_le_bytes(header[4..8].try_into().unwrap()) as u64;
                if module + 4 > item.size {
                    return Err("engine.format".into());
                }
                io(file.seek(fs::SeekFrom::Start(module)))?;
                let mut magic = [0; 4];
                if io(file.read_array(&mut magic))? != 4 || &magic != b"MOD0" {
                    return Err("engine.format".into());
                }
                io(file.seek(fs::SeekFrom::Start(0)))?;
            }
            self.file = Some(file);
        }
        let count = io(self.file.as_mut().unwrap().read_array(&mut self.buffer))?;
        self.hash.push(&self.buffer[..count], item.size)?;
        self.done += count as u64;
        self.file_read += count as u64;
        if self.file_read > item.size {
            return Err("manifest.size".into());
        }
        if count == 0 || self.file_read == item.size {
            if self.file_read != item.size {
                return Err("manifest.size".into());
            }
            core::mem::take(&mut self.hash).finish(item)?;
            self.file = None;
            self.file_read = 0;
            self.index += 1;
        }
        Ok(self.index == self.entry.manifest.files.len())
    }
    pub fn install(self) -> Result<(), String> {
        let destination = format!("{ROOT}/versions/{}", self.entry.manifest.id);
        if fs::get_entry_type(&destination).is_ok() {
            return Err("install.exists".into());
        }
        // Same-filesystem rename: no partial installed version becomes visible.
        io(fs::rename_directory(&self.base, &destination))
    }
}
