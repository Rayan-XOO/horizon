# Notices

## Create

This mod is a Rust rewrite of [Create](https://github.com/Creators-of-Create/Create) for Horizon, by
leanwrldd. It is not made or endorsed by the Create Team.

Create is by the Create Team / the Creators of Create. Its licence is in two parts:

- **Code: MIT.** Create's gameplay rules are ported from its MIT-licensed source. This mod's code is MIT as well,
  under `LICENSE` beside this file, which keeps Create's copyright line.
- **Assets: All Rights Reserved.** Create's own assets are the files under `src/main/resources/assets/` in Create's
  repository: models, textures, sounds, block states and language text. This package doesn't carry them. The
  launcher layers them from the player's own copy of Create's jar (`create-1.21.1-6.0.10.jar`, fetched from
  Modrinth by its exact hash), as `[[jar]]` in `horizon-mod.toml` asks.
- **What the package still has under `assets/create/`** is only what the port must change for Horizon, and none of
  Create's text: the content build drops every file the jar has unchanged and every language entry whose text is the
  jar's (`tools/build_content.py`, `prune_jar_copies`). Create's words (names, the goggles' overlay, Ponder's titles and
  captions) are read from the jar's language file by key at run time.
  - The block states the port refits (fewer state properties than Create's, for Horizon's block declarations). They
    are edited from Create's files, so they are Copyright (c) The Create Team / The Creators of Create, All Rights
    Reserved; don't copy or redistribute them separately from this mod.
  - The Water Wheels' wood models name Create's model as their parent and only vanilla's wood sprites.
  - Ponder's scenes (`assets/create/ponder/`): the steps of Create's scenes (its MIT code) with language keys for the text,
    and each scene's blocks converted from Create's scene file. The blocks are Copyright (c) The Create Team / The
    Creators of Create, All Rights Reserved.

Create's data files (recipes, loot tables, tags) are under its MIT code licence.

## Ponder

Ponder's interface sheets (`assets/create/textures/gui/ponder/logo.png` and `widgets.png`) come from
[Ponder](https://github.com/Creators-of-Create/Ponder) 1.0.82, which is under the MIT licence:

Copyright (c) 2022 The Create Team

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Libraries

- [Horizon](https://gitlab.com/horizon-rust/horizon)'s mod SDK (`horizon-mod-api`): LGPL-3.0-or-later. It isn't in this
  package. The launcher fetches the SDK for the pinned game build and compiles the mod against it.
- [flate2](https://github.com/rust-lang/flate2-rs) 1.1.10: MIT OR Apache-2.0.
- [zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) 0.6.8: Zlib.
- [crc32fast](https://github.com/srijs/rust-crc32fast) 1.5.2: MIT OR Apache-2.0.
- [cfg-if](https://github.com/rust-lang/cfg-if) 1.0.5: MIT OR Apache-2.0.

Minecraft is a trademark of Mojang Synergies AB. This mod contains no Minecraft, Mojang or Microsoft code or assets.
Horizon players use their own copy of the game.

## Oracle (not shipped)

`oracle/` holds the parity harness for Create 6.0.10: `run.py`, a NeoForge probe under `oracle/probe`, its checked
results under `oracle/results`, and the scenarios. It is a development tool and is not in the package. The Create JAR
is downloaded outside the repository and is never committed. `inventory.json`, `stress.tsv` and `scenarios.tsv` are
numbers and ids observed from Create; they contain no Create assets.
