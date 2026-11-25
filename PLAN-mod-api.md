# Android mod ABI / SDK expansion

The standing brief is `/home/rayan/terminals/task-mod-api.md`. Read it at the start of every run. The 1.21.11 parity stages are paused unless a merge or a workspace build is broken.

One line per finished slice in your own lane section only. Do not edit another lane's section.

## Status

- 2026-11-25: work started. ABI 4, SDK wire v1. No first-person hooks in any lane yet.

## Progress main

- No entries yet.

## Progress codex

- No entries yet.

## Progress net

- No entries yet.

## Progress qa

- 2026-11-25: merged master, lane-net and lane-codex into lane-qa. The plan conflict at the end of `PLAN-1.21.11-native.md` was resolved by keeping both lane-qa run 61 and main runs 108-114. Added `PLAN-mod-api.md` and its pointer in the native plan.
- 2026-11-25: pinned ABI 4 sizes/offsets in `crates/horizon-native-abi/tests/abi4_layout.rs` and the wire v1 calls, request bytes and version refusal in `crates/horizon-mod-sdk/tests/wire_v1.rs` (4 tests).
- 2026-11-25: added the MIT `mods/first-person-demo` with idle, swing, inspect and wave poses for the arm and held item, plus 4 host tests; the poses are published per `Call::Frame` today. Wiring them to the new hand/item hook is pending main's hook.
- 2026-11-25: `tools/mod_api_smoke.py` builds both mods for this machine and drives `hello-android` through ABI 4 and the demo through SDK wire v1; both load and answer. No phone or Android NDK used.
- 2026-11-25: no first-person hooks exist in master or lane-codex yet, so the demo cannot move the rendered arm and item until the hook lands. Next qa slice: add a narrow hook invocation test as soon as main lands it, then re-run the old ABI/wire smoke.

## Progress mods

- Do not refresh `.sdk/horizon` until main and codex mark the new hooks and the snapshot refresh here.

## SDK snapshot refresh steps

Written after the new hooks land on master and tests pass. The mods lane copies the new SDK crates into `horizon-mods-port/.sdk/horizon` only after that.

## Done when (P0)

- A prebuilt SDK mod can pose the first-person arm and held item every frame, visible in the Linux client.
- Render-pass order is documented, with hooks after the hand, after the world and before the HUD.
- Snapshot exposes swim, sleep, offhand, in-water, falling, sneak, sprint and attack-strength.
- A mod can read files from the active resource pack stack.
- ABI 4 / wire v1 mods still load.
- `docs/android-mods.md` and rustdocs describe the new version.
- The qa MIT demo mod builds as `.hnmod`, moves the arm and item through the new hooks, and its host tests pass.
