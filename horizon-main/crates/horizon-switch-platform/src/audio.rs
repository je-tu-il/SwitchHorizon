//! libnx audout output. Public ABI: switch/services/audout.h (libnx Authors, ISC).
use std::{
    ffi::c_void,
    io, ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
#[repr(C)]
struct AudioOutBuffer {
    next: *mut Self,
    buffer: *mut c_void,
    buffer_size: u64,
    data_size: u64,
    data_offset: u64,
}
#[repr(C, align(4096))]
struct Samples([i16; 2048]);
unsafe extern "C" {
    fn audoutInitialize() -> u32;
    fn audoutExit();
    fn audoutGetSampleRate() -> u32;
    fn audoutGetChannelCount() -> u32;
    fn audoutGetPcmFormat() -> u32;
    fn audoutStartAudioOut() -> u32;
    fn audoutStopAudioOut() -> u32;
    fn audoutAppendAudioOutBuffer(buffer: *mut AudioOutBuffer) -> u32;
    fn audoutWaitPlayFinish(
        released: *mut *mut AudioOutBuffer,
        count: *mut u32,
        timeout: u64,
    ) -> u32;
}
static OPEN: AtomicBool = AtomicBool::new(false);
fn check(result: u32) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("audout: {result:#x}")))
    }
}
struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            audoutStopAudioOut();
            audoutExit();
        }
    }
}
/// One default stereo output. The callback receives interleaved f32 at 48 kHz.
pub struct AudioOutput {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl AudioOutput {
    pub fn open(mut callback: impl FnMut(&mut [f32]) + Send + 'static) -> io::Result<Self> {
        if OPEN.swap(true, Ordering::AcqRel) {
            return Err(io::Error::other("Switch audio output already open"));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let (ready, result) = mpsc::sync_channel(1);
        let spawned = thread::Builder::new()
            .name("Switch audio".into())
            .spawn(move || {
                let mut playback = || -> io::Result<()> {
                    check(unsafe { audoutInitialize() })?;
                    // Session drops before the sample allocations, including on initialization errors.
                    let mut samples = [Box::new(Samples([0; 2048])), Box::new(Samples([0; 2048]))];
                    let mut buffers: Box<[_; 2]> =
                        Box::new(std::array::from_fn(|i| AudioOutBuffer {
                            next: ptr::null_mut(),
                            buffer: samples[i].0.as_mut_ptr().cast(),
                            buffer_size: 4096,
                            data_size: 4096,
                            data_offset: 0,
                        }));
                    let _session = Session;
                    if unsafe {
                        audoutGetSampleRate() != 48_000
                            || audoutGetChannelCount() != 2
                            || audoutGetPcmFormat() != 2
                    } {
                        return Err(io::Error::other("unsupported Switch audio format"));
                    }
                    let mut float = [0f32; 2048];
                    let mut fill = |i: usize| {
                        float.fill(0.);
                        callback(&mut float);
                        for (sample, value) in samples[i].0.iter_mut().zip(float) {
                            *sample = (value.clamp(-1., 1.) * 32767.).round() as i16;
                        }
                    };
                    for i in 0..2 {
                        fill(i);
                        check(unsafe { audoutAppendAudioOutBuffer(&mut buffers[i]) })?;
                    }
                    check(unsafe { audoutStartAudioOut() })?;
                    let _ = ready.send(Ok(()));
                    while !stopped.load(Ordering::Acquire) {
                        let mut released = ptr::null_mut();
                        let mut count = 0;
                        let result =
                            unsafe { audoutWaitPlayFinish(&mut released, &mut count, 100_000_000) };
                        // Horizon kernel timeout result: the output may be suspended in HOME.
                        if result == 0xea01 {
                            continue;
                        }
                        check(result)?;
                        if count == 0 {
                            continue;
                        }
                        let Some(i) = (0..2).find(|&i| ptr::eq(released, &buffers[i])) else {
                            return Err(io::Error::other("audout released an unknown buffer"));
                        };
                        fill(i);
                        check(unsafe { audoutAppendAudioOutBuffer(&mut buffers[i]) })?;
                    }
                    Ok(())
                };
                if let Err(error) = playback() {
                    eprintln!("Switch audio: {error}");
                    let _ = ready.send(Err(error));
                }
                OPEN.store(false, Ordering::Release);
            });
        let worker = match spawned {
            Ok(worker) => worker,
            Err(error) => {
                OPEN.store(false, Ordering::Release);
                return Err(error);
            }
        };
        let output = Self {
            stop,
            worker: Some(worker),
        };
        match result.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(output),
            Ok(Err(error)) => {
                output.stop.store(true, Ordering::Release);
                Err(error)
            }
            Err(error) => {
                output.stop.store(true, Ordering::Release);
                Err(io::Error::other(error))
            }
        }
    }
}
impl Drop for AudioOutput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
