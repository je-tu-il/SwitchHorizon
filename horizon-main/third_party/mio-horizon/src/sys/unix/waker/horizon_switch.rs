//! Switch BSD sockets can wake poll from another thread using loopback UDP.
use std::{io, net::UdpSocket, os::fd::{AsRawFd, RawFd}};
#[derive(Debug)]
pub(crate) struct Waker { sender: UdpSocket, receiver: UdpSocket }
impl Waker {
    pub(crate) fn new_unregistered() -> io::Result<Self> {
        let receiver = UdpSocket::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
        let sender = UdpSocket::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
        sender.connect(receiver.local_addr()?)?;
        receiver.connect(sender.local_addr()?)?;
        sender.set_nonblocking(true)?;
        receiver.set_nonblocking(true)?;
        Ok(Self { sender, receiver })
    }
    pub(crate) fn wake(&self) -> io::Result<()> {
        loop {
            match self.sender.send(&[1]) {
                Ok(_) => return Ok(()),
                // A full socket already holds a notification for poll.
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
    }
    pub(crate) fn fd(&self) -> Option<RawFd> { Some(self.receiver.as_raw_fd()) }
    pub(crate) fn woken(&self) -> bool { false }
    pub(crate) fn ack_and_reset(&self) {
        let mut bytes = [0; 256];
        loop {
            match self.receiver.recv(&mut bytes) {
                Ok(_) => continue,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                _ => break,
            }
        }
    }
}
