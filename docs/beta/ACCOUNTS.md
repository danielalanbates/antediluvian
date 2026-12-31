# Accounts and sign-in

How a character is reached, and how to switch Sign in with Apple on.

## The three ways in

| Way | Works today | How |
|---|---|---|
| Account key | Yes | The game makes one on first run (`web_...` in the browser's storage, `local-...` in the Mac app's support folder). It is the only credential the server knows. |
| Device code | Yes | Escape, "Play on another device" shows an 8-character code for ten minutes. On the other device: "I have a character" in the character creator. The other device then holds the same key. |
| Sign in with Apple (browser) | Needs the setup below | The server checks Apple's signed token and hands back the key linked to that Apple account. The Mac app joins through a device code. |

A code works once, one per account at a time. Five wrong guesses close the
connection. Codes live only in the server's memory.

## Turn on Sign in with Apple

The web client asks the server whether Apple sign-in is on, so nothing has to
be rebuilt. It needs a paid Apple Developer Program membership.

1. In the developer account, make an App ID with Sign in with Apple enabled.
2. Make a Services ID, enable Sign in with Apple on it and pick that App ID as
   its primary. Domain: `batesai.org`. Return URL: `https://batesai.org/play/`.
3. On the game server, add the Services ID to the service's environment and
   restart it:

   ```
   ANTEDILUVIA_APPLE_CLIENT_ID=<the Services ID>
   ```

   `ANTEDILUVIA_APPLE_REDIRECT` changes the return URL (default
   `https://batesai.org/play/`).
4. The server log prints `Sign in with Apple: on for ...`, then how many of
   Apple's keys it has. The server fetches those keys itself, with `curl`,
   from `appleid.apple.com`, every six hours.

No private key or client secret is involved: the browser flow returns a signed
identity token and the server checks the signature, issuer, audience, nonce
and age. Nothing from Apple is stored but a hash of the account's subject id.

## Code

| Part | File |
|---|---|
| Codes, token check, key fetch | `crates/server/src/accounts.rs` |
| Links table | `crates/server/src/db.rs` (`links`) |
| Messages | `LinkCode`, `LinkRedeem`, `SignIn`, `SignInOptions`, `Account`, `LinkNote` in `crates/protocol/src/lib.rs` |
| The panel | `crates/client-bevy/src/link.rs` |
| Apple's script | `antediluviaApplePrepare`, `antediluviaAppleSignIn` in `web/index.html` |

Not tested against Apple itself: there is no Services ID. The token check is
tested with a key pair made for the purpose.

`archive/apple-sign-in/` holds an older native helper for the Mac app. It would
need a provisioning profile; the device code does the same job without one.
