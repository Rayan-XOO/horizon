//! Self-signed DTLS certificate generation.
//!
//! Patched for Horizon: built with pure-Rust crypto (p256, sha2) and a hand-written DER template,
//! so the WebRTC stack needs no C library (upstream uses rcgen on aws-lc-rs).
#![allow(missing_docs)]


use std::fmt;

use ecdsa::SigningKey;
use p256::NistP256;
use sha2::Digest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificateError {
    InvalidFormat,
    FingerprintMismatch,
    GenerationFailed,
}

impl fmt::Display for CertificateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CertificateError::InvalidFormat => write!(f, "Invalid certificate format"),
            CertificateError::FingerprintMismatch => write!(f, "Fingerprint mismatch"),
            CertificateError::GenerationFailed => write!(f, "Certificate generation failed"),
        }
    }
}

impl std::error::Error for CertificateError {}

pub use crate::DtlsCertificate;

const OID_EC_PUBLIC_KEY: &[u8] = &[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const OID_PRIME256V1: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const OID_ECDSA_SHA256: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const OID_COMMON_NAME: &[u8] = &[0x06, 0x03, 0x55, 0x04, 0x03];

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = body.len();
    if n < 0x80 {
        out.push(n as u8);
    } else if n < 0x100 {
        out.extend([0x81, n as u8]);
    } else {
        out.extend([0x82, (n >> 8) as u8, n as u8]);
    }
    out.extend_from_slice(body);
    out
}

fn seq(parts: &[&[u8]]) -> Vec<u8> {
    tlv(0x30, &parts.concat())
}

fn bit_string(body: &[u8]) -> Vec<u8> {
    let mut b = vec![0];
    b.extend_from_slice(body);
    tlv(0x03, &b)
}

pub fn generate_self_signed_certificate() -> Result<DtlsCertificate, CertificateError> {
    let secret = loop {
        let bytes: [u8; 32] = rand::random();
        if let Ok(k) = p256::SecretKey::from_slice(&bytes) {
            break k;
        }
    };
    let public = secret.public_key().to_sec1_bytes();
    let d = secret.to_bytes();

    let algorithm = seq(&[OID_EC_PUBLIC_KEY, OID_PRIME256V1]);
    let spki = seq(&[&algorithm, &bit_string(&public)]);
    let name = seq(&[&tlv(0x31, &seq(&[OID_COMMON_NAME, &tlv(0x0c, b"DTLS Peer")]))]);
    let validity = seq(&[&tlv(0x17, b"250101000000Z"), &tlv(0x17, b"491231235959Z")]);
    let mut serial: [u8; 16] = rand::random();
    serial[0] = (serial[0] & 0x7f) | 0x01;
    let sig_alg = seq(&[OID_ECDSA_SHA256]);
    let version = tlv(0xa0, &tlv(0x02, &[2]));
    let tbs = seq(&[&version, &tlv(0x02, &serial), &sig_alg, &name, &validity, &name, &spki]);

    let key = SigningKey::<NistP256>::from(&secret);
    use ecdsa::signature::hazmat::PrehashSigner;
    let signature: ecdsa::Signature<NistP256> = key
        .sign_prehash(&sha2::Sha256::digest(&tbs))
        .map_err(|_| CertificateError::GenerationFailed)?;
    let certificate = seq(&[&tbs, &sig_alg, &bit_string(signature.to_der().as_bytes())]);

    let sec1 = seq(&[&tlv(0x02, &[1]), &tlv(0x04, &d), &tlv(0xa1, &bit_string(&public))]);
    let private_key = seq(&[&tlv(0x02, &[0]), &algorithm, &tlv(0x04, &sec1)]);

    Ok(DtlsCertificate { certificate, private_key })
}

pub fn calculate_fingerprint(cert_der: &[u8]) -> Vec<u8> {
    sha2::Sha256::digest(cert_der).to_vec()
}

pub fn format_fingerprint(fingerprint: &[u8]) -> String {
    fingerprint.iter().map(|byte| format!("{:02X}", byte)).collect::<Vec<String>>().join(":")
}
impl DtlsCertificate {
    /// Returns the certificate fingerprint as raw bytes.
    ///
    /// The fingerprint is computed by hashing the DER-encoded certificate
    /// with SHA-256 and is therefore 32 bytes long.
    ///
    /// This method requires the `rcgen` feature to be enabled.
    pub fn fingerprint(&self) -> Vec<u8> {
        calculate_fingerprint(&self.certificate)
    }

    /// Returns the certificate fingerprint as a human-readable string.
    ///
    /// The string is the SHA-256 fingerprint formatted as uppercase
    /// hex byte pairs separated by colons, for example "AF:12:F6:...".
    ///
    /// This method requires the `rcgen` feature to be enabled.
    pub fn fingerprint_str(&self) -> String {
        format_fingerprint(&self.fingerprint())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_self_signed_certificate() {
        // Generate a certificate
        let cert = generate_self_signed_certificate().unwrap();

        // Check certificate format
        assert!(!cert.certificate.is_empty());
        assert!(!cert.private_key.is_empty());

        // Fingerprint should be 32 bytes (SHA-256)
        assert_eq!(cert.fingerprint().len(), 32);
    }

    #[test]
    fn test_unique_serial_numbers() {
        // Generate two certificates
        let cert1 = generate_self_signed_certificate().unwrap();
        let cert2 = generate_self_signed_certificate().unwrap();

        // Fingerprints should be different (unique serial numbers + keys)
        assert_ne!(cert1.fingerprint(), cert2.fingerprint());

        // Parse the certificates to verify serial numbers are different
        use x509_parser::prelude::*;
        let (_, parsed1) = X509Certificate::from_der(&cert1.certificate).unwrap();
        let (_, parsed2) = X509Certificate::from_der(&cert2.certificate).unwrap();
        assert_ne!(
            parsed1.serial, parsed2.serial,
            "Serial numbers must be unique for Firefox compatibility"
        );
    }

    #[test]
    fn test_fingerprint_formatting() {
        let test_fingerprint = vec![0xAF, 0x12, 0xF6, 0x38, 0x2A];
        let formatted = format_fingerprint(&test_fingerprint);
        assert_eq!(formatted, "AF:12:F6:38:2A");

        // Test with an actual generated certificate
        let cert = generate_self_signed_certificate().unwrap();
        let formatted = format_fingerprint(&cert.fingerprint());

        // Verify the format
        assert_eq!(formatted.len(), 95); // 32 bytes * 3 - 1 = 95 (32 hex pairs with : between them)
        assert!(formatted.contains(':'));

        // Each segment should be 2 hex chars
        for segment in formatted.split(':') {
            assert_eq!(segment.len(), 2);
            // Verify it's valid hex
            assert!(u8::from_str_radix(segment, 16).is_ok());
        }
    }
}
