#![no_std]

extern crate alloc;

pub mod bundle;
pub mod i18n;
pub mod status;
pub mod ui;

#[path = "../../horizon-core/src/version.rs"]
pub mod version;
