// libnx declarations follow its public headers (ISC, libnx Authors).
// Native TLS setup follows the documented devkitA64 ABI and bevy-horizon's
// compat.rs, John Uzoka, MIT/Apache-2.0, commit 3eac779b232ee47cd0eb957676c64386ac7b0f1d.
use super::PadSnapshot;
use core::{arch::asm, ffi::c_void};
use std::sync::{Mutex, OnceLock};

unsafe extern "C" {
    fn __real_rename(from: *const libc::c_char, to: *const libc::c_char) -> i32;
    fn csrngInitialize() -> u32;
    fn csrngGetRandomBytes(out: *mut c_void, size: usize) -> u32;
    fn csrngExit();
}

/// libnx's filesystem rename does not replace an existing destination.
/// Preserve the previous file until the replacement succeeds, and restore it
/// on failure. Leftover recovery files are never overwritten.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_rename(from: *const libc::c_char, to: *const libc::c_char) -> i32 {
    use std::{ffi::{CStr, CString}, os::unix::ffi::OsStrExt, sync::atomic::{AtomicU64, Ordering}};
    static RENAME: Mutex<()> = Mutex::new(());
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let _guard = RENAME.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let result = __real_rename(from, to);
        if result == 0 { return 0; }
        let original_error = *libc::__errno();
        if original_error != libc::EEXIST && original_error != libc::ENOTEMPTY { return result; }
        let destination = CStr::from_ptr(to);
        let destination_path = std::path::Path::new(std::ffi::OsStr::from_bytes(destination.to_bytes()));
        if !destination_path.is_file() { return result; }
        if CStr::from_ptr(from).to_bytes() == destination.to_bytes() { return 0; }
        for _ in 0..16 {
            let mut bytes = destination.to_bytes().to_vec();
            bytes.extend_from_slice(format!(".horizon-old-{:016x}", NEXT.fetch_add(1, Ordering::Relaxed)).as_bytes());
            let backup = CString::new(bytes).unwrap();
            let backup_path = std::path::Path::new(std::ffi::OsStr::from_bytes(backup.as_bytes()));
            if !matches!(backup_path.try_exists(), Ok(false)) { continue; }
            if __real_rename(to, backup.as_ptr()) != 0 { return -1; }
            if __real_rename(from, to) == 0 { libc::unlink(backup.as_ptr()); return 0; }
            let error = *libc::__errno();
            __real_rename(backup.as_ptr(), to);
            *libc::__errno() = error;
            return -1;
        }
        *libc::__errno() = original_error;
        -1
    }
}

/// Rust std's HashMap seed path calls newlib's getrandom entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getrandom(out: *mut c_void, size: usize, flags: u32) -> isize {
    if flags & !3 != 0 || size > isize::MAX as usize {
        unsafe { *libc::__errno() = libc::EINVAL; }
        return -1;
    }
    if size == 0 { return 0; }
    unsafe {
        if csrngInitialize() != 0 { *libc::__errno() = libc::EIO; return -1; }
        let result = csrngGetRandomBytes(out, size);
        csrngExit();
        if result != 0 { *libc::__errno() = libc::EIO; return -1; }
    }
    size as isize
}

/// The prepared-resource and ZIP readers exclusively use positioned reads
/// after initialization. Serialize seek/read/restore because newlib lacks pread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pread(fd: i32, out: *mut c_void, size: usize, offset: libc::off_t) -> isize {
    static POSITIONED_READ: Mutex<()> = Mutex::new(());
    let _guard = POSITIONED_READ.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let saved = libc::lseek(fd, 0, libc::SEEK_CUR);
        if saved < 0 { return -1; }
        if libc::lseek(fd, offset, libc::SEEK_SET) < 0 { return -1; }
        let result = libc::read(fd, out, size);
        let error = *libc::__errno();
        let restored = libc::lseek(fd, saved, libc::SEEK_SET);
        if result < 0 { *libc::__errno() = error; return -1; }
        if restored < 0 { return -1; }
        result
    }
}

unsafe extern "C" {
    fn nwindowGetDefault() -> *mut c_void;
    fn nwindowGetDimensions(window: *mut c_void, width: *mut u32, height: *mut u32) -> u32;
    fn nwindowSetDimensions(window: *mut c_void, width: u32, height: u32) -> u32;
    fn appletMainLoop() -> bool;
    fn hidInitialize() -> u32;
    fn hidSetSupportedNpadStyleSet(styles: u32) -> u32;
    fn hidSetSupportedNpadIdType(ids: *const u32, count: usize) -> u32;
    fn hidGetNpadStatesHandheld(id: u32, state: *mut PadSnapshot, count: usize) -> usize;
    fn hidGetNpadStatesFullKey(id: u32, state: *mut PadSnapshot, count: usize) -> usize;
    fn hidGetNpadStatesJoyDual(id: u32, state: *mut PadSnapshot, count: usize) -> usize;
    fn socketInitialize(config: *const c_void) -> u32;
    fn consoleInit(console: *mut c_void) -> *mut c_void;
    fn consoleUpdate(console: *mut c_void);
    fn consoleExit(console: *mut c_void);
    fn fsdevTranslatePath(path: *const i8, device: *mut *mut c_void, out: *mut i8) -> i32;
    fn fsFsGetFreeSpace(fs: *mut c_void, path: *const i8, out: *mut i64) -> u32;
    fn fsFsCommit(fs: *mut c_void) -> u32;
    fn nifmInitialize(service: u32) -> u32;
    fn nifmGetCurrentIpAddress(out: *mut u32) -> u32;
    fn nifmExit();
    fn __real_threadCreate(
        thread: *mut c_void,
        entry: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
        stack: *mut c_void,
        stack_size: usize,
        priority: i32,
        core: i32,
    ) -> u32;
}

/// LLVM local-exec TLS uses TPIDR_EL0; newlib stores its thread pointer in
/// ThreadVars.tls_tp at 0x1f8 in the kernel TLS page addressed by TPIDRRO_EL0.
/// No Rust thread-local may be accessed before this function has run.
#[inline(never)]
pub fn initialize_thread_pointer() {
    unsafe {
        let page: usize;
        asm!("mrs {}, tpidrro_el0", out(reg) page, options(nomem, nostack, preserves_flags));
        let pointer = ((page + 0x1f8) as *const usize).read();
        asm!("msr tpidr_el0, {}", in(reg) pointer, options(nostack, preserves_flags));
    }
}

extern "C" fn initialize_main_thread() {
    initialize_thread_pointer();
}
#[unsafe(no_mangle)]
pub extern "C" fn userAppInit() {
    initialize_thread_pointer();
}
#[used]
#[unsafe(link_section = ".init_array.00001")]
static MAIN_THREAD_TLS: extern "C" fn() = initialize_main_thread;

pub fn open_console() {
    unsafe {
        consoleInit(core::ptr::null_mut());
    }
}
pub fn update_console() {
    unsafe {
        consoleUpdate(core::ptr::null_mut());
    }
}
pub fn close_console() {
    unsafe {
        consoleExit(core::ptr::null_mut());
    }
}

struct ThreadEntry {
    callback: unsafe extern "C" fn(*mut c_void),
    argument: *mut c_void,
}
unsafe extern "C" fn thread_entry(raw: *mut c_void) {
    initialize_thread_pointer();
    let entry = unsafe { Box::from_raw(raw.cast::<ThreadEntry>()) };
    let callback = entry.callback;
    let argument = entry.argument;
    drop(entry);
    unsafe {
        callback(argument);
    }
}

/// newlib's pthreads also reach this libnx entry point.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_threadCreate(
    thread: *mut c_void,
    entry: unsafe extern "C" fn(*mut c_void),
    arg: *mut c_void,
    stack: *mut c_void,
    stack_size: usize,
    priority: i32,
    core: i32,
) -> u32 {
    let context = Box::into_raw(Box::new(ThreadEntry {
        callback: entry,
        argument: arg,
    }));
    let result = unsafe {
        __real_threadCreate(
            thread,
            thread_entry,
            context.cast(),
            stack,
            stack_size,
            priority,
            core,
        )
    };
    if result != 0 {
        drop(unsafe { Box::from_raw(context) });
    }
    result
}

pub fn native_window() -> *mut c_void {
    unsafe { nwindowGetDefault() }
}
pub fn dimensions() -> [u32; 2] {
    let mut size = [1280, 720];
    unsafe {
        nwindowGetDimensions(native_window(), &mut size[0], &mut size[1]);
    }
    size
}
pub fn set_dimensions(size: [u32; 2]) -> bool {
    unsafe { nwindowSetDimensions(native_window(), size[0], size[1]) == 0 }
}
pub fn main_loop() -> bool {
    unsafe { appletMainLoop() }
}
pub fn available_space(path: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut device = core::ptr::null_mut();
    let mut native_path = [0i8; 0x301]; // libnx FS_MAX_PATH
    let mut free = 0i64;
    unsafe {
        if fsdevTranslatePath(path.as_ptr().cast(), &mut device, native_path.as_mut_ptr()) != 0
            || device.is_null()
        {
            return None;
        }
        if fsFsGetFreeSpace(device, native_path.as_ptr(), &mut free) != 0 {
            return None;
        }
    }
    u64::try_from(free).ok()
}

pub fn commit_filesystem(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    let mut device = core::ptr::null_mut();
    let mut translated = [0i8; 0x301];
    unsafe {
        if fsdevTranslatePath(path.as_ptr().cast(), &mut device, translated.as_mut_ptr()) != 0 || device.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let result = fsFsCommit(device);
        if result != 0 { return Err(std::io::Error::other(format!("filesystem commit: {result:#x}"))); }
    }
    Ok(())
}

pub fn append_startup_note(message: &str) {
    use std::io::Write;
    let path = "sdmc:/switch/horizon/engine-startup.log";
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{:?}: {message}", std::time::SystemTime::now());
        let _ = file.sync_all();
        drop(file);
        let _ = commit_filesystem(std::path::Path::new(path));
    }
}

pub fn local_ipv4() -> Option<std::net::Ipv4Addr> {
    unsafe {
        // NifmServiceType_User; the u32 result contains bytes in network order.
        if nifmInitialize(0) != 0 {
            return None;
        }
        let mut address = 0;
        let result = nifmGetCurrentIpAddress(&mut address);
        nifmExit();
        if result != 0 {
            return None;
        }
        let address = std::net::Ipv4Addr::from(address.to_ne_bytes());
        (!address.is_unspecified()).then_some(address)
    }
}
pub fn initialize_network() -> Result<(), u32> {
    static RESULT: OnceLock<u32> = OnceLock::new();
    match *RESULT.get_or_init(|| unsafe { socketInitialize(core::ptr::null()) }) {
        0 => Ok(()),
        rc => Err(rc),
    }
}

// libnx runs .init_array/.fini_array itself. GCC's empty crti/crtn hooks are
// supplied here because the final executable is linked with rust-lld.
#[unsafe(no_mangle)]
pub extern "C" fn _init() {}
#[unsafe(no_mangle)]
pub extern "C" fn _fini() {}

#[unsafe(no_mangle)]
pub extern "C" fn sysconf(name: i32) -> i64 {
    match name {
        8 => 4096,   // devkitA64 newlib _SC_PAGESIZE
        9 | 10 => 3, // application cores, excluding the system core
        _ => -1,
    }
}

pub fn pad() -> PadSnapshot {
    static INITIALIZED: OnceLock<bool> = OnceLock::new();
    if !*INITIALIZED.get_or_init(|| unsafe {
        hidInitialize() == 0
            && hidSetSupportedNpadStyleSet(1 | 2 | 4) == 0
            && hidSetSupportedNpadIdType([0u32, 0x20].as_ptr(), 2) == 0
    }) {
        return PadSnapshot::default();
    }
    static STATE: Mutex<PadSnapshot> = Mutex::new(PadSnapshot {
        sample: 0,
        buttons: 0,
        left: [0; 2],
        right: [0; 2],
        attributes: 0,
        reserved: 0,
    });
    let mut current = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut sampled = PadSnapshot::default();
    unsafe {
        for (id, sample) in [
            (
                0x20,
                hidGetNpadStatesHandheld
                    as unsafe extern "C" fn(u32, *mut PadSnapshot, usize) -> usize,
            ),
            (0, hidGetNpadStatesFullKey),
            (0, hidGetNpadStatesJoyDual),
        ] {
            if sample(id, &mut sampled, 1) > 0 && sampled.connected() {
                *current = sampled;
                return sampled;
            }
        }
    }
    *current = PadSnapshot::default();
    *current
}
