//! Nintendo Switch entropy from libnx's cryptographically secure random service.
use crate::Error;
use core::{ffi::c_void, mem::MaybeUninit};
unsafe extern "C" {
    fn csrngInitialize() -> u32;
    fn csrngGetRandomBytes(out: *mut c_void, size: usize) -> u32;
    fn csrngExit();
}
pub fn getrandom_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    if dest.is_empty() { return Ok(()); }
    unsafe {
        if csrngInitialize() != 0 { return Err(Error::UNEXPECTED); }
        let result = csrngGetRandomBytes(dest.as_mut_ptr().cast(), dest.len());
        csrngExit();
        if result == 0 { Ok(()) } else { Err(Error::UNEXPECTED) }
    }
}
