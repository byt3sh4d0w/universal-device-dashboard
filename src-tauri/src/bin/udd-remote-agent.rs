use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use std::error::Error;
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use universal_device_dashboard::core::SamplingWorker;
use universal_device_dashboard::remote_protocol::RemoteSnapshot;
use universal_device_dashboard::remote_transport::{RemoteTransport, validate_bind};

const SESSION_DURATION: Duration = Duration::from_secs(15 * 60);
const CONNECTION_DEADLINE: Duration = Duration::from_secs(5);
const MAX_SAMPLE_AGE_MS: u128 = 10_000;
const USAGE: &str = "Usage: udd-remote-agent <bind-IP:port> <server-chain.pem> <server-key.pem> <viewer-ca.pem> <viewer-cert.pem>";

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [bind, chain, key, ca, viewer] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let address: SocketAddr = bind.to_str().ok_or(USAGE)?.parse()?;
    validate_bind(address)?;
    let tls = RemoteTransport::new(
        CertificateDer::pem_file_iter(chain)?.collect::<Result<Vec<_>, _>>()?,
        PrivateKeyDer::from_pem_file(key)?,
        CertificateDer::from_pem_file(ca)?,
        &CertificateDer::from_pem_file(viewer)?,
    )?;
    let worker = SamplingWorker::start()?;
    let listener = TcpListener::bind(address)?;
    listener.set_nonblocking(true)?;
    let expires = Instant::now() + SESSION_DURATION;
    eprintln!("Read-only telemetry listening at {address} for 15 minutes. Press Ctrl+C to stop.");
    while Instant::now() < expires {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false)?;
                let deadline = expires.min(Instant::now() + CONNECTION_DEADLINE);
                let _ = tls.serve_one(socket, deadline, || {
                    let snapshot = worker.read_snapshot()?;
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_millis();
                    let age = now.checked_sub(u128::from(snapshot.sampled_at_ms))?;
                    (age <= MAX_SAMPLE_AGE_MS).then(|| RemoteSnapshot::from_snapshot(&snapshot))
                });
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Remote agent: {error}");
        std::process::exit(1);
    }
}
