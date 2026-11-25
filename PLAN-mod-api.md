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
- 25.11.2026: SDK 0.3 получил `render::block_highlight` и `render::light_marker`: контур блока идёт через тот же путь, что и `NativeBlockRim`, числа света через тексты F3. Запросы сбрасываются каждый кадр, на мод 64 контура и 64 числа, ширина и значения света ограничены. Варианты добавлены в конец `Output`, wire v1 не тронут. Тест SDK на границы значений, `cargo check -p horizon-client --lib` зелёные. Документация обновлена.
- 25.11.2026: SDK 0.3 получил `render::name_tag` и `render::particle`: имя сущности проходит через `native_render_name_tag`, частицы через `native_add_particle` с обычными клиентскими ограничениями. Текст до 256 символов, имя частицы `namespace:path` до 128 байт, до 32 частиц на мод за кадр. Варианты добавлены в конец `Output`, wire v1 не тронут. Тест SDK на границы и roundtrip, `cargo check -p horizon-client --lib` зелёный. Документация обновлена.
- 25.11.2026: добавлен `render::entity_scale`: размер модели сущности меняется только в `base_transform_at` через `sdk_visuals`, без правки размеров и серверного состояния. Множитель 0.01..100, `None` возвращает ванильный размер, нечисловые значения игнорируются. Вариант добавлен в конец `Output`, wire v1 не тронут. Тест на transform в `horizon-client-lib` и тест SDK зелёные. Документация обновлена.

## Прогресс lane-codex (codex)

- 25.11.2026: ABI 5 и SDK 0.4 (wire v2) публикуют снимок движений, поз, второй руки, силы атаки и удерживаемого ввода. Время после отдыха берётся из статистики сервера.
  Загрузчик подбирает формат для готовых модов wire v1. Поля ABI 4 сохранили смещения.
  Проверено: cargo check --workspace, тесты SDK/ABI и загрузка готовых библиотек ABI 4 / wire v1 на Linux. Версии и семантика описаны в RU/EN и rustdocs.

- 25.11.2026: SDK читает и перечисляет ресурсы по `namespace:path` из активного оверлея паков, включая `assets/` модов.
  `resources::version()` меняется при загрузке ресурсов. Хостовый тест читает файл анимации через wire v2.
  Шаги обновления снимка SDK ниже применяются после слияния этого набора в master и проверок там.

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
- 25.11.2026: слияние lane-net: сохранены Network/Clipboard Input и Output в первом порядке, хостовые тесты обеих веток собраны в одном модуле, дубли вариантов Output убраны. 12 тестов SDK зелёные.
- 25.11.2026: слияние lane-codex: восстановлены варианты Output для `chat.tell`, `net.send`, `net.send_raw` и `clipboard.set`, потерянные при автослиянии; хостовые тесты codex и net остались вместе. 12 тестов SDK зелёные.
- 25.11.2026: в `wire_v1.rs` проверен проход `block_highlight` и `light_marker` через вызов wire v1: мод публикует оба оверлея, игра получает их как Output. 10 тестов wire v1 зелёные.
- 25.11.2026: слиты новые хуки master (name tag, частицы) и codex (состояние игрока, клавиши, resource pack); конфликт в `wire_v1.rs` решён сохранением тестов оверлеев и состояния с ресурсами. 13 тестов wire v1 и 12 тестов SDK зелёные.
- 25.11.2026: хостовой тест wire v1 на `name_tag` и `particle`: табличка и частица доходят как Output, частица без пространства имён отклоняется. Старые ABI 4 / wire v1 моды по-прежнему грузятся и отвечают (smoke). 13 тестов wire v1 зелёные.

## Прогресс lane-net (net)

Фокус: сетевые хуки (ping/latency, перехват исходящего чата, буфер обмена, свои пакеты, список игроков), без повтора работы main/codex.

- 25.11.2026: создан файл плана в этой ветке и ссылка в PLAN-1.21.11-native.md.
- 2026-11-25 net: сетевые возможности SDK при ABI 4 и wire 1 (старые моды грузятся): `game::latency` (пинг с сервера, число из таб-листа и F3, `None` до замера), `chat::tell` (строка от игрока: `/` выполняет команду, адресат шлёт строку только ему), `chat::client` (только себе), `net::available`/`net::send` (сообщения серверным модам Horizon), `net::send_raw` (пакет по своему каналу на любом сервере). Серверная половина отвечает на `tell` через broadcast/tell, пакеты идут через `native_net_send_to_server`/`native_send_packet`. Документация обновлена на русском и английском.
- 2026-11-25 net: хостовые тесты SDK `wire_tests` 6/6 (отказ без сервера, проверка mod_net, правила сырого канала, снимок пинга, пустой адресат); `chat_as_tests` 2/2 (строка `chat_as` доходит до гостя как `<Bob> text`, офлайн-адресат не получает ничего). Проверки клиента, clippy SDK и public tree зелёные.
- 2026-11-25 net: `clipboard::get` читает последнее скопированное игрой (Ctrl+V), `clipboard::set` ставит копию через `SystemClipboard`; поле снимка и Output добавлены в конец. Тесты SDK 7/7.

## Обновление снимка SDK для horizon-mods-port

Выполнить после того, как набор хуков слит в master и тесты зелёные:

1. Скопировать `crates/horizon-native-abi` и `crates/horizon-mod-sdk` в `horizon-mods-port/.sdk/horizon`.
2. Пересобрать пример мода и прогнать `tools/mod-smoke`.
3. Только после этого перепортировать `java-ports/punchy` с настоящими анимациями руки и предмета.

## Статус P0

- Хуки руки и предмета: сделаны в SDK и хосте, ожидают проверки в окне (зона qa/main).
- Порядок render pass: сделаны проходы после мира и после руки, порядок задокументирован.
- Оверлей мира: контур блока и числа света работают через SDK, с лимитом на мод и сбросом каждый кадр.
- Имя сущности и частицы: хуки в SDK и хосте, частицы идут через клиентские ограничения.
- Размер модели: render-only множитель через `sdk_visuals`, размеры и столкновения не меняются.
- Снимок состояния: зона codex.
- Чтение resource pack: зона codex.
- ABI 4 / wire v1: совместимость сохранена.
- Документация: обновлена в `docs/android-mods.md`.

## Done when (P0)

- A prebuilt SDK mod can pose the first-person arm and held item every frame, visible in the Linux client.
- Render-pass order is documented, with hooks after the hand, after the world and before the HUD.
- A mod can outline one block and show its light numbers for a frame, within a per-mod cap.
- A mod can override one entity's name tag and spawn its own particle for a frame.
- A mod can scale one entity's drawn model without changing its hitbox.
- Snapshot exposes swim, sleep, offhand, in-water, falling, sneak, sprint and attack-strength.
- A mod can read files from the active resource pack stack.
- ABI 4 / wire v1 mods still load.
- `docs/android-mods.md` and rustdocs describe the new version.
- The qa MIT demo mod builds as `.hnmod`, moves the arm and item through the new hooks, and its host tests pass.
