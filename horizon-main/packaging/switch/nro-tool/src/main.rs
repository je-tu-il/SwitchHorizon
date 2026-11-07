//! Convert an already compiled ARM64 ELF with the same library cargo-nx uses.
use std::{fs::{File, OpenOptions}, io::Read};
use linkle::format::{nacp::Nacp, nxo::Nxo};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !(3..=5).contains(&args.len()) { return Err("usage: horizon-nro-tool ELF OUTPUT.nro ICON.jpg [NAME [VERSION]]".into()); }
    let mut header = [0; 64];
    File::open(&args[0])?.read_exact(&mut header)?;
    if &header[..6] != b"\x7fELF\x02\x01" || u16::from_le_bytes([header[18],header[19]]) != 183 {
        return Err("expected an actual ARM64 ELF".into());
    }
    let metadata: Nacp = serde_json::from_value(serde_json::json!({"default_name":args.get(3).map_or("Horizon Minecraft - Switch",String::as_str),"default_author":"Horizon Team","version":args.get(4).map_or("0.1.0",String::as_str)}))?;
    let mut output = OpenOptions::new().write(true).create_new(true).open(&args[1])?;
    Nxo::from_elf(&args[0])?.write_nro(&mut output, None, Some(&args[2]), Some(metadata))?;
    println!("NRO generated: {}", args[1]);
    Ok(())
}
