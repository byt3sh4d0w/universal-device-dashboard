use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
use std::net::{IpAddr, SocketAddrV4};
use std::time::Duration;

const SERVICE_TYPE: &str = "_udd-viewer._tcp.local.";

/// Best-effort discovery for the lifetime of the opt-in listener.
pub(super) struct Advertisement {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Advertisement {
    pub(super) fn start(
        address: SocketAddrV4,
        fingerprint_prefix: &str,
    ) -> Result<Self, mdns_sd::Error> {
        let record = service_record(address, fingerprint_prefix)?;
        let advertisement = Self {
            daemon: ServiceDaemon::new()?,
            fullname: record.get_fullname().to_owned(),
        };
        advertisement.daemon.disable_interface(IfKind::All)?;
        advertisement
            .daemon
            .enable_interface(IfKind::Addr(IpAddr::V4(*address.ip())))?;
        advertisement.daemon.register(record)?;
        Ok(advertisement)
    }
}

impl Drop for Advertisement {
    fn drop(&mut self) {
        // Commands are processed in order so unregister can send its goodbye before shutdown.
        let _ = self.daemon.unregister(&self.fullname);
        if let Ok(stopped) = self.daemon.shutdown() {
            let _ = stopped.recv_timeout(Duration::from_millis(300));
        }
    }
}

fn service_record(
    address: SocketAddrV4,
    fingerprint_prefix: &str,
) -> Result<ServiceInfo, mdns_sd::Error> {
    if !address.ip().is_private()
        || address.port() == 0
        || fingerprint_prefix.len() != 16
        || !fingerprint_prefix
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(mdns_sd::Error::Msg("Invalid UDD discovery record".into()));
    }
    // The instance and host labels expose only a short, untrusted certificate hint.
    let label = format!("udd-{fingerprint_prefix}");
    let host = format!("{label}.local.");
    let interface_address = IpAddr::V4(*address.ip());
    let mut record = ServiceInfo::new(
        SERVICE_TYPE,
        &label,
        &host,
        interface_address,
        address.port(),
        None,
    )?;
    record.set_interfaces(vec![IfKind::Addr(interface_address)]);
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishes_only_the_selected_endpoint_and_certificate_hint() {
        let address = "192.168.1.40:7451".parse::<SocketAddrV4>().unwrap();
        let record = service_record(address, "00bcdef012345678").unwrap();
        assert_eq!(
            record.get_fullname(),
            "udd-00bcdef012345678._udd-viewer._tcp.local."
        );
        assert_eq!(record.get_hostname(), "udd-00bcdef012345678.local.");
        assert_eq!(record.get_port(), address.port());
        assert_eq!(record.get_addresses().len(), 1);
        assert!(record.get_addresses().contains(&IpAddr::V4(*address.ip())));
        assert_eq!(record.get_properties().iter().count(), 0);
    }

    #[test]
    fn rejects_addresses_and_hints_outside_the_discovery_contract() {
        for address in ["8.8.8.8:7451", "127.0.0.1:7451", "192.168.1.40:0"] {
            assert!(service_record(address.parse().unwrap(), "0123456789abcdef").is_err());
        }
        let address = "192.168.1.40:7451".parse().unwrap();
        for hint in [
            "1234",
            "0123456789ABCDEF",
            "0123456789abcde.",
            "0123456789abcdef0",
        ] {
            assert!(service_record(address, hint).is_err());
        }
    }
}
