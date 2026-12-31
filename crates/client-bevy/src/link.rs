// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The "Other devices" panel: carry a character between the app and the
//! browser with a one-time code, or keep it behind Sign in with Apple.
//!
//! In the world it hands out a code; on the character creation screen it takes
//! one. Both ways end with `ServerMsg::Account`: this device stores that key
//! and logs in with it. Sign in with Apple shows only when the server offers
//! it, and runs in the browser (Apple's own page asks for the password). The
//! app reaches the same account by code.

use antediluvia_protocol::{ClientMsg, ServerMsg, PROTOCOL_VERSION};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use crate::net::NetTx;
use crate::Session;

/// Letters in a code, not counting the dash.
pub const CODE_LEN: usize = 8;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct LinkState {
    pub open: bool,
    /// The server knows these messages at all.
    pub offered: bool,
    /// Services ID and return address, when Apple sign-in is on.
    pub apple: Option<(String, String)>,
    pub typed: String,
    /// The code this player asked for, and seconds left on it.
    pub code: Option<(String, f32)>,
    /// (good news, what happened).
    pub note: Option<(bool, String)>,
    /// A new key to log in with, sent by [`panel`].
    pub login: Option<String>,
}

/// Keep what a code can hold: letters and digits, shouted.
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).take(CODE_LEN).collect()
}

/// `ABCD-EF__` while typing.
pub fn shown(typed: &str) -> String {
    let mut out = String::new();
    for i in 0..CODE_LEN {
        if i == CODE_LEN / 2 {
            out.push('-');
        }
        out.push(typed.chars().nth(i).unwrap_or('_'));
    }
    out
}

/// Server messages for this panel; gives back any other.
pub fn on_server_msg(msg: ServerMsg, session: &mut Session) -> Option<ServerMsg> {
    match msg {
        ServerMsg::SignInOptions { apple, redirect } => {
            session.link.offered = true;
            session.link.apple = apple.map(|a| (a, redirect));
        }
        ServerMsg::LinkCode { code, secs } => {
            session.link.code = Some((code, secs as f32));
            session.link.note = None;
        }
        ServerMsg::LinkNote { ok, text } => session.link.note = Some((ok, text)),
        ServerMsg::Account { key } => take_key(key, session),
        other => return Some(other),
    }
    None
}

/// Store the key on this device and log in with it.
fn take_key(key: String, session: &mut Session) {
    #[cfg(target_arch = "wasm32")]
    {
        let kept = web_sys::window().and_then(|w| {
            let store = w.local_storage().ok().flatten()?;
            store.set_item("antediluvia_id_prev", &session.account_id).ok()?;
            store.set_item("antediluvia_id", &key).ok()?;
            w.location().reload().ok()
        });
        if kept.is_none() {
            session.link.note = Some((false, "This browser keeps no site data here, so the character cannot stay on it.".into()));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let dir = std::path::Path::new(&home).join("Library/Application Support/Antediluvia");
            let file = dir.join("local_account_id");
            // Only where the launcher keeps one: a developer's bare run
            // must not make files.
            if file.exists() {
                let _ = std::fs::copy(&file, dir.join("local_account_id.prev"));
                if let Err(e) = std::fs::write(&file, &key) {
                    warn!("[link] could not keep the key: {e}");
                }
            }
        }
        session.account_id = key.clone();
        session.builder = None;
        session.link = LinkState { offered: true, login: Some(key), ..default() };
    }
}

// ─── Panel ───────────────────────────────────────────────────────────────────

#[derive(Component)]
pub struct LinkRoot;

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum LinkBtn {
    /// Open the panel (the button on the character creation screen).
    Open,
    GetCode,
    /// The code field: a tap asks for the text where there is no keyboard.
    Field,
    UseCode,
    Apple,
    Close,
}

const PANEL: Color = Color::srgba(0.07, 0.06, 0.05, 0.98);
const EDGE: Color = Color::srgb(0.72, 0.58, 0.30);
const GOLD: Color = Color::srgb(0.98, 0.90, 0.55);
const TEXT: Color = Color::srgb(0.93, 0.90, 0.80);
const DIM: Color = Color::srgb(0.66, 0.63, 0.55);
const GOOD: Color = Color::srgb(0.55, 0.85, 0.50);
const BAD: Color = Color::srgb(0.95, 0.50, 0.42);
const BTN: Color = Color::srgb(0.17, 0.15, 0.12);
const BTN_HOVER: Color = Color::srgb(0.27, 0.24, 0.19);

fn line(p: &mut ChildBuilder, s: impl Into<String>, size: f32, color: Color) {
    p.spawn((Text::new(s), TextFont { font_size: size, ..default() }, TextColor(color)));
}

pub fn button(p: &mut ChildBuilder, s: &str, what: LinkBtn, bg: Color, fg: Color) {
    p.spawn((
        Button,
        Node {
            padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(bg),
        BorderColor(EDGE),
        BorderRadius::all(Val::Px(4.0)),
        what,
    ))
    .with_children(|b| line(b, s, 14.0, fg));
}

fn spawn_panel(commands: &mut Commands, l: &LinkState, in_world: bool) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            Interaction::default(),
            GlobalZIndex(70),
            LinkRoot,
        ))
        .with_children(|dim| {
            dim.spawn((
                Node {
                    width: Val::Px(440.0),
                    max_width: Val::Vw(94.0),
                    max_height: Val::Vh(96.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(20.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor(EDGE),
                BorderRadius::all(Val::Px(8.0)),
            ))
            .with_children(|p| {
                line(p, if in_world { "Play on another device" } else { "I already have a character" }, 22.0, GOLD);
                if !l.offered {
                    line(p, "This server does not offer codes yet. Use the account key in the Escape menu.", 13.0, TEXT);
                } else if in_world {
                    line(p, "Get a code here. On the other device, open the game, choose \"I already have a character\" and type it.", 13.0, TEXT);
                    if let Some((code, left)) = &l.code {
                        line(p, code.clone(), 34.0, GOLD);
                        line(p, format!("Works once, for {} more minutes. Anyone who types it can play this character.", (left / 60.0).ceil() as u32), 12.0, DIM);
                    }
                    button(p, if l.code.is_some() { "Get a new code" } else { "Get a code" }, LinkBtn::GetCode, BTN, GOLD);
                } else {
                    line(p, "On the device where you play now: Escape, then \"Play on another device\". Type the code it shows.", 13.0, TEXT);
                    p.spawn(Node { column_gap: Val::Px(10.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        r.spawn((
                            Button,
                            Node { min_width: Val::Px(172.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                            BackgroundColor(Color::srgb(0.02, 0.02, 0.02)),
                            BorderColor(EDGE),
                            LinkBtn::Field,
                        ))
                        .with_children(|f| line(f, shown(&l.typed), 24.0, GOLD));
                        button(r, "Use code", LinkBtn::UseCode, BTN, GOLD);
                    });
                }
                if l.apple.is_some() {
                    if cfg!(target_arch = "wasm32") {
                        line(
                            p,
                            if in_world { "Or tie this character to your Apple account and sign in anywhere:" } else { "Or sign in. A new Apple account starts with the character you make here." },
                            13.0,
                            TEXT,
                        );
                        button(p, "Sign in with Apple", LinkBtn::Apple, Color::BLACK, Color::WHITE);
                    } else {
                        line(p, "Playing with Apple? Sign in at batesai.org/play, enter the world, and get a code there.", 12.0, DIM);
                    }
                }
                if let Some((ok, text)) = &l.note {
                    line(p, text.clone(), 13.0, if *ok { GOOD } else { BAD });
                }
                button(p, "Close  (Esc)", LinkBtn::Close, BTN, TEXT);
            });
        });
}

/// Draws the panel when what it shows changes, and runs its buttons and keys.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    mut commands: Commands,
    time: Res<Time>,
    mut kb: EventReader<KeyboardInput>,
    mut session: ResMut<Session>,
    tx: Res<NetTx>,
    mut drawn: Local<Option<(LinkState, bool)>>,
    roots: Query<Entity, With<LinkRoot>>,
    mut buttons: Query<(Ref<Interaction>, &LinkBtn, &mut BackgroundColor)>,
) {
    // Bypass change detection until something really changes.
    let in_world = session.sheet.is_some();
    let mut l = session.link.clone();
    if let Some((_, left)) = l.code.as_mut() {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            l.code = None;
        }
    }
    #[cfg(target_arch = "wasm32")]
    for (token, nonce, error) in web::drain() {
        if token.is_empty() {
            l.note = Some((false, error));
        } else {
            l.note = Some((true, "Checking with the server...".into()));
            tx.send(ClientMsg::SignIn { provider: "apple".into(), token, nonce, account: session.account_id.clone() });
        }
    }

    if let Some(key) = l.login.take() {
        tx.send(ClientMsg::Login {
            proto: PROTOCOL_VERSION,
            apple_id: key,
            character_name: None,
            create: None,
            wire: crate::net::wanted_wire(),
        });
    }

    let mut use_code = false;
    if l.open {
        for ev in kb.read().filter(|e| e.state.is_pressed()) {
            match &ev.logical_key {
                Key::Character(c) if !in_world => l.typed = clean(&format!("{}{c}", l.typed)),
                Key::Backspace => {
                    l.typed.pop();
                }
                Key::Enter => use_code = !in_world,
                Key::Escape => l.open = false,
                _ => {}
            }
        }
    } else {
        kb.clear();
    }
    for (i, what, mut bg) in &mut buttons {
        if !matches!(what, LinkBtn::Apple | LinkBtn::Field) {
            let want = if *i == Interaction::None { BTN } else { BTN_HOVER };
            if bg.0 != want {
                bg.0 = want;
            }
        }
        if !i.is_changed() || *i != Interaction::Pressed {
            continue;
        }
        match what {
            LinkBtn::Open => {
                l.open = true;
                l.note = None;
            }
            LinkBtn::Close => l.open = false,
            LinkBtn::GetCode => tx.send(ClientMsg::LinkCode),
            LinkBtn::UseCode => use_code = true,
            LinkBtn::Field => {
                #[cfg(target_arch = "wasm32")]
                if let Some(t) = web_sys::window()
                    .and_then(|w| w.prompt_with_message("Type the code from your other device:").ok().flatten())
                {
                    l.typed = clean(&t);
                }
            }
            LinkBtn::Apple => {
                #[cfg(target_arch = "wasm32")]
                if let Some((id, back)) = &l.apple {
                    web::sign_in(id, back);
                }
            }
        }
    }
    if use_code {
        if l.typed.len() == CODE_LEN {
            tx.send(ClientMsg::LinkRedeem { code: l.typed.clone() });
            l.note = Some((true, "Checking...".into()));
        } else {
            l.note = Some((false, format!("A code has {CODE_LEN} letters and digits.")));
        }
    }
    if l != session.link {
        #[cfg(target_arch = "wasm32")]
        if l.open && !session.link.open && l.apple.is_some() {
            web::prepare();
        }
        session.bypass_change_detection().link = l.clone();
    }

    // Minutes, not frames, redraw the code's countdown.
    let mut face = l;
    if let Some((_, left)) = face.code.as_mut() {
        *left = (*left / 60.0).ceil() * 60.0;
    }
    let want = face.open.then_some((face, in_world));
    if *drawn != want {
        for e in &roots {
            commands.entity(e).despawn_recursive();
        }
        if let Some((l, w)) = &want {
            spawn_panel(&mut commands, l, *w);
        }
        *drawn = want;
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    //! Sign in with Apple is Apple's own script; the page loads it
    //! (`antediluviaApplePrepare`) and runs it (`antediluviaAppleSignIn`),
    //! then hands the answer back through [`antediluvia_identity`].
    use std::sync::Mutex;
    use wasm_bindgen::prelude::*;

    static INBOX: Mutex<Vec<(String, String, String)>> = Mutex::new(Vec::new());

    /// The page's answer: a token and its nonce, or what went wrong.
    #[wasm_bindgen]
    pub fn antediluvia_identity(token: String, nonce: String, error: String) {
        INBOX.lock().unwrap().push((token, nonce, error));
    }

    pub fn drain() -> Vec<(String, String, String)> {
        std::mem::take(&mut *INBOX.lock().unwrap())
    }

    fn call(name: &str, args: &[&str]) {
        let Some(w) = web_sys::window() else { return };
        if let Ok(f) = js_sys::Reflect::get(&w, &JsValue::from_str(name)) {
            if let Ok(f) = f.dyn_into::<js_sys::Function>() {
                let a: js_sys::Array = args.iter().map(|s| JsValue::from_str(s)).collect();
                let _ = f.apply(&JsValue::NULL, &a);
            }
        }
    }

    pub fn prepare() {
        call("antediluviaApplePrepare", &[]);
    }

    pub fn sign_in(client_id: &str, redirect: &str) {
        call("antediluviaAppleSignIn", &[client_id, redirect]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_read_however_it_is_typed() {
        assert_eq!(clean(" abcd-ef23 "), "ABCDEF23");
        assert_eq!(clean("abcdefghijk"), "ABCDEFGH");
        assert_eq!(shown(""), "____-____");
        assert_eq!(shown("ABCDE"), "ABCD-E___");
    }

    #[test]
    fn the_panel_hears_the_server_and_passes_on_the_rest() {
        let mut s = Session::default();
        assert!(on_server_msg(ServerMsg::Pong, &mut s).is_some());
        assert!(!s.link.offered);
        on_server_msg(ServerMsg::SignInOptions { apple: None, redirect: String::new() }, &mut s);
        assert!(s.link.offered && s.link.apple.is_none());
        on_server_msg(ServerMsg::LinkCode { code: "ABCD-EFGH".into(), secs: 600 }, &mut s);
        assert_eq!(s.link.code, Some(("ABCD-EFGH".into(), 600.0)));
        // A key for this device: it logs in with it, and the builder closes.
        s.builder = Some(Default::default());
        on_server_msg(ServerMsg::Account { key: "web_0123abcd".into() }, &mut s);
        assert!(s.builder.is_none());
        assert_eq!(s.account_id, "web_0123abcd");
        assert_eq!(s.link.login.as_deref(), Some("web_0123abcd"));
    }
}
