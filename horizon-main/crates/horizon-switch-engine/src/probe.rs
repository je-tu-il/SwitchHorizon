//! On-console checks of the real std/platform/protocol path, not a game simulation.
use std::{
    cell::Cell,
    fs::{self, File},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};

thread_local! { static CHECK: Cell<usize> = const { Cell::new(7) }; }
fn main() {
    horizon_switch_platform::initialize_thread_pointer();
    horizon_switch_platform::open_console();
    println!(
        "Horizon runtime test - not a playable game\nChecking the real Rust std / libnx path..."
    );
    horizon_switch_platform::update_console();
    let root = "sdmc:/switch/horizon-runtime-test";
    let _ = fs::create_dir_all(root);
    let Ok(mut out) = File::create(format!("{root}/runtime-results.txt")) else {
        return;
    };
    let _ = writeln!(out, "Horizon native runtime test. Not a playable game.");
    let now = Instant::now();
    CHECK.set(42);
    let shared = Arc::new(std::sync::Mutex::new(0usize));
    let mut threads = Vec::new();
    for i in 0..3 {
        let shared = shared.clone();
        threads.push(std::thread::spawn(move || {
            assert_eq!(CHECK.get(), 7);
            CHECK.set(i);
            *shared.lock().unwrap() += i;
            assert_eq!(CHECK.get(), i);
        }));
    }
    for thread in threads {
        thread.join().unwrap();
    }
    let tls = CHECK.get() == 42 && *shared.lock().unwrap() == 3;
    let _ = writeln!(
        out,
        "Threads and TLS: {}",
        if tls { "PASS" } else { "FAIL" }
    );
    std::thread::sleep(Duration::from_millis(25));
    let _ = writeln!(
        out,
        "Monotonic clock: {}",
        if now.elapsed() >= Duration::from_millis(25) {
            "PASS"
        } else {
            "FAIL"
        }
    );
    let path = format!("{root}/scratch.bin");
    let data = b"Horizon std SD-card round trip";
    let disk = fs::write(&path, data)
        .and_then(|()| fs::read(&path))
        .is_ok_and(|read| read == data);
    let _ = writeln!(out, "Filesystem: {}", if disk { "PASS" } else { "FAIL" });
    let _ = fs::remove_file(path);
    let network = horizon_switch_platform::initialize_network();
    let _ = writeln!(out, "Network service: {network:?}");
    if network.is_ok() {
        let tested = (|| -> std::io::Result<()> {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let address = listener.local_addr()?;
            let worker = std::thread::spawn(move || -> std::io::Result<()> {
                let mut client = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
                client.set_read_timeout(Some(Duration::from_secs(2)))?;
                client.write_all(b"Horizon")?;
                let mut echoed = [0; 7];
                client.read_exact(&mut echoed)?;
                if &echoed != b"Horizon" {
                    return Err(std::io::ErrorKind::InvalidData.into());
                }
                Ok(())
            });
            let deadline = Instant::now() + Duration::from_secs(3);
            let mut peer = loop {
                match listener.accept() {
                    Ok((peer, _)) => break peer,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        std::thread::sleep(Duration::from_millis(1))
                    }
                    Err(error) => return Err(error),
                }
            };
            peer.set_read_timeout(Some(Duration::from_secs(2)))?;
            let mut data = [0; 7];
            peer.read_exact(&mut data)?;
            peer.write_all(&data)?;
            worker
                .join()
                .map_err(|_| std::io::Error::other("network thread panic"))??;
            Ok(())
        })();
        let _ = writeln!(out, "std TCP loopback: {tested:?}");
    }
    let handshake = horizon_protocol::packets::handshake::Serverbound::Intention(
        horizon_protocol::packets::handshake::Intention {
            protocol: 777,
            host: "localhost".into(),
            port: 25565,
            intent: 1,
        },
    )
    .encode();
    let _ = writeln!(
        out,
        "Shared Minecraft handshake: {}",
        if handshake == b"\x00\x89\x06\x09localhost\x63\xdd\x01" {
            "PASS"
        } else {
            "FAIL"
        }
    );
    let _ = writeln!(
        out,
        "Minecraft version: {}",
        horizon_core::version::VANILLA_VERSION
    );
    let _ = writeln!(
        out,
        "Minecraft protocol: {}",
        horizon_core::version::PROTOCOL_VERSION
    );
    let _ = writeln!(
        out,
        "Native window: {:?}",
        horizon_switch_platform::dimensions()
    );
    let _ = writeln!(out, "Runtime checks finished; no gameplay is claimed.");
    let _ = out.flush();
    println!(
        "Checks finished. Results: {root}/runtime-results.txt\nPress PLUS to return to the homebrew menu."
    );
    while horizon_switch_platform::main_loop() {
        horizon_switch_platform::update_console();
        if horizon_switch_platform::pad().buttons & (1 << 10) != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    horizon_switch_platform::close_console();
}
