//! Mojang's multiplayer tokens: the token a NetherNet offer carries is issued by Minecraft's
//! authorization service and signed with one of the RSA keys it publishes ([`JWKS_URL`]).
//! Checking it is what makes the offer's gamertag and XUID trustworthy; the login chain is then
//! bound to the same key (`Conn::nethernet`).
//!
//! The keys are fetched by the host (this crate does no HTTP) and handed in as JSON.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rsa::{BigUint, RsaPublicKey};

use crate::crypto::Jwt;

pub const JWKS_URL: &str = "https://authorization.franchise.minecraft-services.net/.well-known/keys";
pub const ISSUER: &str = "https://authorization.franchise.minecraft-services.net/";
pub const AUDIENCE: &str = "api://auth-minecraft-services/multiplayer";
/// Clock difference allowed between the service and this host.
const LEEWAY_SECS: u64 = 300;

/// The service's signing keys, by key id.
#[derive(Clone, Default)]
pub struct Jwks {
    keys: Vec<(String, RsaPublicKey)>,
}

impl Jwks {
    pub fn parse(json: &str) -> Result<Self, &'static str> {
        let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "keys are not JSON")?;
        let mut keys = Vec::new();
        for k in v.get("keys").and_then(|k| k.as_array()).ok_or("no keys")? {
            if k.get("kty").and_then(|t| t.as_str()) != Some("RSA") {
                continue;
            }
            let field = |name: &str| k.get(name).and_then(|f| f.as_str()).and_then(|f| URL_SAFE_NO_PAD.decode(f).ok());
            let (Some(kid), Some(n), Some(e)) = (k.get("kid").and_then(|i| i.as_str()), field("n"), field("e")) else {
                continue;
            };
            if let Ok(key) = RsaPublicKey::new(BigUint::from_bytes_be(&n), BigUint::from_bytes_be(&e)) {
                keys.push((kid.to_string(), key));
            }
        }
        if keys.is_empty() {
            return Err("no usable RSA keys");
        }
        Ok(Self { keys })
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// The token's claims, once its signature, issuer, audience and lifetime check out.
pub fn verify_token(token: &str, jwks: &Jwks, now_secs: u64) -> Result<serde_json::Value, &'static str> {
    let jwt = Jwt::parse(token).map_err(|_| "token is not a JWT")?;
    let kid = jwt.header.get("kid").and_then(|k| k.as_str()).ok_or("token names no key")?;
    let (_, key) = jwks.keys.iter().find(|(id, _)| id == kid).ok_or("token signed by an unknown key")?;
    if !jwt.verify_rs256(key) {
        return Err("token signature does not verify");
    }
    let c = &jwt.claims;
    if c.get("iss").and_then(|i| i.as_str()) != Some(ISSUER) {
        return Err("token from another issuer");
    }
    let aud_ok = match c.get("aud") {
        Some(serde_json::Value::String(a)) => a == AUDIENCE,
        Some(serde_json::Value::Array(a)) => a.iter().any(|x| x.as_str() == Some(AUDIENCE)),
        _ => false,
    };
    if !aud_ok {
        return Err("token for another audience");
    }
    let exp = c.get("exp").and_then(|e| e.as_u64()).ok_or("token has no expiry")?;
    if now_secs > exp + LEEWAY_SECS {
        return Err("token expired");
    }
    if c.get("nbf").and_then(|n| n.as_u64()).is_some_and(|nbf| now_secs + LEEWAY_SECS < nbf) {
        return Err("token not valid yet");
    }
    if c.get("sub").and_then(|s| s.as_str()).is_none_or(str::is_empty) {
        return Err("token has no subject");
    }
    Ok(c.clone())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rsa::RsaPrivateKey;
    use rsa::pkcs1v15::SigningKey;
    use rsa::signature::{SignatureEncoding, Signer};
    use rsa::traits::PublicKeyParts;

    /// A stand-in authorization service: its JWKS and tokens signed like the real one's.
    pub(crate) struct FakeService {
        key: RsaPrivateKey,
    }

    impl FakeService {
        pub(crate) fn new() -> Self {
            Self { key: RsaPrivateKey::new(&mut rand_core::OsRng, 1024).unwrap() }
        }

        pub(crate) fn jwks(&self) -> Jwks {
            let p = self.key.to_public_key();
            let json = serde_json::json!({ "keys": [{
                "kty": "RSA", "use": "sig", "kid": "K1",
                "n": URL_SAFE_NO_PAD.encode(p.n().to_bytes_be()),
                "e": URL_SAFE_NO_PAD.encode(p.e().to_bytes_be()),
            }]});
            Jwks::parse(&json.to_string()).unwrap()
        }

        pub(crate) fn token(&self, claims: serde_json::Value) -> String {
            let head = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","kid":"K1","typ":"JWT"}"#);
            let signed = format!("{head}.{}", URL_SAFE_NO_PAD.encode(claims.to_string()));
            let sig = SigningKey::<sha2::Sha256>::new(self.key.clone()).sign(signed.as_bytes());
            format!("{signed}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
        }
    }

    pub(crate) fn claims(exp: u64) -> serde_json::Value {
        serde_json::json!({ "iss": ISSUER, "aud": AUDIENCE, "exp": exp, "sub": "s", "xname": "Kent", "xid": "2535" })
    }

    #[test]
    fn tokens_from_the_service_verify_and_others_do_not() {
        let service = FakeService::new();
        let jwks = service.jwks();
        let now = 1_000_000;
        assert_eq!(verify_token(&service.token(claims(now + 60)), &jwks, now).unwrap()["xname"], "Kent");
        assert_eq!(verify_token(&service.token(claims(now - 3600)), &jwks, now), Err("token expired"));
        let mut other = claims(now + 60);
        other["aud"] = "api://elsewhere".into();
        assert_eq!(verify_token(&service.token(other), &jwks, now), Err("token for another audience"));
        // The service's signature over one player's claims does not cover another's.
        let real = service.token(claims(now + 60));
        let mut parts: Vec<String> = real.split('.').map(str::to_string).collect();
        let mut stolen = claims(now + 60);
        stolen["xname"] = "Thief".into();
        parts[1] = URL_SAFE_NO_PAD.encode(stolen.to_string());
        assert_eq!(verify_token(&parts.join("."), &jwks, now), Err("token signature does not verify"));
        assert_eq!(verify_token(&FakeService::new().token(claims(now + 60)), &jwks, now), Err("token signature does not verify"));
    }
}
