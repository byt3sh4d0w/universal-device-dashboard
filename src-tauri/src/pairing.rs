//! Opt-in LAN sharing with single-use enrollment and a separate monitoring credential.

mod auth;
mod discovery;
mod trust_store;

use self::auth::{
    Authorization, CODE_BYTES, CODE_DURATION, Invitation, Request, send_result, viewer_id,
};
use self::trust_store::{TrustRecord, TrustStore, TrustStoreError};
use crate::core::{Metric, SamplingWorker};
use crate::remote_protocol::{RemoteSnapshot, write_snapshot};
use crate::remote_transport::DeadlineSocket;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rcgen::generate_simple_self_signed;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::server::NoServerSessionStorage;
use rustls::{ServerConfig, ServerConnection, StreamOwned, version};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_SAMPLE_AGE_MS: u64 = 10_000;
const SESSION_UNAVAILABLE: &str = "Android sharing is unavailable";
const FAILED_REQUEST_WINDOW: Duration = Duration::from_secs(30);
const MAX_TRACKED_PEERS: usize = 64;
const MAX_FAILED_REQUESTS: u8 = 4;
const BATTERY_INTERVAL: Duration = Duration::from_secs(15);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingSession {
    pub code: Option<String>,
    pub address: String,
    pub expires_at_ms: u64,
    pub code_expires_at_ms: Option<u64>,
    pub trusted_viewers: Vec<String>,
    pub persistent_trust: bool,
    pub discovery_available: bool,
    pub last_read_at_ms: Option<u64>,
}

#[derive(Default)]
pub struct PairingService {
    active: Mutex<Option<ActiveSession>>,
    data_dir: Option<PathBuf>,
}

struct ActiveSession {
    endpoint: SocketAddrV4,
    fingerprint: [u8; 32],
    expires_at_ms: u64,
    expires: Instant,
    control: Arc<SessionControl>,
    worker: JoinHandle<()>,
}

struct SessionControl {
    stopped: AtomicBool,
    connection: Mutex<Option<TcpStream>>,
    last_read_at_ms: AtomicU64,
    discovery_available: AtomicBool,
    auth: Mutex<Authorization>,
}

impl PairingService {
    pub fn with_data_dir(data_dir: PathBuf) -> Self {
        Self {
            data_dir: Some(data_dir),
            active: Mutex::default(),
        }
    }

    fn lock_store(&self) -> Result<Option<File>, String> {
        let Some(directory) = &self.data_dir else {
            return Ok(None);
        };
        fs::create_dir_all(directory).map_err(|_| "Could not open the dashboard data directory")?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("remote-trust.lock"))
            .map_err(|_| "Could not open the remote sharing lock")?;
        lock.try_lock()
            .map_err(|_| "Another dashboard instance is using the trusted phones")?;
        Ok(Some(lock))
    }

    pub fn start(
        &self,
        address: Ipv4Addr,
        duration_minutes: u16,
        worker: Arc<SamplingWorker>,
    ) -> Result<PairingSession, String> {
        if !address.is_private() {
            return Err("Choose the PC's private IPv4 address on the same Wi-Fi".into());
        }
        if !matches!(duration_minutes, 30 | 60 | 120 | 480) {
            return Err("Choose a supported sharing duration".into());
        }
        let mut active = self.active.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        if let Some(session) = active.as_ref().filter(|session| session.is_running()) {
            return if *session.endpoint.ip() == address {
                session.status()
            } else {
                Err("Stop the current Android sharing session before changing addresses".into())
            };
        }
        if let Some(session) = active.take() {
            session.stop()?;
        }
        let store_lock = self.lock_store()?;

        let listener = TcpListener::bind(SocketAddrV4::new(address, 7443))
            .or_else(|error| {
                if error.kind() == io::ErrorKind::AddrInUse {
                    TcpListener::bind(SocketAddrV4::new(address, 0))
                } else {
                    Err(error)
                }
            })
            .map_err(|error| format!("Could not share on {address}: {error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|_| SESSION_UNAVAILABLE)?;
        let port = listener
            .local_addr()
            .map_err(|_| SESSION_UNAVAILABLE)?
            .port();
        let (tls, leaf, record) = sharing_identity(address)?;
        let duration = Duration::from_secs(u64::from(duration_minutes) * 60);
        let now = Instant::now();
        let wall_time = unix_time_ms().ok_or("The PC clock is unavailable")?;
        let expires = now + duration;
        let endpoint = SocketAddrV4::new(address, port);
        let fingerprint = Sha256::digest(leaf.as_ref()).into();
        let prefix = viewer_id(&fingerprint);
        let mut auth = Authorization::new(record);
        auth.invite(new_invitation(now, expires)?);
        let control = Arc::new(SessionControl::new(auth));
        let thread_control = control.clone();
        let thread = thread::Builder::new()
            .name("dashboard-android-sharing".into())
            .spawn(move || {
                let _store_lock = store_lock;
                let advertisement = discovery::Advertisement::start(endpoint, &prefix).ok();
                thread_control
                    .discovery_available
                    .store(advertisement.is_some(), Ordering::Relaxed);
                serve(listener, tls, worker, &thread_control, expires);
                drop(advertisement);
            })
            .map_err(|_| "Could not start Android sharing")?;
        *active = Some(ActiveSession {
            endpoint,
            fingerprint,
            expires_at_ms: wall_time.saturating_add(duration.as_millis() as u64),
            expires,
            control,
            worker: thread,
        });
        active.as_ref().ok_or(SESSION_UNAVAILABLE)?.status()
    }

    pub fn stop(&self) -> Result<(), String> {
        let mut active = self.active.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        active.take().map_or(Ok(()), ActiveSession::stop)
    }

    pub fn invite(&self) -> Result<PairingSession, String> {
        let active = self.active.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        let session = active
            .as_ref()
            .filter(|session| session.is_running())
            .ok_or("Start sharing before creating a pairing code")?;
        let invitation = new_invitation(Instant::now(), session.expires)?;
        if !session
            .control
            .auth
            .lock()
            .map_err(|_| SESSION_UNAVAILABLE)?
            .invite(invitation)
        {
            return Err("Remove a trusted phone before pairing another".into());
        }
        session.status()
    }

    pub fn revoke(&self, id: &str) -> Result<(), String> {
        if id.len() != 16 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Invalid trusted phone ID".into());
        }
        let mut active = self.active.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        if active.as_ref().is_some_and(|session| !session.is_running())
            && let Some(ended) = active.take()
        {
            ended.stop()?;
        }
        if let Some(session) = active.as_ref() {
            session
                .control
                .auth
                .lock()
                .map_err(|_| SESSION_UNAVAILABLE)?
                .revoke(id)
                .map_err(|error| error.to_string())?;
            session.control.last_read_at_ms.store(0, Ordering::Relaxed);
            session.control.disconnect();
        } else {
            let _store_lock = self.lock_store()?;
            if let Some(record) = TrustStore::load().map_err(store_error)? {
                Authorization::new(Some(record))
                    .revoke(id)
                    .map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }

    pub fn saved_viewers(&self) -> Result<Vec<String>, String> {
        let _active = self.active.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        match TrustStore::load() {
            Ok(record) => Ok(record.map_or_else(Vec::new, |record| {
                record.verifier_digests.iter().map(viewer_id).collect()
            })),
            Err(TrustStoreError::Unavailable) => Ok(Vec::new()),
            Err(error) => Err(store_error(error)),
        }
    }

    pub fn status(&self) -> Result<Option<PairingSession>, String> {
        let mut active = self.active.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        if active
            .as_ref()
            .is_some_and(|session| session.worker.is_finished())
        {
            active.take();
        }
        active
            .as_ref()
            .filter(|session| session.is_running())
            .map(ActiveSession::status)
            .transpose()
    }
}

impl Drop for PairingService {
    fn drop(&mut self) {
        let active = self
            .active
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(session) = active.take() {
            let _ = session.stop();
        }
    }
}

impl ActiveSession {
    fn is_running(&self) -> bool {
        Instant::now() < self.expires && !self.worker.is_finished()
    }

    fn status(&self) -> Result<PairingSession, String> {
        let auth = self.control.auth.lock().map_err(|_| SESSION_UNAVAILABLE)?;
        let timestamp = self.control.last_read_at_ms.load(Ordering::Relaxed);
        let invitation_data = auth.invitation(Instant::now());
        Ok(PairingSession {
            code: invitation_data.map(|data| {
                invitation(
                    *self.endpoint.ip(),
                    self.endpoint.port(),
                    &self.fingerprint,
                    &data.code,
                )
            }),
            address: self.endpoint.ip().to_string(),
            expires_at_ms: self.expires_at_ms,
            code_expires_at_ms: invitation_data.map(|data| data.expires_at_ms),
            trusted_viewers: auth.devices().iter().map(viewer_id).collect(),
            persistent_trust: auth.persistent(),
            discovery_available: self.control.discovery_available.load(Ordering::Relaxed),
            last_read_at_ms: (timestamp != 0).then_some(timestamp),
        })
    }

    fn stop(self) -> Result<(), String> {
        self.control.stopped.store(true, Ordering::Release);
        self.control.disconnect();
        self.worker.thread().unpark();
        self.worker
            .join()
            .map_err(|_| "Android sharing worker stopped unexpectedly".into())
    }
}

impl SessionControl {
    fn new(auth: Authorization) -> Self {
        Self {
            stopped: AtomicBool::new(false),
            connection: Mutex::new(None),
            last_read_at_ms: AtomicU64::new(0),
            discovery_available: AtomicBool::new(false),
            auth: Mutex::new(auth),
        }
    }

    fn disconnect(&self) {
        if let Some(socket) = self
            .connection
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

/// Ask the operating system which source address it would use on its default route.
/// A UDP connect selects the route without sending a datagram.
pub fn suggested_address() -> Option<String> {
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    probe.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match probe.local_addr().ok()?.ip() {
        IpAddr::V4(address) if address.is_private() => Some(address.to_string()),
        _ => None,
    }
}

fn new_invitation(now: Instant, session_expires: Instant) -> Result<Invitation, String> {
    let mut code = [0; CODE_BYTES];
    getrandom::fill(&mut code).map_err(|_| "Could not create a secure pairing secret")?;
    let remaining = CODE_DURATION.min(session_expires.saturating_duration_since(now));
    let expires_at_ms = unix_time_ms()
        .ok_or("The PC clock is unavailable")?
        .saturating_add(remaining.as_millis() as u64);
    Ok(Invitation {
        code,
        expires: now + remaining,
        expires_at_ms,
    })
}

fn store_error(error: TrustStoreError) -> String {
    match error {
        TrustStoreError::Unavailable => "The operating system credential store is unavailable",
        TrustStoreError::Corrupt => "The saved PC identity could not be read",
    }
    .into()
}

type SharingIdentity = (
    Arc<ServerConfig>,
    CertificateDer<'static>,
    Option<TrustRecord>,
);

fn sharing_identity(address: Ipv4Addr) -> Result<SharingIdentity, String> {
    let (record, persistent) = match TrustStore::load() {
        Ok(Some(record)) => (record, true),
        Err(TrustStoreError::Corrupt) => return Err(store_error(TrustStoreError::Corrupt)),
        other => {
            let record =
                generate_identity(address).map_err(|_| "Could not create a TLS identity")?;
            let saved = other.is_ok() && TrustStore::save(&record).is_ok();
            (record, saved)
        }
    };
    let (tls, leaf) = tls_identity(&record).map_err(|_| "The saved TLS identity is invalid")?;
    Ok((tls, leaf, persistent.then_some(record)))
}

fn generate_identity(address: Ipv4Addr) -> Result<TrustRecord, rcgen::Error> {
    let identity = generate_simple_self_signed(vec![address.to_string()])?;
    Ok(TrustRecord {
        certificate_der: identity.cert.der().to_vec(),
        private_key_der: identity.signing_key.serialize_der(),
        verifier_digests: Vec::new(),
    })
}

fn tls_identity(
    record: &TrustRecord,
) -> Result<(Arc<ServerConfig>, CertificateDer<'static>), rustls::Error> {
    let leaf = CertificateDer::from(record.certificate_der.clone());
    let key = PrivatePkcs8KeyDer::from(record.private_key_der.clone());
    let mut tls = ServerConfig::builder_with_protocol_versions(&[&version::TLS13])
        .with_no_client_auth()
        .with_single_cert(vec![leaf.clone()], key.into())?;
    // Each request uses a fresh pinned handshake with encrypted credentials and no early data.
    tls.session_storage = Arc::new(NoServerSessionStorage {});
    tls.send_tls13_tickets = 0;
    tls.max_early_data_size = 0;
    Ok((Arc::new(tls), leaf))
}

fn invitation(
    address: Ipv4Addr,
    port: u16,
    fingerprint: &[u8; 32],
    secret: &[u8; CODE_BYTES],
) -> String {
    let mut bytes = [0; 54];
    bytes[..4].copy_from_slice(&address.octets());
    bytes[4..6].copy_from_slice(&port.to_be_bytes());
    bytes[6..38].copy_from_slice(fingerprint);
    bytes[38..].copy_from_slice(secret);
    format!("UDD2-{}", URL_SAFE_NO_PAD.encode(bytes))
}

fn serve(
    listener: TcpListener,
    tls: Arc<ServerConfig>,
    worker: Arc<SamplingWorker>,
    control: &SessionControl,
    expires: Instant,
) {
    let mut failures = HashMap::<IpAddr, (u8, Instant)>::new();
    let mut battery: Option<(Instant, Metric<f64>)> = None;
    while !control.stopped.load(Ordering::Acquire) && Instant::now() < expires {
        match listener.accept() {
            Ok((socket, peer)) => {
                let now = Instant::now();
                failures.retain(|_, (_, expires)| *expires > now);
                if failures
                    .get(&peer.ip())
                    .is_some_and(|(count, _)| *count >= MAX_FAILED_REQUESTS)
                {
                    continue;
                }
                if socket.set_nonblocking(false).is_err() {
                    continue;
                }
                let Ok(cancel_socket) = socket.try_clone() else {
                    continue;
                };
                let Ok(mut active) = control.connection.lock() else {
                    break;
                };
                if control.stopped.load(Ordering::Acquire) {
                    break;
                }
                *active = Some(cancel_socket);
                drop(active);
                let deadline = expires.min(Instant::now() + CONNECTION_TIMEOUT);
                let result = send_sample(socket, tls.clone(), &control.auth, deadline, || {
                    let snapshot = worker.read_snapshot()?;
                    let age = unix_time_ms()?.checked_sub(snapshot.sampled_at_ms)?;
                    if age > MAX_SAMPLE_AGE_MS {
                        return None;
                    }
                    if battery.as_ref().is_none_or(|(expires, _)| *expires <= now) {
                        battery = Some((now + BATTERY_INTERVAL, crate::remote_battery::sample()));
                    }
                    let reading = &battery.as_ref()?.1;
                    Some(RemoteSnapshot::with_extended_metrics(&snapshot).with_battery(reading))
                });
                match result {
                    Ok(Outcome::Read) => {
                        failures.remove(&peer.ip());
                        if let Some(timestamp) = unix_time_ms() {
                            control.last_read_at_ms.store(timestamp, Ordering::Relaxed);
                        }
                    }
                    Ok(Outcome::Enrolled) => {
                        failures.remove(&peer.ip());
                    }
                    Ok(Outcome::Rejected) => {
                        if failures.len() < MAX_TRACKED_PEERS || failures.contains_key(&peer.ip()) {
                            let (count, _) = failures
                                .entry(peer.ip())
                                .or_insert((0, now + FAILED_REQUEST_WINDOW));
                            *count += 1;
                        }
                    }
                    Err(_) => {}
                }
                let Ok(mut active) = control.connection.lock() else {
                    break;
                };
                *active = None;
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::park_timeout(Duration::from_millis(60));
            }
            Err(_) => break,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Read,
    Enrolled,
    Rejected,
}

fn send_sample(
    socket: TcpStream,
    tls: Arc<ServerConfig>,
    auth: &Mutex<Authorization>,
    deadline: Instant,
    snapshot: impl FnOnce() -> Option<RemoteSnapshot>,
) -> io::Result<Outcome> {
    let connection = ServerConnection::new(tls).map_err(io::Error::other)?;
    let mut stream = StreamOwned::new(connection, DeadlineSocket::new(socket, deadline));
    let request = Request::read(&mut stream)?;
    let is_read = request.is_read();
    let accepted = request.authenticate(
        &mut *auth
            .lock()
            .map_err(|_| io::Error::other(SESSION_UNAVAILABLE))?,
        Instant::now(),
    )?;
    send_result(&mut stream, accepted)?;
    if accepted && is_read {
        let snapshot = snapshot().ok_or_else(|| io::Error::other("No fresh telemetry sample"))?;
        write_snapshot(&mut stream, &snapshot)?;
        stream.flush()?;
    }
    stream.conn.send_close_notify();
    let _ = stream.flush();
    Ok(match (accepted, is_read) {
        (true, true) => Outcome::Read,
        (true, false) => Outcome::Enrolled,
        (false, _) => Outcome::Rejected,
    })
}

fn unix_time_ms() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_protocol::read_snapshot;
    use rustls::pki_types::ServerName;
    use rustls::{ClientConfig, ClientConnection, RootCertStore};
    use std::io::Read;

    fn test_identity(address: Ipv4Addr) -> (Arc<ServerConfig>, CertificateDer<'static>) {
        tls_identity(&generate_identity(address).unwrap()).unwrap()
    }

    #[test]
    fn invitation_binds_the_address_port_leaf_and_full_secret() {
        let address = Ipv4Addr::new(192, 168, 1, 40);
        let (_, leaf) = test_identity(address);
        let fingerprint = Sha256::digest(leaf.as_ref()).into();
        let secret = [91; CODE_BYTES];
        let code = invitation(address, 7451, &fingerprint, &secret);
        let decoded = URL_SAFE_NO_PAD
            .decode(code.strip_prefix("UDD2-").unwrap())
            .unwrap();
        assert_eq!(decoded.len(), 54);
        assert_eq!(decoded[..4], address.octets());
        assert_eq!(decoded[4..6], 7451_u16.to_be_bytes());
        assert_eq!(&decoded[6..38], &Sha256::digest(leaf.as_ref())[..]);
        assert_eq!(decoded[38..], secret);
    }

    #[test]
    fn a_session_rejects_public_and_wildcard_bind_addresses() {
        let worker = Arc::new(SamplingWorker::start().unwrap());
        let pairing = PairingService::default();
        for address in [
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::new(8, 8, 8, 8),
        ] {
            assert!(pairing.start(address, 60, worker.clone()).is_err());
            assert!(pairing.status().unwrap().is_none());
        }
    }

    #[test]
    fn tls_requires_both_the_expected_identity_and_the_full_secret() {
        let worker = SamplingWorker::start().unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let sample = loop {
            if let Some(snapshot) = worker.read_snapshot() {
                break RemoteSnapshot::from_snapshot(&snapshot);
            }
            assert!(
                Instant::now() < until,
                "timed out waiting for native telemetry"
            );
            thread::sleep(Duration::from_millis(20));
        };
        let (server, leaf) = test_identity(Ipv4Addr::LOCALHOST);
        let (_, wrong_leaf) = test_identity(Ipv4Addr::LOCALHOST);
        let secret = [14; CODE_BYTES];
        let token = [17; 32];
        let mut auth = Authorization::new(None);
        assert!(auth.invite(Invitation {
            code: secret,
            expires: Instant::now() + CODE_DURATION,
            expires_at_ms: 0
        }));
        let auth = Mutex::new(auth);
        for (trusted_leaf, operation, credential, expected) in [
            (leaf.clone(), 1, token, true),
            (leaf.clone(), 1, [24; 32], false),
            (leaf.clone(), 2, token, true),
            (leaf, 2, [24; 32], false),
            (wrong_leaf, 2, token, false),
        ] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let socket =
                TcpStream::connect_timeout(&listener.local_addr().unwrap(), CONNECTION_TIMEOUT)
                    .unwrap();
            let (peer, _) = listener.accept().unwrap();
            let mut roots = RootCertStore::empty();
            roots.add(trusted_leaf).unwrap();
            let client = ClientConfig::builder_with_protocol_versions(&[&version::TLS13])
                .with_root_certificates(roots)
                .with_no_client_auth();
            let deadline = Instant::now() + CONNECTION_TIMEOUT;
            thread::scope(|scope| {
                let response = scope.spawn(|| {
                    send_sample(peer, server.clone(), &auth, deadline, || {
                        assert!(
                            expected,
                            "unauthorized connection reached the telemetry source"
                        );
                        Some(sample.clone())
                    })
                });
                let conn = ClientConnection::new(
                    Arc::new(client),
                    ServerName::IpAddress(Ipv4Addr::LOCALHOST.into()),
                )
                .unwrap();
                let mut stream = StreamOwned::new(conn, DeadlineSocket::new(socket, deadline));
                let mut request = vec![operation];
                request.extend_from_slice(&credential);
                if operation == 1 {
                    request.extend_from_slice(&secret);
                }
                let mut reply = [0];
                let received = stream
                    .write_all(&request)
                    .and_then(|()| stream.read_exact(&mut reply));
                let result = response.join().unwrap();
                if received.is_ok() {
                    assert_eq!(reply[0], u8::from(expected));
                    assert_eq!(
                        result.unwrap(),
                        match (expected, operation) {
                            (false, _) => Outcome::Rejected,
                            (true, 1) => Outcome::Enrolled,
                            (true, _) => Outcome::Read,
                        }
                    );
                    if expected && operation == 2 {
                        assert_eq!(read_snapshot(&mut stream).unwrap(), sample);
                    }
                } else {
                    assert!(!expected);
                    assert!(result.is_err());
                }
            });
        }
    }

    #[test]
    fn stopping_a_session_closes_its_active_socket_and_listener() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let (tls, leaf) = test_identity(Ipv4Addr::LOCALHOST);
        let worker = Arc::new(SamplingWorker::start().unwrap());
        let now = Instant::now();
        let control = Arc::new(SessionControl::new(Authorization::new(None)));
        let thread_control = control.clone();
        let expires = now + Duration::from_secs(1800);
        let remote = thread::spawn(move || serve(listener, tls, worker, &thread_control, expires));
        let session = ActiveSession {
            endpoint: SocketAddrV4::new(Ipv4Addr::LOCALHOST, address.port()),
            fingerprint: Sha256::digest(leaf.as_ref()).into(),
            expires_at_ms: u64::MAX,
            expires,
            control: control.clone(),
            worker: remote,
        };
        let mut socket = TcpStream::connect_timeout(&address, CONNECTION_TIMEOUT).unwrap();
        socket.set_read_timeout(Some(CONNECTION_TIMEOUT)).unwrap();
        let until = Instant::now() + CONNECTION_TIMEOUT;
        while control.connection.lock().unwrap().is_none() {
            assert!(
                Instant::now() < until,
                "listener failed to accept the test connection"
            );
            thread::sleep(Duration::from_millis(10));
        }
        session.stop().unwrap();
        match socket.read(&mut [0]) {
            Ok(0) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
                ) => {}
            other => panic!("expected the remote socket to close: {other:?}"),
        }
        assert!(TcpStream::connect_timeout(&address, CONNECTION_TIMEOUT).is_err());
    }
}
