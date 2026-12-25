//! Non-blocking loopback/LAN TCP + UDP server for the X500 remote-control bridge.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use tracing::{debug, info, warn};

use super::protocol::{RemoteCommand, RemoteTelemetry};

/// Default loopback port for the X500 JSON TCP/UDP remote-control bridge.
pub const DEFAULT_REMOTE_CONTROL_PORT: u16 = 45991;
/// Maximum buffered line size accepted per client before discarding.
const MAX_LINE_BYTES: usize = 4096;
/// How long one look for commands waits on a client that sends none.
const READ_WAIT: Duration = Duration::from_millis(100);
/// How long the simulation waits on a client that no longer takes its telemetry. The client
/// is dropped then.
const WRITE_WAIT: Duration = Duration::from_millis(10);

/// Non-blocking TCP + UDP remote-control listener feeding [`RemoteCommand`]s
/// into the simulation loop and broadcasting [`RemoteTelemetry`] lines.
pub struct RemoteControlServer {
    tcp_addr: SocketAddr,
    #[cfg(test)]
    udp_addr: SocketAddr,
    rx: Receiver<RemoteCommand>,
    telemetry_out: Arc<Mutex<Vec<TcpStream>>>,
    udp_socket: Option<UdpSocket>,
    udp_peer: Arc<Mutex<Option<SocketAddr>>>,
    stop_flag: Arc<std::sync::atomic::AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl RemoteControlServer {
    /// Binds both TCP and UDP sockets on `bind_addr` and spawns lightweight I/O threads.
    pub fn bind(bind_addr: SocketAddr) -> io::Result<Self> {
        let tcp = TcpListener::bind(bind_addr)?;
        let tcp_addr = tcp.local_addr()?;
        tcp.set_nonblocking(true)?;

        let udp = UdpSocket::bind(SocketAddr::new(tcp_addr.ip(), tcp_addr.port()))
            .or_else(|_| UdpSocket::bind(SocketAddr::new(tcp_addr.ip(), 0)))?;
        let udp_addr = udp.local_addr()?;
        #[cfg(not(test))]
        let _ = udp_addr;
        udp.set_nonblocking(true)?;

        let udp_send = udp.try_clone().ok();
        let (tx, rx) = mpsc::channel();
        let clients: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
        let udp_peer: Arc<Mutex<Option<SocketAddr>>> = Arc::new(Mutex::new(None));
        let stop_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let tcp_thread = spawn_tcp_accept(
            tcp,
            tx.clone(),
            Arc::clone(&clients),
            Arc::clone(&stop_flag),
        );
        let udp_thread = spawn_udp_reader(udp, tx, Arc::clone(&udp_peer), Arc::clone(&stop_flag));

        info!(%tcp_addr, %udp_addr, "X500 remote-control bridge listening");
        Ok(Self {
            tcp_addr,
            #[cfg(test)]
            udp_addr,
            rx,
            telemetry_out: clients,
            udp_socket: udp_send,
            udp_peer,
            stop_flag,
            threads: vec![tcp_thread, udp_thread],
        })
    }

    /// Actual bound TCP address.
    #[must_use]
    pub const fn tcp_addr(&self) -> SocketAddr {
        self.tcp_addr
    }

    /// Actual bound UDP address.
    #[cfg(test)]
    #[must_use]
    pub const fn udp_addr(&self) -> SocketAddr {
        self.udp_addr
    }

    /// Non-blocking drain of all queued inbound [`RemoteCommand`]s.
    pub fn drain_commands(&self) -> Vec<RemoteCommand> {
        let mut out = Vec::new();
        while let Ok(cmd) = self.rx.try_recv() {
            out.push(cmd);
        }
        out
    }

    /// Broadcasts one telemetry snapshot to all connected TCP clients and the last UDP peer.
    pub fn broadcast_telemetry(&self, telemetry: &RemoteTelemetry) {
        let line = telemetry.to_json_line();
        let bytes = line.as_bytes();
        if let Ok(mut clients) = self.telemetry_out.lock() {
            clients.retain_mut(|stream| stream.write_all(bytes).is_ok());
        }
        if let (Some(sock), Ok(peer_guard)) = (&self.udp_socket, self.udp_peer.lock())
            && let Some(peer) = *peer_guard
            && let Err(err) = sock.send_to(bytes, peer)
        {
            debug!(%err, %peer, "UDP telemetry send failed");
        }
    }

    /// Number of currently connected TCP clients.
    #[must_use]
    pub fn client_count(&self) -> usize {
        self.telemetry_out.lock().map_or(0, |c| c.len())
    }
}

impl Drop for RemoteControlServer {
    fn drop(&mut self) {
        self.stop_flag
            .store(true, std::sync::atomic::Ordering::Release);
        for handle in self.threads.drain(..) {
            if handle.join().is_err() {
                warn!("remote-control I/O thread panicked on join");
            }
        }
    }
}

fn spawn_tcp_accept(
    listener: TcpListener,
    tx: Sender<RemoteCommand>,
    clients: Arc<Mutex<Vec<TcpStream>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(std::sync::atomic::Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, peer)) => {
                    if let Err(err) = wait_on_client(&stream) {
                        debug!(%err, %peer, "remote-control TCP client not usable");
                        continue;
                    }
                    if let Ok(reader) = stream.try_clone() {
                        if let Ok(mut guard) = clients.lock() {
                            guard.push(stream);
                        }
                        let client_tx = tx.clone();
                        let client_stop = Arc::clone(&stop);
                        let _reader_thread = std::thread::spawn(move || {
                            read_tcp_client(reader, peer, client_tx, client_stop);
                        });
                    }
                }
                Err(ref err) if err.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => {
                    warn!(%err, "remote-control TCP accept error");
                    break;
                }
            }
        }
    })
}

/// Has reads and writes on the accepted `stream` wait, each for its own time. On Windows it
/// comes as non-blocking as its listener, and a reader would go round without a pause.
pub(super) fn wait_on_client(stream: &TcpStream) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(READ_WAIT))?;
    stream.set_write_timeout(Some(WRITE_WAIT))?;
    stream.set_nodelay(true)
}

fn read_tcp_client(
    mut stream: TcpStream,
    peer: SocketAddr,
    tx: Sender<RemoteCommand>,
    stop: Arc<std::sync::atomic::AtomicBool>,
) {
    let mut accum = Vec::with_capacity(512);
    let mut chunk = [0_u8; 512];
    while !stop.load(std::sync::atomic::Ordering::Acquire) {
        match stream.read(&mut chunk) {
            Ok(0) => {
                debug!(%peer, "remote-control TCP client disconnected");
                break;
            }
            Ok(n) => {
                if let Some(bytes) = chunk.get(..n) {
                    accum.extend_from_slice(bytes);
                }
                drain_json_lines(&mut accum, &tx);
                if accum.len() > MAX_LINE_BYTES {
                    accum.clear();
                }
            }
            Err(ref err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(err) => {
                debug!(%err, %peer, "remote-control TCP read ended");
                break;
            }
        }
    }
}

fn drain_json_lines(accum: &mut Vec<u8>, tx: &Sender<RemoteCommand>) {
    while let Some(pos) = accum.iter().position(|&b| b == b'\n') {
        let line_bytes: Vec<u8> = accum.drain(..pos.saturating_add(1)).collect();
        if let Ok(line) = std::str::from_utf8(&line_bytes)
            && let Some(cmd) = RemoteCommand::from_json_line(line)
            && tx.send(cmd).is_err()
        {
            return;
        }
    }
}

fn spawn_udp_reader(
    sock: UdpSocket,
    tx: Sender<RemoteCommand>,
    udp_peer: Arc<Mutex<Option<SocketAddr>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = [0_u8; 2048];
        while !stop.load(std::sync::atomic::Ordering::Acquire) {
            match sock.recv_from(&mut buf) {
                Ok((n, peer)) => {
                    if let Ok(mut guard) = udp_peer.lock() {
                        *guard = Some(peer);
                    }
                    if let Some(slice) = buf.get(..n)
                        && let Ok(text) = std::str::from_utf8(slice)
                        && let Some(cmd) = RemoteCommand::from_json_line(text)
                        && tx.send(cmd).is_err()
                    {
                        return;
                    }
                }
                Err(ref err) if err.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                // On Windows, telemetry sent to a client that has gone comes back as this.
                // The next client can still send commands.
                Err(ref err) if err.kind() == io::ErrorKind::ConnectionReset => {
                    debug!(%err, "a remote-control UDP client has gone");
                }
                Err(err) => {
                    warn!(%err, "remote-control UDP receive error");
                    break;
                }
            }
        }
    })
}
