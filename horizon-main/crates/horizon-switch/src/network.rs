//! Native BSD IPC with bounded, nonblocking connect/send/receive.
//! nx is MIT (XorTroll et al.); its public BSD service types are used directly.
use alloc::{
    alloc::{alloc_zeroed, dealloc},
    string::String,
    vec::Vec,
};
use core::net::Ipv4Addr;
use core::{alloc::Layout, ptr::NonNull};
use horizon_switch::status::{self, Decoder, ServerConfig, ServerStatus};
use nx::{
    ipc::{
        client::IClientObject,
        sf::{self, Buffer},
    },
    service::{self, bsd::*},
    svc,
};

fn io<T>(result: nx::result::Result<T>) -> Result<T, String> {
    result.map_err(|_| "network.io".into())
}
fn bsd<T>(result: nx::result::Result<BsdResult<T>>) -> Result<i32, String> {
    match io(result)? {
        BsdResult::Ok(value, _) => Ok(value),
        BsdResult::Err(_) => Err("network.io".into()),
    }
}
fn pending(errno: i32) -> bool {
    matches!(errno, 11 | 35 | 36 | 115)
}

struct Transfer {
    ptr: NonNull<u8>,
    layout: Layout,
    handle: svc::Handle,
}
impl Transfer {
    fn new(size: usize) -> Result<Self, String> {
        let layout = Layout::from_size_align(size, 4096).map_err(|_| "network.init")?;
        let ptr = NonNull::new(unsafe { alloc_zeroed(layout) }).ok_or("network.init")?;
        match io(svc::create_transfer_memory(
            ptr.as_ptr(),
            size,
            svc::MemoryPermission::None(),
        )) {
            Ok(handle) => Ok(Self {
                ptr,
                layout,
                handle,
            }),
            Err(e) => {
                unsafe {
                    dealloc(ptr.as_ptr(), layout);
                }
                Err(e)
            }
        }
    }
}
impl Drop for Transfer {
    fn drop(&mut self) {
        let _ = svc::close_handle(self.handle);
        unsafe {
            dealloc(self.ptr.as_ptr(), self.layout);
        }
    }
}

pub struct Network {
    session: UserBsdService,
    monitor: UserBsdService,
    _transfer: Transfer,
    fd: Option<i32>,
    connected: bool,
    sent: usize,
    request: Vec<u8>,
    decoder: Decoder,
    deadline: u64,
}
impl Network {
    pub fn new() -> Result<Self, String> {
        let mut session = io(service::new_service_object::<UserBsdService>())?;
        let mut monitor = io(service::new_service_object::<UserBsdService>())?;
        let config = BsdServiceConfig::default();
        let size = config.min_transfer_mem_size();
        let transfer = Transfer::new(size)?;
        let registered = session.register_client(
            config,
            sf::ProcessId::new(),
            size,
            sf::CopyHandle::from(transfer.handle),
        );
        let pid = io(registered)?;
        if io(monitor.start_monitoring(sf::ProcessId::from(pid))).is_err() {
            monitor.close_session();
            session.close_session();
            return Err("network.init".into());
        }
        Ok(Self {
            session,
            monitor,
            _transfer: transfer,
            fd: None,
            connected: false,
            sent: 0,
            request: Vec::new(),
            decoder: Decoder::default(),
            deadline: 0,
        })
    }
    pub fn cancel(&mut self) {
        if let Some(fd) = self.fd.take() {
            let _ = self.session.close(fd);
        }
    }
    pub fn start(&mut self, config: &ServerConfig, protocol: i32) -> Result<(), String> {
        self.cancel();
        self.request = status::request(config, protocol)?;
        let ip = config
            .host
            .parse::<Ipv4Addr>()
            .map_err(|_| "network.ipv4")?;
        let fd = bsd(self
            .session
            .socket(SocketDomain::INet, SocketType::Stream, IpProto::TCP))?;
        self.fd = Some(fd);
        if let Err(e) = bsd(self.session.fcntl(fd, FcntlCmd::SetFl, 0x800)) {
            self.cancel();
            return Err(e);
        }
        let mut address = SocketAddrRepr::from((ip, config.port));
        // nx 5e0a67c initializes sa_len to 6. BSD expects sizeof(sockaddr_in)=16.
        // SocketAddrRepr is repr(C), with its length byte at offset zero.
        unsafe {
            (&mut address as *mut SocketAddrRepr as *mut u8)
                .write(core::mem::size_of::<SocketAddrRepr>() as u8);
        }
        let connect = io(self.session.connect(fd, Buffer::from_var(&address)));
        self.connected = match connect {
            Ok(BsdResult::Ok(_, _)) => true,
            Ok(BsdResult::Err(errno)) if pending(errno) => false,
            _ => {
                self.cancel();
                return Err("network.io".into());
            }
        };
        self.sent = 0;
        self.decoder = Decoder::default();
        self.deadline = nx::arm::get_system_tick_as_nanos() + config.timeout_secs * 1_000_000_000;
        Ok(())
    }
    pub fn active(&self) -> bool {
        self.fd.is_some()
    }
    pub fn tick(&mut self) -> Result<Option<ServerStatus>, String> {
        let result = self.poll();
        if result.is_err() || matches!(result, Ok(Some(_))) {
            self.cancel();
        }
        result
    }
    fn poll(&mut self) -> Result<Option<ServerStatus>, String> {
        let Some(fd) = self.fd else {
            return Ok(None);
        };
        if nx::arm::get_system_tick_as_nanos() >= self.deadline {
            return Err("network.timeout".into());
        }
        if !self.connected {
            let mut poll = [PollFd {
                fd,
                events: PollFlags::PollOut(),
                revents: Default::default(),
            }];
            bsd(self.session.poll(Buffer::from_mut_array(&mut poll), 0))?;
            if poll[0]
                .revents
                .intersects(PollFlags::PollError() | PollFlags::PollHangup())
            {
                return Err("network.io".into());
            }
            if !poll[0].revents.contains(PollFlags::PollOut()) {
                return Ok(None);
            }
            let mut error = 0i32;
            bsd(self.session.get_sock_opt(
                fd,
                IpProto::Socket as i32,
                SocketOptions::Error as i32,
                Buffer::from_other_mut_var(&mut error),
            ))?;
            if error != 0 {
                return Err("network.io".into());
            }
            self.connected = true;
        }
        if self.sent < self.request.len() {
            match io(self.session.send(
                fd,
                SendFlags::DontWait(),
                Buffer::from_array(&self.request[self.sent..]),
            ))? {
                BsdResult::Ok(n, _) if n > 0 => self.sent += n as usize,
                BsdResult::Err(errno) if pending(errno) => return Ok(None),
                _ => return Err("network.io".into()),
            }
            if self.sent < self.request.len() {
                return Ok(None);
            }
        }
        let mut bytes = [0u8; 4096];
        match io(self.session.recv(
            fd,
            ReadFlags::DontWait(),
            Buffer::from_mut_array(&mut bytes),
        ))? {
            BsdResult::Ok(n, _) if n > 0 => self
                .decoder
                .push(&bytes[..n as usize])
                .map_err(String::from),
            BsdResult::Err(errno) if pending(errno) => Ok(None),
            _ => Err("network.io".into()),
        }
    }
}
impl Drop for Network {
    fn drop(&mut self) {
        self.cancel();
        self.monitor.close_session();
        self.session.close_session();
    }
}
