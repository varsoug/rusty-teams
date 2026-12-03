# Personal Teams Free (#169) — handoff for the next agent

Branch: `personal-rework` in `D:\Coding Projects\Rusty Teams` (fork: `varsoug/rusty-teams`).
Base: upstream `danieldaeschle/rusty-teams` `main` at `61e92166` + squashed PR #171 and local fixes.
Latest commit at handoff: `b3822f10`. Working tree clean. All changes pushed to the fork.

## Read these first

1. `AGENTS.md`, `GUARDRAILS.md`, `CONTRIBUTING.md` in the repo root — the project rules win.
2. `docs/decisions/0025-personal-teams-path.md` (upstream, merged #170: refuse personal accounts on the work path) and `docs/decisions/0027-teams-free-path.md` (this branch, proposed: personal path).
3. `docs/research/personal-avatars-findings.md` — **full investigation log**: avatar endpoint capture, every workaround tried and rejected, presence probes, trouter CDP facts, and a concrete 5-step implementation plan for personal realtime. This file is the primary handoff artifact.
4. `docs/research/internal-endpoints.md` — sanitized endpoint table (proven personal hosts, avatar and presence rows).
5. Session-dir CDP scripts (`cdp_*.py`) were used in `C:/Users/Oleg/.kimi-code/sessions/.../session_02b77786-e1f4-4898-9a68-fef76bed71c4/`; they are not in the repo. Recreate them from the findings doc if needed. Enable the debug port with `TEAMS_WEBVIEW_CDP_PORT=9223` (dev env flag added in `crates/webview/src/lib.rs`).

## What works (live-verified on Windows 11, personal MSA)

- Fresh cold start on Windows: email prompt + consumer realm lookup; `UnsupportedAccount` from the realtime loop now triggers `SwitchToPersonal` and relaunch. WebView2 opens `teams.live.com` in its own `WebView2-personal` profile.
- Personal CSA sync: chat list, message history, read state (`isRead` flag) and incoming/outgoing plain messages. User confirmed sending and receiving work.
- People search by email (from PR #171) and personal outbox send path.
- No `Read-only mode` wording in personal mode for actions not implemented yet (reactions/delete/edit/forward show `Not available in personal Teams yet`).

## Known blockers / unfinished

| Item | Status | Where to continue |
|---|---|---|
| Avatar dots | Fetch+cache works (17 JPEGs from `profilepicturev2`, preloaded into Directory, `Ready` at render), but the UI still draws initials. Demo avatars draw fine via the same `photo_disc`; JPEG→PNG conversion did not help. | `docs/research/personal-avatars-findings.md` → "What did NOT work". Next idea: make `RenderImage` come from `window.use_asset::<ImgResourceLoader>` instead of the hand-built `RenderImage`; requires visual verification on desktop 2. |
| Presence dots | HTTP endpoints 401/404; web client uses Trouter. Live CDP facts captured; personal realtime not implemented. | Same findings doc → "Proposed personal realtime implementation (not started)". Five concrete steps listed. |
| Reply/edit/delete/react on personal | Refused as Unsupported as designed — no live capture yet. | `crates/chatsvc/src/personal/protocol.rs` `is_researched`; capture the POST body via CDP on teams.live.com first. |
| Upstream merge | #169 still lacks `status: accepted`; PR #171 still draft. Feature PRs are gated. | Comment already left on PR #171 with rebase/fixes; coordinate with d0dg3r before upstream PRs. |

## Environment / operational notes

- Rust 1.100.1 in PATH; cargo, gh CLI available and logged in as `varsoug`.
- Build: `cargo build -p app --bin teams`; tests: `cargo test -p app --bin teams <filter>`, `-p app-state --lib`, `-p teams-core --lib`, `-p chatsvc --lib personal`, `-p browser --lib`, `-p session --lib`.
- `cargo check --workspace` green on Windows. Full `app` test suite has flaky `layout_guard` failures under parallel load on this machine (green in isolation) — not caused by this branch.
- The user asked: **launch Rusty Teams only on desktop 2 and do not switch desktops / pull them away from their work**. Respect this. Do not rely on `Graphics.CopyFromScreen` from the inspecting desktop; both windows were invisible there.
- Live personal account is the user's own MSA; no real account data in code/tests/logs. CDP scripts log only key names, status codes and lengths. Never write tokens, chat text or ids into the repo.
- `docs/research/*` is gitignored; use `git add -f` for research docs.

## Suggested next step

Implement personal realtime from the 5-step plan in `personal-avatars-findings.md`, starting with the JS string-replacement mode in `crates/chatsvc/src/realtime/runner.rs` (registrar URL, `X-Skypetoken`, `SkypeSpacesWeb`, `App::Personal`, in-page authz). Verify with CDP on an actively navigated personal tab (park-on-idle produces false negatives) that `unifiedPresenceService` callbacks arrive, then map them into `Directory::set_presence`. Keep the work path untouched; run `cargo check --workspace` and both test suites before pushing.
