use crate::remote_protocol::{RemoteSnapshot, write_snapshot};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{NoServerSessionStorage, WebPkiClientVerifier};
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned, version};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct RemoteTransport {
    tls: Arc<ServerConfig>,
    client_fingerprint: [u8; 32],
}

impl RemoteTransport {
    pub fn new(
        server_chain: Vec<CertificateDer<'static>>,
        server_key: PrivateKeyDer<'static>,
        viewer_ca: CertificateDer<'static>,
        viewer_leaf: &CertificateDer<'_>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut roots = RootCertStore::empty();
        roots.add(viewer_ca)?;
        let verifier = WebPkiClientVerifier::builder(Arc::new(roots)).build()?;
        let mut tls = ServerConfig::builder_with_protocol_versions(&[&version::TLS13])
            .with_client_cert_verifier(verifier)
            .with_single_cert(server_chain, server_key)?;
        // Every poll authenticates the viewer again. Disable resumptions and 0-RTT input.
        tls.session_storage = Arc::new(NoServerSessionStorage {});
        tls.send_tls13_tickets = 0;
        tls.max_early_data_size = 0;
        Ok(Self {
            tls: Arc::new(tls),
            client_fingerprint: Sha256::digest(viewer_leaf.as_ref()).into(),
        })
    }

    pub fn serve_one(
        &self,
        socket: TcpStream,
        deadline: Instant,
        snapshot: impl FnOnce() -> Option<RemoteSnapshot>,
    ) -> io::Result<()> {
        let conn = ServerConnection::new(self.tls.clone()).map_err(io::Error::other)?;
        let mut stream = StreamOwned::new(conn, DeadlineSocket::new(socket, deadline));
        while stream.conn.is_handshaking() {
            stream.conn.complete_io(&mut stream.sock)?;
        }
        let viewer = stream
            .conn
            .peer_certificates()
            .and_then(|chain| chain.first());
        if !viewer.is_some_and(|leaf| Sha256::digest(leaf.as_ref())[..] == self.client_fingerprint)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Viewer is not enrolled",
            ));
        }
        let snapshot = snapshot().ok_or_else(|| io::Error::other("No fresh telemetry sample"))?;
        write_snapshot(&mut stream, &snapshot)?;
        stream.conn.send_close_notify();
        stream.flush()
    }
}

pub fn validate_bind(address: SocketAddr) -> io::Result<()> {
    let ip = address.ip();
    if address.port() == 0
        || !(ip.is_loopback() || matches!(ip, std::net::IpAddr::V4(v4) if v4.is_private()))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select an explicit loopback or private IPv4 interface and nonzero port",
        ));
    }
    Ok(())
}

pub(crate) struct DeadlineSocket {
    socket: TcpStream,
    deadline: Instant,
}

impl DeadlineSocket {
    pub(crate) fn new(socket: TcpStream, deadline: Instant) -> Self {
        Self { socket, deadline }
    }

    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))
    }
}

impl Read for DeadlineSocket {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(Some(self.remaining()?))?;
        self.socket.read(buffer)
    }
}

impl Write for DeadlineSocket {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.socket.set_write_timeout(Some(self.remaining()?))?;
        self.socket.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}
