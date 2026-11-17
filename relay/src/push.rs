//! Web Push from the relay to a phone (plan 18 §6.5 "The phone surface"; LS12: push text says
//! only a count).
//!
//! - **VAPID** (RFC 8292). The relay has its own P-256 key, made once and kept in its database. It
//!   signs a short-lived ES256 token for each push service it talks to. The browser subscribes with
//!   the public half. This is the relay's key, never a device's.
//! - **Encrypted payloads** (RFC 8291, `aes128gcm` from RFC 8188). Each push is encrypted for the
//!   browser's own key, so the push service (Apple, Google, Mozilla, Microsoft) reads nothing.
//! - **Only a count.** What is encrypted is a [`PushNote`]: a kind word from a closed list and a
//!   number, such as `{"v":1,"kind":"approval","count":1}`. The phone shows "1 approval waiting"
//!   and opens the details from its sealed frames.
//! - **Known push services only.** A subscription's address must be HTTPS on a known push
//!   service's host, so the relay can't be pointed at anything else (no request forgery).

use std::time::Duration;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use base64::Engine;
use hkdf::Hkdf;
use p256::ecdsa::signature::{Signer as _, Verifier as _};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use sha2::Sha256;

use crate::proto::{PushNote, Subscription};

/// The record size the relay writes: one record always holds a whole note.
const RS: u32 = 4096;
/// How long a VAPID token is good for. RFC 8292 allows up to 24 hours.
const TOKEN_SECS: u64 = 12 * 3600;
/// How long a push stays queued at the push service when the phone is off.
pub const TTL_SECS: u64 = 24 * 3600;

/// The push services' hosts a subscription may name: Google (Chrome, Android), Mozilla, Apple
/// (Safari, iOS home-screen apps) and Microsoft (Edge). `*.` matches any subdomain.
pub const PUSH_HOSTS: &[&str] = &[
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
    "web.push.apple.com",
    "*.push.apple.com",
    "*.notify.windows.com",
];

fn b64u() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

/// Decodes base64url with or without padding, as browsers hand it over.
pub fn unb64u(s: &str) -> Result<Vec<u8>, String> {
    b64u()
        .decode(s.trim_end_matches('='))
        .map_err(|_| "not base64url".to_owned())
}

/// A fresh P-256 secret key.
pub fn new_secret() -> Result<SecretKey, String> {
    loop {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(|e| format!("a push key: {e}"))?;
        if let Ok(k) = SecretKey::from_slice(&b) {
            return Ok(k);
        }
    }
}

/// A public key as the Push API writes it: uncompressed, 65 bytes.
pub fn public_bytes(k: &PublicKey) -> Vec<u8> {
    k.to_encoded_point(false).as_bytes().to_vec()
}

/// The relay's VAPID key.
pub struct Vapid {
    secret: SecretKey,
}

impl Vapid {
    pub fn from_secret(secret: SecretKey) -> Vapid {
        Vapid { secret }
    }

    pub fn secret_bytes(&self) -> Vec<u8> {
        self.secret.to_bytes().to_vec()
    }

    /// The public key, base64url: what the browser subscribes with.
    pub fn public_b64u(&self) -> String {
        b64u().encode(public_bytes(&self.secret.public_key()))
    }

    /// The `Authorization` header for a push to `endpoint`, at `now` (seconds since 1970).
    pub fn header(&self, endpoint: &str, subject: &str, now: u64) -> Result<String, String> {
        let aud = origin(endpoint)?;
        let head = b64u().encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = serde_json::json!({ "aud": aud, "exp": now + TOKEN_SECS, "sub": subject });
        let body = b64u().encode(serde_json::to_vec(&claims).map_err(|e| e.to_string())?);
        let signing = format!("{head}.{body}");
        let key = p256::ecdsa::SigningKey::from(&self.secret);
        let sig: p256::ecdsa::Signature = key.sign(signing.as_bytes());
        Ok(format!(
            "vapid t={signing}.{}, k={}",
            b64u().encode(sig.to_bytes()),
            self.public_b64u()
        ))
    }
}

/// Checks a VAPID `Authorization` header as a push service does: the token is signed by the key
/// it names, is for `aud`, and hasn't expired at `now`. Returns that key, base64url. The fake push
/// service in the tests uses it.
pub fn verify_vapid(header: &str, aud: &str, now: u64) -> Result<String, String> {
    let rest = header.strip_prefix("vapid ").ok_or("not a VAPID header")?;
    let (mut t, mut k) = (None, None);
    for part in rest.split(',').map(str::trim) {
        if let Some(v) = part.strip_prefix("t=") {
            t = Some(v);
        } else if let Some(v) = part.strip_prefix("k=") {
            k = Some(v);
        }
    }
    let (t, k) = (t.ok_or("no token")?, k.ok_or("no key")?);
    let (signing, sig) = t.rsplit_once('.').ok_or("a token has three parts")?;
    let vk = p256::ecdsa::VerifyingKey::from_sec1_bytes(&unb64u(k)?)
        .map_err(|_| "a VAPID key is malformed")?;
    let sig = p256::ecdsa::Signature::from_slice(&unb64u(sig)?)
        .map_err(|_| "a VAPID signature is malformed")?;
    vk.verify(signing.as_bytes(), &sig)
        .map_err(|_| "a VAPID signature doesn't verify")?;
    let (_, claims) = signing.split_once('.').ok_or("a token has three parts")?;
    let claims: serde_json::Value =
        serde_json::from_slice(&unb64u(claims)?).map_err(|_| "a token's claims are malformed")?;
    if claims["aud"] != aud {
        return Err("a token for another push service".to_owned());
    }
    let exp = claims["exp"].as_u64().ok_or("a token has no expiry")?;
    if exp <= now || exp > now + 24 * 3600 {
        return Err("a token's expiry is out of range".to_owned());
    }
    if !claims["sub"].as_str().is_some_and(|s| !s.is_empty()) {
        return Err("a token has no subject".to_owned());
    }
    Ok(k.to_owned())
}

/// `scheme://host[:port]` of a URL: a VAPID token's audience.
pub fn origin(url: &str) -> Result<String, String> {
    let (scheme, rest) = url.split_once("://").ok_or("not a URL")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.contains('@') {
        return Err("not a URL".to_owned());
    }
    Ok(format!("{scheme}://{host}"))
}

/// The host of a URL, without its port.
fn host_of(url: &str) -> Result<String, String> {
    let o = origin(url)?;
    let hostport = o.split_once("://").map(|x| x.1).unwrap_or_default();
    let host = if let Some(v6) = hostport.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default().to_owned()
    } else {
        hostport.split(':').next().unwrap_or_default().to_owned()
    };
    Ok(host.to_ascii_lowercase())
}

/// Whether a subscription's address may be pushed to: HTTPS on one of `hosts`. With `insecure`
/// (tests and a home relay's own fake), plain HTTP is allowed too.
pub fn endpoint_ok(endpoint: &str, hosts: &[String], insecure: bool) -> Result<(), String> {
    if endpoint.len() > 2048 {
        return Err("a push address is too long".to_owned());
    }
    let https = endpoint.starts_with("https://");
    if !https && !(insecure && endpoint.starts_with("http://")) {
        return Err("a push address must be HTTPS".to_owned());
    }
    let host = host_of(endpoint)?;
    let known = hosts.iter().any(|h| match h.strip_prefix("*.") {
        Some(suffix) => host.ends_with(&format!(".{suffix}")),
        None => host == *h,
    });
    if known {
        Ok(())
    } else {
        Err(format!("{host} isn't a known push service"))
    }
}

/// Checks a subscription's keys: a P-256 point and a 16-byte secret.
pub fn subscription_ok(s: &Subscription) -> Result<(), String> {
    PublicKey::from_sec1_bytes(&unb64u(&s.p256dh)?)
        .map_err(|_| "a push key isn't a P-256 point")?;
    if unb64u(&s.auth)?.len() != 16 {
        return Err("a push secret is 16 bytes".to_owned());
    }
    Ok(())
}

/// Encrypts `payload` for a browser whose key is `ua_public` (65 bytes) and secret `auth`
/// (RFC 8291), with a fresh key and salt.
pub fn encrypt(ua_public: &[u8], auth: &[u8], payload: &[u8]) -> Result<Vec<u8>, String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| format!("a push salt: {e}"))?;
    encrypt_with(&new_secret()?, &salt, ua_public, auth, payload)
}

/// [`encrypt`] with a given key and salt: RFC 8291's own example is checked with this.
pub fn encrypt_with(
    as_secret: &SecretKey,
    salt: &[u8; 16],
    ua_public: &[u8],
    auth: &[u8],
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let ua = PublicKey::from_sec1_bytes(ua_public).map_err(|_| "a push key is malformed")?;
    let as_pub = public_bytes(&as_secret.public_key());
    let shared = p256::ecdh::diffie_hellman(as_secret.to_nonzero_scalar(), ua.as_affine());
    let (cek, nonce) = keys(shared.raw_secret_bytes(), auth, ua_public, &as_pub, salt)?;
    let mut plain = payload.to_vec();
    plain.push(2); // The last record's delimiter, with no padding.
    if plain.len() + 16 > RS as usize {
        return Err("a push payload is too large".to_owned());
    }
    let sealed = Aes128Gcm::new_from_slice(&cek)
        .map_err(|_| "a push key")?
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| "a push couldn't be encrypted")?;
    let mut out = Vec::with_capacity(21 + as_pub.len() + sealed.len());
    out.extend_from_slice(salt);
    out.extend_from_slice(&RS.to_be_bytes());
    out.push(as_pub.len() as u8);
    out.extend_from_slice(&as_pub);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Decrypts a push as the browser does, with its secret key and auth secret. The fake push service
/// in the tests uses it, and it is the reference for the phone web app.
pub fn decrypt(ua_secret: &SecretKey, auth: &[u8], body: &[u8]) -> Result<Vec<u8>, String> {
    if body.len() < 21 {
        return Err("a push is too short".to_owned());
    }
    let salt: [u8; 16] = body[..16].try_into().map_err(|_| "a push's salt")?;
    let idlen = body[20] as usize;
    let keyid = body
        .get(21..21 + idlen)
        .ok_or("a push's key is cut short")?;
    let sealed = &body[21 + idlen..];
    let as_pub = PublicKey::from_sec1_bytes(keyid).map_err(|_| "a push's key is malformed")?;
    let shared = p256::ecdh::diffie_hellman(ua_secret.to_nonzero_scalar(), as_pub.as_affine());
    let ua_public = public_bytes(&ua_secret.public_key());
    let (cek, nonce) = keys(shared.raw_secret_bytes(), auth, &ua_public, keyid, &salt)?;
    let mut plain = Aes128Gcm::new_from_slice(&cek)
        .map_err(|_| "a push key")?
        .decrypt(Nonce::from_slice(&nonce), sealed)
        .map_err(|_| "a push doesn't decrypt")?;
    // Strip padding back to the delimiter.
    while plain.last() == Some(&0) {
        plain.pop();
    }
    if plain.pop() != Some(2) {
        return Err("a push has no last-record delimiter".to_owned());
    }
    Ok(plain)
}

fn keys(
    ecdh: &[u8],
    auth: &[u8],
    ua_public: &[u8],
    as_public: &[u8],
    salt: &[u8; 16],
) -> Result<([u8; 16], [u8; 12]), String> {
    let mut info = b"WebPush: info\0".to_vec();
    info.extend_from_slice(ua_public);
    info.extend_from_slice(as_public);
    let mut ikm = [0u8; 32];
    Hkdf::<Sha256>::new(Some(auth), ecdh)
        .expand(&info, &mut ikm)
        .map_err(|_| "a push key couldn't be made")?;
    let prk = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut cek = [0u8; 16];
    let mut nonce = [0u8; 12];
    prk.expand(b"Content-Encoding: aes128gcm\0", &mut cek)
        .and_then(|()| prk.expand(b"Content-Encoding: nonce\0", &mut nonce))
        .map_err(|_| "a push key couldn't be made")?;
    Ok((cek, nonce))
}

/// What came of one push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// The push service took it.
    Taken,
    /// The subscription is gone (404 or 410): forget it.
    Gone,
    /// Anything else: dropped. The next push carries the count again.
    Failed,
}

/// Sends pushes to push services.
pub struct Sender {
    agent: ureq::Agent,
    subject: String,
    hosts: Vec<String>,
    insecure: bool,
}

impl Sender {
    pub fn new(subject: &str, hosts: Vec<String>, insecure: bool) -> Sender {
        let mut cfg = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)));
        if insecure {
            // Tests push to a fake service on loopback; a proxy from the environment would miss it.
            cfg = cfg.proxy(None);
        }
        Sender {
            agent: cfg.build().into(),
            subject: subject.to_owned(),
            hosts,
            insecure,
        }
    }

    pub fn allows(&self, endpoint: &str) -> Result<(), String> {
        endpoint_ok(endpoint, &self.hosts, self.insecure)
    }

    /// Encrypts `note` for `sub` and posts it.
    pub fn send(&self, vapid: &Vapid, sub: &Subscription, note: &PushNote, now: u64) -> Sent {
        let go = || -> Result<u16, String> {
            self.allows(&sub.endpoint)?;
            let body = encrypt(
                &unb64u(&sub.p256dh)?,
                &unb64u(&sub.auth)?,
                &serde_json::to_vec(note).map_err(|e| e.to_string())?,
            )?;
            let resp = self
                .agent
                .post(&sub.endpoint)
                .header("TTL", TTL_SECS.to_string())
                .header("Urgency", "high")
                .header("Content-Encoding", "aes128gcm")
                .header("Content-Type", "application/octet-stream")
                .header(
                    "Authorization",
                    vapid.header(&sub.endpoint, &self.subject, now)?,
                )
                .send(&body[..])
                .map_err(|e| e.to_string())?;
            Ok(resp.status().as_u16())
        };
        match go() {
            Ok(200..=202) => Sent::Taken,
            Ok(404 | 410) => Sent::Gone,
            _ => Sent::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8291 Appendix A: the worked example, byte for byte.
    #[test]
    fn rfc_8291_example() {
        let as_secret =
            SecretKey::from_slice(&unb64u("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw").unwrap())
                .unwrap();
        assert_eq!(
            b64u().encode(public_bytes(&as_secret.public_key())),
            "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"
        );
        let ua_secret =
            SecretKey::from_slice(&unb64u("q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94").unwrap())
                .unwrap();
        let ua_public = public_bytes(&ua_secret.public_key());
        assert_eq!(
            b64u().encode(&ua_public),
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"
        );
        let auth = unb64u("BTBZMqHH6r4Tts7J_aSIgg").unwrap();
        let salt: [u8; 16] = unb64u("DGv6ra1nlYgDCS1FRnbzlw")
            .unwrap()
            .try_into()
            .unwrap();
        let plain = b"When I grow up, I want to be a watermelon";
        let out = encrypt_with(&as_secret, &salt, &ua_public, &auth, plain).unwrap();
        assert_eq!(
            b64u().encode(&out),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
        assert_eq!(decrypt(&ua_secret, &auth, &out).unwrap(), plain);
    }

    #[test]
    fn a_vapid_token_verifies_for_its_audience_only() {
        let v = Vapid::from_secret(new_secret().unwrap());
        let h = v
            .header(
                "https://fcm.googleapis.com/fcm/send/abc",
                "mailto:x@y.z",
                1_000,
            )
            .unwrap();
        assert_eq!(
            verify_vapid(&h, "https://fcm.googleapis.com", 1_001).unwrap(),
            v.public_b64u()
        );
        assert!(verify_vapid(&h, "https://evil.example", 1_001).is_err());
        assert!(verify_vapid(&h, "https://fcm.googleapis.com", 1_000 + TOKEN_SECS).is_err());
    }

    #[test]
    fn only_known_push_services_over_https() {
        let hosts: Vec<String> = PUSH_HOSTS.iter().map(|s| (*s).to_owned()).collect();
        assert!(endpoint_ok("https://fcm.googleapis.com/fcm/send/x", &hosts, false).is_ok());
        assert!(endpoint_ok("https://api.push.apple.com/3/x", &hosts, false).is_ok());
        assert!(
            endpoint_ok(
                "https://wns2-by3p.notify.windows.com/w/?token=x",
                &hosts,
                false
            )
            .is_ok()
        );
        for bad in [
            "http://fcm.googleapis.com/fcm/send/x",
            "https://169.254.169.254/latest/meta-data",
            "https://localhost/x",
            "https://fcm.googleapis.com.evil.example/x",
            "https://user@fcm.googleapis.com/x",
            "https://notify.windows.com.evil/x",
        ] {
            assert!(endpoint_ok(bad, &hosts, false).is_err(), "{bad}");
        }
    }
}
