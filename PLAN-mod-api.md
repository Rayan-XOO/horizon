# PLAN-mod-api (Android mod ABI / SDK expansion)

Source of truth for the 25.11.2026 direction: `/home/rayan/terminals/task-mod-api.md`.
Parity work in `PLAN-1.21.11-native.md` is paused unless a merge or workspace build is broken.

Rules (from task-mod-api.md): work only in your worktree/zone, merge other 1.21.11 branches at run start, resolve conflicts, build clean. Small commits, human messages, no AI/assistant/model mentions, no Co-authored-by, no em/en dashes (use `-`). No pushing to `horizon-mods-port`, no installing builds on phones, no changes to Steam/backup/`папка-мамка`, no cracks.

## STATUS (echo)
- 2026-11-25: handed to lanes. P0 not started (per task-mod-api.md).

## Lane: net (`lane-net`, this worktree)
Focus when free (and not fixing broken protocol/LAN mid-run): network ABI surfaces for Android/native SDK mods: ping/latency, outgoing chat-send intercept, clipboard, custom payload packets, player list. Do not duplicate render/snapshot work of main/codex. Compatibility with ABI 4 required.

Progress log (append, short):
- (initial) Created this file in lane-net worktree; added pointer in `PLAN-1.21.11-native.md`. No code changes yet to mod ABI/network surfaces in this run beyond setup. 
- 2026-11-25 net: network ABI surfaces. SDK wire 2 (package 0.3, ABI 4 unchanged, wire-1 mods still load): `game::latency` (server-sampled ping, the tab/F3 number), `chat::tell` (line as the player; `/` runs a command, target = `/tell`), `chat::client`, `net::available`/`net::send` (Horizon mod messages to the server mods) and `net::send_raw` (plain plugin channel packet to any server). Server halves answer `tell` through broadcast/tell, keeping the `broadcast_message` hook; `net` lands on the `native_net_send_to_server`/`native_send_packet` paths. Lua/Rust docs updated in docs/android-mods.md (ru+en).
- 2026-11-25 net: tests: horizon-mod-sdk `wire_tests` 6/6 (host-side: no server refuses, mod_net gating, raw channel rules, latency snapshot, empty target); horizon-client-lib `chat_as_tests` 2/2 (disguised `chat_as` line reaches the guest as `<Bob> text`; an offline target gets nothing). Client check, clippy for the SDK, public tree green.
- 2026-11-25 net: `clipboard` on the SDK (`clipboard::get` reads what the game last copied, the Ctrl+V text; `clipboard::set` queues a copy through `SystemClipboard`), snapshot field and output added; SDK `wire_tests` 7/7 (new clipboard case). rustfmt on the touched client file.
