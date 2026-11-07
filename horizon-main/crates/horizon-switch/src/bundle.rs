//! The on-SD contract between the launcher and a separately ported game engine.
use alloc::{collections::BTreeSet, format, string::String, vec::Vec};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const ROOT: &str = "sdmc:/switch/horizon";
pub const MAX_MANIFEST: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub struct Integrity {
    hash: Sha256,
    count: u64,
}
impl Integrity {
    pub fn push(&mut self, bytes: &[u8], expected_size: u64) -> Result<(), String> {
        self.count += bytes.len() as u64;
        if self.count > expected_size {
            return Err("manifest.size".into());
        }
        self.hash.update(bytes);
        Ok(())
    }
    pub fn finish(self, expected: &BundleFile) -> Result<(), String> {
        if self.count != expected.size {
            return Err("manifest.size".into());
        }
        if !format!("{:x}", self.hash.finalize()).eq_ignore_ascii_case(&expected.sha256) {
            return Err("file.hash".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub id: String,
    pub minecraft: String,
    pub protocol: i32,
    pub files: Vec<BundleFile>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BundleFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && id != "."
        && id != ".."
}

fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 240
        && path.split('/').all(|name| {
            !name.is_empty()
                && name.len() <= 255
                && name != "."
                && name != ".."
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
        && (path == "engine.nro" || path.starts_with("resources/"))
}

impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_MANIFEST {
            return Err("manifest.size".into());
        }
        let manifest: Self =
            serde_json::from_slice(bytes).map_err(|_| String::from("manifest.json"))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1
            || !valid_id(&self.id)
            || self.id.starts_with('.')
            || !valid_id(&self.minecraft)
            || self.protocol < 0
        {
            return Err("manifest.schema".into());
        }
        if self.files.len() < 2 || self.files.len() > 32768 {
            return Err("manifest.files".into());
        }
        let mut names = BTreeSet::new();
        let mut engine = false;
        let mut resources = false;
        let mut total = 0u64;
        for file in &self.files {
            if !valid_path(&file.path)
                || !names.insert(file.path.to_ascii_lowercase())
                || file.sha256.len() != 64
                || !file.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("manifest.path".into());
            }
            total = total.checked_add(file.size).ok_or("manifest.size")?;
            if total > 16 * 1024 * 1024 * 1024 {
                return Err("manifest.size".into());
            }
            engine |= file.path == "engine.nro" && file.size >= 0x80;
            resources |= file.path.starts_with("resources/") && file.size > 0;
        }
        if !engine || !resources {
            return Err("manifest.files".into());
        }
        Ok(())
    }

    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// No --world or --connect: the engine opens its own Minecraft title screen.
    pub fn launch(&self) -> (String, String) {
        let base = format!("{ROOT}/versions/{}", self.id);
        let engine = format!("{base}/engine.nro");
        let game_root = ROOT.strip_prefix("sdmc:").unwrap_or(ROOT);
        let resource_root = base.strip_prefix("sdmc:").unwrap_or(&base);
        let args = format!(
            "{engine} --resources {resource_root}/resources --game-dir {game_root}/instances/{id} --home {game_root}/instances/{id}",
            id = self.id
        );
        (engine, args)
    }
}

/// Structural NRO check only. This cannot prove that an engine implements gameplay.
pub fn validate_nro(header: &[u8], file_size: u64) -> Result<(), String> {
    if header.len() < 0x80 || &header[0x10..0x14] != b"NRO0" {
        return Err("engine.format".into());
    }
    let word = |offset| u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap()) as u64;
    let image = word(0x18);
    let text = (word(0x20), word(0x24));
    let ro = (word(0x28), word(0x2c));
    let data = (word(0x30), word(0x34));
    if image < 0x80
        || image > file_size
        || text.0 != 0
        || text.1 < 0x80
        || text.1 != ro.0
        || ro.0 + ro.1 != data.0
        || data.0 + data.1 != image
        || [text.0, text.1, ro.0, ro.1, data.0, data.1]
            .iter()
            .any(|n| n % 0x1000 != 0)
    {
        return Err("engine.format".into());
    }
    if word(0) & 0xfc00_0000 != 0x1400_0000 {
        return Err("engine.format".into());
    }
    Ok(())
}
