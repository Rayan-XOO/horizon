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
