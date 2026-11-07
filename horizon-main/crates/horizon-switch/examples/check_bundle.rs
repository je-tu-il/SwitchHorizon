//! Developer-side validation using the actual launcher's installation contract.
use std::{fs::File, io::Read, path::PathBuf};
use horizon_switch::bundle::{Integrity, Manifest, validate_nro};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::args_os().nth(1).ok_or("expected bundle folder")?);
    let manifest = Manifest::parse(&std::fs::read(root.join("manifest.json"))?)?;
    let mut bytes = [0; 65536];
    for expected in &manifest.files {
        let mut file = File::open(root.join(&expected.path))?;
        let mut integrity = Integrity::default();
        loop {
            let length = file.read(&mut bytes)?;
            if length == 0 { break; }
            integrity.push(&bytes[..length], expected.size)?;
        }
        integrity.finish(expected)?;
        if expected.path == "engine.nro" {
            let mut header = [0; 128];
            File::open(root.join(&expected.path))?.read_exact(&mut header)?;
            validate_nro(&header, expected.size)?;
        }
    }
    println!("Verified {} files for {} ({} bytes)", manifest.files.len(), manifest.id, manifest.total_bytes());
    Ok(())
}
