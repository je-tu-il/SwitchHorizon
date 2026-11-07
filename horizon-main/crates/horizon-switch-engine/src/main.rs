fn main() {
    horizon_switch_platform::initialize_thread_pointer();
    startup_note("engine 0.1.5: Rust main reached");
    // Resolve argv[0] before Options changes the working directory.
    let _ = horizon_threads::current_exe();
    let default_game = "/switch/horizon/instances/26.3-switch";
    let arguments: Vec<_> = std::env::args().collect();
    let option = |keys: &[&str]| {
        arguments
            .windows(2)
            .find(|pair| keys.contains(&pair[0].as_str()))
            .map(|pair| pair[1].as_str())
    };
    let game_directory = option(&["--game-dir", "--gameDir"]);
    if game_directory.is_none() {
        if let Err(error) = std::fs::create_dir_all(default_game)
            .and_then(|()| std::env::set_current_dir(default_game))
        {
            eprintln!("Switch game directory: {error}");
            return;
        }
    }
    let home = option(&["--home"])
        .or(game_directory)
        .unwrap_or(default_game);
    horizon_client::logging::set_game_home(home.into());
    if let Err(error) = horizon_switch_platform::initialize_network() {
        startup_note(&format!("BSD initialization failed: {error:#x}"));
        eprintln!("Switch BSD initialization failed: 0x{error:08x}");
    }
    startup_note("entering Horizon client (resources, window, GPU and menus)");
    horizon_client::entry::main();
    startup_note("Horizon client returned normally");
    // The existing Minecraft Quit Game button exits the event loop. Once its
    // resources are released, return to instance selection via hbmenu next-load.
    unsafe extern "C" {
        fn envHasNextLoad() -> bool;
        fn envSetNextLoad(path: *const u8, argv: *const u8) -> u32;
    }
    let launcher = b"sdmc:/switch/horizon/horizon.nro\0";
    if unsafe { envHasNextLoad() } {
        let result = unsafe { envSetNextLoad(launcher.as_ptr(), launcher.as_ptr()) };
        startup_note(&format!("return to instance launcher: {result:#x}"));
    }
}

#[cfg(target_os = "horizon")]
fn startup_note(message: &str) {
    horizon_switch_platform::append_startup_note(message);
}
