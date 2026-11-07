use std::path::PathBuf;
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("horizon") {
        return;
    }
    println!("cargo:rerun-if-env-changed=HORIZON_DEVKITPRO");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let devkit = std::env::var_os("HORIZON_DEVKITPRO")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target/switch-port-research/sysroot/opt/devkitpro"));
    for path in [
        devkit.join("libnx/lib"),
        devkit.join("portlibs/switch/lib"),
        devkit.join("devkitA64/aarch64-none-elf/lib/pic"),
        devkit.join("devkitA64/aarch64-none-elf/lib"),
        devkit.join("devkitA64/lib/gcc/aarch64-none-elf/15.2.0/pic"),
    ] {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    let script = root.join("packaging/switch/engine.ld");
    println!("cargo:rerun-if-changed={}", script.display());
    println!("cargo:rustc-link-arg=-T{}", script.display());
    for arg in [
        "--undefined=_start",
        "--wrap=threadCreate",
        "--wrap=rename",
        "--gc-sections",
        "-z",
        "notext",
        "--eh-frame-hdr",
    ] {
        println!("cargo:rustc-link-arg={arg}");
    }
    if std::env::var_os("CARGO_FEATURE_GAME").is_some() {
        for name in [
            "EGL",
            "glapi",
            "drm_nouveau",
            "expat",
            "z",
            "zstd",
            "stdc++",
        ] {
            println!("cargo:rustc-link-lib=static={name}");
        }
    }
    for name in ["nx", "sysbase", "c", "m", "gcc"] {
        println!("cargo:rustc-link-lib=static={name}");
    }
}
