//! libnx framebuffer ABI from switch/display/framebuffer.h and nvidia/map.h (ISC).
use core::ffi::c_void;
use horizon_switch::ui::{HEIGHT, Surface, WIDTH};
#[repr(C)]
struct NvMap {
    handle: u32,
    id: u32,
    size: u32,
    cpu_addr: *mut c_void,
    kind: u32,
    has_init: bool,
    is_cpu_cacheable: bool,
}
#[repr(C)]
struct Framebuffer {
    win: *mut c_void,
    map: NvMap,
    buf: *mut c_void,
    buf_linear: *mut c_void,
    stride: u32,
    width_aligned: u32,
    height_aligned: u32,
    num_fbs: u32,
    fb_size: u32,
    has_init: bool,
}
const _: () =
    assert!(core::mem::size_of::<NvMap>() == 32 && core::mem::size_of::<Framebuffer>() == 80);
unsafe extern "C" {
    fn framebufferCreate(
        fb: *mut Framebuffer,
        window: *mut c_void,
        width: u32,
        height: u32,
        format: u32,
        count: u32,
    ) -> u32;
    fn framebufferMakeLinear(fb: *mut Framebuffer) -> u32;
    fn framebufferBegin(fb: *mut Framebuffer, stride: *mut u32) -> *mut c_void;
    fn framebufferEnd(fb: *mut Framebuffer);
    fn framebufferClose(fb: *mut Framebuffer);
    fn hidInitializeTouchScreen();
    fn hidGetTouchScreenStates(states: *mut TouchScreenState, count: usize) -> usize;
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TouchState {
    delta_time: u64,
    attributes: u32,
    finger_id: u32,
    x: u32,
    y: u32,
    diameter_x: u32,
    diameter_y: u32,
    rotation_angle: u32,
    reserved: u32,
}
#[repr(C)]
#[derive(Default)]
struct TouchScreenState {
    sampling_number: u64,
    count: i32,
    reserved: u32,
    touches: [TouchState; 16],
}
const _: () = assert!(
    core::mem::size_of::<TouchState>() == 40 && core::mem::size_of::<TouchScreenState>() == 656
);
pub fn touch() -> Option<[u32; 2]> {
    let mut state = TouchScreenState::default();
    if unsafe { hidGetTouchScreenStates(&mut state, 1) } > 0 && state.count > 0 {
        Some([state.touches[0].x, state.touches[0].y])
    } else {
        None
    }
}
pub struct Display {
    framebuffer: Box<Framebuffer>,
}
pub struct Pixels<'a> {
    data: &'a mut [u32],
    stride: usize,
}
impl Surface for Pixels<'_> {
    fn pixel(&mut self, x: i32, y: i32, rgb: u32) {
        if x < 0 || y < 0 || x >= WIDTH as i32 || y >= HEIGHT as i32 {
            return;
        }
        self.data[y as usize * self.stride + x as usize] =
            ((rgb >> 16) & 255) | (rgb & 0xff00) | ((rgb & 255) << 16) | 0xff000000;
    }
}
impl Display {
    pub fn new() -> Result<Self, String> {
        unsafe {
            hidInitializeTouchScreen();
        }
        let mut framebuffer = Box::new(unsafe { core::mem::zeroed::<Framebuffer>() });
        let result = unsafe {
            framebufferCreate(
                &mut *framebuffer,
                horizon_switch_platform::native_window(),
                WIDTH as u32,
                HEIGHT as u32,
                1,
                2,
            )
        };
        if result != 0 {
            return Err(format!("framebufferCreate: {result:#x}"));
        }
        let mut display = Self { framebuffer };
        let result = unsafe { framebufferMakeLinear(&mut *display.framebuffer) };
        if result != 0 {
            return Err(format!("framebufferMakeLinear: {result:#x}"));
        }
        Ok(display)
    }
    pub fn draw(&mut self, model: &horizon_switch::ui::Model) -> Result<(), String> {
        let mut stride = 0;
        let data = unsafe { framebufferBegin(&mut *self.framebuffer, &mut stride) };
        if data.is_null() || stride < (WIDTH * 4) as u32 {
            return Err("framebufferBegin".into());
        }
        let pixels = unsafe {
            core::slice::from_raw_parts_mut(data.cast::<u32>(), stride as usize / 4 * HEIGHT)
        };
        horizon_switch::ui::Painter::new(Pixels {
            data: pixels,
            stride: stride as usize / 4,
        })
        .draw(model);
        unsafe {
            framebufferEnd(&mut *self.framebuffer);
        }
        Ok(())
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        unsafe {
            framebufferClose(&mut *self.framebuffer);
        }
    }
}
