//! Bounded Java server-list status exchange, independent of std and transport.
//! Gameplay still belongs to horizon-protocol + horizon-client, not this module.
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

pub const MAX_STATUS: usize = 65536;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub timeout_secs: u64,
}
impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "192.168.1.50".into(),
            port: 25565,
            username: "SwitchPlayer".into(),
            timeout_secs: 5,
        }
    }
}
impl ServerConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.host.is_empty()
            || self.host.len() > 255
            || self.host.contains('\0')
            || self.port == 0
            || !(1..=30).contains(&self.timeout_secs)
            || self.username.is_empty()
            || self.username.len() > 16
            || !self
                .username
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("network.config");
        }
        Ok(())
    }
}

fn varint(mut value: u32, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        out.push(byte | if value > 0 { 0x80 } else { 0 });
        if value == 0 {
            break;
        }
    }
}

pub fn request(config: &ServerConfig, protocol: i32) -> Result<Vec<u8>, &'static str> {
    config.validate()?;
    let mut body = Vec::new();
    body.push(0);
    varint(protocol as u32, &mut body);
    varint(config.host.len() as u32, &mut body);
    body.extend_from_slice(config.host.as_bytes());
    body.extend_from_slice(&config.port.to_be_bytes());
    body.push(1);
    let mut out = Vec::new();
    varint(body.len() as u32, &mut out);
    out.extend(body);
    out.extend([1, 0]);
    Ok(out)
}

fn read_varint(bytes: &[u8]) -> Result<Option<(usize, usize)>, &'static str> {
    let mut result = 0u32;
    for (i, &byte) in bytes.iter().take(5).enumerate() {
        if i == 4 && byte > 0x07 {
            return Err("network.packet");
        }
        result |= ((byte & 0x7f) as u32) << (i * 7);
        if byte & 0x80 == 0 {
            return Ok(Some((result as usize, i + 1)));
        }
    }
    if bytes.len() >= 5 {
        Err("network.packet")
    } else {
        Ok(None)
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct ServerStatus {
    pub version: ServerVersion,
    pub players: Players,
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct ServerVersion {
    pub name: String,
    pub protocol: i32,
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Players {
    pub online: u32,
    pub max: u32,
}

#[derive(Default)]
pub struct Decoder {
    bytes: Vec<u8>,
}
impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) -> Result<Option<ServerStatus>, &'static str> {
        if self.bytes.len() + bytes.len() > MAX_STATUS + 5 {
            return Err("network.packet");
        }
        self.bytes.extend_from_slice(bytes);
        let Some((length, prefix)) = read_varint(&self.bytes)? else {
            return Ok(None);
        };
        if !(2..=MAX_STATUS).contains(&length) {
            return Err("network.packet");
        }
        if self.bytes.len() < prefix + length {
            return Ok(None);
        }
        let body = &self.bytes[prefix..prefix + length];
        if body[0] != 0 {
            return Err("network.packet");
        }
        let (json_len, json_prefix) = read_varint(&body[1..])?.ok_or("network.packet")?;
        if 1 + json_prefix + json_len != body.len() {
            return Err("network.packet");
        }
        serde_json::from_slice(&body[1 + json_prefix..])
            .map(Some)
            .map_err(|_| "network.packet")
    }
}
