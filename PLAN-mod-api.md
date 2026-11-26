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
- SDK 0.4 выбирает wire v2 через `horizon_sdk_wire_version`. Для готовых библиотек wire v1 хост сохраняет исходную схему запроса и номера вариантов ответа. Новые варианты добавляются в конец `Output`.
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
- 25.11.2026: слиты новые коммиты lane-codex и lane-qa, конфликт в `Output` решён сохранением всех добавленных вариантов в конце перечисления. Тесты SDK (14 + 14) и smoke зелёные.
- 25.11.2026: добавлен `render::entity_tint`: цвет тела и слоёв модели одной сущности задаётся через `sdk_visuals` как `0xAARRGGBB`, `None` возвращает ванильные цвета. Вариант добавлен в конец `Output`, wire v1 и v2 совместимы. Тесты SDK, wire v1 и transform/color в `horizon-client-lib` зелёные. Документация обновлена.
- 25.11.2026: добавлен `render::hand_visible(hand, bool)`: SDK-мод может убрать руку, пустую кисть, предмет и карту на кадр и вернуть их ванильный вид. Хост скрывает руку через отмену в `native_render_hand`, флаги сбрасываются каждый кадр, активный мод с `false` имеет приоритет. Вариант добавлен в конец `Output`, wire v1 не тронут. Тесты SDK и хоста зелёные, документация обновлена.

- 25.11.2026: слиты lane-net, lane-qa и lane-codex (уже актуальны), `cargo check --workspace` зелёный.
- 25.11.2026: SDK 0.4 получил `render::arm_pose(hand, pose)`: отдельная поза пустой руки и рук под картой поверх позы руки, предмет не двигается. Хост хранит позу на кадр и применяет её в `pose_view` после позы руки. Вариант добавлен в конец `Output`, wire v1 не тронут.
- 25.11.2026: тест wire v1 проверяет позу руки в ответе, тест `pose_view` проверяет порядок сложения. RU/EN документация обновлена.
- 25.11.2026: слиты новые коммиты lane-net (титлы, сайдбар, босс-бары и адрес сервера), проверки зелёные.
- 25.11.2026: SDK 0.4 получил третий проход `render::set_hud_pre` с параметрами, данными и очисткой. Он рисуется после эффектов камеры, перед HUD и его фоном, в отдельной карте проходов. Публикация идёт из `Mod::frame`, источник и данные пересылаются только при изменении. Вариант добавлен в конец `Output`, `Input` не менялся, старые моды не ломаются. Тесты SDK, новый тест прохода и `cargo check -p horizon-client --lib` зелёные, RU/EN документация обновлена.
- 25.11.2026: слит хостовой тест lane-qa на серверную информацию, проверки после слияния зелёные.
- 25.11.2026: SDK 0.4 получил `render::entity_layer(id, model, texture, color, full_bright)`: дополнительный слой модели сущности рисуется с её позой, в том числе у игрока. Имена ограничены 128 байтами, на мод 16 слоёв за кадр, цвет `None` даёт белый. Вариант добавлен в конец `Output`, старые моды не ломаются. Тест модели в `sdk_tests`, тесты SDK и wire зелёные, RU/EN документация обновлена.
- 25.11.2026: слияние lane-net: сохранены варианты `EntityLayer` и `HudLayerVisible` в конце `Output`, оба набора тестов wire v1. Тесты SDK (37), модели и хуки зелёные.
- 25.11.2026: слит lane-codex: новый порядок added-вариантов `HudLayerVisible`, затем `EntityLayer`, сохранены поля и очистка обоих хуков в хосте. Тесты SDK (38), модели, smoke .hnmod зелёные.
- 26.11.2026: слиты lane-net, lane-qa и lane-codex без конфликтов, рабочие правки сохранены.
- 26.11.2026: SDK 0.4 получил `render::entity_part_pose(id, part, pose)` для одной части модели сущности поверх анимации ванили и пака. Вариант добавлен в конец `Output`, поля ABI и wire v1 не тронуты, хост хранит позы на кадр и очищает их каждый кадр.
- 26.11.2026: позы применяются к телу, слоям, плащу, ушам и частям для частиц, углы переводятся из градусов в радианы. Ограничения сложения исправлены: поворот до 3600 градусов, нулевой масштаб оставляет исходный. Документация RU/EN обновлена.
- 26.11.2026: проверено `cargo check -p horizon-client --lib`, 68 тестов SDK и три теста поз на хосте. Для обновления снимка SDK в портах нужен проверенный merge в master.
- 26.11.2026: SDK 0.4 получил четвёртый проход `render::set_hud_post` с параметрами, данными и очисткой. Он рисуется после HUD и меню на цели HUD; с HDR видит линейный свет кадра до показа. Вариант `Output::HudPost` добавлен в конец, wire v1 не тронут. Native hook `hud_post` зарегистрирован, stamp API поднят до 647, catalog сгенерирован, RU/EN документация обновлена.
- 26.11.2026: слиты lane-net, lane-qa и lane-codex; конфликт в `Output` решён сохранением `HudPost` и `ServerPlugin`, в тестах wire v1 добавлено поле `server_plugin_message` в два набора экспортов. 81 тест SDK зелёный.
- 26.11.2026: позы first-person вынесены из SDK в `render/poses.rs` отдельным коммитом без изменения поведения. SDK 0.4 получил `render::item_part_pose(hand, layer, pose)` для слоёв модели предмета от первого лица. Поза складывается с преобразованием слоя, индекс ограничен 31, вариант `Output` добавлен в конец; RU/EN документация обновлена. Тесты SDK на очистку значений и wire v1, тесты матрицы позы на хосте зелёные. `pr_ready` красный по слоям, rustfmt, clippy и каталогу хуков на базе до этого коммита, эти проверки не затронуты.

## Прогресс lane-codex (codex)

- 25.11.2026: ABI 5 и SDK 0.4 (wire v2) публикуют снимок движений, поз, второй руки, силы атаки и удерживаемого ввода. Время после отдыха берётся из статистики сервера.
  Загрузчик подбирает формат для готовых модов wire v1. Поля ABI 4 сохранили смещения.
  Проверено: cargo check --workspace, тесты SDK/ABI и загрузка готовых библиотек ABI 4 / wire v1 на Linux. Версии и семантика описаны в RU/EN и rustdocs.

- 25.11.2026: SDK читает и перечисляет ресурсы по `namespace:path` из активного оверлея паков, включая `assets/` модов.
  `resources::version()` меняется при загрузке ресурсов. Хостовый тест читает файл анимации через wire v2.
  Шаги обновления снимка SDK ниже применяются после слияния этого набора в master и проверок там.

- 25.11.2026: SDK получил чтение камеры и команды для абсолютных yaw/pitch, FOV, перспективы F5, дистанции от третьего лица и масштаба hurt tilt.
  Однокадровые параметры сбрасываются перед следующим `Mod::frame`, дистанция проходит проверку препятствий.
  Вызовы и диапазоны описаны в RU/EN и rustdocs.

- 25.11.2026: добавлены события колеса и одиночные клики атаки/использования через штатную очередь.
  Wheel-события получает wire v2, исходная обработка колеса сохраняется. Проверены SDK и сборка клиента.
  Поведение описано в RU/EN и rustdocs.

- 25.11.2026: добавлено чтение инвентаря, хотбара, брони, второй руки и открытого контейнера, включая creative и предмет на курсоре.
  Читаются прочность, чары, текстовые подсказки, активные эффекты и их таймеры. Запросы выполняются из колбэка SDK.
  ABI 5 / wire v2 сохраняют формат; API и единицы измерения описаны в RU/EN и rustdocs.

- 25.11.2026: `hud::overlay` рисует примитивы после слоёв хотбара, здоровья с бронёй и эффектов. `hud::append_tooltip` добавляет строки к подсказке предмета.
  Оба вызова действуют в пределах кадра. Обновлены RU/EN и rustdocs.
  Снимок SDK для портов следует обновить после слияния и проверки master.

- 25.11.2026: хост проверяет схемы запроса wire v1 до `Init`, включая ранние схемы с сетевыми полями и буфером обмена.
  Для сетевых и совмещённых сборок с другим порядком вариантов преобразуются ответы. Проверено на готовых Linux-библиотеках из прежних исходников.
  Хостовый smoke собирает текущие ABI и SDK и упаковывает демо в .hnmod.

- 25.11.2026: проверена загрузка двух сборок SDK 0.4 с разным порядком прежних вариантов ответа.
  Схема определяется без запуска пользовательских колбэков. После слияния сохранены тесты чтения слотов и HUD.
  Флаг сна также берётся из позиции кровати, которую клиент получает от сервера.


- 25.11.2026: `cargo check --workspace` и локальная проверка target Android arm64 (API 26) зелёные.
  Smoke на Linux собрал и проверил .hnmod; тест камеры читает FOV, дистанцию и время анимации урона.
  Для обновления SDK в портах нужен merge итоговых коммитов в master.


- 25.11.2026: `resources::read/list` учитывают подготовленный `horizon-data.bin` и обычные файлы активного дерева.
  Пять клиентских тестов проверяют чтение, перечисление, ограничения и приоритет выбранного пака.
  Проверены workspace, Android arm64 (API 26), загрузка ABI 4 / wire v1 и упаковка демо.
  Чтение ресурсов и версия SDK описаны в RU/EN и rustdocs, шаги обновления снимка приведены ниже.

- 25.11.2026: при слиянии перехвата чата сохранён номер варианта управления видимостью руки.
  Хуки описаны в RU/EN. Тесты ABI/SDK, проверка workspace и сборка демо .hnmod прошли.

- 25.11.2026: `input::hand_state()` читает взмах, высоту рук и активное использование, включая еду во второй руке.
  Новый запрос хоста сохраняет ABI 5 / wire v2. Обновлены RU/EN и rustdocs.
  Проверены workspace, SDK, Android arm64 API 26, сборка демо и готовые библиотеки ABI 4 / wire v1.

- 25.11.2026: слиты master и lane-net с чтением списка игроков.
  Список игроков и снимок руки используют разные запросы; сохранён порядок HandVisible и ChatAct из lane-codex.
  В RU/EN описаны оба вызова. Проверены SDK/ABI, workspace, Android arm64 и демо .hnmod.

- 25.11.2026: `input::action_held()` читает удержание девяти игровых действий в текущем колбэке, включая переназначения и переключатели.
  Добавлен отдельный запрос SDK. ABI 5 и wire v2 сохранены, тесты ABI/SDK и `cargo check --workspace` прошли.

- 25.11.2026: Linux-клиент по `HORIZON_PREBUILT_MODS=1` читает `.hnmod` из тестовой игровой папки.
  Smoke загружает обе библиотеки на хосте, проверяет позы руки и предмета и собирает пакет с платформой Linux.
  Визуальная проверка отрисовки остаётся отдельным пунктом P0.

- 25.11.2026: после слияния зафиксированы старые форматы сетевого снимка.
  При загрузке SDK выбирает формат wire v1 или wire v2 до `Init`, сохраняя прежние номера ответов.
  Проверены готовая библиотека ABI 4, две сборки wire v1 и ранняя сборка wire v2.

- 25.11.2026: `input::held()` передаёт `custom_name` и `custom_data` основной руки в SNBT, как для второй руки и событий использования.
  ABI 5 / wire v2 сохраняют прежний формат. Обновлены RU/EN и rustdocs.
  Демо `.hnmod` проверено на Linux с Vulkan в `--offscreen`: взмах руки в `.local/fp.xS5ze3`, движение и осмотр меча в `.local/fp.7LczVr`.
  Проверены снимок основной руки, workspace, Android arm64 API 26, загрузка ABI 4 / wire v1 и smoke демо.
  Для обновления снимка SDK в портах нужен проверенный merge в master.

- 25.11.2026: разрешены конфликты master и lane-codex в SDK.
  Хост wire v2 принимает оба порядка команд HUD и слоя модели, прежние номера wire v1 сохранены.
  Тесты ABI и SDK проходят, включая ответы с обоими порядками команд.

- 25.11.2026: `game::motion()` читает скорость, дистанцию падения, контакт с землёй и погружение тела и глаз в воду.
  Запрос `MOTION_READ = 16` добавлен без изменений ABI 5 и wire v2. RU/EN и rustdocs обновлены.
  Прошли workspace, Android arm64 API 26, тесты ABI/SDK, загрузка ABI 4 / wire v1 и smoke демо .hnmod.

- 25.11.2026: восстановлен формат записей списка игроков для готовых SDK-модов.
  Отображаемые имена доступны через запрос 17. На старом хосте SDK читает исходный список и возвращает `display_name: None`.
  Проверены оба формата списка, готовая библиотека с SDK из 0b55e33, загрузка ABI 4 и wire v1, workspace, Android arm64 (ABI и SDK) и smoke демо .hnmod.

- 25.11.2026: `inventory::components` читает SNBT компонентов по слоту, включая `Slot::Carried` в открытом инвентаре. Тот же слот принимает `inventory::tooltip`.
  Запрос добавлен в конец перечня, ABI 5 / SDK 0.4 / wire v2 сохранены. Обновлены RU/EN и rustdocs.
  Проверены workspace, ABI/SDK на Android arm64 API 26, тесты на хосте, готовая библиотека ABI 4, две схемы wire v1 и smoke демо `.hnmod`.
  Клиентский тест на ресурсах 26.3 проверил чтение `custom_data` под курсором и пустой ответ после закрытия инвентаря.

- 25.11.2026: `inventory::styled_tooltip` читает цвета, шрифты и начертания по фрагментам локализованной подсказки.
  Новый запрос оставляет доступным прежний формат `inventory::tooltip`. ABI 5 / SDK 0.4 / wire v2. Обновлены RU/EN и rustdocs.
  Прошли проверка workspace, клиентский тест на ресурсах 26.3, тесты ABI/SDK, Android arm64 API 26 и smoke демо `.hnmod`.
  Загрузились готовая библиотека ABI 4 и две библиотеки wire v1.

- 26.11.2026: удалён дубль `net_entities_json` после слияния веток.
  `status.net.entities` использует перенесённый в отдельный файл форматтер.
  `cargo check --workspace --offline` проходит.

- 26.11.2026: `game::boat_rowing()` отдаёт ID лодки или плота и фазы вёсел из отрисовки.
  Новый запрос сохраняет ABI 5 / SDK 0.4.0 / wire v2. Семантика описана в RU/EN и rustdocs.
  Клиентский тест фазы, проверка workspace и Android arm64 API 26 прошли.
  Снимок P0 можно обновить с коммита `4b8518222d4077bba11bf5990bf94be7e21dc1b0` из `master` по шагам ниже.
  На нём прошли тесты ABI/SDK, загрузка готовых ABI 4 и wire v1 и упаковка демо `.hnmod`.

- 26.11.2026: `game::sleep_state()` читает координаты кровати и таймер сна или пробуждения для анимаций.
  Запрос добавлен отдельно от снимка игрока. ABI 5 / SDK 0.4.0 / wire v2 сохранены, RU/EN и rustdocs обновлены.
  Прошли клиентский тест 26.3, проверка workspace и SDK/ABI для Android arm64, тесты хоста,
  загрузка готовых ABI 4 и wire v1, проверка rustdocs и сборка демо `.hnmod`.

- 26.11.2026: `input::hand_frame()` читает высоту и взмах с кадровой интерполяцией и стопки, используемые отрисовкой обеих рук.
  Тест на ресурсах 26.3 проверяет, что при опускании руки запрос возвращает прежний предмет и его слот. Запрос 32 добавлен к ABI 5 / SDK 0.4.0 / wire v2.
  Обновлены RU/EN и rustdocs. Прошли проверка workspace и Android arm64 API 26, тесты ABI/SDK, загрузка готовых ABI 4 и wire v1, проверка демо `.hnmod`.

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
- 25.11.2026: слиты `render::entity_scale` и камера/FOV/колесо от codex; конфликт в `Output` решён добавлением обоих новых вариантов, 14 тестов wire v1 и 14 тестов SDK зелёные.
- 25.11.2026: wire v1 проверяет масштаб модели сущности и команды камеры: FOV и перспектива доходят как Output, неверный FOV не публикуется. 15 тестов wire v1 зелёные.
- 25.11.2026: слиты инвентарь/тултипы/эффекты от codex; конфликт в `wire_v1.rs` решён сохранением тестов камеры и инвентаря. 16 тестов wire v1 зелёные.
- 25.11.2026: тест wire v1 на чтение инвентаря и открытого контейнера: hotbar, прочность, чары и слоты меню приходят через `inventory::get`/`menu`. 17 тестов wire v1 зелёные.
- 25.11.2026: слияние master вернуло `hud::overlay`, `hud::append_tooltip` и их варианты Output, потерянные автослиянием, плюс тест main. 18 тестов wire v1, ABI 4/wire v1 smoke зелёные.
- 25.11.2026: слиты дополнительные legacy-форматы wire и совместимость ответов SDK 0.4; автослияние продублировало тест HUD, дубль убран. 18 тестов wire v1 зелёные.
- 25.11.2026: слит `render::entity_tint` из master, конфликт в `Output` решён сохранением HUD-вариантов и tint. Хостовой тест wire v1 проверяет цвет и возврат к ванильному. 19 тестов SDK, smoke ABI 4 и .hnmod зелёные, `cargo check -p horizon-client --lib` проходит.
- 25.11.2026: загруженная хостом библиотека демо проверяет весь цикл анимации: событие `fp_action` переключает swing и inspect, каждый кадр заново публикует позы руки и предмета, после окончания анимации демо возвращается в idle. Два теста одной библиотеки защищены общим локом. Smoke ABI 4 и упаковка .hnmod зелёные.
- 25.11.2026: слияние master, lane-net и lane-codex в lane-qa, конфликты в PLAN-mod-api.md, crates/horizon-mod-sdk/src/lib.rs и docs/android-mods.md разрешены. Проверено: cargo check -p horizon-native-abi -p horizon-mod-sdk, cargo check --manifest-path mods/first-person-demo/Cargo.toml, 4 теста demo/pose, 14 тестов SDK lib, 20 тестов wire_v1, 1 тест abi4_layout, 2 теста sdk_load, smoke tools/mod_api_smoke.py — все зелёные. ABI 4 / wire v1 моды по-прежнему грузятся. Демо мод first-person-demo перемещает руку и предмет через render::hand_pose и render::item_pose.
- 25.11.2026: добавлен хостовой тест wire_v1 на серверную информацию: мод читает latency, заголовок и подпись таб-листа, бренд сервера, пустые значения при отсутствии сервера. Выбор строк сайдбара вынесен в `sdk_sidebar_rows`, тест проверяет тот же порядок, скрытие, формат и лимит 15, что и HUD. Проверено: 1 тест scoreboard, 23 теста SDK lib, 26 тестов wire_v1, smoke ABI 4 и .hnmod зелёные.
- 25.11.2026: демо `first-person-demo` публикует `render::arm_pose` вместе с hand/item позами; pose/sdk_load тесты проверяют отдельную позу пустой руки. Проверено: `cargo test --offline -p horizon-native-abi --features host`, `cargo test --offline -p horizon-mod-sdk --features host`, `cargo test --offline --manifest-path mods/first-person-demo/Cargo.toml`, `python3 tools/mod_api_smoke.py`.
- 25.11.2026: демо запускает swing по хуку `input::hand_state()`, а не только по своей клавише: новый взмах определяется по спаду `progress`. Хостовой тест демо и тест загруженной библиотеки `sdk_load` проверяют позы руки, пустой руки и предмета без клавиш и команд. 5 тестов демо и 3 теста загруженной библиотеки зелёные.
- 25.11.2026: после слияния master, lane-net и lane-codex проверены `cargo check --workspace --offline`, тесты SDK (32), ABI и демо, smoke ABI 4 / wire v1 и упаковка `.hnmod`. Старые моды по-прежнему грузятся.
- 25.11.2026: хостовые тесты FOV и колеса проверяют приоритет FOV из SDK, откат неверных значений и передачу колеса в SDK до отмены экраном. Три набора тестов зелёные.
- 25.11.2026: тест состояния игрока проверяет все флаги позы и движения, греблю и предмет второй руки. Клиент проверен с CFLAGS на локальный sysroot: в системе нет libudev.h и alsa headers. Тесты SDK, ABI, демо и smoke зелёные.
- 25.11.2026: хостовой тест wire передаёт все команды камеры: абсолютные углы, поворот игрока, дистанцию третьего лица и масштаб урона. Неверные углы, дистанция больше 1024 и масштаб больше четырёх не публикуются. Тест в `wire_v1.rs` вместе с проверкой FOV и перспективы.
- 25.11.2026: восстановлен native hook `hud_pre` после появления точки в рендере: добавлен fragment, stamp поднял API до 646, обновлены catalog, docs и `RenderHooks::hud_pre` с `HudPreEvent`. Зелёные `catalog_matches_hook_points`, 19 тестов `horizon-mod-api-gen`, тест камеры wire v1 и два `gfx::pack_post` теста, зависшие под параллельной нагрузкой, при отдельном запуске. `check_file_size.py --base HEAD` проходит. Общерепозиторные rustfmt, clippy и layers красные на существующих файлах, не на этом наборе.
- 25.11.2026: слиты master, lane-net и lane-codex. Конфликт в `wire_v1.rs` решён сохранением теста камеры и двух тестов из net; в `CAMERA_CONTROLS_EXPORTS` добавлены поля `chat_info` и `disconnect`, без которых тесты не компилировались.
- 25.11.2026: новые хостовые тесты: форматированные строки подсказки (цвет, тень, шрифт, флаги), событие выхода с причиной и пустой причиной, компоненты основной руки из снимка, системная строка чата с overlay и пустым отправителем. 48 тестов SDK зелёные, ABI/demo/smoke по-прежнему проходят, старые ABI 4 / wire v1 моды грузятся.

- 26.11.2026: узкие хостовые тесты новых выборок 30..33 в `wire_v1.rs`: старый таб-лист без порядка даёт `list_order = 0`, фазы вёсел и состояние сна приходят с хоста, старый хост возвращает `None` для гребли, сна и кадра руки. Четыре теста зелёные, всего 58 в `wire_v1`; SDK (31), ABI 4, демо (5) и smoke `.hnmod` тоже зелёные. Старые ABI 4 / wire v1 моды по-прежнему грузятся.

- 26.11.2026: хостовые тесты выборок 28 и 29 в `wire_v1.rs`: мод читает зарегистрированные каналы и отслеживаемые сущности с id, типом и позицией сервера, а старый хост без этих выборок отдаёт пустые списки без паники. Сборка workspace зелёная с заголовками из локального sysroot (в системе нет libudev.h). Проверено: 60 тестов SDK, ABI 4, демо (5), smoke ABI 4 / wire v1 и упаковка `.hnmod`.
- 26.11.2026: слит lane-net (52fbe65, флаг шляпы профиля в `net::tab_rows`). Проверено на хосте: `horizon-native-abi` (host) 1 тест, `horizon-mod-sdk` (host) 61 тест wire_v1, демо 5 тестов, `tools/mod_api_smoke.py` (ABI 4 load, wire v1/sdk_load, `.hnmod` check) зелёный. ABI 4 / wire v1 совместимость сохранена.
- 26.11.2026: демо `first-person-demo` теперь анимирует вторую руку и предмет по выборке `input::hand_frame()`: поза следует интерполированной высоте и взмаху, без старого хоста второй руки нет. Добавлены тесты чистой функции и публикации Output для Off, а также тест загруженной библиотеки с подставным кадром.
- 26.11.2026: проверено на хосте без телефона: демо 7 тестов, SDK lib 31, sdk_load 4, wire_v1 61, ABI 4 layout/load, `tools/mod_api_smoke.py` и упаковка `.hnmod` зелёные. Старые ABI 4 / wire v1 моды по-прежнему грузятся.

- 26.11.2026: узкие тесты нового хука `render::arm_part_pose`: вызов wire v1 доставляет именованную позу `right_sleeve`, а тест хоста проверяет сложение 9 чисел, масштаб и границы. Демо двигает рукавы основной и второй руки, тесты поз и загруженной библиотеки проверяют возврат в idle. ABI 4 / wire v1 загружаются.
  Проверено: SDK 32 lib + 64 wire_v1 + 4 sdk_load, ABI 4 (1 layout, 1 load), демо 7, хост `arm_part_poses_add_up_and_stay_bounded`, `tools/mod_api_smoke.py` с упаковкой `.hnmod`.
- 26.11.2026: хостовой тест wire v1 на первый проход `render::set_post`: исходник, параметры и слова доходят в `Reply::post`, повтор не шлёт неизменённые исходник и данные, `clear_post` убирает проход. Нечисловой параметр заменяется нулём.
- 26.11.2026: тест wire v1 читает заголовок и подпись таб-листа, бренд и замеренный пинг из снимка; без сервера те же вызовы отдают пустые строки и `None`.
- 26.11.2026: хостовой тест wire v1 публикует все три прохода одним модом: мир, руку и HUD. Каждый хранит свои исходник и данные; очистка прохода после руки не убирает два других. ABI 4 / wire v1 и демо грузятся по-прежнему.
- 26.11.2026: проекция `net::server_links` вынесена в чистую функцию, хостовой тест проверяет порядок ссылок, подпись известного и своего типа, unknown id и адреса. Тест зелёный.
- 26.11.2026: решение о входящей строке чата вынесено в чистую функцию; тест проверяет Send, замену с обрезкой пробелов, пустую замену и отмену. Тест зелёный.

- 26.11.2026: узкий хостовой тест `resources::version()`: версия активной загрузки ресурсов доходит в кадр мода, следующая загрузка меняет значение, без паков результат 0. У хука codex не было теста в qa. Проверено: SDK 69, ABI 4, демо 7, smoke ABI 4 / wire v1 и упаковка `.hnmod`.
- 26.11.2026: слиты новые хуки main: поза части модели сущности и строки чата. Хостовой тест wire v1 проверяет, что `entity_part_pose` доходит как `Output` с id сущности, именем части и девятью числами; нулевой масштаб заменяется единицей. Тесты `net::chat_rows` main на порядок и старый хост сохранены. Проверено: SDK 72, ABI 4, демо 7, smoke ABI 4 / wire v1 и упаковка `.hnmod`.
- 26.11.2026: слит хук server-half plugin-сообщений от net. После слияния тесты не компилировались: в `PART_POSE_EXPORTS` не было нового поля `server_plugin_message`, поле добавлено. Демо получило opt-in и отвечает на `fp_demo:pose` через `net::send_to_player`; тест загруженной библиотеки проверяет UUID, канал, байты ответа и отсутствие ответа на чужой канал. ABI 4 / wire v1 по-прежнему грузятся, smoke `.hnmod` зелёный.

- 26.11.2026: узкие тесты wire v1 на имя сущности из `net::entities()`: новый хост отдаёт имя зомби и `None` у предмета, старый хост без выборки 36 возвращает те же записи через `ENTITIES_READ` без имён. Проверено: 76 тестов wire v1, SDK, ABI 4, демо (7), smoke ABI 4 / wire v1 и упаковка `.hnmod`. Старые моды по-прежнему грузятся.

- 26.11.2026: тест снимка проверяет `game::player_flying()` и `game::get_clock()`: кадр видит флаг полёта и оба времени, без снимка получает `false` и `None`. Всего 77 тестов wire v1 зелёных.

- 26.11.2026: слит проход `render::set_hud_post` из master. Тест-таргет SDK не собирался: в двух новых наборах `Exports` не хватало поля `server_plugin_message`, поле добавлено. Хостовой тест проверяет пределы исходника и данных, нечисловые параметры, версию данных и очистку прохода после HUD. Проверено: 37 тестов lib, 81 wire v1, ABI 4, демо 7, smoke ABI 4 / wire v1 с упаковкой `.hnmod` и `cargo check -p horizon-client --lib` с заголовками из sysroot. Старые моды грузятся.

## Прогресс lane-net (net)

- 2026-11-26 net: `net::entities()` теперь отдаёт `name` - заданное сервером имя сущности (`SetEntityData`, `DATA_CUSTOM_NAME`) обычным текстом, `None`, пока имя не задано и после снятия, у любой сущности (моб, питомец, предмет, armor stand, серверный NPC), не только у той, что рисует модель; это закрывает радиары и полосы здоровья над именованными мобами. Новый lookup `ENTITIES_WITH_NAME_READ = 36`, старый `ENTITIES_READ` шлёт запись без имени (wire v1 мод получает `name = None`); `horizon-ctl status.net.entities` печатает `name`. `Entity`/`entities`/`tab_header`/`tab_footer`/`server_brand`/`server_address` перенесены в `net.rs` (файл-лимит 3000), `wire_v1.rs` переименован в `wire_v1_tests.rs`. Тесты: `a_set_entity_data_custom_name_reaches_the_tracked_name`, `tracked_entities_are_projected...`, `net_entities_json...`, SDK 34 lib + 65 wire + 4 sdk_load, `game::remote` 44, clippy SDK, file-size, `mod_api_smoke`, docs ru+en.
- 2026-11-26 net: починен разрыв сборки `wire_v1.rs` после хука входящего чата: в `ARM_PART_EXPORTS` не было поля `incoming_chat`, из-за чего `horizon-mod-sdk` тест-таргет не компилировался (25 ошибок в старом логе). Добавлено поле, заодно убран дубль записи о `status.net.server_links` в этом разделе. Проверено: `horizon-mod-sdk` 29 lib + 65 wire_v1 + 4 sdk_load, `game::sdk_mods` 11 зелёные, fmt/clippy SDK, public tree зелёный.
- 2026-11-26 net: входящий чат можно менять и отменять из SDK (opt-in, пара к исходящему `Mod::player_chat`). Мод возвращает `true` из `Mod::wants_incoming_chat` (необязательный экспорт `horizon_sdk_wants_incoming_chat`) и получает `Mod::incoming_chat(text)`; ответ через `chat::intercept` - `Cancel` прячет строку, `Replace(text)` показывает свои слова обычным текстом. `Call::IncomingChat` добавлен в конец (тег 10, `Sync..Disconnect` 5..9 не сдвинулись), `Output::ChatAct` переиспользован; `sdk_chat_received` теперь принимает `&mut Text` и возвращает bool, `chat_received` его возвращает. Тесты SDK: opt-in, тег 10 и `an_incoming_chat_call_carries_the_mods_answer` (wire 64, lib 34), клиент `game::chat`/`game::sdk_mods` 34, clippy SDK, `mod_api_smoke`, docs ru+en.
- 2026-11-26 net: `net::tab_rows()` даёт моду те же строки таб-листа в порядке оверлея, готовыми для отрисовки, вместе с колонкой очков цели слота `list` (текст или число для сердечек), спрайтом пинга и лицом. Это закрывает пункт 9 (список игроков) для модов, которые прячут ванильный таб-лист через `hud::hide_layer`. Новый lookup `TAB_ROWS_READ = 34`; выборка очков вынесена в `sdk_tab_score`. Тест `a_frame_reads_the_drawn_tab_rows` и клиентский `sdk_tab_score_lists_the_slot_objective_the_overlay_draws`, SDK 55, docs ru+en.
- 2026-11-26 net: `TabRow.hat` теперь настоящий флаг профиля (`PlayerInfo.modelCustomisation`, поле `show_hat` у `TabPlayer`), а не всегда `false`: мод, который прячет ванильный таб-лист и рисует свой через `net::tab_rows()`, показывает шляпу ровно там, где её рисует оверлей (по умолчанию включена, если профиль её не выключал). Сборка строк вынесена в чистую `tab_rows_from`; тест `tab_rows_keep_each_profiles_hat_and_default_to_hidden`, клиент проверен.
- 2026-11-26 net: `net::server_links()` отдаёт ссылки, опубликованные сервером на соединении (`ServerLinks`, то же, что открывает "Ссылки сервера..." в паузе): подпись обычным текстом, id известного типа (`None` у своей подписи) и уже проверенный `http`/`https` адрес. Новый lookup `SERVER_LINKS_READ = 35`, подпись строится через `link_label_plain`. Тесты `a_frame_reads_the_server_links`, `an_old_host_has_no_server_links_to_report`, `link_plain_reports_the_known_label_and_reads_unknown_ids_as_report_bug`; wire_v1 63/63, docs ru+en.
- 2026-11-26 net: те же ссылки сервера видны в `horizon-ctl status` (`status.net.server_links`): подпись, id типа или `null`, url, в порядке сервера. Проекция `net_server_links_json` в `remote_net_status.rs`, тест `net_server_links_json_mirrors_the_links_a_mod_reads`; `cargo check --tests` чист.

- 2026-11-26 net: список игроков, `net::tab_players()` теперь отдаёт порядок строки `list_order` (`PlayerInfoUpdatePacket` `UPDATE_LIST_ORDER`, `PlayerInfo.getTabListOrder`), который сервер задаёт для сортировки таб-листа, - в доке он обещан, но поля не было. Новый lookup `TAB_PLAYERS_WITH_ORDER_READ = 30` (полная запись) и старый `TAB_PLAYERS_READ` через `encode_tab_players_v1` (запись без заказа), поэтому wire v1 мод получает `list_order = 0`, а не пустой список. Хост берёт `TabPlayer.list_order` в `sdk_tab_players`. Тест `a_frame_reads_the_drawn_tab_list` читает `Bob|[ADMIN] Bob|7`; SDK 26 lib + 54 wire v1, clippy SDK чист, docs ru+en.
- 2026-11-26 net: `status.net.entities` показывает в `horizon-ctl status` те же сущности сервера, что читает `net::entities()` (`id`, `kind`, позиция от сервера), в том же порядке по id. Проекция вынесена в `game/remote_net_status.rs`, тест `net_entities_json_mirrors_the_tracked_entities_a_mod_reads`; заодно тесты и `open_hash_order` съехали из `remote.rs` в соседние `remote_tests.rs`/`remote_changed.rs` без смены поведения, чтобы файл не рос. `cargo test -p horizon-client --lib --no-default-features -- game::remote` 96 зелёных, check_file_size чист.
- 2026-11-26 net: сетевые поверхности теперь видны и через `horizon-ctl status`: в `remote_status` добавлен блок `net` (`brand`, `mod_net`, `channels`, `latency`, список `players` с именем, UUID, режимом, пингом и признаком локального), те же данные, что читают `net::server_brand`/`net::channels`/`net::players`/`game::latency`. Раньше их можно было увидеть только из мода. Проекция вынесена в `net_players_json`, тест `net_players_json_mirrors_the_tab_list_a_mod_reads` проверяет форму; `cargo check -p horizon-client --lib --no-default-features` чист.

- 2026-11-25 net: network ABI surfaces. SDK 0.3 (wire 1 in the C call, ABI 4 unchanged, wire-1 mods still load): `game::latency` (server-sampled ping, the tab/F3 number), `chat::tell` (line as the player; `/` runs a command, target = `/tell`), `chat::client`, `net::available`/`net::send` (Horizon mod messages to the server mods) and `net::send_raw` (plain plugin channel packet to any server). Server halves answer `tell` through broadcast/tell, keeping the `broadcast_message` hook; `net` lands on the `native_net_send_to_server`/`native_send_packet` paths. Lua/Rust docs updated in docs/android-mods.md (ru+en).
- 2026-11-25 net: tests: horizon-mod-sdk `wire_tests` (host-side: no server refuses, mod_net gating, raw channel rules, latency snapshot, empty target); horizon-client-lib `chat_as_tests` 2/2 (disguised `chat_as` line reaches the guest as `<Bob> text`; an offline target gets nothing). Client check, clippy for the SDK, public tree green.
- 2026-11-25 net: `clipboard` on the SDK (`clipboard::get` reads what the game last copied, the Ctrl+V text; `clipboard::set` queues a copy through `SystemClipboard`), snapshot field and output added; SDK `wire_tests` 8/8 (new clipboard case) once the master outputs were put back after `Carry`.
- 2026-11-25 net: `net::players()` читает таб-лист сервера (имя, UUID, режим, пинг, локальный) в порядке вкладок; новая выборка `PLAYERS_READ` и `Remote::tab_player_list` (без работы со скинами). Тест wire v1 читает двух игроков и локального.
- 2026-11-25 net: исходящий чат можно перехватить из SDK (opt-in). `Mod::wants_player_chat` -> истина экспортирует необязательный символ `horizon_sdk_wants_player_chat`; игра тогда шлёт `Call::PlayerChat` в `Mod::player_chat`, ответ - `chat::intercept(ChatAct)` в конец `Output`: `Send`/`Cancel`/`Replace`. Старые моды символ не экспортируют и вызов не получают; маршрут в `sdk_player_chat` из `handle_chat_input`. Тесты SDK 20 (перехват, roundtrip) и клиент зелёные.
- 2026-11-25 net: слиты master, lane-qa и lane-codex; конфликты Output/ChatAct vs HandVisible и HAND_STATE_READ vs PLAYERS_READ разрешены сохранением обоих вариантов (Output в порядке HEAD: ChatAct, HandVisible; PLAYERS_READ=7, HAND_STATE_READ=8). `cargo test -p horizon-mod-sdk` 23/23 и `mod_api_smoke` зелёные, `cargo check -p horizon-client --lib` проходит.
- 2026-11-25 net: входящие плагин-сообщения (пункт 9, receive-сторона). Мод opt-in через `Mod::wants_plugin_messages` (символ `horizon_sdk_wants_plugin_messages`) получает `Mod::plugin_message(channel, data)` для каждого `CustomPayloadPacket` от сервера на любом сервере; каналы Horizon маршрутизируются раньше и до мода не доходят (`remote.rs` arm, `sdk_mods::plugin_message`). `Call::PluginMessage` добавлен в конец (теги Sync=5, PlayerChat=6, PluginMessage=7 не сдвинулись), старые моды символ не экспортируют. Тесты SDK+wire 24/24, `cargo check -p horizon-client --lib` зелёный, demo собирается; docs ru+en.
- 2026-11-25 net: заголовок и подпись таб-листа в SDK. `net::tab_header()` и `net::tab_footer()` отдают текст `SetTabListHeader` (Bukkit `setPlayerListHeaderFooter`) плоской строкой; поля `tab_header`/`tab_footer` добавлены в конец `Snapshot` (`sdk_mods::snapshot` читает `game.tab_list`), пусто без сервера. Тест `tab_header_and_footer_read_the_snapshot`, SDK 24/24 host, clippy, public tree и smoke зелёные; docs ru+en.
- 2026-11-25 net: бренд сервера в SDK. `net::server_brand()` отдаёт строку, которую сервер присылает каналом brand ("vanilla", "Paper", имя прокси); поле `server_brand` в конце `Snapshot`, берётся из `Remote.brand`, пусто без сервера. Тест `server_brand_reads_the_snapshot`, SDK host зелёный, `cargo check -p horizon-client --lib`, docs ru+en.
- 2026-11-25 net: скоринг-сайдбар в SDK. `net::scoreboard()` отдаёт `net::Scoreboard` (название цели, заголовок, строки `name`/`score`) или `None`; новый lookup `SCOREBOARD_READ = 9`, хост строит из `game.score` тем же выбором цели/сортировкой/скрытием/лимитом 15 строк, что и HUD. Тест `a_frame_reads_the_sidebar_scoreboard`, SDK 20+25 host зелёные, clippy, `cargo check -p horizon-client --lib`, public tree, docs ru+en.
- 2026-11-25 net: адрес сервера в SDK. `net::server_address()` отдаёт строку, к которой подключён игрок (`host` или `host:port`), новый lookup `SERVER_ADDRESS_READ = 10`, хост читает `Remote.session.address`; в одиночной игре и без сервера пусто. Тест `a_frame_reads_the_server_address`, SDK 26 host зелёные, clippy, `cargo check -p horizon-client --lib`, public tree, docs ru+en.
- 2026-11-25 net: полосы боссов в SDK. `net::boss_bars()` отдаёт полосы, которые клиент показывает игроку по пакетам сервера, в порядке добавления: имя, прогресс 0..1, цвет и стиль строками; новый lookup `BOSS_BARS_READ = 11`, хост читает `boss_overlay.bars(now)`. Тест `a_frame_reads_the_boss_bars`, SDK 27 host зелёные, `cargo check -p horizon-client --lib`, docs ru+en.
- 2026-11-25 net: заголовок, подзаголовок и action bar в SDK. `net::titles()` отдаёт то, что сейчас рисуется по пакетам сервера (`SetTitleText`, `SetSubtitleText`, `SetActionBarText`) обычным текстом, поле `None` по истечении времени; lookup `TITLES_READ = 12`, хост читает `self.titles`. Тест `a_frame_reads_title_subtitle_and_action_bar`, SDK 28 host зелёные, `cargo check -p horizon-client --lib`, docs ru+en.
- 2026-11-25 net: входящий чат снова доходит до SDK-мода. Раньше `Mod::chat` был объявлен и декодировался, но хост его никогда не звал. Теперь `remote.rs::chat_received` после нативного хука передаёт финальную строку в `sdk_mods::sdk_chat_line`, а тот зовёт `Call::Chat` только у запущенных модов с `Registration::on_chat`. Вызов только читающий (после решения показать). Тест `on_chat_registers_the_flag_and_a_chat_call_reaches_the_mod` (SDK 34), docs ru+en.
- 2026-11-25 net: `net::block_id(x, y, z)` отдаёт блок в загруженной позиции (`net::Block { id, state }`), новый lookup `BLOCK_READ = 13`, хост отвечает `sdk_block` из `self.world` и `res.facts()`, вне загруженных чанков `None`. Тесты `a_frame_reads_blocks_of_the_loaded_world` (SDK 31 host) и `a_block_lookup_names_loaded_blocks_and_misses_the_rest` (26.3 и 1.21.11), clippy, `cargo check -p horizon-client --lib`, docs ru+en.
- 2026-11-25 net: видимость HUD в SDK (пункт 8). `game::hud_visible()` (F1, `Options.hideGui`), `game::debug_screen()` (F3) и `net::tab_list_visible()` (таб-лист, то же правило, что рисует HUD в `draw_tab_list`, через новый `TabList::is_visible`). Поля добавлены в конец `Snapshot`; легаси-кодировщик `legacy::Snapshot` их не шлёт, wire v1 моды не затронуты. Тесты SDK 35 host, tab_list с `is_visible`, `cargo check -p horizon-client --lib --no-default-features`, docs ru+en.
- 2026-11-25 net: скрытие слоя HUD из SDK (дополнение к пункту 8). `hud::hide_layer`/`hud::show_layer` с `hud::VanillaLayer` (BossOverlay, Chat, Crosshair, Effects, Hotbar, PlayerHealth, ScoreboardSidebar, TabList, Title) прячут или возвращают один слой ванильного HUD на кадр через `gui_layer`; запущенный мод с `false` важнее мода с `true`. Вариант `HudLayerVisible` в конце `Output`, wire v1 не тронут. Тесты SDK 36 и wire (скрытие слоя), `cargo check -p horizon-client --lib --no-default-features` зелёные; docs ru+en.
- 2026-11-25 net: настройки сервера в SDK (пункт 9, пинг/латентность и права). `net::server_info()` отдаёт `net::ServerInfo`: уровень прав (0..4), сложность и её замок, границу мира (`WorldBorder`: центр, размер, цель, остаток тиков, статус). Lookup `SERVER_INFO_READ = 14`, хост строит из `ui.registries.permission`, `ui.difficulty`, `level.difficulty_locked` и `self.border`, `None` без игрока (титул/меню). Тест `a_frame_reads_server_info_from_the_snapshot`, SDK 36+1 host, `cargo check -p horizon-client --lib --no-default-features`, docs ru+en.

- 2026-11-25 net: входящий чат с полями ванили. `Mod::chat` получает только текст; новый opt-in `Mod::wants_chat_info` (символ `horizon_sdk_wants_chat_info`) даёт `Mod::chat_info(chat::ChatLine)` с `system`, `overlay`, `sender` (UUID с дефисами) и `chat_type`. `Call::ChatInfo` в конец перечисления (тег 8), `sdk_chat_received` строит из того, что уже считает `chat_received`, `remote.rs` не вырос. Тесты SDK (roundtrip тег, opt-in, доставка полей), 39 wire_v1, 26 lib, sdk_load и демо зелёные; `cargo check -p horizon-client --lib`, clippy SDK, public tree, file-size; docs ru+en.
- 2026-11-25 net: имя в таб-листе для `net::players`. У записи появилось поле `display_name` (`Option<String>`): заданное сервером `tabListDisplayName` (ранг, цвет) обычным текстом, `None`, когда сервер его не шлёт. Поле в конце `net::Player`, хост строит из `TabPlayer.display_name` через `comp_text(...).plain()`, `wire_v1` читает имя Bob-а в `a_frame_reads_the_player_list`; ABI 4 и wire v1 прежние, старые моды не затронуты. Тесты SDK 22+39, `cargo check -p horizon-client --lib --no-default-features`, docs ru+en.
- 2026-11-25 net: событие выхода с сервера в SDK. `Mod::wants_disconnect` (символ `horizon_sdk_wants_disconnect`) включает `Mod::disconnect(reason)` при кике, обрыве сети или перезапуске сервера; причина обычным текстом, пусто без сообщения. `Call::Disconnect` добавлен в конец (теги 0..8 не сдвинулись), добровольный выход и закрытие одиночного мира вызов не шлют. Host зовёт из `leave_server(Some(reason))`. Тесты SDK на тег и opt-in, `cargo check` SDK и клиента зелёные, docs ru+en.
- 2026-11-25 net: `clipboard::get` теперь читает живой системный буфер, как Ctrl+V (`KeyboardHandler.getClipboard`), а не только последнюю копию самой игры: текст, скопированный в браузере, мод видит. Хост вынесен в `clipboard_text(&mut dyn Clipboard)`. ABI 5 / wire v2 прежние. Тест с `MemoryClipboard` зелёный, docs ru+en.
- 2026-11-25 net: `net::teams()` отдаёт команды скоринга сервера (`/team`, `PlayerTeam`) в `net::Team`: имя, отображаемое имя, цвет реестра (`red`/`None`), префикс, суффикс обычным текстом и участники. Новый lookup `TEAMS_READ = 18`, хост строит `sdk_teams` из `score.board.teams`; никакого рендера не трогает. ABI 5 / wire v2 / wire v1 прежние. Тест SDK `a_frame_reads_the_scoreboard_teams` и клиентский `sdk_teams_carry_prefix_suffix_colour_and_members` (43 wire v1, 29 SDK, 2 клиентских) зелёные, clippy SDK чист, docs ru+en.
- 2026-11-25 net: все цели скоринга в SDK, а не только рисуемый сайдбар. `net::objectives()` (`OBJECTIVES_READ = 19`) отдаёт имя, заголовок обычным текстом и слот показа (`sidebar`/`list`/`below_name`/`sidebar.team.<цвет>`/`None`); `net::objective_scores(name)` (`OBJECTIVE_SCORES_READ = 20`) отдаёт строки одной цели по имени, отсортированные как сайдбар, без скрытых `#...` и без потолка 15 строк, `None` если цели нет. Хост строит в `game/scoreboard.rs` из `score.board`; ABI 5 / wire v2 / wire v1 прежние. Тесты `a_frame_reads_all_objectives_and_one_objectives_scores` (45 wire v1) и `sdk_objectives_report_slot_and_scores_by_name` зелёные. Заодно починен унаследованный разрыв сборки `wire_v1.rs`: `CAMERA_CONTROLS_EXPORTS` не имел полей `chat_info`/`disconnect` после слияния camera. clippy SDK чист, `cargo check -p horizon-client --lib`, demo и `mod_api_smoke` зелёные, docs ru+en.
- 2026-11-25 net: переписанная модом исходящая строка теперь проходит `normalizeChatMessage` заново (`settle_outgoing_line` в `game/chat.rs`), как набранная: раньше `Replace` мог отправить строку длиннее 256 UTF-16 и сервер кикал, а строка из одних пробелов уходила пустой. Правило Chat-опции (`chat_abilities`) теперь тоже проверяет переписанную строку. Тест `a_rewritten_line_is_settled_like_a_typed_one` зелёный, `cargo check -p horizon-client --lib --no-default-features` и clippy по файлу чистые.
- 2026-11-25 net: `net::connection()` отдаёт живые параметры соединения (`net::Connection`): дистанцию видимости сервера в чанках, его дистанцию симуляции и включает ли он проверку подписи чата. Новый lookup `CONNECTION_READ = 21`, хост берёт `Remote.view_distance`/`simulation_distance`/`enforces_secure_chat()` в `sdk_connection`; без удалённого соединения `None`. `net::ServerInfo` не менялся, старые моды не затронуты. Тест `a_frame_reads_the_connection_facts` (50 host) зелёный, `cargo check -p horizon-client --lib --no-default-features`, demo и `mod_api_smoke` зелёные, docs ru+en.
- 2026-11-25 net: `hud::hud_layers()` отдаёт слои обычного HUD, которые игра рисует в этом кадре (`HUD_LAYERS_READ = 22`): те же переключатели, что у `render` (F1, наблюдатель, опция чата, пустые полосы/цель/заголовок), плюс скрытие запущенного мода. `VanillaLayer::ALL`/`from_id`, `sidebar_objective` стал `pub(super)`. Тесты `a_frame_reads_the_drawn_hud_layers` и `hud_layers_follow_the_same_switches_the_hud_draws_with` зелёные, SDK 52, docs ru+en. Клиентский ignored-тест запустить не удалось: `HORIZON_TEST_RESOURCES` на этой машине битый.
- 2026-11-25 net: `net::tab_players()` отдаёт таб-лист ровно в том виде, в каком его рисует оверлей (`HUD`): `PlayerTabOverlay` порядок `sorted_players` (80 строк), `getNameForDisplay` имя с префиксом/суффиксом команды, поле команды и `spectator` (`TAB_PLAYERS_READ = 23`). Пусто, пока список опущен или нет сервера. Тест `a_frame_reads_the_drawn_tab_list` зелёный, wire v1 совместим, docs ru+en.
- 2026-11-25 net: `game::stat(kind, key)` читает статистику прямиком из `Stats.values` по типу и ключу, как экран статистики и `/scoreboard`; короткие ids достраиваются до `minecraft:` (`STAT_READ = 24`). Хост `sdk_stat` возвращает `None` без мира и для несчитанной статистики. Тест `a_frame_reads_a_player_statistic` (SDK 53) зелёный, wire v1 совместим.
- 2026-11-25 net: `world::biome(x, y, z)` отдаёт id биома в загруженной позиции (`BIOME_READ = 25`), та же кварт-ячейка, что у клиентского `biome_at`; биомы сервера приходят с чанком, поэтому работает и на своём мире, и на сервере, вне чанков `None`. Хост `sdk_biome` из `world_biomes!`, ABI 5 / wire v2 / wire v1 прежние. Тесты `a_biome_lookup_reads_the_loaded_chunk_biome` (1.21.11) и `a_frame_reads_blocks_of_the_loaded_world` (53 wire v1) зелёные, docs ru+en.
- 2026-11-25 net: `game::weather()` отдаёт погоду уровня (`WEATHER_READ = 26`): `raining`/`thundering` и уровни `rain`/`thunder` 0..1 из `weather_levels(1.0)` и `world.weather`, как их задаёт сервер пакетами (`/weather`). Хост `sdk_weather`, работает и на своём мире, и на сервере, `None` без мира. Тест `weather_reads_the_level_rain_and_thunder` и wire-поле в `a_frame_reads_blocks_of_the_loaded_world` зелёные, docs ru+en.
- 2026-11-26 net: `world::time_since_rest()` отдаёт статистику `time_since_rest` в игровых тиках (`TIME_SINCE_REST_READ = 27`), хост `sdk_time_since_rest`, `None` без мира. Тест `a_frame_reads_the_time_since_rest` и весь `wire_v1` 54/54 зелёные, `cargo check -p horizon-client --lib --no-default-features` чист, docs ru+en.
- 2026-11-26 net: `net::channels()` отдаёт plugin-каналы, которые сервер зарегистрировал на соединении (`minecraft:register`/`minecraft:unregister`, набор Bukkit/Fabric/прокси), в порядке регистрации: тот, кто зовёт `net::send_raw`, видит, какие каналы сервер уже принимает. `Remote.channels` пополняется в общем `CustomPayload`-пути через уже проверенные `lan::channel_registration`/`apply_channels`; lookup `CHANNELS_READ = 28`, хост `sdk_channels`, без сервера пусто. Тест `net_channels_reach_the_mod_through_the_host_lookup` (SDK 25/25) зелёный, клиентский `sdk` 12/12, clippy SDK и клиента чист, docs ru+en.
- 2026-11-26 net: `net::entities()` отдаёт сущности сервера в уровне клиента по возрастанию id (`Entity { id, kind, position }`, position как прислал сервер), чтобы радар/полоса здоровья/список группы читали серверные данные без угадывания по рисунку. `Remote.tracked_entities` через `tracked_entities_from` (сортировка по id), lookup `ENTITIES_READ = 29`, хост `sdk_entities`, без сервера пусто. Тесты `net_entities_reach_the_mod_through_the_host_lookup` (SDK) и `tracked_entities_are_projected_by_id_with_the_type_and_position` (клиент), wire v1 54/54, `cargo check -p horizon-client --lib --no-default-features` и clippy чистые, docs ru+en.
- 2026-11-26 render P0: `render::arm_part_pose(hand, part, pose)` даёт модам именованные кости/части first-person руки на кадр (`right_arm/left_arm/right_sleeve/left_sleeve` и другие имена модели игрока). `Output::ArmPartPose` добавлен в конец enum (ABI 4 / wire v1 не сдвинуты), legacy-декодер понимает старые ambiguous render-layer теги с новыми константами; хост хранит до 32 частей на руку и на мод, суммирует позы add/x,y,z,rot, mul/scale с клампами, сбрасывает каждый кадр; `frame_geometry` применяет поверх базовой позы части перед `render_model`. Тест SDK `arm_part_pose_sanitizes_and_rejects_bad_names`, `cargo test -p horizon-mod-sdk --features horizon-mod-sdk/host` 54/54, `cargo check -p horizon-client --lib --no-default-features` зелёные, docs android-mods обновлены.
- 2026-11-26 net: ответ серверной половины своей клиентской на канале `mod_id:name` (`native_net_send_to_player`) снова доходит до моду. Раньше `from_server`/`from_client` принимали любой `modid:*` за свой протокол `sdk_work`/`sdk_answer` (шаблон связывал путь в константу), поэтому ответ на `net::send` молча разбирался как kind и терялся. Новый `sdk_mod_on_path` пускает протокол только на точный путь, остальное уходит в `Mod::plugin_message` (клиент) или отбрасывается (сервер, для нативных половин). Тест `only_the_sdk_paths_belong_to_the_work_protocol`, sdk_mods 12 зелёных, docs ru+en.
- 26.11.2026 net: `net::chat_rows()` (`CHAT_ROWS_READ = 37`) отдаёт строки окна чата в порядке отрисовки, старыми сверху, обычным текстом с источником `ChatSource`: пара к скрытию слоя `VanillaLayer::Chat`, мод рисует те же строки обратно. Хост `sdk_chat_rows` берёт их из `Chat::shown_messages(100)` по фильтру настройки чата, список пуст, пока настройка Hidden не рисует слой. Тесты `shown_messages_reads_the_newest_allowed_lines_in_draw_order`, `a_frame_reads_the_chat_lines_in_draw_order` и `a_host_without_chat_rows_has_nothing_to_redraw`, docs ru+en.
- 2026-11-26 net: серверная половина SDK-мода теперь слышит обычные plugin-пакеты от игроков и отвечает им: `Mod::wants_server_plugin_messages` с необязательным экспортом `horizon_sdk_wants_server_plugin_messages` включает `Call::ServerPluginMessage(player, channel, data)` в `Mod::server_plugin_message`, а `net::send_to_player` ставит в очередь `Output::ServerPlugin` как clientbound `ClientboundCustomPayloadPacket` одному игроку. Оба варианта добавлены в конец wire, старые ABI 4 / wire v1 моды вызов не получают; хост шлёт вызов только opted-in модам и только для каналов вне `horizon:*`, общая проверка канала и 1 МиБ вынесена в `net::valid_plugin_payload`. Хук подключён рядом с `native_custom_payload_from_client`, ответ проходит через `native_send_custom_payload_to_player`. Тесты SDK `server_plugin_message_is_an_appended_call`, `plugin_channel_rules_reject_bad_addresses_and_oversized_payloads` и `a_server_mod_answers_a_players_plugin_message`, SDK 31 lib + 73 wire зелёные, `cargo check -p horizon-client --lib --no-default-features` чист, docs ru+en.
- 26.11.2026 net: починена сборка тестов SDK после серверной половины plugin-сообщений: в наборе экспортов позы части модели не хватало поля `server_plugin_message`, из-за чего тест-таргет не компилировался. Проверено: 74 теста `horizon-mod-sdk` зелёные.
- 26.11.2026 net: серверная половина списка игроков доступна через `net::server_players()` (`SERVER_PLAYERS_READ = 38`): uuid из `server_plugin_message`, имя, пинг, режим, измерение и права подключённых игроков, в порядке сервера. В клиентском окне и на старом хосте список пуст, ABI 4 / wire v1 не тронуты. Хост берёт те же поля из `native_server_players`. Тесты `a_server_mod_reads_the_connected_players`, `an_old_host_has_no_server_players_to_report` и `server_players_keep_the_uuid_ping_mode_and_dimension` зелёные; SDK 76, `cargo check -p horizon-client --lib --no-default-features`, clippy SDK, docs ru+en.
- 26.11.2026 net: починена сборка тестов SDK после серверных plugin-сообщений: в двух экспортах прохода HUD не хватало поля `server_plugin_message`. `cargo check -p horizon-mod-sdk --features horizon-mod-sdk/host --tests` зелёный.
- 26.11.2026 net: взял registration-сторону custom payload поверхностей. `net::register_channel`/`unregister_channel` и функции со срезом шлют `minecraft:register`/`minecraft:unregister` с NUL-разделёнными `namespace:path` через уже существующий `net::send_raw`: новый `Output`/`Call` и сдвиг wire не нужны, ABI 4 / wire v1 не тронуты. Пустой список, плохое имя и отсутствие сервера дают false без пакета. Тесты SDK lib и wire v1, docs ru+en зелёные.
- 26.11.2026 net: серверная половина читает каналы одного игрока через `net::player_channels(uuid)` (`PLAYER_CHANNELS_READ = 39`), те же имена, что `net::channels()` видит на этом клиенте. Хост берёт `native_player_channels`, старый хост отдаёт пустой список; ABI 4 / wire v1 не тронуты. Тесты wire v1 на ответ и старый хост, docs ru+en.
- 26.11.2026 net: `net::latency_history()` (`LATENCY_HISTORY_READ = 40`) отдаёт последние замеры пинга в мс от старого к новым из журнала графика F3+3. Игра запрашивает пробу раз в 20 тиков и при закрытом графике, поэтому история есть сразу после входа; пусто без сервера и на старом хосте. ABI 4 / wire v1 не тронуты. Тесты хоста (новый и старый ответ), 85 тестов SDK, clippy и docs ru+en зелёные.
- 26.11.2026 net: после слияния убраны два дубля поля `server_plugin_message` в наборах экспортов прохода после HUD. Тест-таргет SDK снова собирается, 83 теста зелёные.
- 26.11.2026 net: серверная половина получила `net::send_to_players(players, channel, data)` и `net::broadcast_to_players(channel, data)`: те же clientbound plugin-пакеты, что и `send_to_player`, для набора UUID или всех игроков из `net::server_players()`; повторы UUID отбрасываются, пустой список, плохой канал и старый хост дают false без пакета. Новый Output не нужен, ABI 4 / wire v1 не тронуты. Тесты `send_to_players_queues_one_packet_per_player`, `a_server_mod_broadcasts_a_plugin_message_to_the_connected_players` и `an_old_host_has_no_players_to_broadcast_to`; SDK 38 lib + 2 latency + 5 sdk_load + 85 wire зелёные, clippy SDK чист. В RU/EN документации исправлен адрес истории пинга: `net::latency_history()`, а не `game::latency_history()`.


## Обновление снимка SDK для horizon-mods-port

Снимок для портов: ABI 5, SDK 0.4.0, wire v2. Выбирать один проверенный коммит `master` со всеми хуками P0.

1. В исходном дереве Horizon на выбранном коммите запустить `cargo test -p horizon-native-abi -p horizon-mod-sdk --features horizon-native-abi/host,horizon-mod-sdk/host` и `python3 tools/mod_api_smoke.py`. Сохранить хеш коммита рядом со снимком.
2. Из этого же коммита перенести `crates/horizon-native-abi` и `crates/horizon-mod-sdk` в соответствующие каталоги под `.sdk/horizon` в `horizon-mods-port`. Синхронизировать `src/` и зависимости манифестов. Для `horizon-native-abi` сохранить настройки локального Cargo workspace, откуда берутся edition, license и lints.
3. Пересобрать пример и запустить `tools/mod-smoke` в репозитории портов на хосте. После проверки приступить к локальному порту `java-ports/punchy` с анимациями руки и предмета.

## Статус P0

- Хуки руки и предмета: сделаны в SDK и хосте, ожидают проверки в окне (зона qa/main).
- Порядок render pass: сделаны проходы после мира и после руки, порядок задокументирован.
- Оверлей мира: контур блока и числа света работают через SDK, с лимитом на мод и сбросом каждый кадр.
- Имя сущности и частицы: хуки в SDK и хосте, частицы идут через клиентские ограничения.
- Размер модели: render-only множитель через `sdk_visuals`, размеры и столкновения не меняются.
- Цвет модели: render-only `0xAARRGGBB` для тела и слоёв через `sdk_visuals`, размеры и столкновения не меняются.
- Снимок состояния и удерживаемый ввод: ABI 5 / SDK 0.4 wire v2, проверены на хосте.
- Чтение и перечисление ресурсов: проверены на активном паке и подготовленном индексе.
- ABI 4 / wire v1: совместимость сохранена; сетевые варианты `Output` добавлены в конец, после `Carry`.
- Документация: `docs/android-mods.md` (ru+en) описывает сетевые поверхности.

## Done when (P0)

- A prebuilt SDK mod can pose the first-person arm and held item every frame, visible in the Linux client.
- Render-pass order is documented, with hooks after the hand, after the world and before the HUD.
- A mod can outline one block and show its light numbers for a frame, within a per-mod cap.
- A mod can override one entity's name tag and spawn its own particle for a frame.
- A mod can scale one entity's drawn model without changing its hitbox.
- A mod can tint one entity's drawn body and layers without changing its hitbox.
- Snapshot exposes swim, sleep, offhand, in-water, falling, sneak, sprint and attack-strength.
- A mod can read files from the active resource pack stack.
- ABI 4 / wire v1 mods still load.
- `docs/android-mods.md` and rustdocs describe the new version.
- The qa MIT demo mod builds as `.hnmod`, moves the arm and item through the new hooks, and its host tests pass.
