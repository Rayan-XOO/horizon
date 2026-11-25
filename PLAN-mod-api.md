# План расширения Android mod ABI / SDK

Задание из `/home/rayan/terminals/task-mod-api.md`. Парность 7.2, 8.2, 9.x и TNT приостановлена: сначала этот план.

The standing brief is `/home/rayan/terminals/task-mod-api.md`. Read it at the start of every run. One line per finished slice in your own lane section only.

## Карта зон

- main: движок и ABI отрисовки. Хуки руки и предмета от первого лица, порядок render pass, слои сущностей и оверлей мира.
- codex: снимок состояния игрока, ресурсы и камера, версии ABI/SDK, документация.
- qa: тесты и пример мода MIT, починка сборок и конфликтов.
- net: сетевые хуки (ping, чат, буфер обмена, пакеты, список игроков).

## Совместимость

- ABI 4 / wire v1 обязаны грузиться на новой игре.
- Новые поля только в конец `#[repr(C)]` структур, сигнатуры не меняются.
- Новые возможности SDK идут через добавление вариантов в конец `Output`, полей в конец структур и функций в `render`. wire 1 не меняется, старые сообщения декодируются как раньше.
- Публичные документы и коммиты без длинного тире.

## Прогресс master (main)

- 25.11.2026: слиты lane-net, lane-qa, lane-codex. Создан план, добавлена ссылка в PLAN-1.21.11-native.md.
- 25.11.2026: SDK 0.3 получил `render::hand_pose` и `render::item_pose` (Main/Off, семь значений). Игра применяет позы в `native_render_hand_pose` и к модели предмета, сумма по модам ограничена теми же пределами. Позы сбрасываются каждый кадр. Варианты добавлены в конец `Output`, wire v1 не тронут. Тесты SDK и хоста зелёные, `cargo check -p horizon-client --lib` проходит. Документация обновлена.
- 25.11.2026: добавлен `render::entity_outline` для SDK-модов, игровое значение проходит через `native_entity_outline`. Запросы сбрасываются каждый кадр. Документация обновлена.
- 25.11.2026: проверки после правок: `cargo check --workspace` зелёный, clippy затронутых crate и file-size проходят. Общерепозиторные rustfmt/clippy падают на существующих файлах, launcher-тесты требуют fontconfig в окружении.
- 25.11.2026: добавлен второй проход SDK `render::set_hand_post` (с параметрами, данными и очисткой). Он рисуется после руки в `native_hand_drawn`, до контуров и пост-эффектов; первый проход остался после мира. В `Input` добавлено поле в конец, старые моды v1 декодируют запрос без ошибок (проверено тестом). Тесты SDK и `cargo check -p horizon-client --lib` зелёные.
- 25.11.2026: слияние lane-net: сохранены обе части плана, оба набора тестов SDK в одном модуле и оба описания API в документации. Новые `Output` сетевых хуков перенесены в конец перечисления, старые номера вариантов снова проходят тест совместимости. Проверено: 11 тестов SDK и `cargo check -p horizon-client --lib`.
- 25.11.2026: после слияний lane-qa и lane-codex тест старых байт запроса заменён на проверку нужного направления: мод wire 1 читает `Input` с добавленным полем. Прогнаны тесты SDK (11 + 3 + ABI 4), `tools/mod_api_smoke.py` грузит оба мода.

## Прогресс lane-codex (codex)

- Пока без записей.

## Прогресс lane-qa (qa)

- 25.11.2026: слиты master, lane-net и lane-codex. Конфликт в `PLAN-1.21.11-native.md` разрешён сохранением обеих ссылок на этот план.
- 25.11.2026: зафиксированы размеры/смещения ABI 4 в `crates/horizon-native-abi/tests/abi4_layout.rs` и вызовы wire v1, байты запроса и отказ чужой версии в `crates/horizon-mod-sdk/tests/wire_v1.rs` (4 теста).
- 25.11.2026: добавлен MIT мод `mods/first-person-demo` с позами idle, swing, inspect и wave для руки и предмета, плюс 4 хостовых теста. Позы пока публикуются через `Call::Frame`.
- 25.11.2026: `tools/mod_api_smoke.py` собирает оба мода на этой машине и прогоняет `hello-android` через ABI 4, а демо через SDK wire v1; оба грузятся и отвечают. Телефон и Android NDK не использовались.
- 25.11.2026: после появления хуков в master слит их коммит. Добавлены узкие хостовые тесты `render::hand_pose` и `render::item_pose` в `wire_v1.rs`, демо публикует позы руки и предмета через новые хуки, smoke проверяет их в собранной библиотеке.
- 25.11.2026: исправлены два красных теста из слияния с main: `add_pose` складывает позы с насыщением по границам и умножает scale, а порядок `use` в `native_hooks.rs` совпадает с выводом генератора.
- 25.11.2026: слияние master/lane-net/lane-codex: конфликт в `wire_v1.rs` решён сохранением обоих наборов тестов. Тест точных байт `Sync` заменён проверкой неизменного префикса: в `Input` добавлены новые поля, старый формат теперь проверяет структуру `V1Input`. Тесты SDK (11 + 6), ABI 4 и `cargo check -p horizon-client --lib` зелёные.
- 25.11.2026: хостовые тесты wire v1 на проход после руки, контур сущности и сетевые хуки: запрос публикует исходник, параметры и данные, повтор не шлёт неизмененное, очистка шлёт `clear`, старый мод видит новые `Output`. 9 тестов `wire_v1` и smoke ABI 4/wire v1 зелёные.
- 25.11.2026: демо получило `horizon-native.json`; smoke теперь упаковывает его хостовую библиотеку в `.hnmod` и проверяет бандл через `cargo horizon-mod check`. Это только проверка формата на хосте, не сборка под телефон. 4 теста демо зелёные.

## Прогресс lane-net (net)

- 2026-11-25 net: network ABI surfaces. SDK 0.3 (wire 1 in the C call, ABI 4 unchanged, wire-1 mods still load): `game::latency` (server-sampled ping, the tab/F3 number), `chat::tell` (line as the player; `/` runs a command, target = `/tell`), `chat::client`, `net::available`/`net::send` (Horizon mod messages to the server mods) and `net::send_raw` (plain plugin channel packet to any server). Server halves answer `tell` through broadcast/tell, keeping the `broadcast_message` hook; `net` lands on the `native_net_send_to_server`/`native_send_packet` paths. Lua/Rust docs updated in docs/android-mods.md (ru+en).
- 2026-11-25 net: tests: horizon-mod-sdk `wire_tests` (host-side: no server refuses, mod_net gating, raw channel rules, latency snapshot, empty target); horizon-client-lib `chat_as_tests` 2/2 (disguised `chat_as` line reaches the guest as `<Bob> text`; an offline target gets nothing). Client check, clippy for the SDK, public tree green.
- 2026-11-25 net: `clipboard` on the SDK (`clipboard::get` reads what the game last copied, the Ctrl+V text; `clipboard::set` queues a copy through `SystemClipboard`), snapshot field and output added; SDK `wire_tests` 8/8 (new clipboard case) once the master outputs were put back after `Carry`.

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
- ABI 4 / wire v1: совместимость сохранена; сетевые варианты `Output` добавлены в конец, после `Carry`.
- Документация: `docs/android-mods.md` (ru+en) описывает сетевые поверхности.

## Done when (P0)

- A prebuilt SDK mod can pose the first-person arm and held item every frame, visible in the Linux client.
- Render-pass order is documented, with hooks after the hand, after the world and before the HUD.
- Snapshot exposes swim, sleep, offhand, in-water, falling, sneak, sprint and attack-strength.
- A mod can read files from the active resource pack stack.
- ABI 4 / wire v1 mods still load.
- `docs/android-mods.md` and rustdocs describe the new version.
- The qa MIT demo mod builds as `.hnmod`, moves the arm and item through the new hooks, and its host tests pass.
