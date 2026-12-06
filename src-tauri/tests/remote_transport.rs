#![cfg(feature = "remote-agent")]

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose,
};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned, version};
use std::io;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use universal_device_dashboard::core::SamplingWorker;
use universal_device_dashboard::remote_protocol::{RemoteSnapshot, read_snapshot};
use universal_device_dashboard::remote_transport::{RemoteTransport, validate_bind};

fn key(pair: &KeyPair) -> PrivateKeyDer<'static> {
    PrivatePkcs8KeyDer::from(pair.serialize_der()).into()
}

#[test]
fn explicit_local_binds_only() {
    for address in ["127.0.0.1:17420", "192.168.1.25:17420", "[::1]:17420"] {
        assert!(validate_bind(address.parse().unwrap()).is_ok());
    }
    for address in [
        "0.0.0.0:17420",
        "[::]:17420",
        "8.8.8.8:17420",
        "127.0.0.1:0",
    ] {
        assert!(validate_bind(address.parse().unwrap()).is_err());
    }
}

#[test]
fn native_snapshot_requires_tls_server_identity_and_exact_viewer_identity() {
    let mut ca = CertificateParams::default();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    let issuer = CertifiedIssuer::self_signed(ca, KeyPair::generate().unwrap()).unwrap();
    let mut server_params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    server_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let server_key = KeyPair::generate().unwrap();
    let server_cert = server_params.signed_by(&server_key, &issuer).unwrap();
    let mut viewer_params = CertificateParams::default();
    viewer_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    let viewer_key = KeyPair::generate().unwrap();
    let viewer_cert = viewer_params.signed_by(&viewer_key, &issuer).unwrap();
    let other_key = KeyPair::generate().unwrap();
    let other_cert = viewer_params.signed_by(&other_key, &issuer).unwrap();

    let transport = RemoteTransport::new(
        vec![server_cert.der().clone()],
        key(&server_key),
        issuer.der().clone(),
        viewer_cert.der(),
    )
    .unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(issuer.der().clone()).unwrap();
    let builder = ClientConfig::builder_with_protocol_versions(&[&version::TLS13])
        .with_root_certificates(roots);
    let authorized = Arc::new(
        builder
            .clone()
            .with_client_auth_cert(vec![viewer_cert.der().clone()], key(&viewer_key))
            .unwrap(),
    );
    let wrong_viewer = Arc::new(
        builder
            .clone()
            .with_client_auth_cert(vec![other_cert.der().clone()], key(&other_key))
            .unwrap(),
    );
    let no_cert = Arc::new(builder.with_no_client_auth());

    let worker = SamplingWorker::start().unwrap();
    let cutoff = Instant::now() + Duration::from_secs(10);
    let snapshot = loop {
        if let Some(snapshot) = worker.read_snapshot() {
            break RemoteSnapshot::from_snapshot(&snapshot);
        }
        assert!(Instant::now() < cutoff, "native sample did not arrive");
        thread::sleep(Duration::from_millis(20));
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let receive = |config, host: &'static str| {
        let socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let conn = ClientConnection::new(config, ServerName::try_from(host).unwrap()).unwrap();
        read_snapshot(&mut StreamOwned::new(conn, socket))
    };

    thread::scope(|scope| {
        let server = scope.spawn(|| {
            for index in 0..4 {
                let accept_deadline = Instant::now() + Duration::from_secs(5);
                let socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                            assert!(
                                Instant::now() < accept_deadline,
                                "test client did not connect"
                            );
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) => panic!("accept failed: {error}"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                let sent =
                    transport.serve_one(socket, Instant::now() + Duration::from_secs(3), || {
                        assert_eq!(
                            index, 3,
                            "unauthorized connection reached telemetry producer"
                        );
                        Some(snapshot.clone())
                    });
                if index == 1 {
                    assert_eq!(sent.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
                } else {
                    assert_eq!(sent.is_ok(), index == 3);
                }
            }
        });
        assert!(receive(no_cert, "localhost").is_err());
        assert!(receive(wrong_viewer, "localhost").is_err());
        assert!(receive(authorized.clone(), "other-host").is_err());
        assert_eq!(receive(authorized, "localhost").unwrap(), snapshot);
        server.join().unwrap();
    });
}
