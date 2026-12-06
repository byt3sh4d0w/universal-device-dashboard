//! One OS-protected credential keeps the TLS identity and viewer authorization together.
//! Calls may block on the OS credential service and must be serialized by the caller.

use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{SignatureScheme, crypto::ring, sign::CertifiedKey};
use sha2::{Digest, Sha256};

#[cfg(any(target_os = "linux", target_os = "windows"))]
const SERVICE: &str = "io.universal-device-dashboard.desktop";
#[cfg(any(target_os = "linux", target_os = "windows"))]
const ENTRY_NAME: &str = "android-viewer-trust";
const RECORD_PREFIX: &[u8; 5] = b"UDDT\x01";
const HEADER_BYTES: usize = RECORD_PREFIX.len() + 2 + 2 + 1;
const DIGEST_BYTES: usize = 32;
// Windows Generic credentials accept at most 5 * 512 bytes of binary data.
const MAX_RECORD_BYTES: usize = 5 * 512;
pub(super) const MAX_TRUSTED_VIEWERS: usize = 4;

#[derive(Clone)]
pub(super) struct TrustRecord {
    pub(super) certificate_der: Vec<u8>,
    pub(super) private_key_der: Vec<u8>,
    pub(super) verifier_digests: Vec<[u8; DIGEST_BYTES]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TrustStoreError {
    Unavailable,
    Corrupt,
}

pub(super) struct TrustStore;

impl TrustStore {
    pub(super) fn load() -> Result<Option<TrustRecord>, TrustStoreError> {
        let Some(bytes) = platform::load()? else {
            return Ok(None);
        };
        TrustRecord::decode(&bytes).map(Some)
    }

    pub(super) fn save(record: &TrustRecord) -> Result<(), TrustStoreError> {
        let mut bytes = record.encode()?;
        platform::save(&mut bytes)
    }
}

impl TrustRecord {
    // Version 1: prefix, big-endian DER lengths, one-byte digest count, DER objects,
    // fixed-width digests, and SHA-256 of all preceding bytes for corruption detection.
    // The OS credential store owns access control and persistence.
    fn encode(&self) -> Result<Vec<u8>, TrustStoreError> {
        let certificate_length =
            u16::try_from(self.certificate_der.len()).map_err(|_| TrustStoreError::Corrupt)?;
        let key_length =
            u16::try_from(self.private_key_der.len()).map_err(|_| TrustStoreError::Corrupt)?;
        let digest_count =
            u8::try_from(self.verifier_digests.len()).map_err(|_| TrustStoreError::Corrupt)?;
        let size = record_size(certificate_length, key_length, digest_count)?;
        validate_identity(&self.certificate_der, &self.private_key_der)?;

        let mut bytes = Vec::with_capacity(size);
        bytes.extend_from_slice(RECORD_PREFIX);
        bytes.extend_from_slice(&certificate_length.to_be_bytes());
        bytes.extend_from_slice(&key_length.to_be_bytes());
        bytes.push(digest_count);
        bytes.extend_from_slice(&self.certificate_der);
        bytes.extend_from_slice(&self.private_key_der);
        for digest in &self.verifier_digests {
            bytes.extend_from_slice(digest);
        }
        let checksum = Sha256::digest(&bytes);
        bytes.extend_from_slice(&checksum);
        Ok(bytes)
    }

    fn decode(bytes: &[u8]) -> Result<Self, TrustStoreError> {
        if !(HEADER_BYTES + DIGEST_BYTES..=MAX_RECORD_BYTES).contains(&bytes.len()) {
            return Err(TrustStoreError::Corrupt);
        }

        let [
            cert_len_hi,
            cert_len_lo,
            key_len_hi,
            key_len_lo,
            digest_count,
            ..,
        ] = bytes
            .strip_prefix(RECORD_PREFIX)
            .ok_or(TrustStoreError::Corrupt)?
        else {
            return Err(TrustStoreError::Corrupt);
        };
        let certificate_length = u16::from_be_bytes([*cert_len_hi, *cert_len_lo]);
        let key_length = u16::from_be_bytes([*key_len_hi, *key_len_lo]);
        let size = record_size(certificate_length, key_length, *digest_count)?;
        if bytes.len() != size {
            return Err(TrustStoreError::Corrupt);
        }
        let (payload, checksum) = bytes.split_at(size - DIGEST_BYTES);
        if Sha256::digest(payload)[..] != *checksum {
            return Err(TrustStoreError::Corrupt);
        }

        let (certificate_der, remainder) =
            payload[HEADER_BYTES..].split_at(usize::from(certificate_length));
        let (private_key_der, digests) = remainder.split_at(usize::from(key_length));
        validate_identity(certificate_der, private_key_der)?;

        Ok(Self {
            certificate_der: certificate_der.to_vec(),
            private_key_der: private_key_der.to_vec(),
            verifier_digests: digests.as_chunks::<DIGEST_BYTES>().0.to_vec(),
        })
    }
}

fn record_size(
    certificate_length: u16,
    key_length: u16,
    digest_count: u8,
) -> Result<usize, TrustStoreError> {
    let digest_count = usize::from(digest_count);
    let size = HEADER_BYTES
        + usize::from(certificate_length)
        + usize::from(key_length)
        + (digest_count + 1) * DIGEST_BYTES;
    if certificate_length == 0
        || key_length == 0
        || digest_count > MAX_TRUSTED_VIEWERS
        || size > MAX_RECORD_BYTES
    {
        return Err(TrustStoreError::Corrupt);
    }
    Ok(size)
}

fn validate_identity(
    certificate_der: &[u8],
    private_key_der: &[u8],
) -> Result<(), TrustStoreError> {
    let key_der = PrivatePkcs8KeyDer::from(private_key_der).into();
    let key = ring::sign::any_ecdsa_type(&key_der).map_err(|_| TrustStoreError::Corrupt)?;
    let identity = CertifiedKey::new(vec![CertificateDer::from(certificate_der.to_vec())], key);
    identity
        .keys_match()
        .map_err(|_| TrustStoreError::Corrupt)?;
    if identity
        .key
        .choose_scheme(&[SignatureScheme::ECDSA_NISTP256_SHA256])
        .is_none()
    {
        return Err(TrustStoreError::Corrupt);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{ENTRY_NAME, SERVICE, TrustStoreError};
    use dbus_secret_service::{EncryptionType, SecretService};
    use std::collections::HashMap;

    const CONTENT_TYPE: &str = "application/octet-stream";
    fn attributes() -> HashMap<&'static str, &'static str> {
        HashMap::from([("application", SERVICE), ("credential", ENTRY_NAME)])
    }

    fn connect() -> Result<SecretService, TrustStoreError> {
        SecretService::connect_with_max_prompt_timeout(EncryptionType::Dh, 0)
            .map_err(|_| TrustStoreError::Unavailable)
    }

    pub(super) fn load() -> Result<Option<Vec<u8>>, TrustStoreError> {
        let service = connect()?;
        let items = service
            .search_items(attributes())
            .map_err(|_| TrustStoreError::Unavailable)?;
        match (items.unlocked.as_slice(), items.locked.len()) {
            ([item], 0) => item
                .get_secret()
                .map(Some)
                .map_err(|_| TrustStoreError::Unavailable),
            ([], 0) => Ok(None),
            ([], 1) => Err(TrustStoreError::Unavailable),
            _ => Err(TrustStoreError::Corrupt),
        }
    }

    pub(super) fn save(bytes: &mut [u8]) -> Result<(), TrustStoreError> {
        let service = connect()?;
        let items = service
            .search_items(attributes())
            .map_err(|_| TrustStoreError::Unavailable)?;
        match (items.unlocked.as_slice(), items.locked.len()) {
            ([item], 0) => item.set_secret(bytes, CONTENT_TYPE),
            ([], 0) => service.get_default_collection().and_then(|collection| {
                collection
                    .create_item(
                        "Universal Device Dashboard trusted phones",
                        attributes(),
                        bytes,
                        true,
                        CONTENT_TYPE,
                    )
                    .map(|_| ())
            }),
            ([], 1) => return Err(TrustStoreError::Unavailable),
            _ => return Err(TrustStoreError::Corrupt),
        }
        .map_err(|_| TrustStoreError::Unavailable)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{ENTRY_NAME, MAX_RECORD_BYTES, SERVICE, TrustStoreError};
    use std::{ptr::NonNull, slice};
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW, CredWriteW,
    };
    use windows::core::{PCWSTR, PWSTR};

    pub(super) fn load() -> Result<Option<Vec<u8>>, TrustStoreError> {
        load_entry(&format!("{SERVICE}/{ENTRY_NAME}"))
    }

    pub(super) fn save(bytes: &mut [u8]) -> Result<(), TrustStoreError> {
        save_entry(&format!("{SERVICE}/{ENTRY_NAME}"), bytes)
    }

    fn load_entry(name: &str) -> Result<Option<Vec<u8>>, TrustStoreError> {
        let target = credential_target(name);
        let mut pointer = std::ptr::null_mut();
        // SAFETY: target is a live, NUL-terminated UTF-16 string and pointer is writable.
        let result = unsafe {
            CredReadW(
                PCWSTR(target.as_ptr()),
                CRED_TYPE_GENERIC,
                None,
                &mut pointer,
            )
        };
        match result {
            Ok(()) => {
                let credential = Credential(NonNull::new(pointer).ok_or(TrustStoreError::Corrupt)?);
                credential.read().map(Some)
            }
            Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
            Err(_) => Err(TrustStoreError::Unavailable),
        }
    }

    fn save_entry(name: &str, bytes: &mut [u8]) -> Result<(), TrustStoreError> {
        let mut target = credential_target(name);
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            CredentialBlobSize: u32::try_from(bytes.len()).map_err(|_| TrustStoreError::Corrupt)?,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: target and bytes remain live until CredWriteW returns. The target is
        // NUL-terminated, the blob size is exact, and the unused pointers are null.
        unsafe { CredWriteW(&credential, 0) }.map_err(|_| TrustStoreError::Unavailable)
    }

    fn credential_target(name: &str) -> Vec<u16> {
        name.encode_utf16().chain([0]).collect()
    }

    struct Credential(NonNull<CREDENTIALW>);

    impl Credential {
        fn read(&self) -> Result<Vec<u8>, TrustStoreError> {
            // SAFETY: CredReadW initialized this CREDENTIALW; this owner keeps it live.
            let credential = unsafe { self.0.as_ref() };
            let len = credential.CredentialBlobSize as usize;
            if !(1..=MAX_RECORD_BYTES).contains(&len)
                || credential.CredentialBlob.is_null()
                || credential.Persist != CRED_PERSIST_LOCAL_MACHINE
            {
                return Err(TrustStoreError::Corrupt);
            }
            // SAFETY: CredReadW owns the non-null blob of len initialized bytes with
            // the credential allocation. The bytes are copied before it is freed.
            Ok(unsafe { slice::from_raw_parts(credential.CredentialBlob, len) }.to_vec())
        }
    }

    impl Drop for Credential {
        fn drop(&mut self) {
            // SAFETY: this owner frees the allocation returned by CredReadW exactly once.
            unsafe { CredFree(self.0.as_ptr().cast()) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::Security::Credentials::CredDeleteW;

        struct TestEntry(String);

        impl TestEntry {
            fn delete(&self) -> windows::core::Result<()> {
                let target = credential_target(&self.0);
                // SAFETY: target is a live NUL-terminated UTF-16 string for this test entry.
                unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) }
            }
        }

        impl Drop for TestEntry {
            fn drop(&mut self) {
                let _ = self.delete();
            }
        }

        #[test]
        #[ignore = "uses a temporary entry in the current Windows user's Credential Manager"]
        fn windows_credential_round_trip() {
            let mut nonce = [0; 16];
            getrandom::fill(&mut nonce).unwrap();
            let entry = TestEntry(format!(
                "{SERVICE}/trust-test-{:032x}",
                u128::from_be_bytes(nonce)
            ));
            assert_eq!(load_entry(&entry.0).unwrap(), None);
            save_entry(&entry.0, &mut [0, 7, 255, 171]).unwrap();
            assert_eq!(load_entry(&entry.0).unwrap(), Some(vec![0, 7, 255, 171]));
            save_entry(&entry.0, &mut [11, 3]).unwrap();
            assert_eq!(load_entry(&entry.0).unwrap(), Some(vec![11, 3]));
            entry.delete().unwrap();
            assert_eq!(load_entry(&entry.0).unwrap(), None);
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform {
    use super::TrustStoreError;

    pub(super) fn load() -> Result<Option<Vec<u8>>, TrustStoreError> {
        Err(TrustStoreError::Unavailable)
    }

    pub(super) fn save(_: &mut [u8]) -> Result<(), TrustStoreError> {
        Err(TrustStoreError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(digest_count: usize) -> TrustRecord {
        let identity = rcgen::generate_simple_self_signed(vec!["udd.local".into()]).unwrap();
        TrustRecord {
            certificate_der: identity.cert.der().to_vec(),
            private_key_der: identity.signing_key.serialize_der(),
            verifier_digests: (0..digest_count)
                .map(|index| [index as u8; DIGEST_BYTES])
                .collect(),
        }
    }

    #[test]
    fn identity_and_digests_round_trip_with_exact_der_bytes() {
        for digest_count in [0, 1, MAX_TRUSTED_VIEWERS] {
            let record = sample_record(digest_count);
            let bytes = record.encode().unwrap();
            assert!(bytes.len() <= MAX_RECORD_BYTES);
            let decoded = TrustRecord::decode(&bytes).unwrap();
            assert_eq!(decoded.certificate_der, record.certificate_der);
            assert_eq!(decoded.private_key_der, record.private_key_der);
            assert_eq!(decoded.verifier_digests, record.verifier_digests);
        }
    }

    #[test]
    fn rejects_unsupported_truncated_oversized_and_altered_records() {
        let bytes = sample_record(1).encode().unwrap();
        let mut unsupported = bytes.clone();
        unsupported[RECORD_PREFIX.len() - 1] = 2;
        let mut tampered = bytes.clone();
        tampered[bytes.len() - DIGEST_BYTES - 1] ^= 1;
        let mut invalid_count = bytes.clone();
        invalid_count[HEADER_BYTES - 1] = (MAX_TRUSTED_VIEWERS + 1) as u8;
        let oversized = vec![0; MAX_RECORD_BYTES + 1];
        for invalid in [
            &bytes[..bytes.len() - 1],
            unsupported.as_slice(),
            tampered.as_slice(),
            invalid_count.as_slice(),
            oversized.as_slice(),
        ] {
            assert!(matches!(
                TrustRecord::decode(invalid),
                Err(TrustStoreError::Corrupt)
            ));
        }
    }

    #[test]
    fn rejects_invalid_identity_and_excess_digests_before_writing() {
        let excess = sample_record(MAX_TRUSTED_VIEWERS + 1);
        assert_eq!(excess.encode(), Err(TrustStoreError::Corrupt));

        let mut mismatched = sample_record(0);
        mismatched.private_key_der = sample_record(0).private_key_der;
        assert_eq!(mismatched.encode(), Err(TrustStoreError::Corrupt));

        let mut oversized = sample_record(0);
        oversized.certificate_der.resize(MAX_RECORD_BYTES + 1, 0);
        assert_eq!(oversized.encode(), Err(TrustStoreError::Corrupt));
    }

    #[test]
    fn rejects_malformed_identity_with_a_valid_checksum() {
        let record = sample_record(1);
        let mut bytes = record.encode().unwrap();
        bytes[HEADER_BYTES + record.certificate_der.len()] = 0;
        let payload_length = bytes.len() - DIGEST_BYTES;
        let checksum = Sha256::digest(&bytes[..payload_length]);
        bytes[payload_length..].copy_from_slice(&checksum);

        assert!(matches!(
            TrustRecord::decode(&bytes),
            Err(TrustStoreError::Corrupt)
        ));
    }
}
