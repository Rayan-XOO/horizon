# План расширения Android mod ABI / SDK

Задание из `/home/rayan/terminals/task-mod-api.md`. Парность 7.2, 8.2, 9.x и TNT приостановлена: сначала этот план.

## Карта зон

- main: движок и ABI отрисовки. Хуки руки и предмета от первого лица, порядок render pass, слои сущностей и оверлей мира.
- codex: снимок состояния игрока, ресурсы и камера, версии ABI/SDK, документация.
- qa: тесты и пример мода MIT, починка сборок и конфликтов.
- net: сетевые хуки (ping, чат, буфер обмена, пакеты, список игроков).

## Совместимость

- ABI 4 / wire v1 обязаны грузиться на новой игре.
- Новые поля только в конец `#[repr(C)]` структур, сигнатуры не меняются.
- Новые возможности SDK идут через добавление вариантов в конец `Output` и функций в `render`, без изменения `wire::VERSION`.
- Публичные документы и коммиты без длинного тире.

## Прогресс master (main)

- 25.11.2026: слиты lane-net, lane-qa, lane-codex. Создан план, добавлена ссылка в PLAN-1.21.11-native.md.
- 25.11.2026: SDK 0.3 получил `render::hand_pose` и `render::item_pose` (Main/Off, семь значений). Игра применяет позы в `native_render_hand_pose` и к модели предмета, сумма по модам ограничена теми же пределами. Позы сбрасываются каждый кадр. Варианты добавлены в конец `Output`, wire v1 не тронут. Тесты SDK и хоста зелёные, `cargo check -p horizon-client --lib` проходит. Документация обновлена.
- 25.11.2026: добавлен `render::entity_outline` для SDK-модов, игровое значение проходит через `native_entity_outline`. Запросы сбрасываются каждый кадр. Документация обновлена.
- 25.11.2026: добавлен второй проход SDK `render::set_hand_post` (с параметрами, данными и очисткой). Он рисуется после руки в `native_hand_drawn`, до контуров и пост-эффектов; первый проход остался после мира. В `Input` добавлено поле в конец, старые моды v1 декодируют запрос без ошибок (проверено тестом). Тесты SDK и `cargo check -p horizon-client --lib` зелёные.

## Прогресс lane-codex (codex)

- Пока без записей.

## Прогресс lane-qa (qa)

- Пока без записей.

## Прогресс lane-net (net)

- (initial) Created this file in lane-net worktree; added pointer in `PLAN-1.21.11-native.md`. No code changes yet to mod ABI/network surfaces in this run beyond setup. 
- 2026-11-25 net: network ABI surfaces. SDK wire 2 (package 0.3, ABI 4 unchanged, wire-1 mods still load): `game::latency` (server-sampled ping, the tab/F3 number), `chat::tell` (line as the player; `/` runs a command, target = `/tell`), `chat::client`, `net::available`/`net::send` (Horizon mod messages to the server mods) and `net::send_raw` (plain plugin channel packet to any server). Server halves answer `tell` through broadcast/tell, keeping the `broadcast_message` hook; `net` lands on the `native_net_send_to_server`/`native_send_packet` paths. Lua/Rust docs updated in docs/android-mods.md (ru+en).
- 2026-11-25 net: tests: horizon-mod-sdk `wire_tests` 6/6 (host-side: no server refuses, mod_net gating, raw channel rules, latency snapshot, empty target); horizon-client-lib `chat_as_tests` 2/2 (disguised `chat_as` line reaches the guest as `<Bob> text`; an offline target gets nothing). Client check, clippy for the SDK, public tree green.
- 2026-11-25 net: `clipboard` on the SDK (`clipboard::get` reads what the game last copied, the Ctrl+V text; `clipboard::set` queues a copy through `SystemClipboard`), snapshot field and output added; SDK `wire_tests` 7/7 (new clipboard case). rustfmt on the touched client file.
- Пока без записей.

## Обновление снимка SDK для horizon-mods-port

Выполнить после того, как набор хуков слит в master и тесты зелёные:

1. Скопировать `crates/horizon-native-abi` и `crates/horizon-mod-sdk` в `horizon-mods-port/.sdk/horizon`.
2. Пересобрать пример мода и прогнать `tools/mod-smoke`.
3. Только после этого перепортировать `java-ports/punchy` с настоящими анимациями руки и предмета.

## Статус P0

- Хуки руки и предмета: сделаны в SDK и хосте, ожидают проверки в окне (зона qa/main).
- Порядок render pass: сделаны проходы после мира и после руки, порядок задокументирован.
- Снимок состояния: зона codex.
- Чтение resource pack: зона codex.
- ABI 4 / wire v1: совместимость сохранена.
- Документация: в работе.
