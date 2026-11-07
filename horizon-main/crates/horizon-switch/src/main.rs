#![no_std]
#![no_main]

extern crate alloc;
extern crate nx;

mod network;
mod storage;

use alloc::{boxed::Box, format, sync::Arc};
use horizon_switch::{
    bundle::ROOT,
    i18n::tr,
    ui::{Model, Page, Painter, Surface},
    version,
};
use nx::applet::{AppletMessage, ICommonStateGetterClient, ProxyCommon};
use nx::{
    gpu::{
        self,
        canvas::{AlphaBlend, Canvas, CanvasManager, RGBA8},
    },
    input,
    result::*,
    service::hid,
    sync::RwLock,
    util,
};

#[unsafe(no_mangle)]
pub fn initialize_heap(heap: util::PointerAndSize) -> util::PointerAndSize {
    if heap.is_valid() {
        heap
    } else {
        let size = 0x10000000;
        util::PointerAndSize::new(nx::svc::set_heap_size(size).unwrap(), size)
    }
}

struct Display<'a, C>(&'a mut C);
impl<C: Canvas<ColorFormat = RGBA8>> Surface for Display<'_, C> {
    fn pixel(&mut self, x: i32, y: i32, rgb: u32) {
        self.0.draw_single(
            x,
            y,
            RGBA8::new_scaled((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255),
            AlphaBlend::None,
        );
    }
}

#[unsafe(no_mangle)]
pub fn main() -> Result<()> {
    // nx's CanvasManager requires Arc<RwLock<Context>>; this UI uses it on one thread.
    #[allow(clippy::arc_with_non_send_sync)]
    let gpu = Arc::new(RwLock::new(gpu::Context::new(
        gpu::NvDrvServiceKind::Application,
        gpu::ViServiceKind::Manager,
        0x800000,
    )?));
    let mut canvas = CanvasManager::<RGBA8>::new_stray(
        gpu,
        Default::default(),
        2,
        gpu::BlockLinearHeights::OneGob,
    )?;
    let input = input::Context::new(
        hid::NpadStyleTag::FullKey() | hid::NpadStyleTag::Handheld() | hid::NpadStyleTag::JoyDual(),
        1,
    )?;
    let mut handheld = input.get_player(hid::NpadIdType::Handheld);
    let mut controller = input.get_player(hid::NpadIdType::No1);
    let mut model = Model::default();
    let mut sd_ready = false;
    match storage::initialize().and_then(|()| {
        sd_ready = true;
        storage::scan()
    }) {
        Ok(entries) => model.entries = entries,
        Err(key) => model.message(&key),
    }
    let mut net: Option<network::Network> = None;
    let mut verification: Option<storage::Verification> = None;
    let mut was_touch = false;
    let mut dirty = true;
    let lifecycle = nx::applet::get_applet_proxy()
        .as_ref()
        .map(ProxyCommon::get_common_state_getter)
        .transpose()?;
    'application: loop {
        if let Some(state) = &lifecycle {
            while let Ok(message) = state.receive_message() {
                if message == AppletMessage::ExitRequest {
                    break 'application;
                }
                dirty = true;
            }
        }
        let (_, _, a, _) = handheld.get_button_updates();
        let (_, _, b, _) = controller.get_button_updates();
        let pressed = a | b;
        let touch = input.get_touch_state();
        let tapped = touch.count > 0 && !was_touch;
        was_touch = touch.count > 0;
        let mut confirm = pressed.contains(hid::NpadButton::A());
        let back = pressed.contains(hid::NpadButton::B());
        if pressed.contains(hid::NpadButton::Minus()) {
            break;
        }
        dirty |= pressed != hid::NpadButton::default() || tapped;
        match model.page {
            Page::Versions => {
                if pressed.intersects(hid::NpadButton::Down() | hid::NpadButton::StickLDown())
                    && !model.entries.is_empty()
                {
                    model.selected = (model.selected + 1) % model.entries.len();
                }
                if pressed.intersects(hid::NpadButton::Up() | hid::NpadButton::StickLUp())
                    && !model.entries.is_empty()
                {
                    model.selected =
                        (model.selected + model.entries.len() - 1) % model.entries.len();
                }
                if tapped {
                    let t = touch.touches[0];
                    if (64..1216).contains(&t.x) && (268..532).contains(&t.y) {
                        let i = model.selected.saturating_sub(3) + (t.y as usize - 268) / 66;
                        if i < model.entries.len() {
                            model.selected = i;
                        }
                    }
                    confirm |= (928..1216).contains(&t.x) && (562..618).contains(&t.y);
                }
                if confirm && let Some(entry) = model.entries.get(model.selected).cloned() {
                    model.total = entry.manifest.total_bytes();
                    model.done = 0;
                    verification = Some(storage::Verification::new(entry));
                    model.page = Page::Verify;
                }
                if pressed.contains(hid::NpadButton::X()) {
                    match (if sd_ready {
                        Ok(())
                    } else {
                        storage::initialize()
                    })
                    .and_then(|()| {
                        sd_ready = true;
                        storage::scan()
                    }) {
                        Ok(entries) => {
                            model.entries = entries;
                            model.selected =
                                model.selected.min(model.entries.len().saturating_sub(1));
                        }
                        Err(key) => model.message(&key),
                    }
                }
                if pressed.contains(hid::NpadButton::Y()) {
                    model.page = Page::Network;
                }
            }
            Page::Network => {
                if back {
                    if let Some(n) = &mut net {
                        n.cancel();
                    }
                    model.page = Page::Versions;
                }
                if confirm {
                    let started = (|| {
                        let config = storage::server()?;
                        model.server = format!("{}:{}", config.host, config.port);
                        if net.is_none() {
                            net = Some(network::Network::new()?);
                        }
                        let protocol = model
                            .entries
                            .get(model.selected)
                            .map_or(version::PROTOCOL_VERSION, |e| e.manifest.protocol);
                        net.as_mut().unwrap().start(&config, protocol)
                    })();
                    model.network_status = match started {
                        Ok(()) => tr("network.checking").into(),
                        Err(key) => tr(&key).into(),
                    };
                }
                if let Some(n) = &mut net
                    && n.active()
                {
                    match n.tick() {
                        Ok(Some(status)) => {
                            let protocol = model
                                .entries
                                .get(model.selected)
                                .map_or(version::PROTOCOL_VERSION, |e| e.manifest.protocol);
                            model.network_status = format!(
                                "{} · {} · {}/{}",
                                tr(if status.version.protocol == protocol {
                                    "network.available"
                                } else {
                                    "network.mismatch"
                                }),
                                status
                                    .version
                                    .name
                                    .chars()
                                    .take(40)
                                    .collect::<alloc::string::String>(),
                                status.players.online,
                                status.players.max
                            );
                            dirty = true;
                        }
                        Err(key) => {
                            model.network_status = tr(&key).into();
                            dirty = true;
                        }
                        Ok(None) => (),
                    }
                }
            }
            Page::Verify => {
                dirty = true;
                if back {
                    verification = None;
                    model.message("verify.cancelled");
                } else if let Some(job) = &mut verification {
                    model.current_file = job.current_file().into();
                    match job.tick() {
                        Ok(true) => {
                            let job = verification.take().unwrap();
                            if job.entry.staged {
                                match job.install().and_then(|()| storage::scan()) {
                                    Ok(entries) => {
                                        model.entries = entries;
                                        model.message("install.done");
                                    }
                                    Err(key) => model.message(&key),
                                }
                            } else {
                                let (path, argv) = job.entry.manifest.launch();
                                let game_dir =
                                    format!("{ROOT}/instances/{}", job.entry.manifest.id);
                                if let Err(key) = storage::directory(&game_dir) {
                                    model.message(&key);
                                } else if nx::hbl::get_next_load_path().is_none()
                                    || nx::hbl::get_next_load_argv().is_none()
                                {
                                    model.message("launch.unsupported");
                                } else {
                                    let result = nx::hbl::set_next_load_entry(
                                        Box::leak(path.into_boxed_str()),
                                        Box::leak(argv.into_boxed_str()),
                                    );
                                    if matches!(result, Ok((true, true))) {
                                        break;
                                    }
                                    model.message("launch.unsupported");
                                }
                            }
                        }
                        Ok(false) => model.done = job.done,
                        Err(key) => {
                            verification = None;
                            model.message(&key);
                        }
                    }
                }
            }
            Page::Message => {
                if confirm || back || tapped {
                    model.page = Page::Versions;
                }
            }
        }
        if dirty {
            canvas.render(None, |surface| {
                Painter::new(Display(surface)).draw(&model);
                Ok(())
            })?;
            dirty = false;
        }
        let _ = canvas.wait_vsync_event(Some(16_000_000));
        nx::thread::sleep(1_000_000)?;
    }
    drop(verification);
    drop(net);
    nx::fs::unmount_all();
    Ok(())
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    nx::util::simple_panic_handler::<nx::diag::log::lm::LmLogger>(
        info,
        nx::diag::abort::AbortLevel::FatalThrow(),
    )
}
