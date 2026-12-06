use super::trust_store::{MAX_TRUSTED_VIEWERS, TrustRecord, TrustStore};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub(super) const CODE_BYTES: usize = 16;
pub(super) const TOKEN_BYTES: usize = 32;
const ENROLL: u8 = 1;
const READ: u8 = 2;
pub(super) const CODE_DURATION: Duration = Duration::from_secs(5 * 60);

pub(super) struct Authorization {
    invitation: Option<Invitation>,
    devices: Vec<[u8; TOKEN_BYTES]>,
    record: Option<TrustRecord>,
}

pub(super) struct Invitation {
    pub(super) code: [u8; CODE_BYTES],
    pub(super) expires: Instant,
    pub(super) expires_at_ms: u64,
}

impl Authorization {
    pub(super) fn new(record: Option<TrustRecord>) -> Self {
        let devices = record
            .as_ref()
            .map_or_else(Vec::new, |record| record.verifier_digests.clone());
        Self {
            invitation: None,
            devices,
            record,
        }
    }

    pub(super) fn invitation(&self, now: Instant) -> Option<&Invitation> {
        self.invitation
            .as_ref()
            .filter(|invitation| now < invitation.expires)
    }

    pub(super) fn invite(&mut self, invitation: Invitation) -> bool {
        if self.devices.len() >= MAX_TRUSTED_VIEWERS {
            return false;
        }
        self.invitation = Some(invitation);
        true
    }

    pub(super) fn persistent(&self) -> bool {
        self.record.is_some()
    }

    pub(super) fn devices(&self) -> &[[u8; TOKEN_BYTES]] {
        &self.devices
    }

    pub(super) fn revoke(&mut self, id: &str) -> io::Result<()> {
        let mut remaining = self.devices.clone();
        remaining.retain(|digest| viewer_id(digest) != id);
        self.save_devices(remaining)
    }

    fn save_devices(&mut self, devices: Vec<[u8; TOKEN_BYTES]>) -> io::Result<()> {
        if let Some(record) = self.record.as_mut() {
            let previous = std::mem::replace(&mut record.verifier_digests, devices.clone());
            if TrustStore::save(record).is_err() {
                record.verifier_digests = previous;
                return Err(io::Error::other(
                    "Could not update the trusted-device store",
                ));
            }
        }
        self.devices = devices;
        Ok(())
    }

    fn enroll(
        &mut self,
        code: &[u8; CODE_BYTES],
        digest: [u8; TOKEN_BYTES],
        now: Instant,
    ) -> io::Result<bool> {
        // A viewer can repeat enrollment with its existing credential if it lost the acknowledgement.
        if self.allows(&digest) {
            return Ok(true);
        }
        if self.devices.len() >= MAX_TRUSTED_VIEWERS
            || !self
                .invitation(now)
                .is_some_and(|value| bool::from(value.code.ct_eq(code)))
        {
            return Ok(false);
        }
        let mut devices = self.devices.clone();
        devices.push(digest);
        self.save_devices(devices)?;
        self.invitation = None;
        Ok(true)
    }

    fn allows(&self, digest: &[u8; TOKEN_BYTES]) -> bool {
        let mut allowed = subtle::Choice::from(0);
        for value in &self.devices {
            allowed |= value.ct_eq(digest);
        }
        bool::from(allowed)
    }
}

pub(super) fn viewer_id(digest: &[u8; TOKEN_BYTES]) -> String {
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) struct Request {
    operation: u8,
    digest: [u8; TOKEN_BYTES],
    code: [u8; CODE_BYTES],
}

impl Request {
    pub(super) fn is_read(&self) -> bool {
        self.operation == READ
    }

    pub(super) fn read(stream: &mut impl Read) -> io::Result<Self> {
        let mut operation = [0];
        stream.read_exact(&mut operation)?;
        let operation = operation[0];
        if !matches!(operation, ENROLL | READ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unknown sharing request",
            ));
        }
        let mut token = [0; TOKEN_BYTES];
        stream.read_exact(&mut token)?;
        let digest = Sha256::digest(token).into();
        let mut code = [0; CODE_BYTES];
        if operation == ENROLL {
            stream.read_exact(&mut code)?;
        }
        Ok(Self {
            operation,
            digest,
            code,
        })
    }

    pub(super) fn authenticate(self, auth: &mut Authorization, now: Instant) -> io::Result<bool> {
        match self.operation {
            ENROLL => auth.enroll(&self.code, self.digest, now),
            READ => Ok(auth.allows(&self.digest)),
            _ => Ok(false),
        }
    }
}

pub(super) fn send_result(stream: &mut impl Write, accepted: bool) -> io::Result<()> {
    stream.write_all(&[u8::from(accepted)])?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inviting(code: [u8; CODE_BYTES], expires: Instant) -> Authorization {
        let mut auth = Authorization::new(None);
        assert!(auth.invite(Invitation {
            code,
            expires,
            expires_at_ms: 0,
        }));
        auth
    }

    #[test]
    fn expired_and_replayed_codes_cannot_enroll_or_replace_a_viewer() {
        let now = Instant::now();
        let deadline = now + CODE_DURATION;
        let code = [1; CODE_BYTES];
        let digest = [2; TOKEN_BYTES];
        let mut auth = inviting(code, deadline);
        assert!(!auth.enroll(&[3; CODE_BYTES], digest, now).unwrap());
        assert!(auth.enroll(&code, digest, now).unwrap());
        assert!(!auth.enroll(&code, [4; TOKEN_BYTES], now).unwrap());
        assert!(auth.enroll(&code, digest, deadline).unwrap());
        assert!(auth.allows(&digest));
        assert!(!auth.allows(&[4; TOKEN_BYTES]));
        let mut unpaired = inviting(code, deadline);
        assert!(!unpaired.enroll(&code, digest, deadline).unwrap());
        assert!(!unpaired.allows(&digest));
    }

    #[test]
    fn monitoring_credential_survives_invitation_expiry_and_revocation_removes_it() {
        let now = Instant::now();
        let code = [1; CODE_BYTES];
        let digest = [2; TOKEN_BYTES];
        let mut auth = inviting(code, now + CODE_DURATION);
        assert!(auth.enroll(&code, digest, now).unwrap());
        assert!(auth.invitation(now + CODE_DURATION).is_none());
        assert!(auth.allows(&digest));
        auth.revoke(&viewer_id(&digest)).unwrap();
        assert!(auth.devices().is_empty());
        assert!(!auth.allows(&digest));
    }
}
