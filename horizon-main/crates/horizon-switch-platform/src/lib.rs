//! Native Switch services. The game itself continues using Horizon's shared systems.
#[cfg(target_os = "horizon")]
mod native;
#[cfg(target_os = "horizon")]
pub use native::*;
#[cfg(target_os = "horizon")]
mod sockets;
#[cfg(target_os = "horizon")]
pub use sockets::{tcp_connect_from, tcp_listen_reuse};
#[cfg(target_os = "horizon")]
mod audio;
#[cfg(target_os = "horizon")]
pub use audio::AudioOutput;

/// libnx HidNpadCommonState; axes are signed, in -32768..32767.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct PadSnapshot {
    pub sample: u64,
    pub buttons: u64,
    pub left: [i32; 2],
    pub right: [i32; 2],
    pub attributes: u32,
    pub reserved: u32,
}

impl PadSnapshot {
    pub fn connected(&self) -> bool {
        self.attributes & 1 != 0
    }
    pub fn left_normalized(&self) -> [f32; 2] {
        self.left.map(|v| (v as f32 / 32767.).clamp(-1., 1.))
    }
    pub fn right_normalized(&self) -> [f32; 2] {
        self.right.map(|v| (v as f32 / 32767.).clamp(-1., 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn libnx_common_state_layout_and_stick_endpoints() {
        assert_eq!(core::mem::size_of::<PadSnapshot>(), 40);
        assert_eq!(core::mem::offset_of!(PadSnapshot, attributes), 32);
        let pad = PadSnapshot {
            left: [-32768, 32767],
            attributes: 1,
            ..Default::default()
        };
        assert_eq!(pad.left_normalized(), [-1., 1.]);
        assert!(pad.connected());
    }
}
