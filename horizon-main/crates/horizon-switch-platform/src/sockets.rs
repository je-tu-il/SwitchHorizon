//! Direct TCP sockets using the Switch's BSD service, including local-port reuse.
use std::{
    io, mem,
    net::{SocketAddr, TcpListener, TcpStream},
    os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd},
    time::{Duration, Instant},
};

fn check(result: libc::c_int) -> io::Result<()> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn option(fd: &OwnedFd, level: i32, name: i32, value: i32) -> io::Result<()> {
    check(unsafe {
        libc::setsockopt(
            fd.as_raw_fd(),
            level,
            name,
            (&value as *const i32).cast(),
            mem::size_of_val(&value) as _,
        )
    })
}
fn socket(address: SocketAddr) -> io::Result<OwnedFd> {
    super::initialize_network().map_err(|rc| io::Error::other(format!("BSD service: {rc:#x}")))?;
    let fd = unsafe {
        libc::socket(
            if address.is_ipv6() {
                libc::AF_INET6
            } else {
                libc::AF_INET
            },
            libc::SOCK_STREAM,
            libc::IPPROTO_TCP,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    option(&fd, libc::SOL_SOCKET, libc::SO_REUSEADDR, 1)?;
    option(&fd, libc::SOL_SOCKET, libc::SO_REUSEPORT, 1)?;
    if address.is_ipv6() {
        option(&fd, libc::IPPROTO_IPV6, libc::IPV6_V6ONLY, 1)?;
    }
    Ok(fd)
}
fn with_address<T>(
    address: SocketAddr,
    f: impl FnOnce(*const libc::sockaddr, libc::socklen_t) -> T,
) -> T {
    match address {
        SocketAddr::V4(address) => {
            let mut raw: libc::sockaddr_in = unsafe { mem::zeroed() };
            raw.sin_len = mem::size_of_val(&raw) as _;
            raw.sin_family = libc::AF_INET as _;
            raw.sin_port = address.port().to_be();
            raw.sin_addr.s_addr = u32::from_ne_bytes(address.ip().octets());
            f(
                (&raw as *const libc::sockaddr_in).cast(),
                mem::size_of_val(&raw) as _,
            )
        }
        SocketAddr::V6(address) => {
            let mut raw: libc::sockaddr_in6 = unsafe { mem::zeroed() };
            raw.sin6_family = libc::AF_INET6 as _;
            raw.sin6_port = address.port().to_be();
            raw.sin6_flowinfo = address.flowinfo().to_be();
            raw.sin6_scope_id = address.scope_id();
            raw.sin6_addr.s6_addr = address.ip().octets();
            f(
                (&raw as *const libc::sockaddr_in6).cast(),
                mem::size_of_val(&raw) as _,
            )
        }
    }
}
pub fn tcp_listen_reuse(address: SocketAddr) -> io::Result<TcpListener> {
    let fd = socket(address)?;
    with_address(address, |raw, len| {
        check(unsafe { libc::bind(fd.as_raw_fd(), raw, len) })
    })?;
    check(unsafe { libc::listen(fd.as_raw_fd(), 16) })?;
    let listener = unsafe { TcpListener::from_raw_fd(fd.into_raw_fd()) };
    listener.set_nonblocking(true)?;
    Ok(listener)
}
pub fn tcp_connect_from(
    port: u16,
    address: SocketAddr,
    timeout: Duration,
) -> io::Result<TcpStream> {
    let fd = socket(address)?;
    let local = SocketAddr::new(
        if address.is_ipv6() {
            std::net::Ipv6Addr::UNSPECIFIED.into()
        } else {
            std::net::Ipv4Addr::UNSPECIFIED.into()
        },
        port,
    );
    with_address(local, |raw, len| {
        check(unsafe { libc::bind(fd.as_raw_fd(), raw, len) })
    })?;
    let stream = unsafe { TcpStream::from_raw_fd(fd.into_raw_fd()) };
    stream.set_nonblocking(true)?;
    let result = with_address(address, |raw, len| unsafe {
        libc::connect(stream.as_raw_fd(), raw, len)
    });
    if result < 0 {
        let error = io::Error::last_os_error();
        if !matches!(
            error.raw_os_error(),
            Some(libc::EINPROGRESS | libc::EWOULDBLOCK)
        ) {
            return Err(error);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut poll = libc::pollfd {
                fd: stream.as_raw_fd(),
                events: libc::POLLOUT,
                revents: 0,
            };
            let result = unsafe {
                libc::poll(
                    &mut poll,
                    1,
                    remaining.as_millis().clamp(1, i32::MAX as u128) as i32,
                )
            };
            if result < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
            if result == 0 {
                continue;
            }
            let mut error = 0i32;
            let mut size = mem::size_of_val(&error) as libc::socklen_t;
            check(unsafe {
                libc::getsockopt(
                    stream.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_ERROR,
                    (&mut error as *mut i32).cast(),
                    &mut size,
                )
            })?;
            if error != 0 {
                return Err(io::Error::from_raw_os_error(error));
            }
            break;
        }
    }
    stream.set_nonblocking(false)?;
    Ok(stream)
}
