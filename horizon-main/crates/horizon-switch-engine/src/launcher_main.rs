//! Current libnx/std launcher. Shares Horizon's existing UI and package contract.
#[cfg(target_os = "horizon")]
mod launcher_display;
mod launcher_storage;
#[cfg(not(target_os = "horizon"))]
fn main() {}
#[cfg(target_os = "horizon")]
fn main() {
    horizon_switch_platform::initialize_thread_pointer();
    let root = std::path::Path::new(horizon_switch::bundle::ROOT);
    let _ = std::fs::create_dir_all(root);
    let mut log = std::fs::File::create(root.join("launcher.log")).ok();
    use std::io::Write;
    if let Some(log) = &mut log {
        let _ = writeln!(
            log,
            "Horizon Switch Launcher 0.3.1 - libnx ABI 1; manifest limit {}",
            horizon_switch::bundle::MAX_MANIFEST
        );
    }
    if let Err(error) = run(root, &mut log) {
        if let Some(log) = &mut log {
            let _ = writeln!(log, "{error}");
            let _ = log.sync_all();
        }
        eprintln!("{error}");
    }
}
#[cfg(target_os = "horizon")]
fn run(root: &std::path::Path, log: &mut Option<std::fs::File>) -> Result<(), String> {
    use horizon_switch::ui::{Model, Page};
    use std::{ffi::CString, io::Write, sync::atomic::Ordering, time::Duration};
    unsafe extern "C" {
        fn envHasNextLoad() -> bool;
        fn envSetNextLoad(path: *const u8, argv: *const u8) -> u32;
    }
    for name in ["versions", "inbox", "instances"] {
        std::fs::create_dir_all(root.join(name))
            .map_err(|e| launcher_storage::error("file.io", e))?;
    }
    let mut model = Model::default();
    fn refresh(root: &std::path::Path, model: &mut Model, log: &mut Option<std::fs::File>) {
        let (entries, warnings) = launcher_storage::scan(root);
        if let Some(log) = log {
            for warning in &warnings {
                let _ = writeln!(log, "SCAN: {warning}");
            }
            let _ = writeln!(log, "SCAN: {} valid version(s)", entries.len());
            let _ = log.flush();
        }
        model.entries = entries;
        model.selected = model.selected.min(model.entries.len().saturating_sub(1));
        if model.entries.is_empty() && !warnings.is_empty() {
            model.message = warnings.join("\n");
            model.page = Page::Message;
        } else {
            model.page = Page::Versions;
        }
    }
    refresh(root, &mut model, log);
    let mut display = launcher_display::Display::new()?;
    let mut verification: Option<launcher_storage::Job> = None;
    let mut last_buttons = 0;
    let mut last_touch = false;
    let mut dirty = true;
    while horizon_switch_platform::main_loop() {
        let pad = horizon_switch_platform::pad();
        let pressed = pad.buttons & !last_buttons;
        last_buttons = pad.buttons;
        let mut confirm = pressed & 1 != 0;
        let back = pressed & 2 != 0;
        let touch = launcher_display::touch();
        if !last_touch && let Some([x, y]) = touch {
            match model.page {
                Page::Versions => {
                    if (64..1216).contains(&x) && (268..532).contains(&y) {
                        let index = model.selected.saturating_sub(3) + (y as usize - 268) / 66;
                        if index < model.entries.len() {
                            model.selected = index;
                            dirty = true;
                        }
                    }
                    if (928..1216).contains(&x) && (562..618).contains(&y) {
                        confirm = true;
                    }
                }
                Page::Message => confirm = true,
                _ => {}
            }
        }
        last_touch = touch.is_some();
        if pressed & (1 << 11) != 0 {
            break;
        }
        match model.page {
            Page::Versions => {
                if !model.entries.is_empty() {
                    if pressed & ((1 << 13) | (1 << 17)) != 0 {
                        model.selected =
                            (model.selected + model.entries.len() - 1) % model.entries.len();
                        dirty = true;
                    }
                    if pressed & ((1 << 15) | (1 << 19)) != 0 {
                        model.selected = (model.selected + 1) % model.entries.len();
                        dirty = true;
                    }
                }
                if pressed & (1 << 2) != 0 {
                    refresh(root, &mut model, log);
                    dirty = true;
                }

                if (confirm || pressed & (1 << 3) != 0)
                    && let Some(entry) = model.entries.get(model.selected).cloned()
                {
                    let full = entry.staged || pressed & (1 << 3) != 0;
                    model.done = 0;
                    model.current_file.clear();
                    match launcher_storage::Job::start(root, entry, full) {
                        Ok(job) => {
                            model.total = job.total;
                            if let Some(log) = log {
                                let _ = writeln!(
                                    log,
                                    "VERIFY: {} / {} bytes",
                                    if full {
                                        "full"
                                    } else {
                                        "engine + 3 sampled resources"
                                    },
                                    job.total
                                );
                                let _ = log.flush();
                            }
                            verification = Some(job);
                            model.page = Page::Verify;
                        }
                        Err(e) => {
                            model.message = e;
                            model.page = Page::Message;
                        }
                    }
                    dirty = true;
                }
            }
            Page::Verify => {
                if back {
                    verification = None;
                    model.message("verify.cancelled");
                    dirty = true;
                } else if let Some(job) = &verification {
                    model.done = job.progress.done.load(Ordering::Relaxed);
                    model.current_file = job
                        .progress
                        .file
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    dirty = true;
                    if let Ok(result) = job.receiver.try_recv() {
                        verification = None;
                        match result {
                            Err(e) => {
                                if let Some(log) = log {
                                    let _ = writeln!(log, "VERIFY: {e}");
                                    let _ = log.flush();
                                }
                                model.message = e;
                                model.page = Page::Message;
                            }
                            Ok(entry) if entry.staged => {
                                let destination = root.join("versions").join(&entry.manifest.id);
                                if destination.exists() {
                                    model.message("install.exists");
                                } else {
                                    match std::fs::rename(
                                        root.join("inbox").join(&entry.manifest.id),
                                        destination,
                                    ) {
                                        Ok(()) => {
                                            refresh(root, &mut model, log);
                                            model.message("install.done");
                                        }
                                        Err(e) => {
                                            model.message = launcher_storage::error("file.io", e);
                                            model.page = Page::Message;
                                        }
                                    }
                                }
                            }
                            Ok(entry) => {
                                let (path, argv) = entry.manifest.launch();
                                let _ = std::fs::create_dir_all(
                                    root.join("instances").join(&entry.manifest.id),
                                );
                                if let Some(log) = log {
                                    let _ = writeln!(log, "LAUNCH: {path}");
                                    let _ = log.flush();
                                }
                                let path = CString::new(path).map_err(|e| e.to_string())?;
                                let argv = CString::new(argv).map_err(|e| e.to_string())?;
                                if unsafe { envHasNextLoad() }
                                    && unsafe {
                                        envSetNextLoad(path.as_ptr().cast(), argv.as_ptr().cast())
                                    } == 0
                                {
                                    break;
                                }
                                model.message("launch.unsupported");
                            }
                        }
                    }
                }
            }
            Page::Message => {
                if confirm || back {
                    model.page = Page::Versions;
                    dirty = true;
                }
            }
            Page::Network => {
                model.page = Page::Versions;
                dirty = true;
            }
        }
        if dirty {
            display.draw(&model)?;
            dirty = false;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    drop(verification);
    Ok(())
}
