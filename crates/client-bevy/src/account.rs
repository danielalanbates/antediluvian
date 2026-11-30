// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Account key (OPS-01).
//!
//! The account id is a player's only credential: `web_<hex>` kept in the
//! browser's localStorage (`antediluvia_id`), or `local-<uuid>` from the
//! macOS launcher's file. Clearing site data used to lose the character for
//! good. The Escape menu now shows the key so it can be copied and kept,
//! and "Use another key" switches a browser to a saved key.
//!
//! The browser half is behind `cfg(target_arch = "wasm32")` and uses only
//! web-sys features the client already enables (Window, Storage, Location).
// Each target uses only its own half (browser switch flow, native chat
// lines); both halves are unit-tested natively.
#![allow(dead_code)]

/// Is `k` an account key this client could have made?
/// `web_` + 8 or 32 lowercase hex (older and current browser ids), or
/// `local-` + a lowercase UUID (the launcher; 32 bare hex when the machine
/// had no `uuidgen`).
pub fn valid_key(k: &str) -> bool {
    let hex = |s: &str| s.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    if let Some(h) = k.strip_prefix("web_") {
        return (h.len() == 8 || h.len() == 32) && hex(h);
    }
    if let Some(u) = k.strip_prefix("local-") {
        let groups: Vec<&str> = u.split('-').collect();
        let uuid = groups.len() == 5
            && groups.iter().zip([8, 4, 4, 4, 12]).all(|(g, n)| g.len() == n && hex(g));
        return uuid || (u.len() == 32 && hex(u));
    }
    false
}

/// Where the macOS launcher keeps this machine's key.
pub const NATIVE_KEY_FILE: &str = "~/Library/Application Support/Antediluvia/local_account_id";

/// Chat lines for "Account key" in the native client.
pub fn native_key_lines(key: &str) -> Vec<String> {
    vec![
        format!("Your account key: {key}"),
        "Keep it private: anyone with it can play your character.".to_string(),
        format!("The launcher keeps it in {NATIVE_KEY_FILE}"),
    ]
}

/// Chat lines for "Use another key" in the native client (no file writes:
/// the launcher owns that file).
pub fn native_switch_lines() -> Vec<String> {
    vec![
        "To play with another key: quit, put the key in".to_string(),
        format!("{NATIVE_KEY_FILE}"),
        "(back up the old one first), then start the game again.".to_string(),
    ]
}

/// What to say after the browser half ran (also used on native tests).
#[derive(Debug, PartialEq, Eq)]
pub enum Switch {
    /// The page is reloading with the new key.
    Reloading,
    Cancelled,
    Same,
    Invalid,
    /// The browser keeps no site data, so a key cannot be stored.
    NoStorage,
}

impl Switch {
    pub fn line(&self) -> &'static str {
        match self {
            Switch::Reloading => "Switching account key, reloading...",
            Switch::Cancelled => "Kept your current account key.",
            Switch::Same => "That is already this browser's key.",
            Switch::Invalid => "That is not an account key (web_ followed by 8 or 32 letters a-f and digits).",
            Switch::NoStorage => "This browser keeps no site data here, so a key cannot be saved.",
        }
    }
}

/// Decide a switch from what was typed (pure part of `use_other_key`).
pub fn judge(current: &str, entered: Option<&str>) -> Result<String, Switch> {
    let Some(k) = entered.map(str::trim).filter(|k| !k.is_empty()) else { return Err(Switch::Cancelled) };
    if k == current {
        Err(Switch::Same)
    } else if !valid_key(k) {
        Err(Switch::Invalid)
    } else {
        Ok(k.to_string())
    }
}

/// Browser: show the key in a dialog whose text field is pre-filled and
/// selectable, so it can be copied.
#[cfg(target_arch = "wasm32")]
pub fn show_key(key: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.prompt_with_message_and_default(
            "Your account key. Copy it and keep it somewhere safe: it is the only way back to your character if this browser forgets it, and anyone who has it can play as you.",
            key,
        );
    }
}

/// Browser: ask for a key, check it, confirm, keep the current one as
/// `antediluvia_id_prev`, store the new one and reload the page.
#[cfg(target_arch = "wasm32")]
pub fn use_other_key(current: &str) -> Switch {
    let Some(w) = web_sys::window() else { return Switch::NoStorage };
    let entered = w.prompt_with_message("Paste the account key to use in this browser:").ok().flatten();
    let key = match judge(current, entered.as_deref()) {
        Ok(k) => k,
        Err(why) => return why,
    };
    let sure = w
        .confirm_with_message(&format!(
            "Switch this browser to {key}?\n\nThe game reloads and logs in with that key. This browser's current key is kept as antediluvia_id_prev in its storage. Write it down first if you may want it back."
        ))
        .unwrap_or(false);
    if !sure {
        return Switch::Cancelled;
    }
    let Some(store) = w.local_storage().ok().flatten() else { return Switch::NoStorage };
    if store.set_item("antediluvia_id_prev", current).is_err() || store.set_item("antediluvia_id", &key).is_err() {
        return Switch::NoStorage;
    }
    let _ = w.location().reload();
    Switch::Reloading
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_the_client_makes_are_valid() {
        assert!(valid_key("web_0123abcd"));
        assert!(valid_key("web_0123456789abcdef0123456789abcdef"));
        assert!(valid_key("local-123e4567-e89b-12d3-a456-426614174000"));
        assert!(valid_key("local-0123456789abcdef0123456789abcdef"));
    }

    #[test]
    fn anything_else_is_refused() {
        for bad in [
            "",
            "web_",
            "web_0123abc",                          // 7
            "web_0123ABCD",                         // upper case is another id
            "web_0123456789abcdef0123456789abcdeg", // not hex
            "web_0123abcd ",
            "local-123e4567-e89b-12d3-a456",
            "local-123E4567-E89B-12D3-A456-426614174000",
            "local_user_1",
            "test_bot_7",
            "daniel",
        ] {
            assert!(!valid_key(bad), "{bad:?}");
        }
    }

    #[test]
    fn switching_checks_what_was_typed() {
        let cur = "web_0123abcd";
        assert_eq!(judge(cur, None), Err(Switch::Cancelled));
        assert_eq!(judge(cur, Some("  ")), Err(Switch::Cancelled));
        assert_eq!(judge(cur, Some(" web_0123abcd ")), Err(Switch::Same));
        assert_eq!(judge(cur, Some("hello")), Err(Switch::Invalid));
        assert_eq!(judge(cur, Some(" web_ffffffff\n")), Ok("web_ffffffff".to_string()));
    }

    #[test]
    fn native_lines_name_the_key_and_the_file() {
        let l = native_key_lines("local-x");
        assert!(l[0].ends_with("local-x"));
        assert!(l.iter().any(|s| s.contains("local_account_id")));
        assert!(native_switch_lines().iter().any(|s| s.contains("local_account_id")));
    }
}
