use horizon_switch::{
    bundle::{BundleFile, Integrity, Manifest, validate_nro},
    status::{Decoder, ServerConfig, request},
};

fn manifest() -> Manifest {
    Manifest {
        schema: 1,
        id: "26.3-switch".into(),
        minecraft: "26.3".into(),
        protocol: 777,
        files: vec![
            BundleFile {
                path: "engine.nro".into(),
                size: 8192,
                sha256: "00".repeat(32),
            },
            BundleFile {
                path: "resources/blocks.json".into(),
                size: 1,
                sha256: "00".repeat(32),
            },
        ],
    }
}

#[test]
fn reject_paths_that_escape_or_alias_on_sd() {
    for path in [
        "../engine.nro",
        "/engine.nro",
        "resources/../engine.nro",
        "resources//a",
        "resources/a:b",
        "resources/a\\b",
        "resources/a b",
    ] {
        let mut m = manifest();
        m.files[1].path = path.into();
        assert!(m.validate().is_err(), "accepted {path}");
    }
    let mut m = manifest();
    let mut alias = m.files[1].clone();
    alias.path = "resources/BLOCKS.json".into();
    m.files.push(alias);
    assert!(m.validate().is_err());
    m = manifest();
    m.id = "..".into();
    assert!(m.validate().is_err());
}

#[test]
fn reject_incomplete_and_oversized_bundles() {
    let mut m = manifest();
    m.files.remove(0);
    assert!(m.validate().is_err());
    m = manifest();
    m.files[1].size = u64::MAX;
    assert!(m.validate().is_err());
    m = manifest();
    m.files[1].sha256 = "z".repeat(64);
    assert!(m.validate().is_err());
    assert!(Manifest::parse(br#"{"schema":1,"id":"1.20.4","files":[]}"#).is_err());
}

#[test]
fn launch_selected_engine_into_its_title_screen_and_own_game_folder() {
    let m = manifest();
    m.validate().unwrap();
    let (nro, args) = m.launch();
    assert_eq!(nro, "sdmc:/switch/horizon/versions/26.3-switch/engine.nro");
    assert_eq!(
        args,
        "sdmc:/switch/horizon/versions/26.3-switch/engine.nro --resources /switch/horizon/versions/26.3-switch/resources --game-dir /switch/horizon/instances/26.3-switch --home /switch/horizon/instances/26.3-switch"
    );
}

#[test]
fn file_integrity_rejects_corruption_truncation_and_extra_bytes() {
    // SHA-256("abc"), published FIPS 180-4 test vector.
    let file = BundleFile {
        path: "resources/a".into(),
        size: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
    };
    let mut good = Integrity::default();
    good.push(b"a", 3).unwrap();
    good.push(b"bc", 3).unwrap();
    good.finish(&file).unwrap();
    let mut bad = Integrity::default();
    bad.push(b"abd", 3).unwrap();
    assert_eq!(bad.finish(&file).unwrap_err(), "file.hash");
    let mut short = Integrity::default();
    short.push(b"ab", 3).unwrap();
    assert_eq!(short.finish(&file).unwrap_err(), "manifest.size");
    assert!(Integrity::default().push(b"abcd", 3).is_err());
}

#[test]
fn desktop_programs_and_synthetic_headers_are_not_engines() {
    assert!(validate_nro(b"MZ", 100000).is_err());
    let mut fake = [0; 0x80];
    fake[0x10..0x14].copy_from_slice(b"NRO0");
    assert!(validate_nro(&fake, 100000).is_err());
}

#[test]
fn handshake_matches_java_status_wire_bytes() {
    let config = ServerConfig {
        host: "localhost".into(),
        ..ServerConfig::default()
    };
    assert_eq!(
        request(&config, 777).unwrap(),
        b"\x10\x00\x89\x06\x09localhost\x63\xdd\x01\x01\x00"
    );
}

fn response() -> Vec<u8> {
    // Independent fixture, no production encoder used to build the response.
    let json = br#"{"version":{"name":"26.3","protocol":777},"players":{"online":2,"max":20}}"#;
    assert_eq!(json.len(), 74);
    let mut out = vec![76, 0, 74];
    out.extend_from_slice(json);
    out
}

#[test]
fn decode_status_for_every_tcp_split() {
    let bytes = response();
    for split in 1..bytes.len() {
        let mut decoder = Decoder::default();
        assert!(decoder.push(&bytes[..split]).unwrap().is_none());
        let status = decoder.push(&bytes[split..]).unwrap().unwrap();
        assert_eq!(status.version.name, "26.3");
        assert_eq!(status.version.protocol, 777);
        assert_eq!(status.players.online, 2);
        assert_eq!(status.players.max, 20);
    }
}

#[test]
fn reject_unbounded_and_malformed_server_frames() {
    for bytes in [
        &[0xff, 0xff, 0xff, 0xff, 0x0f][..],
        &[0x81, 0x80, 0x04],
        &[2, 1, 0],
        &[2, 0, 12],
    ] {
        assert!(Decoder::default().push(bytes).is_err(), "{bytes:?}");
    }
}

#[test]
fn exchange_with_real_loopback_tcp_server() {
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        time::Duration,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let worker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut handshake = [0; 19];
        stream.read_exact(&mut handshake).unwrap();
        assert_eq!(&handshake[..14], b"\x10\x00\x89\x06\x09127.0.0.1");
        assert_eq!(&handshake[14..16], &port.to_be_bytes());
        assert_eq!(&handshake[16..], &[1, 1, 0]);
        for chunk in response().chunks(3) {
            stream.write_all(chunk).unwrap();
        }
    });
    let config = ServerConfig {
        host: "127.0.0.1".into(),
        port,
        ..ServerConfig::default()
    };
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    stream.write_all(&request(&config, 777).unwrap()).unwrap();
    let mut decoder = Decoder::default();
    let mut bytes = [0; 7];
    loop {
        let n = stream.read(&mut bytes).unwrap();
        assert_ne!(n, 0);
        if let Some(status) = decoder.push(&bytes[..n]).unwrap() {
            assert_eq!(status.players.online, 2);
            break;
        }
    }
    worker.join().unwrap();
}
