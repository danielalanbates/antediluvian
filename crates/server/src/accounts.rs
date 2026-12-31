// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Ways back into an account besides the key a device stores.
//!
//! * **One-time codes.** A logged-in player asks for a code and types it on
//!   another device within ten minutes; that device receives the account key.
//! * **Sign in with Apple.** The page obtains an identity token from Apple and
//!   sends it here. The token is checked against Apple's published keys, then
//!   the Apple identity is tied to the player's account key. Offered only when
//!   `ANTEDILUVIA_APPLE_CLIENT_ID` (a Services ID) is set.
//!
//! Neither changes `Login`: both end with the device holding an account key.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use antediluvia_protocol::{ClientMsg, ServerMsg};
use ring::rand::SecureRandom;
use serde_json::Value;

use crate::db::Db;
use crate::Conn;

/// How long a one-time code works.
pub const CODE_SECS: u64 = 600;
/// No 0/O, 1/I/L, or U: codes are read aloud and typed by hand.
const ALPHABET: &[u8; 30] = b"23456789ABCDEFGHJKMNPQRSTVWXYZ";
const CODE_LEN: usize = 8;
const APPLE_ISSUER: &str = "https://appleid.apple.com";
const APPLE_KEYS_URL: &str = "https://appleid.apple.com/auth/keys";
/// Apple's keys are fetched again this often.
const KEYS_REFRESH: Duration = Duration::from_secs(6 * 3600);

pub(crate) fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ─── One-time codes ──────────────────────────────────────────────────────────

/// Live codes. One per account: a new one replaces the last.
#[derive(Default)]
pub struct Codes {
    live: HashMap<String, (String, u64)>,
}

impl Codes {
    pub fn issue(&mut self, account: &str, now: u64) -> Option<String> {
        self.live.retain(|_, (a, until)| *until > now && a != account);
        let rng = ring::rand::SystemRandom::new();
        for _ in 0..8 {
            let mut code = String::with_capacity(CODE_LEN);
            while code.len() < CODE_LEN {
                let mut b = [0u8; 16];
                rng.fill(&mut b).ok()?;
                // 240 = 8 * 30: higher bytes would favour some letters.
                for x in b.iter().filter(|x| **x < 240) {
                    if code.len() < CODE_LEN {
                        code.push(ALPHABET[(*x % 30) as usize] as char);
                    }
                }
            }
            if !self.live.contains_key(&code) {
                self.live.insert(code.clone(), (account.to_string(), now + CODE_SECS));
                return Some(code);
            }
        }
        None
    }

    /// The account behind a code. It works once.
    pub fn redeem(&mut self, typed: &str, now: u64) -> Option<String> {
        let code: String =
            typed.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).take(16).collect();
        let (account, until) = self.live.remove(&code)?;
        (until > now).then_some(account)
    }
}

/// `ABCD-EFGH`, easier to read across a room.
pub fn pretty_code(code: &str) -> String {
    if code.len() == CODE_LEN { format!("{}-{}", &code[..4], &code[4..]) } else { code.to_string() }
}

// ─── Sign in with Apple ──────────────────────────────────────────────────────

/// One of Apple's public keys (a JWK's `kid`, `n`, `e`).
#[derive(Clone)]
pub struct AppleKey {
    kid: String,
    n: Vec<u8>,
    e: Vec<u8>,
}

fn b64url(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u8);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Apple's key document, `{"keys": [{kty, kid, alg, n, e}, ...]}`.
pub fn parse_keys(doc: &str) -> Vec<AppleKey> {
    let Ok(v) = serde_json::from_str::<Value>(doc) else { return Vec::new() };
    let Some(keys) = v["keys"].as_array() else { return Vec::new() };
    keys.iter()
        .filter(|k| k["kty"] == "RSA")
        .filter_map(|k| {
            Some(AppleKey { kid: k["kid"].as_str()?.to_string(), n: b64url(k["n"].as_str()?)?, e: b64url(k["e"].as_str()?)? })
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub enum BadToken {
    /// Not a token, or not one signed the way Apple signs.
    Shape,
    /// Signed with a key we do not hold (yet).
    UnknownKey,
    Signature,
    /// Made for another app, by someone else, or for another sign-in.
    NotForUs,
    Expired,
}

/// Check an identity token and return the stable Apple user id inside it.
/// Nothing in the token is believed before its signature holds.
pub fn check_token(token: &str, keys: &[AppleKey], client_id: &str, nonce: &str, now: u64) -> Result<(String, u64), BadToken> {
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(BadToken::Shape);
    };
    let json = |part: &str| -> Result<Value, BadToken> {
        serde_json::from_slice(&b64url(part).ok_or(BadToken::Shape)?).map_err(|_| BadToken::Shape)
    };
    let head = json(h)?;
    if head["alg"] != "RS256" {
        return Err(BadToken::Shape);
    }
    let key = keys.iter().find(|k| head["kid"] == k.kid.as_str()).ok_or(BadToken::UnknownKey)?;
    let sig = b64url(s).ok_or(BadToken::Shape)?;
    let signed = &token[..h.len() + 1 + p.len()];
    ring::signature::RsaPublicKeyComponents { n: &key.n, e: &key.e }
        .verify(&ring::signature::RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &sig)
        .map_err(|_| BadToken::Signature)?;

    let claims = json(p)?;
    if claims["iss"] != APPLE_ISSUER || claims["aud"] != client_id || nonce.len() < 16 || claims["nonce"] != nonce {
        return Err(BadToken::NotForUs);
    }
    let exp = claims["exp"].as_u64().ok_or(BadToken::Shape)?;
    if exp <= now || claims["iat"].as_u64().is_none_or(|iat| iat > now + 300) {
        return Err(BadToken::Expired);
    }
    let sub = claims["sub"].as_str().filter(|s| !s.is_empty()).ok_or(BadToken::Shape)?;
    Ok((sub.to_string(), exp))
}

/// What the database stores for an identity: a hash, so a copy of the
/// database names nobody's Apple account.
fn subject_hash(provider: &str, sub: &str) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, format!("{provider}:{sub}").as_bytes());
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

struct Apple {
    client_id: String,
    redirect: String,
}

struct State {
    codes: Codes,
    keys: Vec<AppleKey>,
    /// Tokens already used, until they expire: each signs in once.
    used: HashMap<String, u64>,
    refetch: bool,
}

fn state() -> std::sync::MutexGuard<'static, State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { codes: Codes::default(), keys: Vec::new(), used: HashMap::new(), refetch: false }))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn apple() -> Option<&'static Apple> {
    static A: OnceLock<Option<Apple>> = OnceLock::new();
    A.get_or_init(|| {
        let set = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        Some(Apple {
            client_id: set("ANTEDILUVIA_APPLE_CLIENT_ID")?,
            redirect: set("ANTEDILUVIA_APPLE_REDIRECT").unwrap_or_else(|| "https://batesai.org/play/".into()),
        })
    })
    .as_ref()
}

/// Keep Apple's public keys at hand, on a thread of its own so a slow answer
/// never holds up the game. `curl` does the HTTPS: it ships with the server's
/// OS and trusts its certificates.
pub fn start() {
    let Some(a) = apple() else { return };
    tracing::info!("Sign in with Apple: on for {}", a.client_id);
    let _ = std::thread::Builder::new().name("apple-keys".into()).spawn(|| {
        let mut waited = KEYS_REFRESH;
        loop {
            if waited >= KEYS_REFRESH || std::mem::take(&mut state().refetch) {
                waited = Duration::ZERO;
                let got = std::process::Command::new("curl").args(["-fsS", "--max-time", "20", APPLE_KEYS_URL]).output();
                let keys = got.ok().filter(|o| o.status.success()).map(|o| parse_keys(&String::from_utf8_lossy(&o.stdout)));
                match keys {
                    Some(k) if !k.is_empty() => state().keys = k,
                    _ => {
                        tracing::warn!("Sign in with Apple: could not fetch Apple's keys, trying again in a minute");
                        waited = KEYS_REFRESH;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(60));
            waited += Duration::from_secs(60);
        }
    });
}

/// What this server offers, sent to a player with no character yet and to
/// one who has just entered the world.
pub fn options() -> ServerMsg {
    ServerMsg::SignInOptions {
        apple: apple().map(|a| a.client_id.clone()),
        redirect: apple().map(|a| a.redirect.clone()).unwrap_or_default(),
    }
}

/// Handle the account messages; `false` for any other message.
pub fn handle(id: u64, msg: &ClientMsg, conns: &mut HashMap<u64, Conn>, db: &Db) -> bool {
    let note = |conns: &mut HashMap<u64, Conn>, ok: bool, text: &str| {
        if let Some(c) = conns.get(&id) {
            c.send(ServerMsg::LinkNote { ok, text: text.into() });
        }
    };
    let Some((logged_in, own)) = conns.get(&id).map(|c| (c.logged_in, c.account.clone())) else { return false };
    match msg {
        ClientMsg::LinkCode => {
            if !logged_in {
                note(conns, false, "Enter the world first, then ask for a code.");
            } else if let Some(code) = state().codes.issue(&own, unix_now()) {
                if let Some(c) = conns.get(&id) {
                    c.send(ServerMsg::LinkCode { code: pretty_code(&code), secs: CODE_SECS as u32 });
                }
            }
        }
        ClientMsg::LinkRedeem { code } => {
            if logged_in {
                note(conns, false, "A code works before you enter the world: use it on the character creation screen.");
                return true;
            }
            let found = state().codes.redeem(code, unix_now());
            match found {
                Some(key) => {
                    tracing::info!(conn = id, "one-time code used (account={})", crate::redact(&key));
                    if let Some(c) = conns.get(&id) {
                        c.send(ServerMsg::Account { key });
                    }
                }
                None => {
                    note(conns, false, "That code is wrong, used, or older than ten minutes.");
                    crate::login_failed(id, conns);
                }
            }
        }
        ClientMsg::SignIn { provider, token, nonce, account } => {
            let Some(a) = apple().filter(|_| provider == "apple") else {
                note(conns, false, "This server does not offer that sign-in.");
                return true;
            };
            let now = unix_now();
            // Apple's tokens are about 1 KB.
            let checked = if token.len() > 8192 || nonce.len() > 256 {
                Err(BadToken::Shape)
            } else {
                let mut st = state();
                let r = check_token(token, &st.keys, &a.client_id, nonce, now);
                if r == Err(BadToken::UnknownKey) {
                    st.refetch = true;
                }
                r.and_then(|(sub, exp)| {
                    st.used.retain(|_, until| *until > now);
                    match st.used.insert(subject_hash("token", token), exp) {
                        None => Ok(sub),
                        Some(_) => Err(BadToken::Expired),
                    }
                })
            };
            let sub = match checked {
                Ok(s) => s,
                Err(why) => {
                    tracing::info!(conn = id, "sign-in refused: {why:?}");
                    note(conns, false, match why {
                        BadToken::UnknownKey => "Sign in with Apple is starting up here. Try again in a minute.",
                        BadToken::Expired => "That sign-in has expired. Try again.",
                        _ => "Apple's answer could not be checked. Try again.",
                    });
                    crate::login_failed(id, conns);
                    return true;
                }
            };
            let subject = subject_hash("apple", &sub);
            let key = if logged_in { own } else { account.trim().to_string() };
            match db.link_get(&subject) {
                Ok(Some(tied)) if tied == key => note(conns, true, "This character is already tied to your Apple account."),
                Ok(Some(tied)) if !logged_in => {
                    if let Some(c) = conns.get(&id) {
                        c.send(ServerMsg::Account { key: tied });
                    }
                }
                Ok(Some(_)) => note(conns, false, "That Apple account already has another character. To play it, sign in from the character creation screen."),
                Ok(None) if !logged_in && !crate::account_id_ok(&key) => note(conns, false, "Refresh the page and try again."),
                Ok(None) => match db.link_set(&subject, "apple", &key, now) {
                    Ok(()) => note(conns, true, if logged_in {
                        "Done. Sign in with Apple on any device to play this character."
                    } else {
                        "Signed in. Create your character: it will be waiting on every device you sign in on."
                    }),
                    Err(e) => {
                        tracing::error!("link save: {e}");
                        note(conns, false, "The server could not save that. Try again.");
                    }
                },
                Err(e) => {
                    tracing::error!("link load: {e}");
                    note(conns, false, "The server could not look that up. Try again.");
                }
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // A made-up identity signed by a throwaway key, valid at `NOW`.
    const N: &str = "zGO6Ci4sNqLYNKwiQcrponkyK0I8sSdYiMw2yAQ-Q9C-rWHZzkYkz8pDiKgk5yhCxZ16iJffPDvyZOeRb2XilgLjC1eOQMYqz_hpCoBv9IFnBoOYT5_OIpaTZ4O43yB52yizfONHcIgYWUiO4JCQTfQKxY_-ZxsjHkbJ00kjuAUIe9z3xDGYatRMQ00k8ld9xWRLTAxo8vs8Vs6jkYaJLi2l_RW-PLXsLWAmJrL-RrM_PlywdWC0tEowdkKHkZUfyyX8yuczlUJLPxn_krkysiWWOyPOExabpYu1-qGRpfZl15gis4U5CdxaJj2SGVJRBh9BX0pcEY9N5aTbyBj9wQ";
    const TOKEN: &str = concat!(
        "eyJraWQiOiJ0ZXN0a2V5MSIsImFsZyI6IlJTMjU2In0",
        ".eyJpc3MiOiJodHRwczovL2FwcGxlaWQuYXBwbGUuY29tIiwiYXVkIjoib3JnLmV4YW1wbGUuZ2FtZSIsImV4cCI6MjAwMDAwMDYwMCwiaWF0IjoyMDAwMDAwMDAwLCJzdWIiOiIwMDEyMzQuYWJjZGVmLjAwMDEiLCJub25jZSI6IjAxMjM0NTY3ODlhYmNkZWYwMTIzNDU2Nzg5YWJjZGVmIn0",
        ".GfSJ0w0sDIolANSncSYtJDnbJIe6KHI4SHqP9jTF2WmTzCrYPxWQVJUznDYBqdZKsf_YGHQeMpId0ojgrtisZWjaxLIhME4gxHe8bgskpPMI670L_jcXqks6u8ylnZnqeea9ljLNRNWibiW7kW7pgfkohUcSVj-FD4RvVlEg2esiy2JUmhCVRAxIkEOWt4klcddyalFX7z4DUv_JSqeFVhtISwqCANQQETq20942EzGIIfE5lrfkwWiPR3h5ZdtRIv21Olw5ozEAuA698kLJWrQy66ysqcIXcW_q2alfyJWr1BU35drk7k2S1UaOInwt83OMUtXqLXwV09QEJk0i6A"
    );
    const APP: &str = "org.example.game";
    const NONCE: &str = "0123456789abcdef0123456789abcdef";
    const NOW: u64 = 2_000_000_010;

    fn keys() -> Vec<AppleKey> {
        parse_keys(&format!(r#"{{"keys":[{{"kty":"EC","kid":"x"}},{{"kty":"RSA","kid":"testkey1","alg":"RS256","n":"{N}","e":"AQAB"}}]}}"#))
    }

    #[test]
    fn a_good_token_names_its_owner() {
        assert_eq!(keys().len(), 1);
        assert_eq!(check_token(TOKEN, &keys(), APP, NONCE, NOW), Ok(("001234.abcdef.0001".into(), 2_000_000_600)));
    }

    #[test]
    fn anything_off_about_a_token_is_refused() {
        let k = keys();
        assert_eq!(check_token(TOKEN, &k, "org.other.app", NONCE, NOW), Err(BadToken::NotForUs));
        assert_eq!(check_token(TOKEN, &k, APP, "0123456789abcdef0123456789abcdee", NOW), Err(BadToken::NotForUs));
        assert_eq!(check_token(TOKEN, &k, APP, "", NOW), Err(BadToken::NotForUs));
        assert_eq!(check_token(TOKEN, &k, APP, NONCE, 2_000_000_600), Err(BadToken::Expired));
        assert_eq!(check_token(TOKEN, &k, APP, NONCE, 1_999_990_000), Err(BadToken::Expired));
        assert_eq!(check_token(TOKEN, &[], APP, NONCE, NOW), Err(BadToken::UnknownKey));
        for bad in ["", "a.b", "a.b.c", "a.b.c.d", "...."] {
            assert_eq!(check_token(bad, &k, APP, NONCE, NOW), Err(BadToken::Shape), "{bad:?}");
        }
        // Someone else's name in a body signed for this one.
        let parts: Vec<&str> = TOKEN.split('.').collect();
        let mut body = parts[1].to_string();
        let last = body.pop().unwrap();
        body.push(if last == 'A' { 'B' } else { 'A' });
        assert_eq!(check_token(&format!("{}.{body}.{}", parts[0], parts[2]), &k, APP, NONCE, NOW), Err(BadToken::Signature));
        // {"kid":"testkey1","alg":"none"}
        let none = format!("eyJraWQiOiJ0ZXN0a2V5MSIsImFsZyI6Im5vbmUifQ.{}.", parts[1]);
        assert_eq!(check_token(&none, &k, APP, NONCE, NOW), Err(BadToken::Shape));
    }

    #[test]
    fn a_code_opens_its_account_once_and_not_for_long() {
        let mut c = Codes::default();
        let a = c.issue("web_a", 100).unwrap();
        assert_eq!(a.len(), CODE_LEN);
        assert!(a.bytes().all(|b| ALPHABET.contains(&b)));
        let typed = format!(" {} ", pretty_code(&a).to_lowercase());
        assert_eq!(c.redeem(&typed, 200).as_deref(), Some("web_a"));
        assert_eq!(c.redeem(&a, 200), None, "twice");
        let b = c.issue("web_a", 300).unwrap();
        assert_eq!(c.redeem(&b, 300 + CODE_SECS), None, "too late");
        let first = c.issue("web_a", 400).unwrap();
        let second = c.issue("web_a", 401).unwrap();
        assert_eq!(c.redeem(&first, 402), None, "replaced");
        assert_eq!(c.redeem(&second, 402).as_deref(), Some("web_a"));
        assert_eq!(c.redeem("", 402), None);
    }

    #[test]
    fn the_database_ties_one_account_to_an_identity() {
        let db = Db::open(":memory:").unwrap();
        let s = subject_hash("apple", "001234.abcdef.0001");
        assert_eq!(s.len(), 64);
        assert!(!s.contains("001234"));
        assert_eq!(db.link_get(&s).unwrap(), None);
        db.link_set(&s, "apple", "web_a", 1).unwrap();
        assert_eq!(db.link_get(&s).unwrap().as_deref(), Some("web_a"));
        assert!(db.link_set(&s, "apple", "web_b", 2).is_err(), "never moved by a second sign-in");
    }

    #[test]
    fn base64url_matches_the_standard() {
        assert_eq!(b64url("").unwrap(), b"");
        assert_eq!(b64url("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(b64url("Zm9vYg").unwrap(), b"foob");
        assert_eq!(b64url("-_8").unwrap(), [0xfb, 0xff]);
        assert!(b64url("a+b/").is_none());
    }
}
