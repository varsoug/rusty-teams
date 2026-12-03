# Personal Teams Free avatars — live Windows findings (#169, 2026-12-03)

Status: **avatar bytes are fetched and cached correctly; the dots still show initials in the UI. Blocked.**

This file records *what was tried and what was observed* so the work is not repeated. No account data is included.

## Working pipeline (verified)

1. **Capture** — the web client on `teams.live.com/v2/` loads avatars as plain `<img>` requests. Live CDP on the app's own WebView2 page found:

   - `GET https://teams.live.com/api/mt/beta/users/{mri}/profilepicturev2?displayname={name}` → `image/jpeg`, 200 (1850 bytes) or 404 JSON when no photo. Query keys seen: `displayname` (required; any non-empty string), `size`, `ts`, `imageUri` (optional). A bare URL without `displayname` returns 404.
   - `GET https://teams.live.com/api/groups/v1/threads/{thread}/profilepicturev2` → `image/jpeg`, 200, cookies only. Documented, not wired.

2. **Fetch** — `crates/chatsvc/src/personal/avatars.rs` runs a tiny page script through `Session::run_page_script(App::Personal, …)` with `credentials: 'include'`, base64-encodes the bytes in the page and returns them to Rust. No tokens leave the page. `run_page_script` wraps the supplied body in its own async IIFE, so the body must be bare `try { … }` statements — an extra IIFE returns a function and decodes as `None`.

3. **Cache** — `app_state::request_avatars` has a personal branch (no Graph engine) that fetches the JPEG and writes it to the existing `avatars` table. 404 leaves the row absent so a later sync can retry. `Store::all_avatars()` plus `AppState::new` preload all rows into `Directory` before the first frame — personal mode has no engine-driven directory pass.

4. **Verified by tests/logs** — 17 avatars cached (valid JPEG, `FFD8FFE0`, 64×64); `avatars preloaded: 17`; every `face_circle` call receives `AvatarState::Ready`; `square_texture` and `AvatarPhoto::texture()` decode a captured JPEG into pixels at sizes 20/36/56/64; `window.paint_image` returns no error.

## What did NOT work (do not repeat without a new hypothesis)

| Attempt | Result |
|---|---|
| Original canvas + `window.paint_image` | initials remain |
| Replace with `img(ImageSource::Render(texture.image))` (the pattern used by call views / bot tiles) | initials remain |
| `window.refresh()` after `schedule_texture` | initials remain |
| Remove `rounded` / `object_fit` from `img` variant | initials remain |
| Convert JPEG → PNG in `app_state` before caching (17 rows became `image/png`) | initials remain |
| Hunting for a key mismatch | no mismatch: all faces logged `… = ready` |
| Hunting for a decode failure | no failure: captured JPEG builds textures at all UI sizes |
| Hunting for `paint_image` errors | none returned |

Demo mode (`--demo`) draws its avatars correctly. It uses the same `avatar_state_from` → `AvatarState::Ready` → `photo_disc` path with a synthetic PNG (48×48). JPEG vs PNG was ruled out by the conversion attempt above.

The remaining difference is environmental: on this Windows machine the RGBA `RenderImage` built by `AvatarPhoto` does not become visible, while images loaded through `gpui_kit`'s resource loader do. This is where to dig next — e.g. render the cached bytes through `ImageSource::Render` with an image from `window.use_asset::<ImgResourceLoader>` instead of the hand-built `RenderImage`, or instrument the `vendor/gpui-base` GPU upload path. Visual verification requires the desktop session; screenshots were attempted with `Graphics.CopyFromScreen` via PowerShell, but both app windows live on desktop 2 and were not capturable from the inspecting desktop.

## Related blocker: presence dots

Probed through the same personal page-fetch after sign-in:

| Endpoint | Result |
|---|---|
| `GET /ups/global/v1/presence/getpresence/` | 401 (`substatuscode`) |
| `GET /api/mt/beta/users/me/presence` | 404 |
| `GET /api/csa/api/v3/teams/users/me/presence` | 404 |

The web client carries presence over its realtime (trouter) channel. Presence dots in personal mode are blocked on stage 5 of #169; HTTP probing is a dead end.

External cross-check (2026-12-03): public write-ups confirm Trouter is socket.io-framed and carries auth/presence chatter; chat content travels over a separate lazily-opened hub. CDP Network capture on `teams.live.com/v2/` (with the tab actively navigated, not parked on robots.txt) saw:

- `wss://go.trouter.teams.microsoft.com/v4/c?tc=…&ua=SkypeSpaces…` (plus `wss://augloop.office.com/`).
- Frames are socket.io packets `5:n::{…}` with plain JSON (no gzip in this capture): `trouter.connected` carries `id`, `ccid`, and a regional `url` like `https://pub-ent-euno-09-f.trouter.teams.microsoft.com:8443/v4/f/{id}/`; `trouter.message_loss` is routine housekeeping. No presence event was observed at idle.

Earlier "zero WebSocket constructors" was an artefact: the tab had parked itself on `robots.txt` after idle. Next step: keep the tab awake while subscribing to presence via the Trouter control channel, then decode frames from the regional `/v4/f/...` endpoint. No protocol facts invented.

## Reusable research tools

CDP scripts were used in the session directory (`cdp_probe.py`, `cdp_avatar_meta.py`, `cdp_avatar_probe2-5.py`, `cdp_network_presence.py`, `cdp_csa_keys.py`). They attach to `http://127.0.0.1:9223/json/list`; enable the port with `TEAMS_WEBVIEW_CDP_PORT=9223` (development-only env flag in `crates/webview/src/lib.rs`). They log only key names / status codes, never tokens or response bodies.


## Trouter deep-dive (2026-12-03, continued)

Live CDP on an actively navigated `teams.live.com/v2/` tab (park-on-idle must be prevented by periodic `Runtime.evaluate`):

- WS created: `wss://go.trouter.teams.microsoft.com/v4/c?tc=...&ua=SkypeSpaces...` and `wss://augloop.office.com/`.
- Inbound socket.io frames are plain JSON `5:n::{...}` (not gzip in this capture): `trouter.connected` (fields `id`, `ccid`, `url`, `surl`, `curlb`, `healthUrl`; `url` looks like `https://pub-ent-euno-09-f.trouter.teams.microsoft.com:8443/v4/f/{id}/`), `trouter.message_loss`. No presence event at idle.
- Outbound frames: `5:::{"name":"user.authenticate","args":[{"headers":{"X-Skypetoken":"…"}}]}`, `trouter.processed_message_loss`, `ping`.
- HTTP: `POST https://teams.microsoft.com/registrar/prod/v2/registrations` with `X-Skypetoken` and `X-MS-Migration` headers (the work client uses `teams.cloud.microsoft/registrar/prod/V2/registrations` with Bearer).

Our work `crates/chatsvc/assets/trouter.js` already parses `unifiedPresenceService` bodies (`body.presence[]` with `mri`, `presence.availability`, `presence.activity`, `calendarData.isOutOfOffice`) and forwards `{channel:'presence', entries}`. A personal variant would need: registrar URL + X-Skypetoken auth, `SkypeSpacesWeb` registration and presence callback wiring on the personal path. Presence dots remain blocked until that variant exists; HTTP probing is exhausted.


## Proposed personal realtime implementation (not started)

The work realtime stack is coupled to work auth; a personal variant needs these changes, in this order:

1. `crates/chatsvc/src/realtime/runner.rs`: `PageScript::new` currently parameterises only names and two booleans. Add a `personal` mode that replaces the four hardcoded auth/registrar strings in `assets/trouter.js`: registrar → `https://teams.microsoft.com/registrar/prod/v2/registrations`, `Authorization: 'Bearer ' + state.token` → `X-Skypetoken: state.token` (3 sites: registrar POST, `user.authenticate`, DELETE), and registration → `CALLING_REGISTRATION` (`SkypeSpacesWeb`, matching captured `ua=SkypeSpaces`).
2. `runner.rs` `Runner::ensure`: branch on personal — call `Session::run_page_script(App::Personal, <personal ensure body>, args)` instead of `run_with_token(App::Teams, &ic3_scope(), …)`. The SkypeToken must be acquired **inside the page** by reusing the authz sequence from `assets/personal_cookie_fetch.js` (MSAL bearer → POST `/api/auth/v2.0/authz/consumer` → cache `skypeToken.skypetoken`); it must never be returned to Rust (ADR 0027).
3. `realtime/mod.rs`: `Realtime::start_with` must not call a token acquisition for personal; `host::resolve` should use the captured `go.trouter.teams.microsoft.com` default (already the default host).
4. `app-state/src/personal_sync.rs`: after `PersonalSession` event, start a `Realtime` with a personal config on its own instance names, feed `RealtimeEvent::Presence` into `Directory::set_presence` and emit an `AppEvent::Directory`, using the same mapping as `AppState::sync_presence` but without an Engine.
5. Verify with live CDP: after `trouter.connected` + registrar POST, the regional `/v4/f/{id}/` channel should deliver `unifiedPresenceService` callbacks; the existing work `trouter.js` already maps those to `{channel:'presence', entries}` with `mri`/`availability`/`activity`/`isOutOfOffice`.

Do not start (1)-(4) without a live account available for verification; the work path must keep using the untouched code.
