# Horizon Rust Edition — Layout Library

Open `index.html` or the standalone HTML. No external dependencies. For reliable local storage, use a static HTTP server if the browser restricts file URLs.

Settings → Раскладки управления (Расположение кнопок). The active layout can be selected in Settings as well. Includes Modern, Classic, PvP, empty templates; create, rename, duplicate, delete, import/export, drag, size, opacity, camera flag, hide/show and preview. Autosaves locally. Up to 40 profiles and 64 buttons per profile.

## Exchange format
- Single: `{ "format": "horizon-layout-v2", "name": "My layout", "layout": { "preset": "joystick", "aspect": "wide", "global": 100, "template": "modern", "items": [] } }`
- Library: `{ "format": "horizon-layout-library-v2", "profiles": [{ "name": "My layout", "layout": ... }] }`
- Legacy `horizon-web-mock-v1` accepted. Imports create new profiles; they do not overwrite existing profiles.
- Item fields: `id` (local UI identifier), `action` (logical action), `icon` (custom label), `x`, `y` (0–100 center percentages), `scale`, `size`, `alpha`, `hidden`, `camera`. Duplicate actions have separate identifiers. Unknown actions or malformed lists are rejected; numbers are clamped.

This is a browser UI format, **not** the native Horizon Rust `touch_layout.json`. Native application needs a schema adapter and Android bridge. No game execution in browser.

## Assets
`approved-atlas.png`: approved generated 24-button artwork. `controls/`: separate transparent sprites, plus D-pad/joystick composites and legacy function-key tiles. `touch-textures.png` and `.json`: uniform 256 px cell atlas of the 24 approved sprites. `skins/steve.png` retained from earlier version; provenance/license not independently verified. Other assets and layout unchanged. Unofficial project, no affiliation with Mojang/Microsoft.
