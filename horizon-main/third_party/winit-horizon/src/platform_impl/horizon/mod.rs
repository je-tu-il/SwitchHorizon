//! Horizon OS backend, written for the Horizon Switch port.
//! Uses libnx through horizon-switch-platform. Other backends are unchanged.
use std::{cell::Cell, collections::VecDeque, fmt, sync::{Arc, Mutex, Weak, mpsc, atomic::{AtomicBool, AtomicU64, Ordering}}, time::{Duration, Instant}};
use crate::{cursor::Cursor, dpi::{PhysicalPosition, PhysicalSize, Position, Size}, error, event::{Event, StartCause, WindowEvent}, event_loop::{self, ControlFlow, DeviceEvents}, keyboard::Key, window::{self, Theme}};
use smol_str::SmolStr;

pub(crate) use crate::cursor::{NoCustomCursor as PlatformCustomCursor, NoCustomCursor as PlatformCustomCursorSource};
pub(crate) use crate::icon::NoIcon as PlatformIcon;
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct PlatformSpecificEventLoopAttributes;
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct PlatformSpecificWindowAttributes;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WindowId(u64);
impl WindowId { pub const fn dummy() -> Self { Self(u64::MAX) } }
impl From<WindowId> for u64 { fn from(id: WindowId) -> u64 { id.0 } }
impl From<u64> for WindowId { fn from(id: u64) -> Self { Self(id) } }
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct DeviceId;
impl DeviceId { pub const fn dummy() -> Self { Self } }
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct KeyEventExtra { pub key_without_modifiers: Key, pub text_with_all_modifiers: Option<SmolStr> }
#[derive(Clone, Debug)]
pub struct OsError(String);
impl fmt::Display for OsError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) } }

#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MonitorHandle;
impl MonitorHandle {
    pub fn name(&self) -> Option<String> { Some("Nintendo Switch".into()) }
    pub fn size(&self) -> PhysicalSize<u32> { horizon_switch_platform::dimensions().into() }
    pub fn position(&self) -> PhysicalPosition<i32> { (0, 0).into() }
    pub fn scale_factor(&self) -> f64 { 1. }
    pub fn refresh_rate_millihertz(&self) -> Option<u32> { Some(60_000) }
    pub fn video_modes(&self) -> impl Iterator<Item=VideoModeHandle> { std::iter::once(VideoModeHandle) }
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct VideoModeHandle;
impl VideoModeHandle {
    pub fn size(&self) -> PhysicalSize<u32> { MonitorHandle.size() }
    pub fn bit_depth(&self) -> u16 { 32 }
    pub fn refresh_rate_millihertz(&self) -> u32 { 60_000 }
    pub fn monitor(&self) -> MonitorHandle { MonitorHandle }
}

#[derive(Default)]
struct DisplayState { windows: Mutex<Vec<Weak<WindowState>>> }
struct WindowState {
    id: WindowId, title: Mutex<String>, size: Mutex<PhysicalSize<u32>>,
    redraw: AtomicBool, created: AtomicBool, visible: AtomicBool,
    cursor: Mutex<PhysicalPosition<f64>>, grabbed: AtomicBool,
}
pub struct Window { shared: Arc<WindowState> }
impl Window {
    pub(crate) fn new(el: &ActiveEventLoop, attributes: window::WindowAttributes) -> Result<Self, error::OsError> {
        let mut windows = el.display.windows.lock().unwrap_or_else(|e| e.into_inner());
        windows.retain(|window| window.strong_count() > 0);
        if !windows.is_empty() { return Err(os_error!(OsError("Only one native Switch window is supported".into()))); }
        if horizon_switch_platform::native_window().is_null() { return Err(os_error!(OsError("libnx did not create a native window".into()))); }
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let shared = Arc::new(WindowState { id: WindowId(NEXT.fetch_add(1, Ordering::Relaxed)), title: Mutex::new(attributes.title),
            size: Mutex::new(MonitorHandle.size()), redraw: AtomicBool::new(true), created: AtomicBool::new(true),
            visible: AtomicBool::new(true), cursor: Mutex::new((0., 0.).into()), grabbed: AtomicBool::new(false) });
        windows.push(Arc::downgrade(&shared));
        Ok(Self { shared })
    }
    pub(crate) fn maybe_queue_on_main(&self, f: impl FnOnce(&Self) + Send + 'static) { f(self); }
    pub(crate) fn maybe_wait_on_main<R: Send>(&self, f: impl FnOnce(&Self) -> R + Send) -> R { f(self) }
    pub fn id(&self) -> WindowId { self.shared.id }
    pub fn primary_monitor(&self) -> Option<MonitorHandle> { Some(MonitorHandle) }
    pub fn available_monitors(&self) -> VecDeque<MonitorHandle> { VecDeque::from([MonitorHandle]) }
    pub fn current_monitor(&self) -> Option<MonitorHandle> { Some(MonitorHandle) }
    pub fn scale_factor(&self) -> f64 { 1. }
    pub fn request_redraw(&self) { self.shared.redraw.store(true, Ordering::Relaxed); }
    pub fn pre_present_notify(&self) {}
    pub fn reset_dead_keys(&self) {}
    pub fn inner_position(&self) -> Result<PhysicalPosition<i32>, error::NotSupportedError> { Ok((0,0).into()) }
    pub fn outer_position(&self) -> Result<PhysicalPosition<i32>, error::NotSupportedError> { self.inner_position() }
    pub fn set_outer_position(&self, _: Position) {}
    pub fn inner_size(&self) -> PhysicalSize<u32> { *self.shared.size.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn request_inner_size(&self, size: Size) -> Option<PhysicalSize<u32>> {
        let size = size.to_physical::<u32>(1.);
        if size.width == 0 || size.height == 0 || !horizon_switch_platform::set_dimensions([size.width, size.height]) { return None; }
        *self.shared.size.lock().unwrap_or_else(|e| e.into_inner()) = size;
        self.request_redraw(); Some(size)
    }
    pub fn outer_size(&self) -> PhysicalSize<u32> { self.inner_size() }
    pub fn set_min_inner_size(&self, _: Option<Size>) {}
    pub fn set_max_inner_size(&self, _: Option<Size>) {}
    pub fn title(&self) -> String { self.shared.title.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn set_title(&self, text: &str) { *self.shared.title.lock().unwrap_or_else(|e| e.into_inner()) = text.into(); }
    pub fn set_transparent(&self, _: bool) {}
    pub fn set_blur(&self, _: bool) {}
    pub fn set_visible(&self, visible: bool) { self.shared.visible.store(visible, Ordering::Relaxed); }
    pub fn is_visible(&self) -> Option<bool> { Some(self.shared.visible.load(Ordering::Relaxed)) }
    pub fn resize_increments(&self) -> Option<PhysicalSize<u32>> { None }
    pub fn set_resize_increments(&self, _: Option<Size>) {}
    pub fn set_resizable(&self, _: bool) {}
    pub fn is_resizable(&self) -> bool { false }
    pub fn set_minimized(&self, _: bool) {}
    pub fn is_minimized(&self) -> Option<bool> { Some(false) }
    pub fn set_maximized(&self, _: bool) {}
    pub fn is_maximized(&self) -> bool { true }
    pub(crate) fn set_fullscreen(&self, _: Option<super::Fullscreen>) {}
    pub(crate) fn fullscreen(&self) -> Option<super::Fullscreen> { Some(super::Fullscreen::Borderless(Some(MonitorHandle))) }
    pub fn set_decorations(&self, _: bool) {}
    pub fn is_decorated(&self) -> bool { false }
    pub fn set_window_level(&self, _: window::WindowLevel) {}
    pub fn set_window_icon(&self, _: Option<crate::icon::Icon>) {}
    pub fn set_ime_cursor_area(&self, _: Position, _: Size) {}
    pub fn set_ime_allowed(&self, _: bool) {}
    pub fn set_ime_purpose(&self, _: window::ImePurpose) {}
    pub fn focus_window(&self) {}
    pub fn request_user_attention(&self, _: Option<window::UserAttentionType>) {}
    pub fn set_cursor(&self, _: Cursor) {}
    pub fn set_cursor_position(&self, pos: Position) -> Result<(), error::ExternalError> { *self.shared.cursor.lock().unwrap_or_else(|e| e.into_inner()) = pos.to_physical(1.); Ok(()) }
    pub fn set_cursor_grab(&self, mode: window::CursorGrabMode) -> Result<(), error::ExternalError> { self.shared.grabbed.store(mode != window::CursorGrabMode::None, Ordering::Relaxed); Ok(()) }
    pub fn set_cursor_visible(&self, _: bool) {}
    pub fn drag_window(&self) -> Result<(), error::ExternalError> { Err(error::ExternalError::NotSupported(error::NotSupportedError::new())) }
    pub fn drag_resize_window(&self, _: window::ResizeDirection) -> Result<(), error::ExternalError> { self.drag_window() }
    pub fn show_window_menu(&self, _: Position) {}
    pub fn set_cursor_hittest(&self, _: bool) -> Result<(), error::ExternalError> { self.drag_window() }
    pub fn raw_window_handle_rwh_06(&self) -> Result<rwh_06::RawWindowHandle, rwh_06::HandleError> {
        let window = core::ptr::NonNull::new(horizon_switch_platform::native_window()).ok_or(rwh_06::HandleError::Unavailable)?;
        Ok(rwh_06::HorizonWindowHandle::new(window).into())
    }
    pub fn raw_display_handle_rwh_06(&self) -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> { display_handle() }
    pub fn set_enabled_buttons(&self, _: window::WindowButtons) {}
    pub fn enabled_buttons(&self) -> window::WindowButtons { window::WindowButtons::empty() }
    pub fn theme(&self) -> Option<Theme> { Some(Theme::Dark) }
    pub fn has_focus(&self) -> bool { true }
    pub fn set_theme(&self, _: Option<Theme>) {}
    pub fn set_content_protected(&self, _: bool) {}
}

fn display_handle() -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> { Ok(rwh_06::HorizonDisplayHandle::new().into()) }
pub struct ActiveEventLoop { control: Cell<ControlFlow>, exit: Cell<bool>, display: Arc<DisplayState> }
impl ActiveEventLoop {
    pub fn create_custom_cursor(&self, source: window::CustomCursorSource) -> window::CustomCursor { let _ = source.inner; window::CustomCursor { inner: PlatformCustomCursor } }
    pub fn primary_monitor(&self) -> Option<MonitorHandle> { Some(MonitorHandle) }
    pub fn available_monitors(&self) -> VecDeque<MonitorHandle> { VecDeque::from([MonitorHandle]) }
    pub fn listen_device_events(&self, _: DeviceEvents) {}
    pub fn system_theme(&self) -> Option<Theme> { Some(Theme::Dark) }
    pub fn raw_display_handle_rwh_06(&self) -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> { display_handle() }
    pub fn set_control_flow(&self, control: ControlFlow) { self.control.set(control); }
    pub fn control_flow(&self) -> ControlFlow { self.control.get() }
    pub(crate) fn exit(&self) { self.exit.set(true); }
    pub(crate) fn exiting(&self) -> bool { self.exit.get() }
    pub(crate) fn owned_display_handle(&self) -> OwnedDisplayHandle { OwnedDisplayHandle }
}
#[derive(Clone)]
pub(crate) struct OwnedDisplayHandle;
impl OwnedDisplayHandle {
    pub fn raw_display_handle_rwh_06(&self) -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> { display_handle() }
}
pub struct EventLoop<T: 'static> { target: event_loop::ActiveEventLoop, tx: mpsc::Sender<T>, rx: mpsc::Receiver<T> }
impl<T: 'static> EventLoop<T> {
    pub(crate) fn new(_: &PlatformSpecificEventLoopAttributes) -> Result<Self, error::EventLoopError> {
        let (tx, rx) = mpsc::channel();
        Ok(Self { target: event_loop::ActiveEventLoop { p: ActiveEventLoop { control: Cell::new(ControlFlow::Poll), exit: Cell::new(false), display: Arc::new(DisplayState::default()) }, _marker: std::marker::PhantomData }, tx, rx })
    }
    pub fn window_target(&self) -> &event_loop::ActiveEventLoop { &self.target }
    pub fn create_proxy(&self) -> EventLoopProxy<T> { EventLoopProxy(self.tx.clone()) }
    pub fn run<F>(self, mut handler: F) -> Result<(), error::EventLoopError> where F: FnMut(Event<T>, &event_loop::ActiveEventLoop) {
        let target = &self.target;
        handler(Event::NewEvents(StartCause::Init), target);
        handler(Event::Resumed, target);
        while !target.p.exit.get() && horizon_switch_platform::main_loop() {
            handler(Event::NewEvents(StartCause::Poll), target);
            for event in self.rx.try_iter() { handler(Event::UserEvent(event), target); }
            let windows: Vec<_> = target.p.display.windows.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade).collect();
            for window in &windows {
                let id = window::WindowId(window.id);
                if window.created.swap(false, Ordering::Relaxed) {
                    handler(Event::WindowEvent { window_id: id, event: WindowEvent::Resized(*window.size.lock().unwrap_or_else(|e| e.into_inner())) }, target);
                    handler(Event::WindowEvent { window_id: id, event: WindowEvent::Focused(true) }, target);
                }
            }
            handler(Event::AboutToWait, target);
            for window in windows {
                if window.visible.load(Ordering::Relaxed) && window.redraw.swap(false, Ordering::Relaxed) {
                    handler(Event::WindowEvent { window_id: window::WindowId(window.id), event: WindowEvent::RedrawRequested }, target);
                }
            }
            match target.p.control.get() {
                ControlFlow::Poll => std::thread::sleep(Duration::from_millis(1)),
                ControlFlow::Wait => std::thread::sleep(Duration::from_millis(8)),
                ControlFlow::WaitUntil(deadline) => std::thread::sleep(deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(8))),
            }
        }
        handler(Event::LoopExiting, target); Ok(())
    }
}
pub struct EventLoopProxy<T: 'static>(mpsc::Sender<T>);
impl<T: 'static> Clone for EventLoopProxy<T> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<T: 'static> EventLoopProxy<T> {
    pub fn send_event(&self, event: T) -> Result<(), event_loop::EventLoopClosed<T>> { self.0.send(event).map_err(|e| event_loop::EventLoopClosed(e.0)) }
}
