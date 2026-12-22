//! Reading the Login packet: who the player is, and whether Microsoft vouches for it.
//!
//! A client logs in with either a certificate chain (three ES384 JWTs, the middle one signed by
//! Mojang's key, or one self-signed JWT when offline) or, since 1.21.90, a token from Mojang's
//! authentication service. The chain is checked here. The token's signature needs the service's
//! published keys; until that check lands (docs/bedrock.md) a token login counts as unverified.

use crate::crypto::{self, CryptoError, Jwt};
use crate::io::Reader;
use p384::PublicKey;

const MAX_AUTH: usize = 1 << 20;
const MAX_CLIENT_DATA: usize = 4 << 20;

#[derive(Debug, Clone)]
pub struct Identity {
    pub name: String,
    /// The Xbox user id, decimal; empty for an offline (self-signed) login.
    pub xuid: String,
    /// The key the client encrypts with and signed its client data with.
    pub key: PublicKey,
    /// Microsoft vouched for name and XUID (a chain up to Mojang's key, or a checked token).
    pub verified: bool,
    /// The client data JWT's claims: skin, device, language and the like.
    pub client_data: serde_json::Value,
}

impl Identity {
    /// The UUID Floodgate gives a Bedrock player on a Java server: the XUID in the low 64 bits,
    /// so their player data stays theirs across the bridge and with servers running Floodgate.
    pub fn java_uuid(&self) -> u128 {
        u128::from(self.xuid.parse::<u64>().unwrap_or(0))
    }

    /// The name Java players see: Floodgate's `.` prefix keeps a Bedrock gamertag from taking a
    /// Java account's name. Spaces, allowed in gamertags, become `_`.
    pub fn java_name(&self) -> String {
        format!(".{}", self.name.replace(' ', "_")).chars().take(16).collect()
    }

    pub fn language(&self) -> Option<&str> {
        self.client_data.get("LanguageCode")?.as_str()
    }
}

#[derive(Debug)]
pub struct LoginError(pub String);

impl From<CryptoError> for LoginError {
    fn from(e: CryptoError) -> Self {
        LoginError(e.0.to_string())
    }
}

impl From<crate::io::Short> for LoginError {
    fn from(e: crate::io::Short) -> Self {
        LoginError(e.to_string())
    }
}

/// The Login packet's body: its protocol number and the player.
pub fn read_login(body: &[u8]) -> Result<(u32, Identity), LoginError> {
    let mut r = Reader::new(body);
    let protocol = r.i32_be()? as u32;
    let mut payload = Reader::new(r.var_bytes()?);
    let auth = payload.le_string(MAX_AUTH)?;
    let client_jwt = payload.le_string(MAX_CLIENT_DATA)?;
    let auth: serde_json::Value = serde_json::from_str(&auth).map_err(|_| LoginError("auth payload is not JSON".into()))?;
    let mut id = if let Some(token) = auth.get("Token").and_then(|t| t.as_str()).filter(|t| !t.is_empty()) {
        from_token(token)?
    } else {
        let cert = auth
            .get("Certificate")
            .and_then(|c| c.as_str())
            .map(|c| serde_json::from_str::<serde_json::Value>(c).map_err(|_| LoginError("certificate is not JSON".into())))
            .transpose()?
            .unwrap_or_else(|| auth.clone());
        let chain: Vec<&str> = cert
            .get("chain")
            .and_then(|c| c.as_array())
            .ok_or_else(|| LoginError("no certificate chain".into()))?
            .iter()
            .filter_map(|l| l.as_str())
            .collect();
        from_chain(&chain)?
    };
    let client = Jwt::parse(&client_jwt)?;
    if !client.verify_es384(&id.key) {
        return Err(LoginError("client data is not signed by the player's key".into()));
    }
    id.client_data = client.claims;
    Ok((protocol, id))
}

fn identity(name: Option<&str>, xuid: Option<&str>, key: Option<&str>, verified: bool) -> Result<Identity, LoginError> {
    let name = name.filter(|n| !n.is_empty() && n.len() <= 32).ok_or_else(|| LoginError("no player name".into()))?;
    let xuid = xuid.unwrap_or("");
    if !xuid.chars().all(|c| c.is_ascii_digit()) {
        return Err(LoginError("XUID is not a number".into()));
    }
    let key = crypto::parse_key(key.ok_or_else(|| LoginError("no client key".into()))?)?;
    Ok(Identity { name: name.to_string(), xuid: xuid.to_string(), key, verified, client_data: serde_json::Value::Null })
}

fn from_chain(chain: &[&str]) -> Result<Identity, LoginError> {
    let links: Vec<Jwt> = chain.iter().map(|l| Jwt::parse(l)).collect::<Result<_, _>>()?;
    let verified = match links.len() {
        1 => false,
        3 => {
            let mojang = crypto::parse_key(crypto::MOJANG_PUBLIC_KEY)?;
            let mut key = crypto::parse_key(links[0].x5u().ok_or_else(|| LoginError("chain link has no x5u".into()))?)?;
            let mut through_mojang = false;
            for (i, link) in links.iter().enumerate() {
                let named = crypto::parse_key(link.x5u().unwrap_or_default())?;
                if named != key || !link.verify_es384(&key) {
                    return Err(LoginError("broken certificate chain".into()));
                }
                if i == 1 && key == mojang {
                    through_mojang = true;
                }
                key = crypto::parse_key(
                    link.claims.get("identityPublicKey").and_then(|k| k.as_str()).unwrap_or_default(),
                )?;
            }
            if !through_mojang {
                return Err(LoginError("the chain isn't signed by Mojang".into()));
            }
            true
        }
        _ => return Err(LoginError("unexpected chain length".into())),
    };
    let last = &links.last().unwrap().claims;
    let extra = last.get("extraData");
    let s = |k: &str| extra.and_then(|e| e.get(k)).and_then(|v| v.as_str());
    identity(s("displayName"), s("XUID"), last.get("identityPublicKey").and_then(|k| k.as_str()), verified)
}

fn from_token(token: &str) -> Result<Identity, LoginError> {
    let t = Jwt::parse(token)?;
    let s = |k: &str| t.claims.get(k).and_then(|v| v.as_str());
    identity(s("xname"), s("xid"), s("cpk"), false)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::crypto::{encode_key, new_secret, sign_jwt};
    use crate::io::Writer;
    use p384::SecretKey;

    /// A Login body as an offline client sends it: one self-signed link and its client data.
    pub(crate) fn offline_login(protocol: u32, name: &str, key: &SecretKey) -> Vec<u8> {
        let pk = encode_key(&key.public_key());
        let link = sign_jwt(
            key,
            &serde_json::json!({ "identityPublicKey": pk, "extraData": { "displayName": name, "XUID": "2535400000000001", "identity": "x" } }),
        );
        let auth = serde_json::json!({
            "AuthenticationType": 2,
            "Certificate": serde_json::json!({ "chain": [link] }).to_string(),
            "Token": "",
        });
        let client = sign_jwt(key, &serde_json::json!({ "LanguageCode": "ru_RU", "DeviceOS": 1 }));
        let mut payload = Writer::new();
        payload.le_string(&auth.to_string()).le_string(&client);
        let mut w = Writer::new();
        w.i32_be(protocol as i32).var_bytes(&payload.buf);
        w.buf
    }

    #[test]
    fn an_offline_login_reads_but_is_not_verified() {
        let k = new_secret();
        let (protocol, id) = read_login(&offline_login(2225, "Pukh Kent", &k)).unwrap();
        assert_eq!(protocol, 2225);
        assert_eq!(id.name, "Pukh Kent");
        assert!(!id.verified);
        assert_eq!(id.key, k.public_key());
        assert_eq!(id.language(), Some("ru_RU"));
        assert_eq!(id.java_name(), ".Pukh_Kent");
        assert_eq!(id.java_uuid(), 2535400000000001);
    }

    #[test]
    fn client_data_signed_by_another_key_is_refused() {
        let k = new_secret();
        let mut body = offline_login(2225, "A", &k);
        // swap the client data for one signed by someone else
        let other = sign_jwt(&new_secret(), &serde_json::json!({}));
        let good = sign_jwt(&k, &serde_json::json!({ "LanguageCode": "ru_RU", "DeviceOS": 1 }));
        let _ = good;
        let mut r = Reader::new(&body);
        let protocol = r.i32_be().unwrap();
        let mut p = Reader::new(r.var_bytes().unwrap());
        let auth = p.le_string(MAX_AUTH).unwrap();
        let mut payload = Writer::new();
        payload.le_string(&auth).le_string(&other);
        let mut w = Writer::new();
        w.i32_be(protocol).var_bytes(&payload.buf);
        body = w.buf;
        assert!(read_login(&body).is_err());
    }

    #[test]
    fn a_three_link_chain_not_through_mojang_is_refused() {
        let (a, b, c) = (new_secret(), new_secret(), new_secret());
        let link = |signer: &SecretKey, next: &SecretKey, extra: bool| {
            let mut claims = serde_json::json!({ "identityPublicKey": encode_key(&next.public_key()) });
            if extra {
                claims["extraData"] = serde_json::json!({ "displayName": "X", "XUID": "1" });
            }
            sign_jwt(signer, &claims)
        };
        let chain = [link(&a, &b, false), link(&b, &c, false), link(&c, &c, true)];
        let refs: Vec<&str> = chain.iter().map(String::as_str).collect();
        let e = from_chain(&refs).unwrap_err();
        assert!(e.0.contains("Mojang"), "{}", e.0);
    }
}
