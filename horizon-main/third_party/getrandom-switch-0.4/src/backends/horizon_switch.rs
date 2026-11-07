//! Nintendo Switch's cryptographically secure random service (libnx, ISC).
use crate::Error;
use core::{ffi::c_void, mem::MaybeUninit};
pub use crate::util::{inner_u32, inner_u64};
unsafe extern "C" {
    fn csrngInitialize() -> u32;
    fn csrngGetRandomBytes(out: *mut c_void, size: usize) -> u32;
    fn csrngExit();
}
pub fn fill_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    if dest.is_empty() { return Ok(()); }
    // libnx synchronizes its service initialization reference count across threads.
    // On success the service writes exactly the requested number of random bytes.
    unsafe {
        if csrngInitialize() != 0 { return Err(Error::UNEXPECTED); }
        let result = csrngGetRandomBytes(dest.as_mut_ptr().cast(), dest.len());
        csrngExit();
        if result == 0 { Ok(()) } else { Err(Error::UNEXPECTED) }
    }
}
