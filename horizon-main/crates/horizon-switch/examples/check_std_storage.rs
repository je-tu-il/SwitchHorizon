//! Exercise the production std/libnx storage code against an actual local bundle.
#[allow(dead_code)]
#[path = "../../horizon-switch-engine/src/launcher_storage.rs"]
mod launcher_storage;

fn main() -> Result<(), String> {
    let path = std::env::args_os().nth(1).ok_or("bundle directory required")?;
    let path = std::path::Path::new(&path);
    let manifest = launcher_storage::read_manifest(&path.join("manifest.json"))?;
    launcher_storage::verify(path, &manifest, &launcher_storage::Progress::default())?;
    println!("Production storage PASS: {} files / {} bytes", manifest.files.len(), manifest.total_bytes());
    Ok(())
}
