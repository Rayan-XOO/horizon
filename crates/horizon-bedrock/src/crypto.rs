//! The Bedrock login's cryptography: P-384 keys, ES384 JWTs, the ECDH key exchange and the
//! AES-256-CTR stream with its SHA-256 checksums that every batch is sent in afterwards.
//!
//! Reference: CloudburstMC/Protocol (Apache 2.0), `EncryptionUtils` and the encryption codecs.

use aes::cipher::{KeyIvInit, StreamCipher};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use p384::ecdsa::signature::{Signer, Verifier};
use p384::ecdsa::{Signature, SigningKey, VerifyingKey};
use p384::pkcs8::{DecodePublicKey, EncodePublicKey};
use p384::{PublicKey, SecretKey};
use sha2::{Digest, Sha256};

type Ctr = ctr::Ctr128BE<aes::Aes256>;

/// Mojang's key, which signs the middle link of an Xbox-authenticated certificate chain.
pub const MOJANG_PUBLIC_KEY: &str = "MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAECRXueJeTDqNRRgJi/vlRufByu/2G0i2Ebt6YMar5QX/R0DIIyrJMcUpruK4QveTfJSTp3Shlq4Gk34cD/4GUWwkv0DVuzeuB+tXija7HBxii03NHDbPAD0AKnLr2wdAp";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CryptoError(pub &'static str);

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for CryptoError {}

/// A key in the form the protocol passes them: base64 of the X.509 SubjectPublicKeyInfo.
pub fn parse_key(b64: &str) -> Result<PublicKey, CryptoError> {
    let der = STANDARD.decode(b64.trim()).map_err(|_| CryptoError("key is not base64"))?;
    PublicKey::from_public_key_der(&der).map_err(|_| CryptoError("not a P-384 key"))
}

pub fn encode_key(key: &PublicKey) -> String {
    STANDARD.encode(key.to_public_key_der().expect("P-384 keys encode").as_bytes())
}

pub fn new_secret() -> SecretKey {
    SecretKey::random(&mut rand_core::OsRng)
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut b);
    b
}

/// The parts of a compact JWS.
pub struct Jwt {
    pub header: serde_json::Value,
    pub claims: serde_json::Value,
    signed: String,
    signature: Vec<u8>,
}

impl Jwt {
    pub fn parse(token: &str) -> Result<Self, CryptoError> {
        let mut parts = token.trim().split('.');
        let (Some(h), Some(c), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            return Err(CryptoError("JWT is not three parts"));
        };
        let json = |p: &str| -> Result<serde_json::Value, CryptoError> {
            let raw = URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).map_err(|_| CryptoError("JWT part is not base64url"))?;
            serde_json::from_slice(&raw).map_err(|_| CryptoError("JWT part is not JSON"))
        };
        Ok(Self {
            header: json(h)?,
            claims: json(c)?,
            signed: format!("{h}.{c}"),
            signature: URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).map_err(|_| CryptoError("JWT signature is not base64url"))?,
        })
    }

    /// The `x5u` header: the key that signed this link of a chain.
    pub fn x5u(&self) -> Option<&str> {
        self.header.get("x5u")?.as_str()
    }

    pub fn verify_es384(&self, key: &PublicKey) -> bool {
        if self.header.get("alg").and_then(|a| a.as_str()) != Some("ES384") {
            return false;
        }
        let Ok(sig) = Signature::from_slice(&self.signature) else { return false };
        VerifyingKey::from(key).verify(self.signed.as_bytes(), &sig).is_ok()
    }

    /// RS256 (RSASSA-PKCS1-v1_5 with SHA-256), as Mojang's authorization service signs.
    pub fn verify_rs256(&self, key: &rsa::RsaPublicKey) -> bool {
        use rsa::signature::Verifier as _;
        if self.header.get("alg").and_then(|a| a.as_str()) != Some("RS256") {
            return false;
        }
        let Ok(sig) = rsa::pkcs1v15::Signature::try_from(self.signature.as_slice()) else { return false };
        rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(key.clone()).verify(self.signed.as_bytes(), &sig).is_ok()
    }
}

/// An ES384 JWT signed by `key`, with `x5u` naming its public half.
pub fn sign_jwt(key: &SecretKey, claims: &serde_json::Value) -> String {
    let header = serde_json::json!({ "alg": "ES384", "x5u": encode_key(&key.public_key()) });
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let sig: Signature = SigningKey::from(key).sign(signed.as_bytes());
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// An ES384 JWS over `payload` with only the `alg` header, as NetherNet's identity tokens and
/// fingerprint signatures are.
pub fn sign_jws(key: &SecretKey, payload: &str) -> String {
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(r#"{"alg":"ES384"}"#),
        URL_SAFE_NO_PAD.encode(payload)
    );
    let sig: Signature = SigningKey::from(key).sign(signed.as_bytes());
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// The AES key both ends derive: SHA-256 of the salt, then the ECDH secret.
pub fn shared_key(ours: &SecretKey, theirs: &PublicKey, salt: &[u8]) -> [u8; 32] {
    let secret = p384::ecdh::diffie_hellman(ours.to_nonzero_scalar(), theirs.as_affine());
    let mut h = Sha256::new();
    h.update(salt);
    h.update(secret.raw_secret_bytes());
    h.finalize().into()
}

/// One direction of an encrypted connection: a running AES-256-CTR stream and the batch counter
/// that goes into each checksum.
pub struct Stream {
    key: [u8; 32],
    cipher: Ctr,
    counter: u64,
}

impl Stream {
    pub fn new(key: [u8; 32]) -> Self {
        let mut iv = [0u8; 16];
        iv[..12].copy_from_slice(&key[..12]);
        iv[15] = 2;
        Self { key, cipher: Ctr::new(&key.into(), &iv.into()), counter: 0 }
    }

    fn checksum(&self, data: &[u8]) -> [u8; 8] {
        let mut h = Sha256::new();
        h.update(self.counter.to_le_bytes());
        h.update(data);
        h.update(self.key);
        h.finalize()[..8].try_into().unwrap()
    }

    /// Appends the checksum and encrypts in place.
    pub fn seal(&mut self, data: &mut Vec<u8>) {
        let sum = self.checksum(data);
        self.counter += 1;
        data.extend_from_slice(&sum);
        self.cipher.apply_keystream(data);
    }

    /// Decrypts in place and checks and removes the checksum.
    pub fn open(&mut self, data: &mut Vec<u8>) -> Result<(), CryptoError> {
        if data.len() < 8 {
            return Err(CryptoError("encrypted batch too short"));
        }
        self.cipher.apply_keystream(data);
        let body = data.len() - 8;
        let sum = self.checksum(&data[..body]);
        self.counter += 1;
        if sum != data[body..] {
            return Err(CryptoError("batch checksum mismatch"));
        }
        data.truncate(body);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ends_derive_the_same_key() {
        let (a, b) = (new_secret(), new_secret());
        let salt = random_bytes::<16>();
        assert_eq!(shared_key(&a, &b.public_key(), &salt), shared_key(&b, &a.public_key(), &salt));
    }

    #[test]
    fn streams_round_trip_and_catch_tampering() {
        let key = random_bytes::<32>();
        let (mut tx, mut rx) = (Stream::new(key), Stream::new(key));
        for msg in [b"first".to_vec(), vec![0u8; 3000], b"third".to_vec()] {
            let mut d = msg.clone();
            tx.seal(&mut d);
            assert_ne!(d[..msg.len()], msg[..]);
            rx.open(&mut d).unwrap();
            assert_eq!(d, msg);
        }
        let mut d = b"x".to_vec();
        tx.seal(&mut d);
        d[0] ^= 1;
        assert!(rx.open(&mut d).is_err());
    }

    #[test]
    fn jwts_verify_with_their_key_only() {
        let k = new_secret();
        let t = sign_jwt(&k, &serde_json::json!({ "salt": "abc" }));
        let j = Jwt::parse(&t).unwrap();
        assert_eq!(parse_key(j.x5u().unwrap()).unwrap(), k.public_key());
        assert!(j.verify_es384(&k.public_key()));
        assert!(!j.verify_es384(&new_secret().public_key()));
        assert_eq!(j.claims["salt"], "abc");
    }

    #[test]
    fn mojangs_key_parses() {
        parse_key(MOJANG_PUBLIC_KEY).unwrap();
    }
}
