# Нативный клиент 1.21.11

Гибрид «окно 26.3 + `adapt(V1_21_11)`» не считается клиентом 1.21.11.
Скриншоты `client.png` / `day.png` показывают текстуры и модели **26.3**:
состояния 1.21.11 перенумерованы в палитру 26.3 (`BLOCK_STATE_UP`),
неизвестное рисуется камнем. Это выбрасывается из профиля 1.21.11.

26.3 остаётся отдельным рабочим профилем. Пин `version.rs` и
`research-lock.json` не переписываются.

## Что уже есть и что с этим делать

Оставить и переиспользовать:

- `horizon_core::profile::GameProfile`: имя `1.21.11`, протокол 774,
  DataVersion 4671. Выбор `HORIZON_GAME_VERSION=1.21.11`. По умолчанию 26.3.
- Кадр, сжатие и шифрование в `horizon-protocol` (они не зависят от версии).
- Нативные id протокола 774: `v1_21_11_ids.rs` (из `packets.json` генератора).
- Разбор чанка 1.21.11 в `v1_21_11.rs`: секции без счётчика жидкостей,
  свет из четырёх масок long и слоёв по 2048 байт. Проверено на живом сервере
  (`chunks` без leftover).
- Отчёты генератора в `.local/1.21.11-datagen/` (registries 95, blocks 1166,
  items 1505, entities 157, states 29671). Не коммитить.
- Движок окна: wgpu, ввод, аудиомикшер, horizon-ctl. Он не знает версию,
  пока ему не подсунуть чужие модели.

Выбросить из профиля 1.21.11 (адаптер для «клиент 26.3 говорит со старым
сервером» не удалять):

- `net.rs` `server_profile()` → `Connection::adapt(V1_21_11)`.
- `GameProfile::wire_protocol`: пинг 774 не должен включать перевод в 777.
- `mapped_block_state` и камень-заглушка как способ «показать мир 1.21.11».
- Утверждение, что ресурсы `.local/horizon-client/26.3` годятся для этого профиля.

Противоречие сейчас: `uses_adapter()` возвращает false, а вход окна всё равно
зовёт адаптер. Нативный путь это убирает.

## Откуда ресурсы

Только локальные файлы игрока. В git ничего из Mojang не класть
(jar, assets, reports, `.local/`).

| Что | Где лежит |
|---|---|
| client jar | `1.21.11/1.21.11.jar` и `.minecraft/versions/1.21.11/` |
| server jar | `.local/1.21.11-source/server.jar` |
| asset index 29 | `.minecraft/assets` (уже скачан лаунчером) |
| отчёты | `.local/1.21.11-datagen/server-reports/reports/` |
| выход | `.local/horizon-client/1.21.11`, не затирая `26.3` |

`horizon-prepare` сейчас читает `research-lock.json` и откажется от jar 1.21.11.
Его не ломать. Второй профиль готовится отдельной командой с своим корнем
и Java 21 (у 1.21.11 `java_version` 21, не 25). Экспортёры 26.3 против
jar 1.21.11 не компилировать: модели и язык берутся из jar и индекса ассетов,
реестры — из уже снятого `--reports`.

Факты версии, не вместо пина, а рядом с ним: протокол 774, DataVersion 4671,
ресурспак (75, 0), датапак (94, 1). Источник: `version.json` внутри client jar.

## Что сделать версионным

Один процесс, два профиля. Код 26.3 не ветвится «если 1.21.11» по всему
`game.rs`. Версия выбирается на границе: ресурсы, таблицы, кодеки.

| Слой | 26.3 (как сейчас) | 1.21.11 |
|---|---|---|
| `horizon-core` `version.rs` | пин, не трогать | таблица фактов в `profile`, не в пине |
| `horizon-prepare` | `.local/horizon-client/26.3` | отдельный выход, свой lock не в git |
| `horizon-assets` | модели из папки 26.3 | модели из папки 1.21.11 |
| блоки/предметы | таблицы 26.3 | id из `registries.json` / `blocks.json` 1.21.11 |
| `horizon-protocol` пакеты | `ids.rs`, кодеки 777 | кодеки 774 рядом, не перевод в 777 |
| `net.rs` | handshake 777, без adapt | handshake 774, разбор пакетов 774 |
| меню, `/version`, F3 | строка 26.3 | строка `Minecraft 1.21.11` |
| язык и звуки | пак 26.3 | `assets/minecraft/lang` и звуки индекса 29 |

Адаптер (`adapter/`) остаётся только у профиля 26.3, если когда-нибудь
включат `HORIZON_OLDER_SERVERS`. Профиль 1.21.11 его не вызывает.

## Этапы

Готово только если проверка ниже проходит на профиле 1.21.11 **без**
`adapt()` и без папки ресурсов 26.3.

1. **Корень ресурсов.** В работе. Сделано: профиль выбирает
   `.local/horizon-client/1.21.11`; F3, `/version` и заголовок окна берут имя
   профиля; загрузчик сверяет `data_version` с профилем (4671), не с пином 5023.
   Из локального jar распакованы модели, blockstates, текстуры блоков и
   `en_us.json`. Из отчёта собраны `facts.json` (29671 состояний) и
   `block-tags.json`. В git их нет.
   Упор: после реестра загрузчик всё ещё ждёт файлы `horizon-prepare`
   (`render-definitions.json`, биомы, звуки, panorama). Экспортёры 26.3 на
   jar 1.21.11 не гонять. Обход: читать модели прямо из `assets/` этой папки
   и пропускать файлы, которых у 1.21.11 ещё нет, не подставляя папку 26.3.
   26.3 без переменной профиля по-прежнему смотрит в свою папку. Оценка: 2–4 дня.

2. **Реестры.** Игровые таблицы блоков, предметов и сущностей читают отчёт
   1.21.11 (29671 состояний, 1166 блоков, 1505 предметов, 157 сущностей).
   Нет перевода id в 26.3 и нет камня для «неизвестного». Оценка: 2–3 дня.

3. **Нативный play в окне.** Login, чанки, позиция, keep-alive идут кодеками
   774 (`v1_21_11.rs`), не через адаптер. Сервер 1.21.11 принимает вход.
   Оценка: 4–7 дней.

4. **Меш из моделей 1.21.11.** Дневной скриншот равнины: трава, дуб, вода
   различимы и взяты из jar 1.21.11, не из атласа 26.3. Оценка: 5–8 дней.

5. **Действия.** Ходьба, сломать, поставить, инвентарь, чат — пакеты 774,
   сервер их принимает. Оценка: 4–6 дней.

6. **Регрессия 26.3.** Без переменной профиля окно входит на сервер 26.3
   и рисует лес, как `client26.png`. Пин и prepare 26.3 не изменены.
   Оценка: 1–2 дня.

Сумма: около 3–5 недель. Гибридные скриншоты в этот срок не засчитываются.

## Чего не делать

- Не коммитить jar, ассеты, отчёты, `.local/`.
- Не подменять пин 26.3 и не менять `applicationId`.
- Не чинить «камень» дописыванием `BLOCK_STATE_UP`: это путь гибрида.
- Не запускать экспортёры 26.3 на jar 1.21.11.

## Распределение на три ветки (параллельная работа)

- **main** (`master`, папка `1.21.11`): этапы 1, 2, 4. Порт сервера 25566.
- **net** (`lane-net`, папка `1.21.11-net`): этапы 3, 5. Порт 25567.
- **qa** (`lane-qa`, папка `1.21.11-qa`): этап 6, тесты, починка сборки, ревью. Порт 25568.

Каждая ветка в начале прогона сливает в себя две другие. `.local/` общий (junction).

## Прогресс main

- Слияния: `lane-net` (1bccb83) влит, `lane-qa` совпадал с master на момент прогона.
  В `lane-net` нашлась ошибка сборки: `v1_21_11/native.rs:305` — `let ... else`
  в `else` возвращал кортеж, а не расходился (E0308), и лишний импорт
  `packets::configuration`. Исправлено минимально (match + чистка импорта),
  иначе ветка не собиралась.
- Этап 1/4: `model-states.json` больше не обязателен. Если файла нет,
  документ выводится из самого реестра
  (`models/catalog.rs::derive_model_states`, `load_model_states`): схема
  свойств (named-значения либо integer-диапазон для подряд идущих чисел) и
  состояния в нативном порядке. Проверка на 26.3: вывод совпал с готовым
  `model-states.json` для всех 1286 блоков реестра (0 расхождений; в файле
  ещё 2 блока вне реестра — item_frame/glow_item_frame). Для 1.21.11 вывод
  даёт 1166 блоков. Блокстейты и модели пекутся из `assets/` этой папки.
- Этап 4 (заготовка): при профиле 1.21.11 без `occlusion.nbt` световые
  таблицы строятся из фактов (`LightTables::new`), без паники и без 26.3.
- Локально (не в git) из `server.jar` (внутренний `server-1.21.11.jar`)
  распакован `data/` (7557 файлов) в `.local/horizon-client/1.21.11`:
  биомы, `dimension_type`, рецепты, теги, worldgen/структуры. Это закрывает
  `Biomes::load` и `Environment::load` без папки 26.3.
- Прогон (старый бинарь, headless, профиль 1.21.11): после появления
  выведенного `model-states.json` загрузка проходит реестр и печёт модели
  (1122 слоя спрайтов 32 px), затем упирается в следующее отсутствие:
  `block-behaviours.json` / `gameplay-facts.json` (`BlockFacts`). Это
  ровно упор из плана.
- Следующие упоры (по коду загрузки): `occlusion.nbt` → закрыт фолбэком;
  `cached-collision.nbt` (нужен пустой реестр коллизий), `movement-properties.nbt`
  + `attributes.json` (`MotionResources`), `items.json`, `entity-models.json`,
  звуки и панорама. `gameplay-facts.json` — по-состоянийный экспорт из
  объектов блоков, из `--reports` не выводится; путь этапа 2 — построить
  таблицу поведения из `blocks.json` (`definition.type`/`properties`/`states`)
  либо отдельный экспортёр под jar 1.21.11, не запуская экспортёры 26.3.
- Проверка: `cargo check -p horizon-client-render -p horizon-protocol --lib`
  проходит. Линковка lib-тестов падает по памяти машины
  (`rustc-LLVM ERROR: out of memory`, `STATUS_STACK_BUFFER_OVERRUN`), не по
  коду; прогнать тест `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  стоит на qa, когда память свободна.
- Прогон 2. Слияния: `lane-net` (d545466, фикс serverbound в
  `v1_21_11/native.rs`) и `lane-qa` (af5ecda) влиты; конфликт в
  `v1_21_11/native.rs` решён в пользу версии net.
- Таблицы, которых у 1.21.11 не было, теперь выводятся из локальных отчётов и
  моделей: `tools/gen_1211_tables.py` пишет `gameplay-facts.json` (29671
  состояние, по-state факты из blockstates/models: полный куб, окклюзия,
  жидкость, свет, коллизия), `block-behaviours.json` (цепочки классов из
  `definition.type`, per-state sturdy/solid), `movement-properties.nbt`
  (friction/speed/jump/bounce по имени блока), `cached-collision.nbt`
  (полный куб либо пусто через канонические формы), `landing-definitions.json`,
  `damage-catalog.json`, `player-float-ids.json`, `items.json` (плоские
  компоненты из отчёта) и `attributes.json` (реестр атрибутов и базы игрока).
  В git ничего из этого не попадает — только скрипт.
- Версия таблиц: `GameProfile::accepts_data_version` (pin 5023 либо версия
  выбранного профиля). Её читают `movement_properties`, `collision`,
  `block_properties`, каталог атрибутов и каталог урона; 26.3 без переменной
  профиля по-прежнему принимает только 5023 (проверено тестом).
- Из локального client jar добраны `textures/colormap` (трава/листва),
  `textures/font`, `gui`, `misc`, `particle`, `entity`, `environment`,
  `painting`, `map`, `mob_effect`, `font/` — в `.local`, не в git.
- Проверка таблиц без окна: `cargo test -p horizon-items --lib
  blocks::decode::tests::one_twenty -- --ignored` проходит (реестр 29671,
  трава — MODEL+полный куб, вода — INVISIBLE/fluid, листва окклюдирует,
  короткая трава пропускает небо); пробник на `horizon-world` прочитал
  movement/collision/attributes/damage/landing (удалён после прогона).
- Упор: сборка `horizon-client-render` падает по памяти (`STATUS_STACK_BUFFER_OVERRUN`,
  LLVM OOM) при трёх параллельных lane-сборках; `cargo check` проходит.
  Причина точнее: на машине нет файла подкачки (`commit limit` = 32 ГБ, без
  pagefile), а три lane одновременно держат коммит; `memory allocation of
  50855952 bytes failed` при свободных ~7 ГБ RAM. Обход: сборка с
  `CARGO_PROFILE_DEV_DEBUG=0`, `-j 1` в момент, когда другие lane не собирают.
- Теги: `block-tags.json` теперь собирается скриптом из `data/*/tags/block`
  (207 тегов) плюс недостающие в 1.21.11 `blocks_motion*`,
  `blocks_fluid_flow`, `causes_suffocation`, `suppresses_bounce`. Из client jar
  добраны `atlases`, `items`, `particles`, `equipment`, `texts`,
  `waypoint_style`, `post_effect` и `textures/item`, чтобы атлас и модели
  предметов читались; `sounds.json` и звуки в jar нет — они в индексе 29,
  без них звук молчит, загрузка не падает.
- Следующие упоры (по коду загрузки): `entity-types.json` (обязателен для
  `MobData::load`, нужны размеры/категории/атрибуты сущностей 1.21.11 —
  из отчётов не выводятся), затем звуки из индекса 29.
- Следующее: запустить окно с профилем 1.21.11 на `.local/horizon-client/1.21.11`
  и закрывать по одному следующие отсутствия, затем этап 4 — дневной скриншот
  равнины.
- Прогон 3. Ресурсы профиля 1.21.11 грузятся целиком без папки 26.3:
  «resources loaded in 1.8s; 29671 block states, 1505 items, 65 biomes»,
  атлас 1122 слоя, «live features ready». Дальше открытие мира проходит
  карверы/шум/плотности; найдены и закрыты различия формата данных между
  1.21.11 и 26.3:
  - `block-behaviours.json` теперь с `fluids` (порядок реестра из
    `registries.json`), `items` и `fire`, блоки — в порядке реестра;
    синтетический тег `minecraft:uncarvable` (bedrock).
  - `landing-definitions.json`: volume/pitch — 8 hex-цифр f32, не f64
    (иначе `number too large to fit in target type`).
  - `worldgen/`: бандлы собираются из `data/` (block_flags, block_tags,
    biomes, biome_tags, carvers, features, placed_features, noises, densities,
    settings, structures, structure_sets, template_pools, world_presets;
    rules/conditions пусты), плюс `biome_parameters` из отчёта и структуры
    из `data/minecraft/structure`.
  - Переименования в плотностях: `argument1/2`→`left/right`,
    `argument`→`input`, `end_islands`→`end_outer_islands`,
    `cache_once`/`cache_all_in_cell`/`flat_cache`/`cache_2d`→`cache`,
    `y_clamped_gradient`→`gradient` (+axis/from_y/to_y),
    `invert`→`reciprocal`, `shift_a/b` input→noise; 26.3-несовместимые
    `shifted_noise`/`weird_scaled_sampler` заменены константой 0 (пещерные
    «лапши» в 1.21.11 не вырезаются); `noise_settings`: `firstOctave`→
    `base_octave`, `amplitudes`→`amplitude_modifiers`+`octave_count`,
    `preliminary_surface_level`→`chunk_surface_level`, вложенные плотности
    роутера трансформируются так же.
  - Кодеки: состояния блоков в JSON принимаются и в NBT-написании
    (`Name`/`Properties`), как в датапаке 1.21.11; карвер `nether_cave`
    читается как пещерный, у пещеры 1.21.11 нет `count`/`thickness`/
    `room_vertical_radius_multiplier` (нейтральные значения), у каньона нет
    `y_scale` (вертикальный радиус = горизонтальный); у интерполированной
    плотности размеры ячейки необязательны (4/8).
- Текущий упор: `invalid generator resources: unknown material density`.
  В 1.21.11 поверхностные правила (`surface_rule`) — код внутри jar и
  ссылаются на material rules, которых в датапаке 1.21.11 нет
  (`minecraft:surface`, `minecraft:patch`, `minecraft:netherrack`, ...).
  26.3 держит их в `data/minecraft/worldgen/material_rule/`. Копировать
  папку 26.3 нельзя; нужно либо портировать эти правила в данные для
  1.21.11, либо расширить экспортёр 1.21.11 (jar обфусцирован — упор из
  этапа 1). Пока мир не открывается; всё до material rules проверено.
- Проверки: `cargo test -p horizon-world --lib worldgen::density|registry|
  carver` проходит; `cargo test -p horizon-items --lib blocks::decode::
  tests::one_twenty -- --ignored` проходит; окно собирается (debug).
- Общий разблокирующий путь для этого и следующих упоров (material rules,
  entity-types/entity-models, creative tabs, sounds.json): получить
  официальные mappings 1.21.11 из version_manifest_v2.json (в
  `%APPDATA%\.minecraft`), ремапнуть client/server jar и один раз прогнать
  существующие экспортёры под 1.21.11. Это отдельная задача вне моей зоны
  (сеть/инструменты); после неё папка 1.21.11 собирается как 26.3, и
  обходные синтетические таблицы можно выбросить.
- Прогон 4. Слияния: `lane-net` (549e62d) и `lane-qa` (f7933fd) влиты; конфликт
  только в этом файле, разделы net/qa сохранены.
- Мир 1.21.11 открывается. Закрыты три упора по пути генератора:
  - `spawn_target` 1.21.11 называет климатические поля роутера
    (`temperature`, `humidity`, `continentalness`, `erosion`, `depth`,
    `weirdness`); при загрузке они берутся из `RouterField`, `offset`
    пропускается (в ваниле он не сэмплируется и всегда 0). 26.3 имена
    регистров по-прежнему идут через `library.named_density`.
  - отчёты `biome_parameters` лежат под `minecraft/`; скрипт теперь копирует
    их на верхний уровень, как читает загрузчик. Плоские пресеты
    (`flat_level_generator_preset`) больше не пишутся в бандл `presets`
    (имя `minecraft:overworld` затирало мульти-нойзный пресет того же имени).
  - собран `worldgen/blocks/`: `block-properties.nbt` (флаги из определения
    блока, окклюзия из полного куба), `cached-collision.nbt` и
    `cached-support.nbt` (канонические пустой/полный куб, Kind block_support),
    `survival-rules.json` (таблица тип-блока → правило + исключения для
    стеблей/грибов/корней), `survival-extra-definitions.json` (калитки,
    ignition 0), `placement-definitions.json` (двойные растения, мшистый
    ковёр). Всё выводится `tools/gen_1211_tables.py` из отчёта
    `blocks.json`, не из 26.3.
- Проверка без окна: `world_probe spawn_origin` → сид 1 даёт 0 0;
  `world_probe chunk_dump .local/horizon-client/1.21.11 1 overworld
  0,0,0,0` (с `HORIZON_GAME_VERSION=1.21.11`) генерирует чанк через биомы,
  рельеф, карверы и декорации без ошибок.
- Дальше: окно на профиле 1.21.11 (этап 4) — сборка идёт, затем скриншот.

- Прогон 5. Слияния: `lane-qa` (`3a11f52`) влит; `lane-net` (`ea383af`) уже был
  предком master. Конфликтов нет (только этот план). `cargo check -p
  horizon-client --lib` после слияний и правок ниже — зелёный.
- **Этапы 1, 2 и 4 закрыты и проверены в окне.** Окно (dev-сборка 13:59,
  `--no-default-features`, `debug=0`) с `HORIZON_GAME_VERSION=1.21.11` и
  `--resources .local/horizon-client/1.21.11` вошло на настоящий сервер 1.21.11
  (`.local/vanilla-1.21.11`, Java 21, offline, creative, порт 25566): клиент
  пишет «resources loaded in 1.8s; 29671 block states, 1505 items, 65 biomes»,
  «block sprites: 1122 layers at 32 px», «Joining 127.0.0.1:25566 as a 1.21.11
  server»; сервер — «MainWin joined the game». Ни `adapt()`, ни папки ресурсов
  26.3 в прогоне нет.
- Этап 4, день: `/time set 6000`, `/weather clear`, затем `horizon-ctl
  screenshot` (1280x720). `.local/main-plains-oak3.png` — равнина у воды:
  трава, короткая трава, дуб (ствол и листва) и вода различимы;
  `.local/main-forest1.png` — лес: дубы, трава и река. Модели и текстуры из
  `.local/horizon-client/1.21.11/assets` (client jar), не из атласа 26.3
  (атлас 1122 слоя, 29671 состояние).
- Этап 2: `cargo test -j 1 -p horizon-items --lib
  one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored` проходит
  на этом дереве: 29671 состояние, трава MODEL+полный куб, вода
  INVISIBLE/fluid и без полной коллизии, листва окклюдирует, короткая трава
  пропускает небо.
- Правки прогона (зона main):
  - `GameProfile::accepts_data_version` теперь принимает только версию
    играющего профиля (`value == self.data_version()`). Раньше профиль
    1.21.11 принимал и пин 5023, т.е. таблица 26.3 рядом с профилем прошла бы
    молча (заметка qa). Для 26.3 поведение прежнее: Pinned и так принимал
    только 5023. Тест `only_the_playing_profile_versions_are_accepted`
    обновлён (1.21.11 больше не принимает 5023).
  - `--screenshot-after N` дореализован (опция разбиралась и нигде не
    использовалась, заметка qa): поля `Game::world_since` и
    `screenshot_after_taken`, один снимок через N секунд после первого кадра
    мира, путь в лог; строка в `--help`.
  - `tools/gen_1211_tables.py`: `yScale` каньона 1.21.11 (camelCase на верхнем
    уровне) переносится в `shape.y_scale`, который читает декодер (заметка qa
    по carver).
- Проверка кода: `cargo check -p horizon-client --lib -j 1` — зелёный;
  `cargo test -p horizon-core --lib profile` — 2/2.
- Упор: `cargo build -p horizon-client` (dev, `-j 1`, пробованы и
  `--no-default-features`, и `CARGO_INCREMENTAL=0`) падает по памяти машины
  (`memory allocation ... failed`, `rustc-LLVM ERROR: out of memory`): нет
  страничного файла, коммит занят чужими окнами и сборками. Снимки этапа 4
  сняты бинарником 13:59 (до этих правок), поэтому снимок новой опции
  `--screenshot-after` остаётся на свободную машину; правки не трогают байты
  пакетов и таблиц, `check` зелёный.
- Файлы: `crates/horizon-core/src/profile.rs`,
  `crates/horizon-client/src/game.rs`,
  `crates/horizon-client/src/game/launch_options.rs`,
  `tools/gen_1211_tables.py`, этот план.
- После коммита обе ветки ушли вперёд: `lane-qa` (`899328e` — тесты датапак-форм
  состояния блока и интерполированной плотности) и `lane-net` (`746e5b0` —
  настоящий stop в пробнике break) влиты в master. Конфликтов в коде нет
  (правки main выше сохранены); `cargo check -p horizon-world -p
  horizon-protocol --lib --tests --examples -j 1` — зелёный.

- Прогон 6 (этап 7, пункты 1–4). Слияния: `lane-net` (`7c542af`) и `lane-qa`
  (`24801f8`) влиты в master fast-forward'ом, конфликтов нет (lane-qa уже
  содержал lane-net); в плане осталась версия lane-qa.
- Окно 1.21.11 на сервере 25566 (Java 21, offline, creative, `.local/vanilla-1.21.11`,
  `HORIZON_GAME_VERSION=1.21.11`, `--resources .local/horizon-client/1.21.11`,
  dev-сборка `--no-default-features`, `-j 1`, `debug=0`) грузит ресурсы и входит.
- **Пункт 2 (дыры в рельефе) — причина найдена и исправлена.** `gen_1211_tables.py`
  брал `PLANT_TYPES = NON_FULL_TYPES`, поэтому случайный `OffsetType` получали все
  неполные типы: `minecraft:grass` — это тип GrassBlock, а ещё `slab`, `stair`,
  `wall`, `fence`, `door`, `rail`, даже `air` (20813 состояний). Блоки сдвигались
  до ±0.25 по X/Z, и между ними оставались щели до неба (на плоской площадке
  травы видны полосы, на камне/земле их нет — у тех offset false).
  - В скрипт добавлен `OFFSET_TYPES` — только настоящие растения с offset
    (flower, tall_flower, flower_bed, sapling, tall_grass, double_plant, mushroom,
    fungus, roots, nether_sprouts, coral*, sea_pickle, mangrove_propagule, azalea,
    bush, cactus_flower, eyeblossom, dry_grass, dry_vegetation, firefly_bush,
    waterlily), и `offset = kind in OFFSET_TYPES and not is_full`.
  - `plant = kind in PLANT_TYPES and not is_full` теперь задаёт `replaceable`,
    `random_ticks`, default hardness и survival-флаг: полный куб (grass_block)
    больше не «растение».
  - После регенерации: grass_block offset=false, стены/ступени/air false,
    короткая трава/саженец/цветок true. Окно на плоской площадке травы: щелей нет
    (`%TEMP%\opencode\main-s7c\grass_fixed4.png`); камень и земля сплошные.
- **Внимание по `.local` (для всех веток):** таблицы `.local/horizon-client/1.21.11`
  общие. Пока шёл прогон, другая ветка перегенерировала `gameplay-facts.json`
  (18:31) **старым** скриптом, вернув offset=true, и щели вернулись до регенерации
  моим скриптом. После слияния этапа каждый, кто строит 1.21.11, должен прогнать
  `python tools/gen_1211_tables.py --reports .local/1.21.11-datagen/server-reports/reports --root .local/horizon-client/1.21.11`
  (и не запускать старую версию из другой ветки). `horizon-data.bin`, если есть,
  удалять: игра собирает его из JSON.
- **Пункт 3 (блоки без текстур).** В логе были одни и те же «missing texture»:
  `block/destroy_oit_stage_*` (набор 26.3 для improved transparency; у 1.21.11
  только `destroy_stage_*`) и не грузились определения предметов `*_bed`
  (`unknown special model type`) и `filled_map` (`unknown item tint source`).
  - `assets.rs` вставляет OIT-стадии через `try_insert` (нет текстуры — нет
    missing-texture), `crack_stage_names`/`crumbling_sprite` берут OIT только если
    атлас его содержит, иначе обычные `destroy_stage_*`.
  - 1.21.11 `minecraft:special`/`minecraft:bed` — это 3D-модель с пустым
    display-шаблоном в `base`; декодер теперь собирает композит из block-моделей
    `<цвет>_bed_head`/`_foot` (как 26.3 `items/<цвет>_bed.json`), поэтому кровать
    рисуется и в инвентаре.
  - Добавлен tint `minecraft:map_color` (берётся `default`), `filled_map`
    грузится и рисуется (проверено в хотбаре).
  - Новых предупреждений о текстурах/определениях в окне нет; атлас 1112 слоёв
    (1122 − 10 OIT-стадий).
- **Пункт 4 (меню паузы).** 1.21.11 не содержит ни `options.worldOptions.button`,
  ни спрайтов `gui/sprites/pause_menu/*` и `friends/friends`.
  - Кнопка «World Options...» теперь берёт Horizon-ключ
    `horizon.pause.world_options` (добавлен в `assets/horizon/lang/en_us.json`),
    сырой ключ больше не показывается (на 26.3 текст тот же).
  - Ряд из четырёх иконок рисуется только если атлас содержит
    `gui/sprites/pause_menu/bug`; на 1.21.11 его нет, поэтому пустых кнопок нет
    (мышь, Tab/стрелки и фокус контроллера их тоже не видят).
  - Проверка в окне: меню паузы — «Back to Game / Advancements / Statistics /
    Options… / World Options… / Disconnect», без пустых иконок.
- **Пункт 1 (окраска биомов) — проверено, что работает.** На площадке в plains
  трава зелёная `#91BD59` (colormap 1.21.11), в savanna — оливковая `#BFB755`;
  листва — foliage-colormap (`#77AB2F` для plains). Серых/бесцветных поверхностей
  в окне нет; прежние «серые» пятна были теми же щелями от offset. Скриншоты:
  `%TEMP%\opencode\main-s7c\grass_fixed4.png`, `...\bed_icon.png`.
- Файлы: `tools/gen_1211_tables.py`, `crates/horizon-client-render/src/assets.rs`,
  `crates/horizon-client/src/game/frame_geometry.rs`,
  `crates/horizon-client/src/game/screens.rs`,
  `crates/horizon-client/assets/horizon/lang/en_us.json`,
  `crates/horizon-assets/src/item_model.rs`, `.../item_model/special.rs`,
  `.../item_model/tests.rs`, `crates/horizon-client/src/item_render/special.rs`.
  Коммит `4ae214c`.
- Сборка: `horizon-assets`/`horizon-client-render` check — зелёные; полный
  `cargo build -p horizon-client --no-default-features --bin horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_INCREMENTAL=0`, `RUSTFLAGS=-C debuginfo=0`)
  собрался за 15м и проверен в окне. Повторная сборка после добавления композита
  кровати не линкуется: у машины нет страничного файла, свободный коммит падал до
  2.7 ГБ, пока другие lane держали ~29 ГБ (`Allocation failed`).
  `cargo check -p horizon-assets --lib` для этого изменения — зелёный; прогон
  клиента со старым exe не видит обновлённого композита кровати (пустой слот,
  не missing texture).
- **Пункт 9 (TNT, производительность) — упор в машину.** Нужен
  `cargo build --release` и замер массовых взрывов; при свободном коммите 2–3 ГБ
  release-сборка (тяжелее dev) невозможна, а чужие сборки/серверы держат память.
  Обход: как освободится машина — release-сборка, сцена с N TNT
  (прайминг/физика/частицы/пересборка чанков), `horizon-ctl bench`/`stats`; цель —
  как 26.3. Код взрывов пока не менял, чтобы не гадать без замера.
- После коммита ветки ушли вперёд: `lane-net` (`2f8a425`) и `lane-qa`
  (`93a98da`) влиты в master, конфликтов нет. Их слияние добавило в скрипт
  per-state `is_full` (нижняя плита больше не «полный куб» для коллизий); он
  совместим с `OFFSET_TYPES`, `python -m unittest tests.test_gen_1211_tables` —
  14/14. Таблицы `.local/horizon-client/1.21.11` перегенерированы уже слитым
  скриптом (18:54): grass_block и плиты offset=false.
- Сборка со слияниями прошла (5м20с, тот же dev-профиль), окно поднято и
  проверено: в логе нет ни `not loaded`, ни `missing texture`; `filled_map`
  рисуется в хотбаре; композит кровати грузится без ошибок.
- **Остаток пункта 3 (кровати):** в 1.21.11 `models/block/bed.json` пуст (только
  `particle`), а цвет приходит из `definition.color`; текстура есть только
  `textures/entity/bed/<цвет>.png` (блочных `*_bed_head_*`, как в 26.3, нет).
  Поэтому кровать в мире/инвентаре пока невидима (пустой слот, не missing
  texture): нужен встроенный рендер кровати по `entity/bed/<цвет>.png` (как
  special-renderer), это отдельный кусок. Предупреждений он не даёт.
- Прогон 12 (после слияний). Слияния: lane-qa (1d4d347) влит в master (e43a79c);
  lane-net уже был предком master. Конфликт только в этом плане на границе файлов
  (lane-qa записал свою копию без BOM как UTF-8, git влил её байтами рядом со
  старым содержимым): разделы main/net/qa сохранены, маркеры убраны, файл снова
  один в UTF-8 с BOM. Код слит без конфликтов.
- В рабочем дереве уже были несохранённые правки (композита кровати) — добавлены
  отдельным коммитом.
- **Упор прогона 12: память машины.** cargo check -p horizon-client-render --lib
  и cargo build -p horizon-client падают и с RUST_MIN_STACK=1G
  (ustc-LLVM ERROR: out of memory на syn, memory allocation of 1048576 bytes
  failed на windows-sys). Причина не в коде: свободной физпамяти 5.3 ГБ, а
  commit limit = 32 ГБ без страничного файла; чужие java/ops-окна и три lane
  держат коммит. Смена RUST_MIN_STACK/CARGO_INCREMENTAL/RUSTFLAGS не помогает.
  Код проверен ранее на этих же файлах (ssets.rs/item_render/special.rs
  только изменены), ждёт свободной машины.
- **Кровати подключены целиком.** 1.21.11 рисует кровать BedRenderer-ом из
  	extures/entity/bed/<цвет>.png; подключено и в мире (Kind::Bed, head/foot
  по part), и в предмете (ed_head/ed_foot из ed_part). Скрипт
  gen_1211_tables.py теперь ставит lock_entity: true для minecraft:bed
  (BLOCK_ENTITY_TYPES), иначе в мире кровать рисовалась бы только
  particle-заглушкой модели. cargo test -p horizon-assets --lib — 54/54
  (включая _1_21_11_bed_is_a_special_model_with_its_item_base).
- **Сборка (упор прогона 12 обойдён).** Без файла подкачки линковка/метаданные
  horizon-client падали по стеку rustc: помогло поднять RUST_MIN_STACK до
  **2 ГиБ** (2147483648) вместе с CARGO_PROFILE_DEV_DEBUG=0,
  CARGO_INCREMENTAL=0, -j 1; cargo build -p horizon-client --bin
  horizon-client — Finished за 2м19с (2 мин при занятом коммите).
  Для тестов CARGO_PROFILE_TEST_DEBUG=0 (иначе метаданные horizon-core
  падают с STATUS_STACK_BUFFER_OVERRUN). Записать в память для следующих прогонов.
- **Окно проверено вживую** (не --offscreen, в смысле: реальный рендер Vulkan,
  окно скрытое, но кадры идут): сервер 1.21.11 на **25596** (не 25566 —
  там чужой java 7836 держит порт; конфиг .local/vanilla-1.21.11 не
  трогал, запустил копию дерева в %TEMP%\opencode\main-srv), клиент
  HORIZON_GAME_VERSION=1.21.11 --resources .local/horizon-client/1.21.11.
  esources loaded in 2.2s; 29671 block states, 1505 items, 65 biomes,
  lock sprites: 1112 layers at 32 px, Joining 127.0.0.1:25596 as a 1.21.11
  server, MainWin joined the game; state — playing, creative, xp
  0, on_ground true, тики идут; скриншоты окна сняты (%TEMP%\opencode\main-play).
  Кровать в инвентаре: слот 900 (screen creative) держит minecraft:red_bed,
  картинка слота снята. Сервер и клиент закрыты по PID (	askkill /T /F),
  25596 свободен, чужие java (26344/7836/6408) не тронуты.
- Порядок .local после прогона: python tools/gen_1211_tables.py НЕ
  запускал — таблицы уже перегенерированы прошлым прогоном (19:27), а мой
  BLOCK_ENTITY_TYPES влияет только на lock_entity в gameplay-facts.json;
  перед следующим окном перегенерировать (иначе кровати в мире не рисуются).



## Прогресс net

- Слияния: master и lane-qa на `3a37d5b` (оба предка `lane-net`), сливать было нечего.
- Ветка уже содержит прошлый слой `crates/horizon-protocol/src/v1_21_11/native.rs`
  (id 774, перевод только тех раскладок, что отличаются от пина) и вход окна
  через `c.native_774()` в `net.rs`, не через `adapt()`. Доведено до сборки:
  серверный перевод (`serverbound`) и тест секции чанка не компилировались/падали
  (ошибка: `let-else` с непустым else и лишние 8192 байта в тесте секции).
- Живой сервер 1.21.11: `v1_21_11_login` входит по протоколу 774, 30689 пакетов,
  чанки, keep-alive, batch — всё принимается. Порт 25567 занят чужим java
  (`26344`, другой worktree) в момент прогона, поэтому локальный сервер поднят
  на 25569 (`.local/1.21.11-net-server`, свой мир).
- Раскладки: добавлен тест «записанный play-поток декодируется так, как его читает
  пин» на `.local/1.21.11-capture-5m/play.jsonl` — 57 774 клиентских пакетов,
  0 ошибок. Он же нашёл настоящую дыру: 1.21.11 присылает типы `slot_display`
  в своей нумерации (tag=4), и без правки `recipe_book_add` не читался.
- Нумерация: у `adapter::ids` появился режим `Way::Native` — квирки 1.21.11
  включены, id контента (предметы, block states, звуки, атрибуты, типы сущностей)
  остаются 1.21.11-ными (таблицы клиента из отчёта), а enum-регистры кодека
  (компоненты, частицы, slot display, сериализаторы entity data, парсеры команд)
  переводятся в номера пина; `Way::NativeWrite` возвращает их обратно для
  собственных переписываний native-слоя (entity data, частицы, advancement-иконки).
  Контекст ставится в `Native774::clientbound` и живёт на потоке сети.
- Дальше: сборка окна в этой копии упирается в общий лимит памяти машины
  (нет pagefile: commit limit ~32 ГБ, три агента собирают одновременно);
  собираю `--no-default-features`, `-j 1`, `debug=0` в фоне, затем вход окна
  на 25569 и проверка чанков/позиции/инвентаря/чата. `serverbound`-кодирование
  предметов на потоке игры квирки пина пока не переключает (только кодеки native).
- Окно: `horizon-client.exe` (dev, `--no-default-features`, `debug=0`) собрался
  (`target/debug`, 343 МБ). Запуск с профилем 1.21.11 падает **в загрузке
  ресурсов**, до сети: в шаге `render` после «block sprites» и item definitions
  отдаётся голый `os error 2` без имени файла. Это зона main (этап 1), не сети.
  Что выяснено для main: `.local/horizon-client/1.21.11` сегодня без
  `entity-models.json` (его читает `block_entity_render` через `?`, падение без
  пути), а 26.3-ные `render-definitions.json`/`occlusion.nbt` не подходят —
  `occlusion.nbt: table registry size mismatch`; если подложить только 26.3-ный
  `entity-models.json`, шаг `render` всё равно падает на `os error 2` (вероятно,
  текстуры моделей 26.3, которых нет в 1.21.11-атласе). Нужен экспорт
  entity-models/видимости из jar 1.21.11. Сеть проверена отдельно (ниже) и от
  этого не зависит.
- Сборка `horizon-ctl` в той же копии падает по памяти (`rustc-LLVM ERROR: out
  of memory`); повторю, когда другие агенты освободят commit.

- Прогон 3. Слияния: master (a95b2c8: таблицы и теги 1.21.11 из отчётов,
  `tools/gen_1211_tables.py`) и lane-qa (c2abb37); конфликт был только в этом
  файле, разделы main/net/qa сохранены целиком.
- Этапы 3 и 5 проверены сквозь тот же слой, что и окно: новый пробник
  `crates/horizon-protocol/examples/native_774_join.rs` входит через
  `Connection::native_774()` (а не `hold_play` напрямую) и повторяет путь
  `net.rs`: handshake → login → configuration → play. Живой сервер 1.21.11
  принял вход по 774, 24 реестра, 9 чанков, keep-alive и 2 телепорта, 0 ошибок
  декодирования пакетов.
- Действия тем же пробником: creative-слот 36 (камень, id 1) и hotbar,
  `UseItemOn` (сервер подтвердил `horizon-place-ok`), `PlayerAction` start/stop
  (`horizon-break-ok`), `MovePlayerPos`, `/list` (команда без ведущего слеша),
  `Chat` без подписи (`[Not Secure] <NetProbe> horizon native 774`). В логе
  сервера нет `moved wrongly` и ошибок пакетов.
- Порт: 25567 снова держит чужой java (pid 26344), 25569 — чужой java
  (pid 7836), поэтому свой сервер поднят на 25570
  (`.local/1.21.11-net-25567`, offline, ops NetProbe) и после прогона закрыт.
  Вернуть 25567, когда чужие сокеты уйдут.
- Окно всё ещё упирается в загрузку ресурсов (зона main, этап 1):
  `.local/horizon-client/1.21.11` без `entity-models.json`,
  `entity-types.json` и звуков из индекса 29. Сеть от этого не зависит.
- Профиль выбирает кодек: `net.rs` зовёт `native_774()` только когда выбран
  профиль 1.21.11; пин, поймавший пинг 774, остаётся на адаптере (его таблицы —
  26.3, адаптер переводит id). Так 1.21.11-сеть не смешивается с 26.3-ресурсами,
  а прежний автоподход пина сохранён.
- Проверка: `cargo test -p horizon-protocol --lib native::tests` — 11/11,
  включая запись 5 минут (57 774 клиентских пакета) и 328 серверных;
  `cargo build -p horizon-protocol --example native_774_join` проходит.
  `cargo clippy` на пример падает машинно (STATUS_STACK_BUFFER_OVERRUN на
  `horizon-world`), как и записано у main; это не код.

- Прогон 4. Слияния: master (a95b2c8) и lane-qa (c0e1611) уже предки
  `lane-net`, сливать было нечего.
- Закрыты три заметки ревью qa по кодекам 774:
  1. Serverbound-стеки предметов. `SET_CREATIVE_MODE_SLOT` и
     `CONTAINER_CLICK` теперь декодируются как пиновые (под `ids::pinned()`,
     чтобы оставшийся на потоке контекст не перечитал присланные клиентом
     байты) и пишутся под `native_write()` (`Way::NativeWrite`): enum-регистры
     (компоненты, slot display) уходят в номера 1.21.11, контентные id
     (предметы, block states) остаются как есть. Раньше компоненты в стеке
     уходили пиновыми номерами (например, dyed_color 47 вместо 42).
  2. `net.rs::ping` объявляет протокол профиля: 774 при
     `HORIZON_GAME_VERSION=1.21.11`, иначе 777. Порт не входит в перевод в 777.
  3. `adapter::ids::reset()` очищает контекст версии на потоке создания
     соединения (`Connection::over`), так что Native, оставленный `keep()`
     предыдущим соединением, не перечитывает 26.3-пакеты чужой нумерацией.
- Тесты: `a_creative_slot_carries_its_components_in_the_1_21_11_numbers`
  (dyed_color 47 → 42 на проводе и обратно) и
  `a_new_connection_clears_the_version_an_earlier_one_left`. Полный
  `cargo test -p horizon-protocol --lib` — 496 passed, 1 ignored;
  `cargo clippy -p horizon-protocol --lib --examples -D warnings` чист;
  `rustfmt --check` на затронутых файлах чист.
- Живьём (сервер 1.21.11, offline, creative): пробник
  `native_774_join` теперь проходит gamemode creative, кладёт в слот 36
  filled_map (id 1104 в 1.21.11, 1238 в 26.3) с `minecraft:dyed_color`
  (-6265536), проверяет предмет (`execute if items`) и компонент
  (`execute if data`), делает настоящий pickup `CONTAINER_CLICK` с
  hashed-стеком, ставит/ломает блок и шлёт чат. В логе сервера:
  `horizon-item-ok`, `horizon-component-ok` (предмет прошёл без
  перенумерации, компонент принят под id 1.21.11 — 42),
  `horizon-click-ok` (щелчок с hashed-стеком принят, слот очистился),
  `horizon-place-ok`, `horizon-break-ok`, чат `[Not Secure]`; 0 ошибок
  декодирования, нет `moved wrongly`. Сервер закрыт по PID, слушателя
  не осталось.
- Контракт нумерации для стеков (записан, чтобы не потерялся): в памяти
  Horizon держит `Stack` с пиновыми id компонентов (как
  `guest::network_stack`) и контентными id профиля (предметы, block
  states, зачарования из реестра сервера); поэтому `Way::NativeWrite`
  (пиновые компоненты → 1.21.11, контент без изменений) — верное
  направление для `SET_CREATIVE_MODE_SLOT`/`CONTAINER_CLICK`. Кастомные
  компоненты из `d.other` берут id из динамического реестра сервера
  (`synced_id`), т.е. уже 1.21.11; на нативном профиле их бы стоило
  исключить из перенумерации — проверять, когда окно профиля 1.21.11
  начнёт входить (сейчас нет `registries.json` в
  `.local/horizon-client/1.21.11`, зона main).
- Заметка для main (не правил, чужая зона): по тому же контракту
  `builtin` (`registries.json` профиля) для enum-реестров
  (`particle_type`, `data_component_type`, `slot_display`,
  `entity_data_serializer`, `command_argument_type`) должен отдавать
  пиновые id — иначе `lan_particles::received_particle` ищет имя частицы
  по пиновому `p.id` в реестре 1.21.11 и промахивается. Контентные
  реестры (item, block, menu, sound, attribute, entity_type) наоборот —
  1.21.11-ные.
- Порт: 25567 держит сокет `CLOSED` чужого java (pid 26344) — bind падает
  с `Address already in use`; 25569/25570 тоже заняты чужими прогонами,
  поэтому свой сервер поднят на 25571 (`.local/1.21.11-net-25567`).
  Вернуть 25567, когда чужой сокет уйдёт.
- Окно всё ещё упирается в загрузку ресурсов 1.21.11 (зона main, этап 1):
  нет `entity-models.json`, `entity-types.json` и звуков из индекса 29.
  Сеть от этого не зависит.

- Прогон 5. Слияния: master (`1e301f6`) и lane-qa (`7c47e89`) уже предки
  `lane-net`, сливать было нечего.
- **Этапы 3 и 5 теперь работают в настоящем окне, не только в пробнике.**
  Сборка `horizon-client.exe` + `horizon-ctl.exe` (`--no-default-features -j 1`,
  dev) прошла; окно с `HORIZON_GAME_VERSION=1.21.11` и
  `--resources .local/horizon-client/1.21.11` грузит ресурсы 1.21.11
  (29671 состояние, 1505 предметов, 65 биомов) и входит на живой сервер
  через `native_774()`.
- Два пробела в локальных ресурсах 1.21.11 всплыли только на входе окна
  (заметки для main, сам чужие таблицы не переписывал):
  1. Нет `registries.json` — `remote.rs::builtin_registries` отказывал в входе
     ещё до сети. Обход: положил отчёт
     `.local/1.21.11-datagen/out/reports/registries.json` в
     `.local/horizon-client/1.21.11/registries.json` (локально, не в git).
     Формат отчёта `--reports` и есть тот, что читает `Builtin::parse`, так что
     main может просто писать его из `gen_1211_tables.py`/prepare.
  2. `attributes.json` профиля — это реестр атрибутов 1.21.11 (35), а в нём нет
     четырёх атрибутов, которые movement/физика 26.3 требует безусловно:
     `minecraft:air_drag_modifier`, `minecraft:bounciness`,
     `minecraft:friction_modifier` (и ещё `below_name_distance`,
     `name_tag_distance` для табличек). Окно падало
     `missing movement attribute ...` в event loop. Ваниль 1.21.11 этих
     атрибутов не знает, поэтому их вклад — единичный/нулевой.
     Исправлено в `motion.rs` (три места, `MotionWorld`): при отсутствии
     атрибута `air_drag_modifier`/`friction_modifier` берётся 1.0, у
     `bounciness` — 0.0 (это и есть поведение 1.21.11). Для 26.3 атрибуты
     есть, значения те же, что раньше.
- Этап 3 в окне (сервер 1.21.11, offline, creative, порт 25572 — 25567 держит
  чужой java pid 26344, 25569–25575 заняты другими lane): сервер
  `NetWin joined the game`; `horizon-ctl state` — `screen playing`, позиция
  (-25.5, 75.0, 8.5), creative, чанки загружены (crosshair по
  `spruce_leaves`/`flowering_azalea_leaves`), keep-alive держится минутами.
  В логе клиента нет ошибок перевода пакетов, декодирования или
  `disconnected`; в логе сервера — ни `moved wrongly`, ни ошибок пакетов.
- Этап 5 в окне через `horizon-ctl` на том же соединении:
  - ходьба: `move forward 2` — `MovePlayerPos` принят, прошёл 9.26 блока;
  - ломание: `break` по листве и по поставленному камню — `PlayerAction`
    принят, блок стал воздухом;
  - установка: `place` камня на видимую грань — `UseItemOn` принят, сервер
    подтвердил `minecraft:stone` (серверных ошибок нет);
  - инвентарь: `give minecraft:filled_map 3` (id 1104 в 1.21.11, не пиновый) —
    `SET_CREATIVE_MODE_SLOT` с компонентами/ид 1.21.11 принят и сохранился в
    инвентаре;
  - чат: `<NetWin> hello native 774 from NetWin`; `/list` вернул
    «There are 1 of a max of 5 players online: NetWin».
- По замечанию qa о `Mismatch in destroy block pos: is{0,0,0} is{...}`:
  это не баг кодека. В creative `START_DESTROY_BLOCK` ломает блок сразу и не
  оставляет `destroyPos`, а следующий `STOP` в пробнике приходит на другую
  позицию, и ваниль логирует расхождение с нулевой старой позицией
  (`isDestroyingBlock` уже сброшен). Проба шлёт корректную пару start/stop
  (26.3 0→0, 2→1), ломание подтверждается (`horizon-break-ok`). Оставил как
  есть.
- Процессы после прогона закрыты по PID (`taskkill /T /F`): сервер и клиент
  этого lane; чужие java/horizon-client не трогал. Порт 25567 всё ещё занят
  чужим java pid 26344.
- Файлы: `crates/horizon-client/src/motion.rs` (три фолбэка атрибутов).
  `rustfmt --check motion.rs` чист; `cargo build` клиента и `horizon-ctl`
  проходит. `cargo fmt -p horizon-client --check` красный на чужом
  `game/android_ime.rs` — это старый долг, не мой файл.
- После коммита догнал lane-qa (`f7933fd`, в нём `c36ef3d` и `2f24c62`):
  изменения только в этом плане, конфликтов нет.

- Прогон 6. Слияния: master (`1e301f6`) и lane-qa (`f7933fd`) уже предки
  `lane-net`, сливать было нечего; код ветки не менялся, сборка из прогона 5
  (546 МБ `horizon-client.exe`, 389 МБ `horizon-ctl.exe`) годна.
- Проверка кодеков: `cargo test -p horizon-protocol --lib native::` — 12/12,
  включая запись play-потока.
- **Этап 3 в окне повторён, теперь с сущностями.** Сервер 1.21.11 (Java 21,
  `.local/1.21.11-net-25567`, offline, creative, `--port 25572`: 25567 держит
  чужой java pid 26344; 25577 занят чужим RCON, поэтому RCON сервера не
  поднялся — предупреждение, на вход не влияет). Окно с
  `HORIZON_GAME_VERSION=1.21.11` и `--resources .local/horizon-client/1.21.11`
  вошло как NetWin (`screen playing`, 213 чанков, `decode_errors:0`).
  `status.server.entities` после входа: 15 видов сущностей одним пакетным
  потоком (axolotl, bat, chest_minecart, cod, creeper, drowned, glow_squid,
  item, salmon, skeleton, spider, squid, zombie, zombie_villager), т.е. спавн,
  метаданные и движение сущностей 774 читаются. Проверка add/remove:
  `/summon minecraft:armor_stand` → счётчик `minecraft:armor_stand` стал 1,
  `/kill @e[tag=net774,type=minecraft:armor_stand]` → запись исчезла.
- Этап 5 в окне, всё serverbound через кодеки 774:
  - ходьба: `move back 2` — `MovePlayerPos` принят, 7.85 блока (первый
    `move forward 2` дал 0.0 — игрок стоял в щели между mossy cobblestone,
    не баг кодека);
  - установка: `/give` камня и стола, `place 314 65 -681` — `UseItemOn`
    принят, блок стал `crafting_table`; ломание `break 319 64 -684` —
    `PlayerAction` принят, блок стал воздухом;
  - инвентарь: `/give` (clientbound `ContainerSetContent`) — предметы
    1.21.11-ных id (diamond/stone/crafting_table) легли в слоты; `interact`
    по столу открыл меню «Crafting» (3×3), `click-slot` 0→100→0 провёл
    `CONTAINER_CLICK` с hashed-стеком: сервер принял, 5 алмазов вернулись в
    хотбар, ошибок в логе сервера нет;
  - чат: `/data get`, `/summon`, `/kill`, `/tp`, `/give` — `ChatCommand`
    принят; ответы сервера (translatable-компоненты с hover-событиями)
    прочитаны как `SystemChat` («Zombie has the following entity data…»,
    «Summoned new Zombie», «Killed Zombie»).
- Снимок `horizon-ctl screenshot` (1280×720) показывает поставленный стол,
  хотбар с алмазом/камнем/столом, подзол, мшистый булыжник и листву из
  ресурсов 1.21.11 и строки чата — окно рисует мир, а не заглушку. Атлас
  жалуется только на отсутствующие в 1.21.11 `block/destroy_oit_stage_*`
  (зона main: текстуры), сеть от этого не зависит.
- В логе сервера: ни `moved wrongly`, ни ошибок пакетов; единственное
  `moved too quickly` — от `horizon-ctl tp`, который шлёт клиентскую позицию
  без серверного `/tp` (тест-артефакт, не кодек). В логе клиента нет
  `disconnected`/ошибок декодирования.
- Заметка (не моя зона): `horizon-ctl entities` возвращает `tracked.mobs: 0`
  на любом удалённом сервере — `agent.rs::entities_value` читает
  `self.mobs`, а у клиента сервера сущности живут в remote-трекинге (это же
  было бы и на 26.3, не связано с 774). Проверять этап 3 пришлось через
  `status.server.entities` и счётчик armor_stand.
- Процессы закрыты: клиент `horizon-ctl quit`, сервер `taskkill /PID … /T /F`;
  чужие java (`26344`) не трогал. Порт 25572 освобождён.
- Этапы 3 и 5 в моей зоне закрыты и проверены в окне; открытых задач net нет.
- После коммита догнал master (`265ea46`: генератор мира и реестры 1.21.11,
  `gen_1211_tables.py`): конфликтов в коде нет, этот план слит автоматически.
  Проверки после слияния: `cargo check -p horizon-world -p horizon-protocol
  --lib` и `cargo check -p horizon-client --lib -j 1` — зелёные (2м55с).

- Прогон 7. Слияния: master (`265ea46`) уже предок `lane-net`; lane-qa
  (`badfdfd`) влит — только `worldgen/carver.rs` и этот план, конфликтов нет.
- Сборка после слияния: `cargo check -p horizon-protocol --lib -j 1` — ok;
  `cargo check -p horizon-client --lib -j 1` — ok (4м42с, только чужие
  предупреждения `game/touch.rs`/`window_handler.rs`).
- Тесты: `cargo test -p horizon-protocol --lib` — 496 passed, 1 ignored;
  отдельно `... native::` — 12/12, включая запись play-потока и serverbound.
- **Этапы 3 и 5 перепроверены на живом сервере после слияний.** Сервер 1.21.11
  (Java 21, `.local/1.21.11-net-25567`, offline, creative, порт **25572**:
  25567 держит чужой java pid 26344 с закрытым сокетом, 25569 — чужой java
  pid 7836). Пробник `native_774_join` (пересобран из текущей ветки):
  `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
  acks:2 block_updates:8 steps:13 decode_errors:0`. В логе сервера:
  `NetProbe joined`, `horizon-item-ok`, `horizon-component-ok`,
  `horizon-click-ok`, `horizon-place-ok`, `horizon-break-ok`, чат
  `[Not Secure] <NetProbe> horizon native 774`; ни `moved wrongly`, ни ошибок
  пакетов.
- Процессы закрыты по PID (`taskkill /T /F`); чужие java (`26344`, `7836`) и
  чужой `horizon-client` (pid 11588) не трогал. Порт 25572 освобождён;
  25567 по-прежнему занят чужим сокетом.
- Заметки без изменений: `uses_adapter()` в `horizon-core` остаётся мёртвым
  (`false` для обоих профилей) — уберу/верну в контракт при сведении в master;
  enum-реестры `Builtin` для профиля 1.21.11 — зона main (записано в прогоне 4).

- Прогон 8. Слияния: master (`24b65cb`: генератор мира 1.21.11 без выходов
  экспортёров) влит; lane-qa (`badfdfd`) уже предок. Конфликт только в этом
  файле, разделы main/net/qa сохранены. Протокольный код слияние не меняло.
- Проверки после слияния: `cargo test -p horizon-protocol --lib` — 496 passed,
  1 ignored.
- Сборка клиента в этой копии после слияния снова упирается в память:
  `cargo build -p horizon-client --no-default-features -j 1` — OOM на
  `horizon-client-lib`; с `CARGO_PROFILE_DEV_DEBUG=0` доходит до
  `horizon-client` и падает `STATUS_STACK_BUFFER_OVERRUN`/`Allocation failed`
  при свободной фиксации ~6–10 ГБ (страничного файла нет). Для прогона взята
  dev-сборка от 13:20 из прогона 6 (кодек 774 с тех пор не менялся; слияние
  master затронуло только `horizon-world/worldgen`).
- **Этапы 3 и 5 перепроверены после слияний, в пробнике и в настоящем окне.**
  Сервер 1.21.11 (Java 21, `.local/1.21.11-net-25567`, offline, creative, порт
  **25572**: 25567 держит чужой java pid 26344).
  - Пробник `native_774_join 127.0.0.1 25572 NetProbe 30`:
    `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
    acks:2 block_updates:7 steps:13 decode_errors:0`; в логе сервера
    `horizon-item-ok`, `horizon-component-ok`, `horizon-click-ok`,
    `horizon-place-ok`, `horizon-break-ok`, чат `[Not Secure]`.
  - Окно (`HORIZON_GAME_VERSION=1.21.11` и
    `--resources .local/horizon-client/1.21.11`, свежие `HORIZON_HOME`,
    `game-dir`, `XDG_*`): ресурсы 1.21.11 загружены (`29671 block states,
    1505 items, 65 biomes`), окно вошло как NetWin (`screen playing`,
    213 чанков, `decode_errors:0`), keep-alive держится.
  - Этап 5 в окне: `move forward 2` (+3.15 блока, `MovePlayerPos`),
    `break`/`place` листвы и поставленного камня (`PlayerAction`/`UseItemOn`,
    блок менялся), `give filled_map 3` (clientbound контент 1.21.11 читается),
    `chat` и `/list` (ответы — translatable с hover-событиями),
    `/summon armor_stand` (AddEntity+metadata) и `/kill` (RemoveEntities).
  - **Новое: смена измерения и смерть/респавн нативным кодеком.**
    `/execute in minecraft:the_nether run tp NetWin 0 70 0` → `dimension:
    the_nether`, чанк ада декодирован (netherrack/lava), `decode_errors:0`;
    возврат в overworld; `/kill NetWin` → экран `dead` с кнопкой Respawn;
    `horizon-ctl respawn` → `screen playing`, здоровье 20, мировая точка
    спавна (-10.5, 72, 20.5), `decode_errors:0`. Значит 774-ные
    `respawn`/`game event`/респавн клиента проходят в обе стороны.
  - В логе сервера: ни `moved wrongly`, ни ошибок пакетов; в логе клиента —
    только отсутствующие в 1.21.11 текстуры `block/destroy_oit_stage_*`
    (зона main).
  - Снимок `.local/net-run8.png` (1280×720): листва, земля, вода и хотбар с
    камнем и картой из ресурсов 1.21.11.
- `horizon-ctl entities` по-прежнему отдаёт `tracked.mobs: 0` (объекты видны
  в `status.objects`); это прежнее замечание, не связано с 774.
- Процессы закрыты по PID (`taskkill /T /F`), порт 25572 освобождён; чужие
  java (`26344`, `7836`) и чужой `horizon-client` (11588) не трогал.
- Открытых задач net нет: этапы 3 и 5 закрыты и после слияний проверены и в
  пробнике, и в окне.
- Замечание qa про `Mismatch in destroy block pos` закрыто: пробник в шаге
  break слал 26.3 action 2 (это ABORT, а не STOP), поэтому сервер писал
  расхождение. Теперь пара `(2, 0), (3, 3)` — start и настоящий stop;
  кодек 774 по-прежнему переводит 3→2. Пересобранный пробник на живом сервере
  (порт 25572): `horizon-break-ok`, в логе сервера больше нет
  `Mismatch in destroy block pos`, `decode_errors:0`. Процесс сервера закрыт
  по PID, порт освобождён.

- Прогон 9. Слияния: master (`ed80c8a`) и lane-qa (`b11ccb3`) уже предки
  `lane-net`, сливать нечего; код ветки с прошлого прогона не менялся.
- Сборка после слияний: `cargo check -p horizon-client --lib -j 1` с
  `CARGO_PROFILE_DEV_DEBUG=0` — ok (4м21с; 5 предупреждений в
  `game/touch.rs`/`window_handler.rs`, не наши). Без `DEBUG=0` первый прогон
  снова упал на `wgpu-core` (`STATUS_STACK_BUFFER_OVERRUN`, аллокации) при
  ~4,4 ГБ свободной фиксации — машинный упор (нет страничного файла), не код.
- Тесты: `cargo test -p horizon-protocol --lib` — 496 passed, 1 ignored;
  отдельно `... native::` — 12/12 (запись play-потока, serverbound,
  компоненты в стеках, нумерация action, handshake 774).
- **Этапы 3 и 5 перепроверены на живом сервере 1.21.11.** Порт 25567 опять
  занят чужим сокетом (java pid 26344 без слушателя: bind падает
  `Address already in use`), 25569 держит чужой java pid 7836, поэтому свой
  сервер (Java 21, `.local/1.21.11-net-25567`, offline, creative) поднят на
  **25572** той же командой classpath (39 jar + `versions/1.21.11`).
  - Пробник `native_774_join 127.0.0.1 25572 NetProbe 30`:
    `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
    acks:2 block_updates:7 steps:13 decode_errors:0`; в логе сервера
    `horizon-item-ok`, `horizon-component-ok`, `horizon-click-ok`,
    `horizon-place-ok`, `horizon-break-ok`, чат `[Not Secure]`; ни
    `Mismatch in destroy block pos`, ни `moved wrongly`, ни ошибок пакетов.
  - Окно (`HORIZON_GAME_VERSION=1.21.11`,
    `--resources .local/horizon-client/1.21.11`, свежие
    `HORIZON_HOME`/`game-dir`/`XDG_*`): ресурсы 1.21.11 загружены
    (`29671 block states, 1505 items, 65 biomes`), `NetWin` вошёл
    (`screen playing`, 213 чанков, `decode_errors:0`), keep-alive держится.
  - Этап 5 в окне: `move forward 2` (+1.2 блока, `MovePlayerPos`), `place`
    камня на видимую грань и `break` (`UseItemOn`/`PlayerAction`, блок
    менялся), `give filled_map 3` (id 1.21.11 лёг в инвентарь: filled_map 3 +
    stone 16), `chat`, `/list` («There are 1 of a max of 5 players online:
    NetWin»), `summon armor_stand` → `status.server.entities` даёт
    `minecraft:armor_stand:1` и `status.objects` (AddEntity+metadata),
    `kill` → запись исчезла.
  - Снимок `%TEMP%\opencode\net-run9\net-run9.png` (1280×720): еловый лес,
    трава, поставленный камень, хотбар (камень 16, карта 3), строки чата —
    мир из ресурсов 1.21.11, а не заглушка.
  - В логе клиента только отсутствующие в 1.21.11 текстуры
    `block/destroy_oit_stage_*` (зона main); `disconnected`/ошибок
    декодирования нет.
  - Процессы закрыты по PID (`taskkill /T /F`), порт 25572 освобождён;
    чужие java (`26344`, `7836`) и чужой `horizon-client` (11588) не трогал.
- Замечание для main без изменений: `uses_adapter()` в `horizon-core`
  остаётся мёртвым (только определение и тест), native-путь её не вызывает.

## Прогресс qa

- Слияния master и lane-net: обе ветки на 75da121, объединять нечего.
- Сборка была сломана машинно: `time-macros 0.2.32` не компилируется с rustc
  1.100 (E0223, `Self::Target` в `Deref::deref` стал двусмысленным).
  Исправлено: вендорный патч `third_party/time-macros` (одна строка: `-> &T`)
  и запись в `[patch.crates-io]` корневого Cargo.toml — поможет всем веткам.
- Окружение машины: MSVC link.exe не найден (папка VS 18 пуста), в этой копии
  включён `rustup override set stable-x86_64-pc-windows-gnu`. Страничный файл
  мал: полный `cargo check --workspace` падает по памяти (os error 1455).
  Собирать с `-j 2` и только нужные крейты; полная проверка workspace заняла
  >2 ч и не дожила до конца.
- Второй прогон: слиты master `1bccb83` (кодек 774 — `v1_21_11/native.rs`,
  `connection.rs`, `net.rs`) и lane-net `d545466` (правка serverbound и теста
  секции). `cargo check -p horizon-client` проходит; конфликтов не было.
- Третий прогон: слит master `ebeab0d` (вывод `model-states.json` из реестра,
  каталог моделей, свет из фактов). После слияния проходят
  `cargo check -p horizon-client`, `cargo check -p horizon-client-render`.
  Запрошенный main тест
  `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  прогнан и проходит, как и `assets::tests::resources_of_another_data_version_are_rejected`.
- Тесты 1.21.11, добавлено в lane-qa:
  - `assets::tests::resources_of_another_data_version_are_rejected` — манифест
    с `data_version` 4671 не проходит загрузчик профиля 26.3.
  - `registry_counts` — непрерывные protocol_id и отказ при дыре/отсутствующем
    реестре; `load_reports` — сумма состояний и сверка числа предметов с
    `registries.json`. Данные синтетические, `.local` не нужен.
  - `cargo test -p horizon-protocol --lib`: 488 passed (включая native.rs).
  - `cargo test -p horizon-core --lib`: 162 passed.
  - `worldgen::generator::tests` — 20 passed при `--test-threads=1`; при
    параллельном запуске часть тестов падала не по логике, а по нехватке
    памяти (`memory allocation ... failed`, STATUS_STACK_BUFFER_OVERRUN).
- Регрессия 26.3 (этап 6) пройдена вживую на порту 25568:
  `.local/vanilla-26.3-qa` (свой `server.properties`, junction на libraries и
  versions, Java 25), клиент вошёл как HorizonQA, 9 чанков, 36 мобов, статус
  `playing`; PNG 1280x720 показывает лес, траву и дубы. Сервер и клиент
  подняты через `Win32_Process Create`, после снятия кадра клиент закрыт
  командой `quit`, сервер — `taskkill /PID ... /T /F`.
  Клиент запускался debug-сборкой из общей базы (`1.21.11/target/debug`,
  коммит до вендорного патча): своя сборка `naga` в этой копии падает по
  памяти, пока на машине одновременно компилируют другие ветки.
- Упор: `cargo build -p horizon-client` (dev и fast) упирается в
  `rustc-LLVM ERROR: out of memory` — на `naga`, а после освобождения памяти
  на `horizon-world`; свободной фиксации ~4,7 ГБ при 31,7 ГБ без страничного
  файла. Обход для прогона: готовая сборка общей базы; после освобождения
  памяти повторить свою сборку. `CARGO_PROFILE_TEST_DEBUG=0` позволяет
  слинковать тестовый бинарник `horizon-client-render` (так и прогнан тест
  каталога моделей).
- Ревью коммита `5234547` (native 774):
  - `connection::tests::native_774_spans_login_configuration_and_play` —
    новый сквозной тест `Connection::native_774`: handshake 774, login
    `finished` с дописанным id сессии, `login_acknowledged` и
    `finish_configuration` в 774-id, вставка world clocks перед финальным
    пакетом конфигурации, keep-alive в обе стороны (pinned 28 ↔ 774 27,
    774 43 → pinned 45). Проходит; полный `horizon-protocol --lib` —
    488 passed.
  - `Native774` уже говорит на проводе 774, но id пакетов всё ещё
    переводятся через таблицы `ServerVersion` (`VERSION.clientbound_id` /
    `serverbound_id`) в pinned-id: это переходное состояние, пока этап 2
    не заменит таблицы клиента на 1.21.11. Для этапа 3 это достаточно, для
    «нативности» без pinned-таблиц — нет.
  - `net.rs::ping` (список серверов) всегда отправляет
    `PROTOCOL_VERSION` 777, даже когда выбран профиль 1.21.11. Vanilla
    отвечает на status независимо от заявленного протокола, поэтому вход
    не ломается, но по плану пинг профиля должен объявлять 774. Заметка
    для lane-net: `ping` может взять `GameProfile::selected().wire_protocol(None)`.
- Дальше: дожать свою сборку клиента, полный прогон `horizon-world` с
  `--test-threads=1`, затем ревью этапов 1–5 по мере появления коммитов.
- Четвёртый прогон: master был уже влит (master содержит merge lane-qa),
  слит lane-net `116eeb7` («Read 1.21.11 natively…») — конфликтов нет.
  `cargo check -p horizon-protocol --lib` и `cargo test -p horizon-protocol
  --lib` проходят: 490 passed, 1 ignored (было 488; +2 новых теста
  lane-net). `recorded_play_packets_decode_as_the_pinned_client_reads_them`
  проходит на записи `.local/1.21.11-capture-5m/play.jsonl` (>1000
  clientbound-пакетов play декодируются pinned-клиентом через `Native`).
- Ревью `116eeb7` (native `Native`/`NativeWrite`):
  - Идея верная: при чтении 1.21.11 контентные таблицы (items, blocks, sound,
    entity_type, attribute) идут без перенумерации (`Way::Native` → identity),
    а enum-реестры кодеков (component, particle, slot_display, serializer,
    argument parser) — в pinned через `apply_up`. Это требует, чтобы таблицы
    клиента были уже 1.21.11 (этап 2 main); до этого контентные id будут
    неверны.
  - **Найдено: обратное направление (serverbound) не перенумеровывает
    компоненты в стеках предметов.** `Native774::serverbound`
    (`crates/horizon-protocol/src/v1_21_11/native.rs:261`) меняет только id
    пакета и раскладку отдельных пакетов, а payload клиент кодирует сам
    (`net.rs` `NetWriter::send`, строка ~402, `packet.encode()`) без guard'а.
    Адаптер закрывает ровно этот случай конкретными ветками: `SET_CREATIVE_MODE_SLOT
    | CONTAINER_CLICK` декодируются и перекодируются под `ids::renumbering(ids,
    Way::Down)` (`adapter/translate.rs:547-554`); в нативном `serverbound`
    таких веток нет. Значит компоненты в стеках (а без этапа 2 и id предметов)
    уходят на 1.21.11-сервер pinned-номерами. Заметка для lane-net: добавить в
    `Native774::serverbound` те же две ветки, декодируя pinned и кодируя под
    `native_write()` (`Way::NativeWrite`), — это `.down()` для enum-реестров и
    identity для контента, что для нативного профиля и нужно. Остальные
    serverbound-пакеты несут либо чистые позиции/действия, либо id пакета, и
    байт-в-байт проходят, как в адаптере.
  - `recorded_play_packets_...` читает 26 МБ из `.local` и без файла молча
    возвращается (`return`), т.е. это dev-проверка, а не тест с сигналом без
    данных; для CI такой файл недоступен. Не блокер (файл есть локально),
    но по правилам «тестов с сигналом» это ближе к harness.
  - `clientbound` ставит `Way::Native` через `Guard::keep()`, т.е. потоковый
    thread-local остаётся выставленным насовсем. Для отдельного сетевого
    потока это и нужно, но если тот же поток потом откроет соединение 26.3
    (переподключение из окна), `ACTIVE` останется `Native` и 26.3-пакеты
    прочтутся с чужими enum-реестрами. Риск невелик (у play свой поток), но
    стоит сбрасывать контекст в `Connection::native_774`-эквиваленте «выкл»
    или при старте нового соединения — заметка lane-net.
- Тесты кодеков 774, добавлено в lane-qa (`v1_21_11/native.rs`):
  - `a_player_action_loses_the_destroy_direction_of_26_3` — 26.3 action 0→0,
    2→1, 5→4, а 1 и 8 не отправляются вовсе; хвост payload сохраняется.
  - `a_teleport_acknowledgement_drops_the_position_26_3_echoes` — нативный
    `accept_teleportation` несёт только id телепорта.
  - `the_intention_states_774_and_moves_both_directions_on` — handshake
    пишет 774, тот же хост/порт/intent, и оба состояния уходят в Login.
  Все 10 тестов `v1_21_11::native` проходят.
- Проверки после слияний в этом прогоне:
  - `cargo test -p horizon-protocol --lib` — 490 passed, 1 ignored.
  - `cargo test -p horizon-core --lib` — 162 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` — снова
    `memory allocation ... failed`/STATUS_STACK_BUFFER_OVERRUN на сборке
    lib test: в это время на машине шли чужие `rustc` (~2,4 ГБ) и пять
    `opencode`; свободной фиксации было ~2,8 ГБ. Не код.
  - `cargo check -p horizon-client-render --lib --tests` — то же (OOM на
    самой `horizon-client-render`), `cargo check -p horizon-client` доходит
    до `horizon-client-lib` и падает по памяти там. Код до этого места
    (включая `horizon-client-render`, `horizon-protocol`, `horizon-world`)
    компилируется.
- Ревью `309e2f2` (main, модели из реестра):
  - `models/catalog.rs::derive_model_states` строит схему из собранных
    доменов: подряд идущие числа → `integer [min,max]`, иначе сортированные
    `named`; состояния — в порядке реестра. Тест на синтетике проверяет
    integer/named/пустое.
  - `light.rs` при профиле 1.21.11 без `occlusion.nbt` берёт `LightTables::new`
    (полные грани), без паники; для 26.3 файл есть — путь не меняется.
  - `models.rs` теперь всегда идёт через `load_model_states`: для 26.3
    `model-states.json` есть, поведение прежнее.
- Дальше: как освободится память — `horizon-client-render`/`horizon-world`
  lib tests и своя сборка клиента; затем живой вход на 26.3 (порт 25568).
  Блокер по-прежнему машинный (нет страничного файла + чужие сборки), не код.
- `cargo fmt -p horizon-protocol -- --check` красный ещё до нас: на master 29
  расхождений, на lane-qa 31 (мои два добавленных куска в тестах я выровнял
  руками). Это файлы 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`, примеры,
  `adapter.rs`) от прошлых прогонов. Массовый `cargo fmt` сейчас даст
  конфликты с master/lane-net, поэтому оставляю финальный fmt-прогон на
  момент, когда все этапы сойдутся в master.
- Живая регрессия 26.3 (этап 6) — пройдена снова в этом прогоне, порт 25568:
  - Сервер 26.3 поднят из `.local/vanilla-26.3-qa` (Java 25) через
    `Win32_Process Create`: `-cp` из 39 jar `libraries/` +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`
    (`java -jar` не годится: это не bundler, без classpath падает на
    `joptsimple`). `Done (0.330s)`, `*:25568`.
  - Клиент — debug-сборка lane-net `1.21.11-net/target/debug/horizon-client.exe`
    (своя сборка в этой копии по памяти не линкуется, см. ниже), свежие
    `HORIZON_HOME`/`game-dir`/`player-dir` в `%TEMP%\opencode\qa26`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --world-frames 240 --render-distance 6`.
  - Итог: сервер `HorizonQA logged in … joined the game`; smoke-report
    `chunks 213, meshed_sections 3772, frames 241, player (-16.5,66,7.5),
    error null`; ресурсы `35723 block states, 1658 items, 67 biomes` — это
    26.3 (пин цел). Сервер закрыт по PID, слушателя на 25568 не осталось;
    чужие `horizon-client`/`java` не трогал.
  - Оговорка: профиль 26.3 моим слиянием не менялся (добавлены только тесты
    774 и заметки), поэтому нормальный вход достаточно проверен этим
    прогоном на готовом бинаре; ссылку на «свою» сборку дам, когда она
    соберётся.
- Найден ещё один машинный упор: под `RUSTFLAGS=-C debuginfo=0`/`-C
  strip=debuginfo` mingw `ld` 16.1.0 не линкует cdylib `horizon-perf`
  (`bfd_close ... error reading horizon_perf_dll_*.o: invalid operation`),
  тогда как без strip `cargo build -p horizon-perf` проходит. Т.е.
  `CARGO_PROFILE_*_DEBUG=0` спасает от размера, но ломает линковку cdylib на
  этой машине. `horizon-client-render` lib test при этом всё равно упирается
  в память (аллокация 9,4 МБ не удалась) даже когда чужих `rustc` нет
  (свободной фиксации ~4,9 ГБ, страничного файла нет).
- Пятый прогон. Слияния: master (`a95b2c8`) уже был предком; lane-net
  (`c0e1611`) влит fast-forward'ом — свои прежние тесты и заметки сохранены,
  конфликтов нет.
- Ревью `c0e1611` (профиль выбирает кодек): в `net.rs:819` `native_774()`
  теперь только при `GameProfile::selected()==V1_21_11`, иначе `adapt(version)`.
  Это сохраняет прежний автоподход пина к серверу 774 (его таблицы — 26.3,
  адаптер переводит id) и не пускает 1.21.11-кодек на 26.3-ресурсы. Логика
  согласуется с `server_profile`: профиль 1.21.11 возвращает V1_21_11 ещё до
  пинга, пин — по статусу 774. Замечание: `net.rs::ping` (строка ~1402)
  по-прежнему объявляет 777 при профиле 1.21.11 (для списка серверов); на вход
  не влияет. `uses_adapter()` остаётся мёртвым (`false` для обоих профилей) —
  либо убрать, либо вернуть в контракт (заметка main/net).
- Ревью `f07242d` (пробник `native_774_join`): входит через
  `Connection::native_774`, гоняет login/configuration/play, чанки, позицию,
  keep-alive, creative-слот, hotbar, `UseItemOn`, `PlayerAction`,
  `MovePlayerPos`, `ChatCommand`, `Chat`. Это dev-проба, не тест: дефолтный
  порт 25567 (чужая зона) и запись только в консоль. Ошибок в разборе нет,
  `cargo build -p horizon-protocol --example native_774_join` проходит.
- Ревью main `8cf1bf8`/`def260c`/`a95b2c8` (таблицы 1.21.11):
  - `GameProfile::accepts_data_version` под V1_21_11 принимает и 4671, и пин
    5023 (`value == version::DATA_VERSION || value == self.data_version()`).
    Сегодня это не смешивает версии: в `.local/horizon-client/1.21.11`
    `cached-collision.nbt`/`movement-properties.nbt` имеют 4671, а 26.3-ные
    лежат в своей папке. Но контракт разрешает читать 26.3-таблицу под
    профилем 1.21.11 — если файл когда-нибудь окажется рядом, гибрид пройдёт
    молча; стоит либо принимать строго `self.data_version()`, либо явно
    ограничить исключением. Заметка main.
  - `registry.rs:99` и `chunk.rs:282` всё ещё сверяют `DataVersion` с пином
    5023 напрямую. Для 1.21.11 это пока не мешает (реестр берётся из
    `facts.json`, сейвов 1.21.11 нет), но сохранение/загрузка мира 1.21.11
    (этап 4+) на этом откажет. Заметка main.
  - `gen_1211_tables.py` пишет только в `--root`, штампует 4671, 26.3 не
    читает; теги 1.21.11 (207) плюс шесть синтезированных motion/fluid/
    suffocation — проверены по файлу.
  - Производные факты — приближение (так и написано): `hardness` по умолчанию
    0.6 (у воздуха 0.6, у гранита/полированного гранита 0.6 вместо 1.5),
    `requires_tool` всегда False. Для загрузки и отрисовки годится; если
    клиент начнёт предсказывать время добычи, это будет расходиться с
    сервером — заметка main.
- Проверки после слияния (сборка в этой копии):
  - `cargo check -p horizon-protocol --lib` — ok;
    `cargo test -p horizon-protocol --lib` — 494 passed, 1 ignored (на прошлом
    прогоне было 490); пример собирается.
  - `cargo fmt -p horizon-core -- --check` — чисто. `-p horizon-protocol` —
    28 расхождений, все в старых файлах 1.21.11 (`v1_21_11.rs`,
    `v1_21_11_ids.rs`, `v1_21_11/native.rs`, `adapter.rs`, два старых
    примера); новый пример отформатирован. Финальный fmt — при сведении всех
    этапов в master.
  - Машинный тупик сборки повторился: первый `cargo build -p horizon-client
    --no-default-features -j 1` упал `rustc-LLVM ERROR: out of memory` на
    `horizon-client` (lib) при свободной фиксации ~1,8 ГБ (остальные lane
    собирали). Повтор, когда lane освободили commit, собрался за 2м06с;
    `horizon-client.exe` 546 МБ. `horizon-ctl` собрался за 5м45с. 5
    предупреждений — в `game/touch.rs` и `window_handler.rs`, не наши.
- Регрессия 26.3 (этап 6) — пройдена вживую на своей сборке из этой ветки,
  порт 25568:
  - сервер 26.3 из `.local/vanilla-26.3-qa` (Java 25, `-cp` 39 jar +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`) поднят
    через `Win32_Process Create`, `Done (0.378s)`, `*:25568`;
  - клиент `target/debug/horizon-client.exe` (эта ветка, профиль по умолчанию,
    без `HORIZON_GAME_VERSION`), свежие `HORIZON_HOME`/`game-dir`/`player-dir`
    в `%TEMP%\opencode\qa-reg5`, `--server 127.0.0.1:25568 --name HorizonQA
    --offscreen --resources ...\horizon-client\26.3 --render-distance 6
    --control --control-socket ...`; сервер: `HorizonQA ... joined the game`;
  - `horizon-ctl state` — `screen playing`, позиция (-16.5,66,7.5); снимок
    экрана 1280x720 через `horizon-ctl screenshot`: лес, трава, дубы, HUD —
    как 26.3 (`client26.png`); smoke-report `chunks 213, meshed_sections 3981,
    frames 2520, error null`;
  - клиент закрыт `horizon-ctl quit`, сервер — `taskkill /PID … /T /F`;
    слушателя на 25568 не осталось, чужие java/horizon-client не трогал.
- Проверка нативного 774-входа этой сборки (этапы 3 и 5), порт 25568:
  сервер 1.21.11 (Java 21, `.local/1.21.11-qa-25568`, offline, ops QAProbe)
  принял `native_774_join.exe 127.0.0.1 25568 QAProbe 30`:
  `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:1 chats:5
  acks:2 block_updates:20 steps:9 decode_errors:0`; в логе сервера
  `QAProbe joined`, `horizon-place-ok`, `horizon-break-ok`, `/list`.
  Наблюдение для net: при паре `PlayerAction` (26.3 action 0 и 2) сервер
  один раз пишет `Mismatch in destroy block pos: is{0,0,0} is{0,69,6}`, хотя
  блок в creative ломается; похоже на creative-мгновенное разрушение плюс
  abort/stop в пробнике, но стоит сверить, что проба шлёт stop (26.3 3 → 1.21.11 2),
  а не abort, и откуда берётся 0,0,0.
- Найдено по ходу: опция `--screenshot-after` (`launch_options.rs:317`)
  разбирается, но нигде не используется (грепом по `crates/` — только
  объявление/парсинг). Для этапа 4 снимок сейчас берётся через
  `horizon-ctl screenshot`; опцию либо дореализовать (main), либо убрать.
- Окружение этой копии: `RUSTUP_HOME`/`CARGO_HOME` не попадают в шелл
  агента, cargo/rustc зовутся из `C:\Users\Rayan\scoop\persist\rustup\...`
  с `stable-x86_64-pc-windows-gnu` (override на папку already set).
- Полный тестовый прогон на освободившейся машине:
  - `cargo test -p horizon-core --lib` — 163 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` — 503 passed,
    3 ignored за 218 с (прежние прогоны падали по памяти; теперь прошло).
  - `cargo test -p horizon-items --lib` — 128 passed, 2 ignored; отдельно
    `one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored`
    проходит и под профилем по умолчанию: `gameplay-facts.json` 29671
    состояний, `facts.json` 1166 блоков, 1505 предметов, трава/вода/листва/
    короткая трава дают ожидаемые факты. Проверка main засчитана.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` — чисто.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1` (с
    `CARGO_PROFILE_TEST_DEBUG=0`, иначе не линкуется по памяти) — 2274 passed,
    3 failed, 69 ignored. Красные чужие: два `crash::tests::*` падают только
    потому, что `DEBUG=0` убирает символы из отчёта (в обычной сборке им нужен
    debuginfo), и `gfx::hdr::tests::the_menu_blur_keeps_the_light_it_blurs`
    даёт 3.988 вместо 4.0 на Intel UHD/Vulkan. `crash.rs` и `gfx/hdr.rs` не
    менялись ни в одной из трёх веток с базового коммита — это не наш код.
- Дальше: следить за сборкой клиента на 1.21.11 (упор этапа 1, зона main),
  затем ревью этапа 4 (модели/меш) и повторная проверка fmt перед сведением
  в master.
- Шестой прогон. Слияния: master (`1e301f6`, мир 1.21.11 без выходов
  экспортёров 26.3) и lane-net (`8b7d1f8`, `24c3fd7`, `d488df2`) — конфликтов
  нет. `cargo check -p horizon-protocol|horizon-client|horizon-client-render
  --lib` — ok.
- Тесты после слияний:
  - `cargo test -p horizon-protocol --lib` — 496 passed, 1 ignored (+2 к
    прошлому прогону, за счёт слияний lane-net).
  - `cargo test -p horizon-core --lib` — 163 passed, 4 ignored.
  - `cargo test -p horizon-items --lib` — 128 passed, 2 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` — 506 passed
    (503 прежних + 5 новых carver-тестов; в сумме 508, но два фильтруются
    при обычном прогоне как ignored... фактически: 506 passed, 3 ignored),
    225 с.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1`
    (`CARGO_PROFILE_TEST_DEBUG=0`) — 2274 passed, 3 failed, 69 ignored:
    те же три машинных (`crash::tests::*` без debuginfo, HDR-размытие 3.988
    на Intel UHD/Vulkan). Не наши файлы.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` — чисто.
  - `cargo fmt -p horizon-protocol -- --check` — расхождения по-прежнему
    только в старых файлах 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`,
    `adapter.rs`, два старых примера). Новый код lane-net
    (`connection.rs`, `native.rs`, `ids.rs`, пример) отформатирован.
    Финальный fmt — при сведении этапов в master.
- Ревью `1e301f6` (master, мир 1.21.11 без выходов экспортёров):
  - Фолбэк сущностей профильно-защищён (`native_profile_without_mobs()`):
    без `entity-types.json`/`entity-models.json` у 1.21.11 мир открывается
    без мобов; остальные профили оба файла требуют, как раньше.
  - Ошибки загрузки ресурсов теперь называют шаг (`light:`, `motion:`,
    `ui:`, `mesh tables:`, …) — раньше был голый `os error 2` без имени
    файла, ровно то, на чём вязла ветка net.
  - Проверено по живому `carvers.json` 1.21.11: у cave действительно нет
    `count`/`thickness`/`room_vertical_radius_multiplier`, дефолты нейтральны.
    В `worldgen::carver::tests` добавлено 5 тестов: 1.21.11-форма (нейтральные
    константы), форма с полями (читаются как написаны), проверка probability,
    каньон без `y_scale` (нейтраль), каньон с `y_scale` (читается).
  - **Найдено: заметка «у каньона 1.21.11 нет y scale» не соответствует
    данным.** В `carvers.json` 1.21.11 у каньона есть `yScale: 3.0` — на
    верхнем уровне и в camelCase, а декодер читает `shape.y_scale` (запись
    подготовленного 26.3). Реальные данные уходят в фолбэк 1.0 вместо 3.0.
    Заметка main: нормализовать `yScale` в `shape.y_scale` в
    `tools/gen_1211_tables.py` (одно место, скрипт уже переписывает бандл)
    или принять алиас в `CanyonCarver::from_json`. Не блокер: математика
    высекания ещё не перенесена.
  - Также: cave 1.21.11 несёт `yScale` (uniform 0.1–0.9), поля для которого
    в `CaveCarver` нет вовсе; у подготовленного 26.3 его тоже нет — это
    прежний разрыв паритета, не эта ветка.
- Ревью `bf0abde`/`24c3fd7` (lane-net, serverbound-перенумерация): оба
  замечания из моего пятого прогона закрыты.
  - `Native774::serverbound` перекодирует `SET_CREATIVE_MODE_SLOT` и
    `CONTAINER_CLICK`: чтение под `pinned()`, запись под
    `Way::NativeWrite` (гвард scoped, не `keep()`), наружу — 774-id
    (`VERSION.serverbound_id`). Тест `a_creative_slot_carries_its_components
    _in_the_1_21_11_numbers` закрепляет dyed_color 47 → 42 и обратное чтение.
  - `ids::reset()` + вызов в `Connection::over`: контекст прошлой связи на
    потоке больше не течёт в новую; тест `a_new_connection_clears_the_version
    _an_earlier_one_left`. Пробник сбрасывает контекст перед каждым send.
  - `net.rs::ping` объявляет протокол выбранного профиля (774 у 1.21.11),
    как и было замечено.
  - Пробник доказывает компоненты на живом сервере:
    `execute if data entity @s Inventory[...].components."minecraft:dyed_color"`
    → `horizon-component-ok`; клик курсором с hashed-стеком →
    `horizon-click-ok`.
- Своя сборка `horizon-client` (dev, `-j 1`) опять упала
  STATUS_STACK_BUFFER_OVERRUN на lib при свободных ~7,5 ГБ commit — посреди
  сборки чужой `rustc` занял ~2 ГБ (свободно осталось 2 ГБ). Повторить, когда
  машина свободна.
- Живая проверка нативного 774-входа этой ветки, порт 25568: сервер 1.21.11
  (Zulu 25 в `.local\1.21.11-qa-25568`, offline, ops QAProbe; classpath из 39
  jar libraries + versions/1.21.11/server-1.21.11.jar, поднят через
  `Win32_Process Create`, `Done (0.617s)`, закрыт по PID) принял пробник
  этой ветки: `logged_in:true registries:24 chunks:9 keep_alives:1
  teleports:1 chats:7 acks:2 block_updates:16 steps:13 decode_errors:0`; в
  логе `horizon-item-ok`, `horizon-component-ok` (dyed_color на сервере),
  `horizon-click-ok`, `horizon-place-ok`, `horizon-break-ok`.
- **«Mismatch in destroy block pos» объяснён — это не перевод, а нумерация в
  самом пробнике.** Перечитал enum через `javap` по нетройскому jar 26.3:
  26.3 нумерует действия `0=START, 1=CHANGE_DESTROY_DIRECTION, 2=ABORT,
  3=STOP, 4=DROP_ALL, 5=DROP_ITEM, 6=RELEASE, 7=SWAP, 8=STAB`, а 1.21.11 —
  классически `0=START, 1=ABORT, 2=STOP, …`. Перевод в `Native774::serverbound`
  (`0→0, 1|8→отбросить, n→n-1`) корректен: 26.3 ABORT(2)→774 ABORT(1),
  26.3 STOP(3)→774 STOP(2). А пробник в шаге break шлёт 26.3 action **2**,
  считая его STOP (старая нумерация), — реально это ABORT. В creative START
  ломает блок мгновенно и не пишет `destroyPos` (остаётся `BlockPos.ZERO`),
  поэтому последующий ABORT по другой позиции логирует
  `Mismatch in destroy block pos: is{0,0,0} is{…}` из `abortDestroyBlock`.
  Harmless, но заметка lane-net: в `native_774_join.rs` шаг break должен слать
  start(0) и **stop(3)**, чтобы действительно закрыть STOP-ветку; STOP в
  creative никаких предупреждений не даёт (проверено по байткоду
  `ServerPlayerGameMode`: `isDestroyingBlock` в creative не выставляется).
  Тест `a_player_action_loses_the_destroy_direction_of_26_3` закрепляет
  правильное соответствие, менять его не нужно.
- Своя сборка клиента прошла: `cargo build -p horizon-client -j 1` — 3м19с
  (5 предупреждений в `game/touch.rs`/`window_handler.rs`, не наши). Сборка
  `horizon-client-lib --bin horizon-ctl` с тем же флагом упала машинно на
  `horizon-client-render` (STATUS_STACK_BUFFER_OVERRUN при работе чужих
  lane-сборок); для прогона использован ctl прошлой сборки этой копии —
  контрольный протокол не менялся.
- Регрессия 26.3 (этап 6) — пройдена на **своей сборке этой ветки** (после
  слияний, коммит `1e301f6`-base), порт 25568:
  - сервер 26.3 из `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`, `Win32_Process Create`), `Done (0.731s)`, `*:25568`;
  - клиент `target/debug/horizon-client.exe` (без `HORIZON_GAME_VERSION`),
    свежие `HORIZON_HOME`/`game-dir` в `%TEMP%\opencode\qa-reg6`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - сервер: `HorizonQA logged in … joined the game`; `horizon-ctl state` —
    `screen playing`, overworld, survival, игрок (-16.5,66,7.5), тики идут;
  - `horizon-ctl screenshot` 1280x720: лес — дубы, берёзы, трава, подкоренная
    земля, HUD (сердца, еда, хотбар, подсказка управления), рука от первого
    лица; соответствует `client26.png`. Пин и prepare 26.3 не тронуты.
  - клиент закрыт `horizon-ctl quit`, сервер — `taskkill /PID … /T /F`;
    слушателя на 25568 не осталось, чужие процессы не тронуты.
- Итог прогона: этап 6 подтверждён ещё раз на своей сборке; тесты кодеков
  (496), carver-форм 1.21.11 (+5), регрессия 26.3 и ревью двух новых
  коммитов — зелёные. Следующее: ревью этапа 4 (меш из моделей 1.21.11) по
  мере появления коммитов main, финальный fmt при сведении в master.

- Прогон 7. Слияния: `lane-net` (`b11ccb3`, в нём master `ed80c8a`) влит
  fast-forward'ом, `master` уже был предком; конфликтов нет.
- Добавлены тесты под изменения этапов 1–2 из main `34f6e95`, которых у main
  не было (зона qa — тесты реестров/ресурсов):
  - `registry::json::tests::a_data_pack_block_state_uses_name_and_properties`:
    датапак-написание `Name`/`Properties` и подготовленное `id`/`properties`
    дают одно состояние (cave_vines berries=true → id 1); строка без `full`
    даёт default-состояние. Синтетический реестр из NBT, `.local` не нужен.
  - `worldgen::density::tests::a_data_pack_interpolated_node_keeps_vanillas_
    default_cell_sizes`: `interpolated` без `cell_size_xz`/`cell_size_y`
    компилируется с ванильными дефолтами 4/8, с явными размерами — тоже;
    `cell_size_xz: 0` по-прежнему отвергается прежним тестом.
  - Оба прошли (`cargo test -p horizon-world --lib -j 1 ... --test-threads=1`,
    `CARGO_PROFILE_TEST_DEBUG=0`); `rustfmt --check` на файлах чист.

  - `worldgen::carver::generation::tests::a_nether_cave_carver_decodes_as_
    the_cave_shape`: `nether_cave` из 1.21.11 (реальная форма: floor_level -0.7,
    множители числами, `y_scale` 0.5) проходит `WorldCarver::from_json` как
    `Cave`, а не отвергается; 6/6 `worldgen::carver` зелёные.

- Сборка этой ветки после слияний: `cargo build -p horizon-client -j 1`
  с `CARGO_PROFILE_DEV_DEBUG=0` — `Finished` за 7м49с (339 МБ exe).
  Первый заход упал не по коду: `naga` OOM/STATUS_STACK_BUFFER_OVERRUN, пока
  чужая lane собирала; повтор на освободившейся памяти прошёл.
- Полный тестовый прогон на этой сборке/дереве:
  - `horizon-protocol --lib` — 496 passed, 1 ignored;
  - `horizon-core --lib` — 163 passed, 4 ignored;
  - `horizon-items --lib` — 128 passed, 2 ignored; ignored-тест
    `one_twenty_one_eleven_tables_decode_in_registry_order` — ok;
  - `horizon-world --lib -- --test-threads=1` — 510 passed, 3 ignored
    (226 с; сюда входят три новых теста прогона 7);
  - `worldgen::carver` — 6/6 (включая новый `nether_cave`).
- Регрессия 26.3 (этап 6) — пройдена на **своей сборке этой ветки** (HEAD
  `9c83d33`), порт 25568:
  - сервер 26.3 из `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`), поднят `Win32_Process Create` прямо `java.exe`
    (через батник с `set /p CP=<файл` сервер не стартовал — длинный
    classpath, учту на будущее), `Done (0.278s)`, `*:25568`;
  - клиент `target/debug/horizon-client.exe` (без `HORIZON_GAME_VERSION`),
    свежие `HORIZON_HOME`/`game-dir` в `%TEMP%\opencode\qa-reg7`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - сервер: `HorizonQA logged in … joined the game`; `horizon-ctl state` —
    `screen playing`, overworld, survival, игрок (-16.5,66,7.5), тики идут;
  - `horizon-ctl screenshot` 1280x720: лес — дубы, трава, подкоренная земля,
    HUD (сердца, еда, хотбар, подсказка управления), рука от первого лица;
    соответствует `client26.png`. Пин и prepare 26.3 не тронуты;
  - клиент закрыт `horizon-ctl quit`, сервер — `taskkill /PID … /T /F`;
    слушателя на 25568 не осталось, чужие java (26344, 7836) не трогал.
- Ревью main `34f6e95` и `5d4a687`: кодеки `Name`/`Properties` и
  `nether_cave`, необязательные `cell_size_*` (4/8) и перенос `yScale` в
  `shape.y_scale` — по данным совпадают (canyon 3.0, cave uniform 0.1–0.9,
  nether 0.5); в `carvers.json` 1.21.11 после скрипта `y_scale` внутри
  `shape`, как читает декодер. Замечание: у `nether_cave` в самой игре
  по-прежнему нет `y_scale`-поля в `CaveCarver` (прежний разрыв паритета,
  не эта ветка).
- main в `0b328a8` закрыл этапы 1, 2 и 4: окно 1.21.11 на 25566, скриншоты
  `.local/main-plains-oak3.png` (равнина: трава/дуб/вода) и
  `.local/main-forest1.png`; атлас 1122 слоя из client jar, не 26.3. Он же
  ужесточил `accepts_data_version` до версии профиля и дореализовал
  `--screenshot-after` (обе — заметки qa), затем влил `lane-qa` (`899328e`)
  и `lane-net` (`746e5b0`) и поставил `ВСЁ ГОТОВО`. Ниже — проверка этого
  дерева своей сборкой (порт 25568).

- Прогон 8 (финальный). Слияния: `lane-net` (`152bee5`, в нём `746e5b0`) и
  `master` (`6ea211e`, в нём main `0b328a8` и слияния обеих веток) — конфликт
  только в этом плане; разделы main/net/qa сохранены, `ВСЁ ГОТОВО` оставлено
  в конце. Код слит без конфликтов.
- Ревью `746e5b0`: пробник `native_774_join` в шаге break теперь шлёт 26.3
  STOP (3), который `Native774::serverbound` переводит в 774 STOP (2), а не
  ABORT — ровно замечание qa из прогона 6; тест соответствия действий не
  менялся.
- Ревью `0b328a8` (main): `accepts_data_version` теперь принимает только
  версию играющего профиля (26.3-таблица под 1.21.11 и наоборот отвергается;
  тест обновлён — это моя заметка прогона 5). `--screenshot-after N`
  дореализован: один снимок через N секунд после первого кадра мира, путь в
  лог; опция в `--help`.
- Сборка слитого дерева: `cargo build -p horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`) — `Finished` за 1м50с.
- **Этап 4 проверен на этом дереве своей сборкой** (порт 25568, сервер
  1.21.11 из `.local/1.21.11-qa-25568`, Java 21, offline, creative, `QAProbe`
  op; RCON 25577 занят чужой lane — только предупреждение):
  - клиент с `HORIZON_GAME_VERSION=1.21.11` и
    `--resources .local/horizon-client/1.21.11`: «resources loaded in 27.3s;
    29671 block states, 1505 items, 65 biomes», «block sprites: 1122 layers
    at 32 px», «Joining 127.0.0.1:25568 as a 1.21.11 server»; ни `adapt()`,
    ни папки 26.3;
  - `horizon-ctl state` — `screen playing`, creative, 213 чанков,
    `decode_errors:0`; `status.server.entities` — 15 видов (armadillo, bat,
    chest_minecart, chicken, creeper, enderman, glow_squid, item, nautilus,
    pig, sheep, skeleton, spider, squid, zombie);
  - этап 5 на этом же соединении: чат `<QAProbe> qa 774 window ok`, `/list`,
    `/give @s diamond 2` — сервер дал «Diamonds!», предметы в инвентаре
    (2 алмаза + 64 камня); `place` не нашёл видимой грани в траве — это
    геометрия площадки, не кодек (установка/ломание проверены net в окне);
  - `--screenshot-after 15` сработал: `Horizon: screenshot after 15 s:
    …game\screenshots\2026-11-16_15.04.16.png`; кадр 1280x720 — трава,
    высокий дуб, камень в руке из ресурсов 1.21.11 (не 26.3);
  - закрыто: `quit`, сервер `taskkill /PID … /T /F`, слушателя на 25568 нет.
- **Этап 6 перепроверен на этом же бинаре**: сервер 26.3
  (`.local/vanilla-26.3-qa`, Zulu 25, 25568), клиент без
  `HORIZON_GAME_VERSION`: «resources loaded in 3.3s; 35723 block states,
  1658 items, 67 biomes», `screen playing`, survival, `HorizonQA joined`;
  `--screenshot-after 12` дал кадр леса (дубы, трава, HUD, рука) — как
  `client26.png`; пин/prepare 26.3 не тронуты. Сервер и клиент закрыты,
  чужие java (26344, 7836) и чужой `horizon-client` (11588) не трогал.
- Тесты после финальных слияний: `horizon-protocol --lib` — 496 passed,
  1 ignored; `horizon-core --lib` — 163 passed, 4 ignored (включая
  `profile::…only_the_playing_profile_versions_are_accepted`); пример
  `native_774_join` собирается; прогоны `world` (510 passed, 3 ignored) и
  `items` (128 passed, 2 ignored) — того же дерева выше; `rustfmt --check`
  на затронутых файлах чист (у `game.rs` — только старый `android_ime.rs`).
- Итог: этапы 1–6 закрыты и проверены; master `6ea211e` уже несёт
  `ВСЁ ГОТОВО`. Хвост lane-qa (этот коммит — тесты и финальная проверка)
  готов к последнему слиянию в master.


- Прогон 9 (этап 7, пункт 8 — физика). Слияния: `lane-net` (`b424ebc`) и master
  (`5df19c2`) влиты; конфликт только в этом плане (строки этапа 7 совпадали,
  взята версия master с пунктом 9). Код слит без конфликтов.
- Диагностика в окне (сервер 1.21.11, порт 25568, профиль 1.21.11, ресурсы
  `.local/horizon-client/1.21.11`; порт держал мой же старый java — закрыт по
  PID, затем сервер поднялся):
  - скорость: `move forward 2` — 8.38–8.58 блоков за 2.11–2.14 с (4.0–4.3 б/с),
    как ваниль; `back`/`left` те же; спринт удержанием ControlLeft — 13.34
    блока за 2.3 с (5.8 б/с); прыжок — вершина +1.252 (ванильные 0.42/0.08/
    0.98), гравитация и приземление верные. То есть скорость, прыжок и
    гравитация совпадают с ванилой 1.21.11.
  - коллизии были неверные, и это и есть «кривые»: старый
    `cached-collision.nbt` профиля 1.21.11 содержал только две
    канонические формы (пусто и полный куб). В одиночной игре (headless,
    профиль 1.21.11) игрок проходил сквозь забор и упирался в плиту как в
    полный блок (не заходил на половинную высоту), а на выделенном сервере
    клиентское предсказание расходилось с настоящей коллизией сервера —
    отсюда рывки/застревания в окне.
- Исправлено в `tools/gen_1211_tables.py` (зона main, но пункт 8 — мой;
  правка только в секции коллизий, остальные выходы скрипта не меняются):
  - `cached-collision.nbt` теперь per-state: форма собирается из геометрии
    моделей блока (`variants`/`multipart` с условиями по свойствам состояния,
    повороты `x`/`y` на четверть), как её выбирает `BlockStateModelLoader`;
    пусто и полный куб остаются каноническими формами 0/1, остальные —
    неканонические mixed-grid 1/16 (`canonical: 0`, `occupied`, координаты).
  - `NO_COLLISION_TYPES` — семейства, у которых `getCollisionShape` пуст при
    нарисованной модели (цветы, трава, саженцы, факелы, лианы, рельсы,
    провод, культуры, грибы, водоросли и т.п.).
  - В итоге 548 форм вместо двух: плиты (низ/верх/двойная), ступени (24 формы),
    заборы по соединениям (16), стены, панели, двери, люки, слои снега
    (1/16 каждый), ковры, кактус 15/16 и т.д.
  - Файл перегенерирован в `.local/horizon-client/1.21.11`
    (`cached-collision.nbt` и `worldgen/blocks/cached-collision.nbt`,
    `cached-support.nbt`); это `.local`, в git не попадает.
- Проверено в одиночной игре (headless, профиль 1.21.11, ресурсы с новым
  файлом): забор останавливает на грани столба (центр z=3.07 у блока z=3),
  нижняя плита поднимает на y=101.5, нижняя ступень — 101 → 101.5 → 102,
  слои снега 1/16, трава/камень — полный куб, растения проходятся.
- `horizon-ctl move --sprint/--sneak` не применял флаги: агент жмёт
  ControlLeft/ShiftLeft, а `sync_toggle` снимал их при любом событии
  модификаторов. Исправлено: `HeldKeys::remove_unless_held_by` (тест
  `a_mapping_latch_does_not_release_an_agents_key`) и `sync_toggle` не
  отпускает ключ, который держит `Source::Agent`. Проверка сборки отложена:
  машина снова упирается в память (`horizon-world`: `memory allocation ...
  failed`).
- Дальше: собрать клиент после освобождения памяти, снять окно-скриншот
  пункта 8 (забор/плита/ступень), затем регрессия 26.3 и окно-проверки
  остальных пунктов 1–7, 9, когда main и net закроют свои.


- Прогон 10 (этап 7, пункт 8). Слияния: master `aa8de9b` (в нём только
  слияния веток) влит; конфликт был в этом плане, потому что master теперь
  хранит его в UTF-16 (кто-то записал через PowerShell) — git считает файл
  бинарным. Разрешено: содержимое master сохранено, мой раздел добавлен, файл
  записан обратно в UTF-8+CRLF (в git он снова текстовый). Заметка main/net:
  не писать план через `Set-Content`/`Out-File` без `-Encoding utf8`, иначе
  снова UTF-16.
- Этап 6 (26.3) перепроверен на этом дереве, порт 25568: сервер 26.3
  (`.local/vanilla-26.3-qa`, Java 25, `-Xmx512M -XX:+UseSerialGC`,
  `ActiveProcessorCount=2` — при обычном `-Xmx1G` JVM умирает от native OOM
  на этой машине), клиент без `HORIZON_GAME_VERSION`: «resources loaded in
  3.6s; 35723 block states, 1658 items, 67 biomes», вход `QAProbe`, survival;
  снимок — лес (дубы, листва, трава), HUD (сердца, еда, хотбар), рука; как
  `client26.png`. Пин 26.3 не тронут.
- Пункт 8, что уже верно (замеры в окне и headless, профиль 1.21.11):
  ходьба 8.37–8.58 блока за 2.1 с, назад/влево так же; спринт удержанием
  ControlLeft 13.34 за 2.3 с; прыжок +1.252; гравитация/приземление как
  ваниль. Коллизии: плиты (низ/верх/двойная), ступени (24 формы), заборы по
  16 соединениям, слои снега 1/16, растения пусты — всё из моделей блока
  (`tools/gen_1211_tables.py`, `cached-collision.nbt`: 548 форм вместо двух,
  координаты сжаты до плоскостей изменения).
- Остаётся один дефект пункта 8: на **нижнюю плиту** игрок заходит (y=+0.5),
  но у края останавливается и сползает назад (`z` 2.93 → 2.83 за 10 тиков при
  зажатом W); так и на выделенном сервере 1.21.11, и в одиночной игре. На
  том же тесте 26.3 (та же сборка клиента, creative `QA263Phys`) игрок
  проходит плиту и идёт дальше (y 101.5 → 101). Ядро движения
  (`resolve_step_movement`) для обоих вариантов формы (26.3 cube-метаданные
  `[0, 0.5, 1]` и наш сжатый `[0, 0.5]`) даёт одинаковый результат — добавлен
  тест `a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  (`cargo test -p horizon-core --lib geometry::movement` — 7/7). Значит
  разница вне ядра: шаг/запрос формы у перемещённой формы в игровом пути или
  сверка с сервером. Следующий шаг — инструментировать `motion.rs` (лог
  кандидатов шага и собранных форм) и пересобрать клиент; сборка сейчас
  упирается в память машины (`horizon-world`/`horizon-client-render`, native
  OOM у rustc и java при живых чужих серверах).
- Ещё замечено в одиночной игре 1.21.11 (не мой код, заметки):
  - серверный поток пишет `Starting integrated minecraft server version 26.3`
    при профиле 1.21.11 — косметическая строка из пина (main);
  - `recipe_book_add: unknown slot display 16/40` — клиент не читает enum
    `slot_display` встроенного сервера (нужны пиновые номера для enum-реестров
    `Builtin`, заметка net из прогона 4); на выделенном сервере 1.21.11 не
    проявляется;
  - `invalid world generation field: targets` у руд/озёр 1.21.11 в worldgen
    бандле (main): 158 placed features пропускаются, обычный мир при этом
    генерируется.
- Порт 25568: сервер 1.21.11 на этой машине сейчас не поднимается (JVM
  native OOM, как у 26.3) — окно-снимок пункта 8 отложен до освобождения
  памяти; числа выше сняты до этого, на тех же бинарнике и таблицах.


- Хвост прогона 10: окно-снимок пункта 8 и повторная живая проверка не
  сняты — машина занята живыми клиентами main и net (порты 25566/25572),
  JVM и headless-клиент падают native OOM (`memory allocation ... failed`),
  `cargo build`/`cargo test` — `STATUS_STACK_BUFFER_OVERRUN` на
  `horizon-world`/`horizon-client-render`. Это машинный упор, не код;
  `cargo test -p horizon-core --lib` — 164 passed, 4 ignored; тест
  `geometry::movement::a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  в нём проходит. Генератор форм покрыт `tests/test_gen_1211_tables.py`
  (12 тестов: выбор варианта/`multipart` по свойствам, повороты на четверть,
  сжатие сетки — плита `[0, 0.5]`, ступень, полный куб, обрезка пустых краёв,
  пустая сетка, семейства без коллизии); `python -m unittest
  tests.test_gen_1211_tables` — 12/12. Своих процессов не оставил (leftover
  `qa-phys1` client закрыт по PID); чужие java/клиенты не трогал.
- Открыто у qa: (1) ядро разобраться с остановкой на краю нижней плиты
  (кандидат — шаг в игровом пути либо сверка с сервером; числа выше);
  (2) окно-снимки пункта 8 и всех пунктов этапа 7 после того, как main и net
  закроют 1–7 и 9; (3) `pr_ready.py` на свободной машине.


- Прогон 11 (этап 7, пункт 8 — дефект нижней плиты). Слияния: master
  `24801f8` и lane-net `7c542af` уже предки lane-qa — вливать нечего.
- **Причина найдена, это не движение и не кодек, а факты блока.** В
  `tools/gen_1211_tables.py` `classify()` считает блок полным, если **любой**
  его вариант — полный куб. У плиты есть вариант `type=double`, поэтому все
  её состояния (`bottom`, `top`, `double`) получали `full_collision: true` и
  `solid_render: true` в `gameplay-facts.json`. `Game::closest_space_nudge`
  (`LocalPlayer.moveTowardsClosestSpace`) видит по этим фактам «голова в
  удушающем блоке» и каждый тик двигает игрока на 0.1 к ближайшей свободной
  стороне; игрока, вставшего на нижнюю плиту (y ровно на её верху), это
  сталкивало с плиты и снова роняло на землю — те самые `z 2.93 → 2.83` и
  «сползает назад». В 26.3 факты пер-состояние из экспортёров, поэтому там
  дефекта нет.
- Исправлено: `state_geometry()` собирает ячейки и боксы **выбранных этим
  состоянием** моделей (вариант/`multipart`), `state_is_full()` решает по
  геометрии состояния, а фолбэк на блок — только если у блока нет
  blockstate-файла. У плиты `bottom` теперь `full_collision: false`,
  `solid_render: false`, `shape_occlusion: false`, `dampening: 0`,
  контур `[0,0,0..1,0.5,1]`; `double` остаётся полным кубом. Те же факты
  правят контур/окклюзию у ступеней и прочей мебели (был общий союз боксов
  всех вариантов). Заметка main: это же чинит контур выделения и затенение
  плит в этапах 1–4.
- Проверка (одиночная игра профиля 1.21.11, своя сборка, порт не занят):
  падение сверху на нижнюю плиту — приземление на y=121.5 при x=0.5 (было
  проваливание до 121 и сдвиг на x=1.481); на верхнюю — y=122.0; проход по
  линии нижних плит: y=121.5 на всём участке, z уменьшается каждый тик без
  откатов, затем сход на землю y=121 и падение с края площадки — как и должно
  быть. До правки те же шаги давали провал и сдвиг.
- Тесты: `python -m unittest tests.test_gen_1211_tables` — 14 (было 12);
  новые `state_is_full`: половина плиты не полна, даже если у блока есть
  полный вариант; без blockstate-файла — ответ блока. `.local` перегенерирован
  (`states 29671, blocks 1166, full cubes 631`, `bottom` false / `double` true).
- Диагностика временная и убрана: логи `SCAN`/`COLLIDE` в
  `block_collision_scan.rs`/`motion.rs` и `tmp_slab_debug.rs` откатил; в
  коммите только генератор и тест (`3916fc3`). Сборка с логами: сначала
  падала 0xC0000409, прошла с `CARGO_INCREMENTAL=0` за 9м31с.
- Дальше: чистая пересборка, регрессия 26.3 (порт 25568), `pr_ready.py`;
  окно-снимки пункта 8 и всех пунктов этапа 7 — когда main и net закроют
  1–7 и 9. Машинный упор по-прежнему: без страничного файла rustc падает
  0xC0000409 на `horizon-client`/`horizon-client-render`, если чужие сборки
  держат память; помогает `-j 1` + `CARGO_INCREMENTAL=0`.
- Слияния продолжения прогона 11: master `4ae214c` и lane-net `2f8a425`
  (в нём `c3656ee` — только слияния). В `tools/gen_1211_tables.py`
  авто-слияние: правки main (`OFFSET_TYPES`, `plant`) и мой пер-состояние
  расчёт соединены; `plant` по-прежнему считает полноту блока (трава-блок —
  полный куб и не растение), а `offset`/`full_collision`/контур — по
  состоянию. `.local` перегенерирован, плита bottom false / double true,
  `python -m unittest tests.test_gen_1211_tables` — 14/14.
- Ревью `4ae214c` (main, этап 7, пункты 2–4): трава и мебель больше не
  получают случайный `OffsetType` (иначе рвались дыры в рельефе) — это и
  есть дыры пункта 2; кровати рисуются композитом из block-моделей
  `*_bed_head`/`*_bed_foot` (нога со сдвигом 1 по z), `map_color` даёт
  `default`-цвет, отсутствующие `destroy_oit_stage_*` не становятся
  «missing»-текстурой и трещины падают на `destroy_stage_*` (есть тест),
  иконки паузы не рисуются, если в атласе нет `gui/sprites/pause_menu/bug`,
  а подпись World Options берёт `horizon.pause.world_options` (ключ добавлен
  в `en_us.json`). Явных ошибок нет; замечания: `pause_icons_shown` судит
  по одной иконке (достаточно), `try_insert` глушит и другие ошибки атласа
  (приемлемо, спрайт не рисуется). Окраска биомов (пункт 1) в этом коммите
  не закрыта — за main.
- Сборка чистого дерева пока ждёт память: свободной фиксации 26 МБ, чужая
  lane держит `rustc` ~2 ГБ. Начну, как освободится; сборка с логами для
  диагностики уже была, дерево после откатов и слияний не собиралось.
- **Машинный упор сборки объяснён и обойдён.** `STATUS_STACK_BUFFER_OVERRUN`
  (0xC0000409) на `horizon-client`/`horizon-client-lib` — это переполнение
  стека потоков rustc, а не память: с `RUST_MIN_STACK=67108864` (64 МБ)
  `cargo build -p horizon-client -j 1` (`CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`) прошёл за 3м34с; без переменной падал на том же
  дереве стабильно. Заметка main/net: в этой копии экспортировать
  `RUST_MIN_STACK` перед cargo, иначе «падение по памяти» ложно.
- `cargo check -p horizon-client-render --lib` после слияний — ok (main
  правил `assets.rs`); `cargo check -p horizon-client-lib` без переменной
  падал тем же стеком и до кода не дошёл.
- **Новая обязательная проверка пункта 8** (дописана в этап 7 в `01d0ac1`):
  прыжком с земли нельзя залезть на забор/стену (коллизия 1.5), игрок не
  встаёт на верх забора; также стена, калитка, панель. Нашёл и починил:
  - Модель забора/стены/калитки — 16 px (1.0), но коллизия ванилы — **24 px
    (1.5)**: `FenceBlock`/`WallBlock` дают столб 1.5 и полноростные плечи к
    каждой связи, `FenceGateBlock` закрыт — панель 0..1.5, открыт — **пусто**.
    Генератор брал коллизию из модели, поэтому на забор/стену/калитку можно
    было запрыгнуть. Оракул — собственный экспорт 26.3
    (`.local/horizon-client/26.3/cached-collision.nbt`): забор y [0,1.5],
    x/z [0.375,0.625] со связями до края; стена столб [0.25,0.75]; калитка
    закрыта x [0,1], z [0.375,0.625], открыта — shape 0; панель y [0,1.0].
  - Исправлено в `tools/gen_1211_tables.py`: `fence_collision`,
    `wall_collision`, `gate_collision` строят коллизию по правилу ванилы
    (сетка 16x24x16; `compressed_grid`/`_change_planes`/`_fill_cells`
    обобщены на высоту 24 и дробные боксы), `collision_cells` выбирает их по
    типу блока. Панель/прутья остались из модели: 26.3 тоже 1.0, и прыжок
    через одиночную панель — ванильное поведение (в окне игрок её
    перепрыгивает; это не регрессия).
  - Сгенерированный `cached-collision.nbt` 1.21.11 теперь совпадает с 26.3
    для забора (shape: x [0,0.375,0.625,1], y [0,1.5], z то же, occupied
    крест), стены (столб [0.25,0.75], y [0,1.5]) и калитки (закрыта
    1.5/4 px, открыта пустая). Тесты генератора — 18 (было 14): высоты
    забора/стены/калитки, тонкость по оси `facing`, пустая открытая калитка.
- Окно-проверка этой правки (профиль 1.21.11, не `--offscreen`, порт не
  занят): площадка y=120, забор x[-1..1] z=-2, стена z=-4, калитка z=-6,
  панель x=-3 z=-2, плита x=3 z=-2. Прыжок с зажатым W в забор: пик
  y=122.25 (верх забора 122.5), z упирается в -1.07 и не проходит; стена —
  приземление y=121.00, z=-2.95; калитка — y=121.00, z=-5.07; в панель
  пешком упирается (z=-1.14, шаг 0.6 её не берёт), прыжком перелетает
  (y=121 по ту сторону) — как в ваниле. Снимок
  `.local/qa-stage7-fence.png` (забор, стена, калитка, панель, плита).
- Регрессия 26.3 (этап 6) — окно, сервер 26.3 на 25568 (Zulu 25,
  `-Xmx512M -XX:+UseSerialGC -XX:ActiveProcessorCount=2`, stdin от NUL:
  без него в консоль сервера попадает чужой ввод и он завершается). Клиент
  без профиля: `resources loaded in 3.6s; 35723 block states, 1658 items,
  67 biomes`, вход `HorizonQA`, `/tp` в лес (-16.5,66,7.5) (op добавлен в
  `.local/vanilla-26.3-qa/ops.json`), `screen playing`; снимок
  `.local/qa-26.3-regression2.png` — дубы, берёзы, трава, HUD, рука, как
  `client26.png`. Пин/prepare 26.3 не тронуты; сервер и клиент закрыты по
  PID, чужие java/клиенты не трогал.
- Сборка чистого дерева после слияний: `cargo build -p horizon-client -j 1`
  (`RUST_MIN_STACK=67108864`, `CARGO_INCREMENTAL=0`) — 3м34с, отладочные
  логи `SCAN`/`COLLIDE` из `motion.rs`/`block_collision_scan.rs` откатаны
  перед сборкой.
- Тесты после слияний и правки: `cargo check -p horizon-client --lib` — ok
  (2м06с, со `RUST_MIN_STACK`); `cargo test -p horizon-core --lib
  --test-threads=1` — 164 passed, 4 ignored; `cargo test -p horizon-protocol
  --lib` — 496 passed, 1 ignored; `python -m unittest
  tests.test_gen_1211_tables` — 18/18.
- `python tools/pr_ready.py --quick --base master`: scope 3 файла (+158/−7),
  Cargo.lock не менялся; rustfmt/clippy/тесты крейтов — «нет Rust-правок»;
  label `skip-release`. Красные, но не наши: **public tree** (в git лежат
  `packaging/android/.../*.java` — скрипт запрещает Java в дереве; так на
  базе) и **layers** (у `horizon-android`/`horizon-mod-sdk`/
  `horizon-native-abi` нет записи в `tools/layers.json`; так на базе);
  **Python tests** 980 run, 6 failures + 6 errors — на этой машине нет
  MSVC `link.exe` (launcher fixture), а часть скриптов ждёт `/bin/bash`
  (под Windows путь превращается в `C:Users...`). Наш тест генератора в
  этом прогоне зелёный.
- Итог прогона 11: пункт 8 закрыт в окне — плита (падение/проход, факты
  пер-состояние) и забор/стена/калитка (1.5, не залезть), панель как в
  ваниле (1.0). Этап 6 (26.3) зелёный в окне. `ВСЁ ГОТОВО` не ставить:
  пункты 1–7 и 9 этапа 7 — за main/net (у main незакоммиченный рендер
  кроватей, у net — creative/native), скриншоты этих пунктов делает qa
  после их коммитов.
- Заметка main: `tools/gen_1211_tables.py` правили и main (offset/plant), и
  qa (`state_geometry`/`state_is_full`, `collision_cells` +
  `fence_collision`/`wall_collision`/`gate_collision`, обобщённые
  `_fill_cells`/`_change_planes`/`compressed_grid` до сетки 16x24x16).
  При слиянии сохранить обе части и **перегенерировать**
  `.local/horizon-client/1.21.11` (`gen_1211_tables.py --reports … --root
  …`): без этого в прогоне останутся старые 1.0-коллизии забора/стены/
  калитки. Тем же скриптом закрывается и контур/окклюзия плит.
- Осталось у qa: окно-снимки пунктов 1–7 и 9 (после коммитов main/net),
  финальная строка «ВСЁ ГОТОВО» — только когда все пункты этапа 7
  проверены в окне; при сведении — последний `cargo fmt` (старые файлы
  1.21.11 в `horizon-protocol` по-прежнему не отформатированы, это было до
  qa; массовый fmt даст конфликты с чужими ветками).


## Этап 7 — играбельность (ручная проверка пользователя 16.11.2026, НЕ ГОТОВО)

Пользователь зашёл окном (Horizon-1.21.11.bat: сервер 25566, HORIZON_GAME_VERSION=1.21.11) и нашёл:

1. Нет окраски биомов: трава/листва частично серые или жёлто-оливковые (grass/foliage colormap 1.21.11 не применяется).
2. Дыры в рельефе: часть граней/блоков не рисуется, сквозь мир видно небо.
3. Часть блоков без текстур (missing).
4. Меню паузы: пустые иконки-кнопки, вместо текста ключ menu.worldOptions.button… — нет переводов 1.21.11.
5. Инвентарь (E) не открывается.
6. Чат (T, /) не открывается.
7. Список игроков (Tab) не работает.
8. Физика/движение игрока кривые (коллизии, гравитация, прыжок, скорость — сверить с ванилой 1.21.11).
   Обязательная проверка в окне: прыжком с земли НЕЛЬЗЯ залезть на забор/стену (коллизия 1.5 блока), игрок не должен вставать на верх забора; также стена, калитка, панель, ступенька/плита (на них залезать можно).

9. Производительность: массовые взрывы TNT дают ~1 FPS (debug-сборка). Проверить и оптимизировать на release (cargo build --release): прайминг/физика TNT, частицы взрывов, пересборка чанков — цель как в 26.3, без просадок. (ветка main)
Правило: финальную отметку завершения (стоп-фразу цикла) писать отдельной строкой ТОЛЬКО когда каждый пункт выше проверен в ОКНЕ (не --offscreen) со скриншотом через horizon-ctl, и регрессия 26.3 зелёная. Разделение: main — 1–4 (рендер/ресурсы/UI), net — 5–7 (экраны, пакеты чата/инвентаря/таба), qa — 8 + проверки скриншотами всех пунктов.

я╗┐# ╨Э╨░╤В╨╕╨▓╨╜╤Л╨╣ ╨║╨╗╨╕╨╡╨╜╤В 1.21.11

╨У╨╕╨▒╤А╨╕╨┤ ┬л╨╛╨║╨╜╨╛ 26.3 + `adapt(V1_21_11)`┬╗ ╨╜╨╡ ╤Б╤З╨╕╤В╨░╨╡╤В╤Б╤П ╨║╨╗╨╕╨╡╨╜╤В╨╛╨╝ 1.21.11.
╨б╨║╤А╨╕╨╜╤И╨╛╤В╤Л `client.png` / `day.png` ╨┐╨╛╨║╨░╨╖╤Л╨▓╨░╤О╤В ╤В╨╡╨║╤Б╤В╤Г╤А╤Л ╨╕ ╨╝╨╛╨┤╨╡╨╗╨╕ **26.3**:
╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П 1.21.11 ╨┐╨╡╤А╨╡╨╜╤Г╨╝╨╡╤А╨╛╨▓╨░╨╜╤Л ╨▓ ╨┐╨░╨╗╨╕╤В╤А╤Г 26.3 (`BLOCK_STATE_UP`),
╨╜╨╡╨╕╨╖╨▓╨╡╤Б╤В╨╜╨╛╨╡ ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П ╨║╨░╨╝╨╜╨╡╨╝. ╨н╤В╨╛ ╨▓╤Л╨▒╤А╨░╤Б╤Л╨▓╨░╨╡╤В╤Б╤П ╨╕╨╖ ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11.

26.3 ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨╛╤В╨┤╨╡╨╗╤М╨╜╤Л╨╝ ╤А╨░╨▒╨╛╤З╨╕╨╝ ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝. ╨Я╨╕╨╜ `version.rs` ╨╕
`research-lock.json` ╨╜╨╡ ╨┐╨╡╤А╨╡╨┐╨╕╤Б╤Л╨▓╨░╤О╤В╤Б╤П.

Задачи:
1. Встроенный сервер и LAN в профиле 1.21.11 говорят протоколом 774, версия «1.21.11» в статусе/логах/level.dat (DataVersion 4671), регистры и данные 1.21.11.
2. Генерация мира 1.21.11 (не 26.3), формат сохранения 1.21.11; мир, созданный в Horizon 1.21.11, открывается ванильным 1.21.11 и наоборот.
3. Проверка в ОКНЕ: Horizon 1.21.11 открывает мир для LAN, ванильный клиент 1.21.11 заходит и играет; скриншоты обоих окон. 26.3 одиночная игра не ломается (регрессия).
Разделение: net — пункт 1 (LAN/протокол), main — пункт 2 (мир/сохранения), qa — пункт 3.

## ╨з╤В╨╛ ╤Г╨╢╨╡ ╨╡╤Б╤В╤М ╨╕ ╤З╤В╨╛ ╤Б ╤Н╤В╨╕╨╝ ╨┤╨╡╨╗╨░╤В╤М

╨Ю╤Б╤В╨░╨▓╨╕╤В╤М ╨╕ ╨┐╨╡╤А╨╡╨╕╤Б╨┐╨╛╨╗╤М╨╖╨╛╨▓╨░╤В╤М:

- `horizon_core::profile::GameProfile`: ╨╕╨╝╤П `1.21.11`, ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗ 774,
  DataVersion 4671. ╨Т╤Л╨▒╨╛╤А `HORIZON_GAME_VERSION=1.21.11`. ╨Я╨╛ ╤Г╨╝╨╛╨╗╤З╨░╨╜╨╕╤О 26.3.
- ╨Ъ╨░╨┤╤А, ╤Б╨╢╨░╤В╨╕╨╡ ╨╕ ╤И╨╕╤Д╤А╨╛╨▓╨░╨╜╨╕╨╡ ╨▓ `horizon-protocol` (╨╛╨╜╨╕ ╨╜╨╡ ╨╖╨░╨▓╨╕╤Б╤П╤В ╨╛╤В ╨▓╨╡╤А╤Б╨╕╨╕).
- ╨Э╨░╤В╨╕╨▓╨╜╤Л╨╡ id ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗╨░ 774: `v1_21_11_ids.rs` (╨╕╨╖ `packets.json` ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А╨░).
- ╨а╨░╨╖╨▒╨╛╤А ╤З╨░╨╜╨║╨░ 1.21.11 ╨▓ `v1_21_11.rs`: ╤Б╨╡╨║╤Ж╨╕╨╕ ╨▒╨╡╨╖ ╤Б╤З╤С╤В╤З╨╕╨║╨░ ╨╢╨╕╨┤╨║╨╛╤Б╤В╨╡╨╣,
  ╤Б╨▓╨╡╤В ╨╕╨╖ ╤З╨╡╤В╤Л╤А╤С╤Е ╨╝╨░╤Б╨╛╨║ long ╨╕ ╤Б╨╗╨╛╤С╨▓ ╨┐╨╛ 2048 ╨▒╨░╨╣╤В. ╨Я╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛ ╨╜╨░ ╨╢╨╕╨▓╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡
  (`chunks` ╨▒╨╡╨╖ leftover).
- ╨Ю╤В╤З╤С╤В╤Л ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А╨░ ╨▓ `.local/1.21.11-datagen/` (registries 95, blocks 1166,
  items 1505, entities 157, states 29671). ╨Э╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨╕╤В╤М.
- ╨Ф╨▓╨╕╨╢╨╛╨║ ╨╛╨║╨╜╨░: wgpu, ╨▓╨▓╨╛╨┤, ╨░╤Г╨┤╨╕╨╛╨╝╨╕╨║╤И╨╡╤А, horizon-ctl. ╨Ю╨╜ ╨╜╨╡ ╨╖╨╜╨░╨╡╤В ╨▓╨╡╤А╤Б╨╕╤О,
  ╨┐╨╛╨║╨░ ╨╡╨╝╤Г ╨╜╨╡ ╨┐╨╛╨┤╤Б╤Г╨╜╤Г╤В╤М ╤З╤Г╨╢╨╕╨╡ ╨╝╨╛╨┤╨╡╨╗╨╕.

╨Т╤Л╨▒╤А╨╛╤Б╨╕╤В╤М ╨╕╨╖ ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11 (╨░╨┤╨░╨┐╤В╨╡╤А ╨┤╨╗╤П ┬л╨║╨╗╨╕╨╡╨╜╤В 26.3 ╨│╨╛╨▓╨╛╤А╨╕╤В ╤Б╨╛ ╤Б╤В╨░╤А╤Л╨╝
╤Б╨╡╤А╨▓╨╡╤А╨╛╨╝┬╗ ╨╜╨╡ ╤Г╨┤╨░╨╗╤П╤В╤М):

- `net.rs` `server_profile()` тЖТ `Connection::adapt(V1_21_11)`.
- `GameProfile::wire_protocol`: ╨┐╨╕╨╜╨│ 774 ╨╜╨╡ ╨┤╨╛╨╗╨╢╨╡╨╜ ╨▓╨║╨╗╤О╤З╨░╤В╤М ╨┐╨╡╤А╨╡╨▓╨╛╨┤ ╨▓ 777.
- `mapped_block_state` ╨╕ ╨║╨░╨╝╨╡╨╜╤М-╨╖╨░╨│╨╗╤Г╤И╨║╨░ ╨║╨░╨║ ╤Б╨┐╨╛╤Б╨╛╨▒ ┬л╨┐╨╛╨║╨░╨╖╨░╤В╤М ╨╝╨╕╤А 1.21.11┬╗.
- ╨г╤В╨▓╨╡╤А╨╢╨┤╨╡╨╜╨╕╨╡, ╤З╤В╨╛ ╤А╨╡╤Б╤Г╤А╤Б╤Л `.local/horizon-client/26.3` ╨│╨╛╨┤╤П╤В╤Б╤П ╨┤╨╗╤П ╤Н╤В╨╛╨│╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П.

╨Я╤А╨╛╤В╨╕╨▓╨╛╤А╨╡╤З╨╕╨╡ ╤Б╨╡╨╣╤З╨░╤Б: `uses_adapter()` ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В false, ╨░ ╨▓╤Е╨╛╨┤ ╨╛╨║╨╜╨░ ╨▓╤Б╤С ╤А╨░╨▓╨╜╨╛
╨╖╨╛╨▓╤С╤В ╨░╨┤╨░╨┐╤В╨╡╤А. ╨Э╨░╤В╨╕╨▓╨╜╤Л╨╣ ╨┐╤Г╤В╤М ╤Н╤В╨╛ ╤Г╨▒╨╕╤А╨░╨╡╤В.

## ╨Ю╤В╨║╤Г╨┤╨░ ╤А╨╡╤Б╤Г╤А╤Б╤Л

╨в╨╛╨╗╤М╨║╨╛ ╨╗╨╛╨║╨░╨╗╤М╨╜╤Л╨╡ ╤Д╨░╨╣╨╗╤Л ╨╕╨│╤А╨╛╨║╨░. ╨Т git ╨╜╨╕╤З╨╡╨│╨╛ ╨╕╨╖ Mojang ╨╜╨╡ ╨║╨╗╨░╤Б╤В╤М
(jar, assets, reports, `.local/`).

| ╨з╤В╨╛ | ╨У╨┤╨╡ ╨╗╨╡╨╢╨╕╤В |
|---|---|
| client jar | `1.21.11/1.21.11.jar` ╨╕ `.minecraft/versions/1.21.11/` |
| server jar | `.local/1.21.11-source/server.jar` |
| asset index 29 | `.minecraft/assets` (╤Г╨╢╨╡ ╤Б╨║╨░╤З╨░╨╜ ╨╗╨░╤Г╨╜╤З╨╡╤А╨╛╨╝) |
| ╨╛╤В╤З╤С╤В╤Л | `.local/1.21.11-datagen/server-reports/reports/` |
| ╨▓╤Л╤Е╨╛╨┤ | `.local/horizon-client/1.21.11`, ╨╜╨╡ ╨╖╨░╤В╨╕╤А╨░╤П `26.3` |

`horizon-prepare` ╤Б╨╡╨╣╤З╨░╤Б ╤З╨╕╤В╨░╨╡╤В `research-lock.json` ╨╕ ╨╛╤В╨║╨░╨╢╨╡╤В╤Б╤П ╨╛╤В jar 1.21.11.
╨Х╨│╨╛ ╨╜╨╡ ╨╗╨╛╨╝╨░╤В╤М. ╨Т╤В╨╛╤А╨╛╨╣ ╨┐╤А╨╛╤Д╨╕╨╗╤М ╨│╨╛╤В╨╛╨▓╨╕╤В╤Б╤П ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛╨╣ ╨║╨╛╨╝╨░╨╜╨┤╨╛╨╣ ╤Б ╤Б╨▓╨╛╨╕╨╝ ╨║╨╛╤А╨╜╨╡╨╝
╨╕ Java 21 (╤Г 1.21.11 `java_version` 21, ╨╜╨╡ 25). ╨н╨║╤Б╨┐╨╛╤А╤В╤С╤А╤Л 26.3 ╨┐╤А╨╛╤В╨╕╨▓
jar 1.21.11 ╨╜╨╡ ╨║╨╛╨╝╨┐╨╕╨╗╨╕╤А╨╛╨▓╨░╤В╤М: ╨╝╨╛╨┤╨╡╨╗╨╕ ╨╕ ╤П╨╖╤Л╨║ ╨▒╨╡╤А╤Г╤В╤Б╤П ╨╕╨╖ jar ╨╕ ╨╕╨╜╨┤╨╡╨║╤Б╨░ ╨░╤Б╤Б╨╡╤В╨╛╨▓,
╤А╨╡╨╡╤Б╤В╤А╤Л тАФ ╨╕╨╖ ╤Г╨╢╨╡ ╤Б╨╜╤П╤В╨╛╨│╨╛ `--reports`.

╨д╨░╨║╤В╤Л ╨▓╨╡╤А╤Б╨╕╨╕, ╨╜╨╡ ╨▓╨╝╨╡╤Б╤В╨╛ ╨┐╨╕╨╜╨░, ╨░ ╤А╤П╨┤╨╛╨╝ ╤Б ╨╜╨╕╨╝: ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗ 774, DataVersion 4671,
╤А╨╡╤Б╤Г╤А╤Б╨┐╨░╨║ (75, 0), ╨┤╨░╤В╨░╨┐╨░╨║ (94, 1). ╨Ш╤Б╤В╨╛╤З╨╜╨╕╨║: `version.json` ╨▓╨╜╤Г╤В╤А╨╕ client jar.

## ╨з╤В╨╛ ╤Б╨┤╨╡╨╗╨░╤В╤М ╨▓╨╡╤А╤Б╨╕╨╛╨╜╨╜╤Л╨╝

╨Ю╨┤╨╕╨╜ ╨┐╤А╨╛╤Ж╨╡╤Б╤Б, ╨┤╨▓╨░ ╨┐╤А╨╛╤Д╨╕╨╗╤П. ╨Ъ╨╛╨┤ 26.3 ╨╜╨╡ ╨▓╨╡╤В╨▓╨╕╤В╤Б╤П ┬л╨╡╤Б╨╗╨╕ 1.21.11┬╗ ╨┐╨╛ ╨▓╤Б╨╡╨╝╤Г
`game.rs`. ╨Т╨╡╤А╤Б╨╕╤П ╨▓╤Л╨▒╨╕╤А╨░╨╡╤В╤Б╤П ╨╜╨░ ╨│╤А╨░╨╜╨╕╤Ж╨╡: ╤А╨╡╤Б╤Г╤А╤Б╤Л, ╤В╨░╨▒╨╗╨╕╤Ж╤Л, ╨║╨╛╨┤╨╡╨║╨╕.

| ╨б╨╗╨╛╨╣ | 26.3 (╨║╨░╨║ ╤Б╨╡╨╣╤З╨░╤Б) | 1.21.11 |
|---|---|---|
| `horizon-core` `version.rs` | ╨┐╨╕╨╜, ╨╜╨╡ ╤В╤А╨╛╨│╨░╤В╤М | ╤В╨░╨▒╨╗╨╕╤Ж╨░ ╤Д╨░╨║╤В╨╛╨▓ ╨▓ `profile`, ╨╜╨╡ ╨▓ ╨┐╨╕╨╜╨╡ |
| `horizon-prepare` | `.local/horizon-client/26.3` | ╨╛╤В╨┤╨╡╨╗╤М╨╜╤Л╨╣ ╨▓╤Л╤Е╨╛╨┤, ╤Б╨▓╨╛╨╣ lock ╨╜╨╡ ╨▓ git |
| `horizon-assets` | ╨╝╨╛╨┤╨╡╨╗╨╕ ╨╕╨╖ ╨┐╨░╨┐╨║╨╕ 26.3 | ╨╝╨╛╨┤╨╡╨╗╨╕ ╨╕╨╖ ╨┐╨░╨┐╨║╨╕ 1.21.11 |
| ╨▒╨╗╨╛╨║╨╕/╨┐╤А╨╡╨┤╨╝╨╡╤В╤Л | ╤В╨░╨▒╨╗╨╕╤Ж╤Л 26.3 | id ╨╕╨╖ `registries.json` / `blocks.json` 1.21.11 |
| `horizon-protocol` ╨┐╨░╨║╨╡╤В╤Л | `ids.rs`, ╨║╨╛╨┤╨╡╨║╨╕ 777 | ╨║╨╛╨┤╨╡╨║╨╕ 774 ╤А╤П╨┤╨╛╨╝, ╨╜╨╡ ╨┐╨╡╤А╨╡╨▓╨╛╨┤ ╨▓ 777 |
| `net.rs` | handshake 777, ╨▒╨╡╨╖ adapt | handshake 774, ╤А╨░╨╖╨▒╨╛╤А ╨┐╨░╨║╨╡╤В╨╛╨▓ 774 |
| ╨╝╨╡╨╜╤О, `/version`, F3 | ╤Б╤В╤А╨╛╨║╨░ 26.3 | ╤Б╤В╤А╨╛╨║╨░ `Minecraft 1.21.11` |
| ╤П╨╖╤Л╨║ ╨╕ ╨╖╨▓╤Г╨║╨╕ | ╨┐╨░╨║ 26.3 | `assets/minecraft/lang` ╨╕ ╨╖╨▓╤Г╨║╨╕ ╨╕╨╜╨┤╨╡╨║╤Б╨░ 29 |

╨Р╨┤╨░╨┐╤В╨╡╤А (`adapter/`) ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╤В╨╛╨╗╤М╨║╨╛ ╤Г ╨┐╤А╨╛╤Д╨╕╨╗╤П 26.3, ╨╡╤Б╨╗╨╕ ╨║╨╛╨│╨┤╨░-╨╜╨╕╨▒╤Г╨┤╤М
╨▓╨║╨╗╤О╤З╨░╤В `HORIZON_OLDER_SERVERS`. ╨Я╤А╨╛╤Д╨╕╨╗╤М 1.21.11 ╨╡╨│╨╛ ╨╜╨╡ ╨▓╤Л╨╖╤Л╨▓╨░╨╡╤В.

## ╨н╤В╨░╨┐╤Л

╨У╨╛╤В╨╛╨▓╨╛ ╤В╨╛╨╗╤М╨║╨╛ ╨╡╤Б╨╗╨╕ ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╨╜╨╕╨╢╨╡ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В ╨╜╨░ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 **╨▒╨╡╨╖**
`adapt()` ╨╕ ╨▒╨╡╨╖ ╨┐╨░╨┐╨║╨╕ ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ 26.3.

1. **╨Ъ╨╛╤А╨╡╨╜╤М ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓.** ╨Т ╤А╨░╨▒╨╛╤В╨╡. ╨б╨┤╨╡╨╗╨░╨╜╨╛: ╨┐╤А╨╛╤Д╨╕╨╗╤М ╨▓╤Л╨▒╨╕╤А╨░╨╡╤В
   `.local/horizon-client/1.21.11`; F3, `/version` ╨╕ ╨╖╨░╨│╨╛╨╗╨╛╨▓╨╛╨║ ╨╛╨║╨╜╨░ ╨▒╨╡╤А╤Г╤В ╨╕╨╝╤П
   ╨┐╤А╨╛╤Д╨╕╨╗╤П; ╨╖╨░╨│╤А╤Г╨╖╤З╨╕╨║ ╤Б╨▓╨╡╤А╤П╨╡╤В `data_version` ╤Б ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝ (4671), ╨╜╨╡ ╤Б ╨┐╨╕╨╜╨╛╨╝ 5023.
   ╨Ш╨╖ ╨╗╨╛╨║╨░╨╗╤М╨╜╨╛╨│╨╛ jar ╤А╨░╤Б╨┐╨░╨║╨╛╨▓╨░╨╜╤Л ╨╝╨╛╨┤╨╡╨╗╨╕, blockstates, ╤В╨╡╨║╤Б╤В╤Г╤А╤Л ╨▒╨╗╨╛╨║╨╛╨▓ ╨╕
   `en_us.json`. ╨Ш╨╖ ╨╛╤В╤З╤С╤В╨░ ╤Б╨╛╨▒╤А╨░╨╜╤Л `facts.json` (29671 ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╣) ╨╕
   `block-tags.json`. ╨Т git ╨╕╤Е ╨╜╨╡╤В.
   ╨г╨┐╨╛╤А: ╨┐╨╛╤Б╨╗╨╡ ╤А╨╡╨╡╤Б╤В╤А╨░ ╨╖╨░╨│╤А╤Г╨╖╤З╨╕╨║ ╨▓╤Б╤С ╨╡╤Й╤С ╨╢╨┤╤С╤В ╤Д╨░╨╣╨╗╤Л `horizon-prepare`
   (`render-definitions.json`, ╨▒╨╕╨╛╨╝╤Л, ╨╖╨▓╤Г╨║╨╕, panorama). ╨н╨║╤Б╨┐╨╛╤А╤В╤С╤А╤Л 26.3 ╨╜╨░
   jar 1.21.11 ╨╜╨╡ ╨│╨╛╨╜╤П╤В╤М. ╨Ю╨▒╤Е╨╛╨┤: ╤З╨╕╤В╨░╤В╤М ╨╝╨╛╨┤╨╡╨╗╨╕ ╨┐╤А╤П╨╝╨╛ ╨╕╨╖ `assets/` ╤Н╤В╨╛╨╣ ╨┐╨░╨┐╨║╨╕
   ╨╕ ╨┐╤А╨╛╨┐╤Г╤Б╨║╨░╤В╤М ╤Д╨░╨╣╨╗╤Л, ╨║╨╛╤В╨╛╤А╤Л╤Е ╤Г 1.21.11 ╨╡╤Й╤С ╨╜╨╡╤В, ╨╜╨╡ ╨┐╨╛╨┤╤Б╤В╨░╨▓╨╗╤П╤П ╨┐╨░╨┐╨║╤Г 26.3.
   26.3 ╨▒╨╡╨╖ ╨┐╨╡╤А╨╡╨╝╨╡╨╜╨╜╨╛╨╣ ╨┐╤А╨╛╤Д╨╕╨╗╤П ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╤Б╨╝╨╛╤В╤А╨╕╤В ╨▓ ╤Б╨▓╨╛╤О ╨┐╨░╨┐╨║╤Г. ╨Ю╤Ж╨╡╨╜╨║╨░: 2тАУ4 ╨┤╨╜╤П.

2. **╨а╨╡╨╡╤Б╤В╤А╤Л.** ╨Ш╨│╤А╨╛╨▓╤Л╨╡ ╤В╨░╨▒╨╗╨╕╤Ж╤Л ╨▒╨╗╨╛╨║╨╛╨▓, ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓ ╨╕ ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣ ╤З╨╕╤В╨░╤О╤В ╨╛╤В╤З╤С╤В
   1.21.11 (29671 ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╣, 1166 ╨▒╨╗╨╛╨║╨╛╨▓, 1505 ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓, 157 ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣).
   ╨Э╨╡╤В ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨░ id ╨▓ 26.3 ╨╕ ╨╜╨╡╤В ╨║╨░╨╝╨╜╤П ╨┤╨╗╤П ┬л╨╜╨╡╨╕╨╖╨▓╨╡╤Б╤В╨╜╨╛╨│╨╛┬╗. ╨Ю╤Ж╨╡╨╜╨║╨░: 2тАУ3 ╨┤╨╜╤П.

3. **╨Э╨░╤В╨╕╨▓╨╜╤Л╨╣ play ╨▓ ╨╛╨║╨╜╨╡.** Login, ╤З╨░╨╜╨║╨╕, ╨┐╨╛╨╖╨╕╤Ж╨╕╤П, keep-alive ╨╕╨┤╤Г╤В ╨║╨╛╨┤╨╡╨║╨░╨╝╨╕
   774 (`v1_21_11.rs`), ╨╜╨╡ ╤З╨╡╤А╨╡╨╖ ╨░╨┤╨░╨┐╤В╨╡╤А. ╨б╨╡╤А╨▓╨╡╤А 1.21.11 ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В ╨▓╤Е╨╛╨┤.
   ╨Ю╤Ж╨╡╨╜╨║╨░: 4тАУ7 ╨┤╨╜╨╡╨╣.

4. **╨Ь╨╡╤И ╨╕╨╖ ╨╝╨╛╨┤╨╡╨╗╨╡╨╣ 1.21.11.** ╨Ф╨╜╨╡╨▓╨╜╨╛╨╣ ╤Б╨║╤А╨╕╨╜╤И╨╛╤В ╤А╨░╨▓╨╜╨╕╨╜╤Л: ╤В╤А╨░╨▓╨░, ╨┤╤Г╨▒, ╨▓╨╛╨┤╨░
   ╤А╨░╨╖╨╗╨╕╤З╨╕╨╝╤Л ╨╕ ╨▓╨╖╤П╤В╤Л ╨╕╨╖ jar 1.21.11, ╨╜╨╡ ╨╕╨╖ ╨░╤В╨╗╨░╤Б╨░ 26.3. ╨Ю╤Ж╨╡╨╜╨║╨░: 5тАУ8 ╨┤╨╜╨╡╨╣.

5. **╨Ф╨╡╨╣╤Б╤В╨▓╨╕╤П.** ╨е╨╛╨┤╤М╨▒╨░, ╤Б╨╗╨╛╨╝╨░╤В╤М, ╨┐╨╛╤Б╤В╨░╨▓╨╕╤В╤М, ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╤М, ╤З╨░╤В тАФ ╨┐╨░╨║╨╡╤В╤Л 774,
   ╤Б╨╡╤А╨▓╨╡╤А ╨╕╤Е ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В. ╨Ю╤Ж╨╡╨╜╨║╨░: 4тАУ6 ╨┤╨╜╨╡╨╣.

6. **╨а╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3.** ╨С╨╡╨╖ ╨┐╨╡╤А╨╡╨╝╨╡╨╜╨╜╨╛╨╣ ╨┐╤А╨╛╤Д╨╕╨╗╤П ╨╛╨║╨╜╨╛ ╨▓╤Е╨╛╨┤╨╕╤В ╨╜╨░ ╤Б╨╡╤А╨▓╨╡╤А 26.3
   ╨╕ ╤А╨╕╤Б╤Г╨╡╤В ╨╗╨╡╤Б, ╨║╨░╨║ `client26.png`. ╨Я╨╕╨╜ ╨╕ prepare 26.3 ╨╜╨╡ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╤Л.
   ╨Ю╤Ж╨╡╨╜╨║╨░: 1тАУ2 ╨┤╨╜╤П.

╨б╤Г╨╝╨╝╨░: ╨╛╨║╨╛╨╗╨╛ 3тАУ5 ╨╜╨╡╨┤╨╡╨╗╤М. ╨У╨╕╨▒╤А╨╕╨┤╨╜╤Л╨╡ ╤Б╨║╤А╨╕╨╜╤И╨╛╤В╤Л ╨▓ ╤Н╤В╨╛╤В ╤Б╤А╨╛╨║ ╨╜╨╡ ╨╖╨░╤Б╤З╨╕╤В╤Л╨▓╨░╤О╤В╤Б╤П.

## ╨з╨╡╨│╨╛ ╨╜╨╡ ╨┤╨╡╨╗╨░╤В╤М

- ╨Э╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨╕╤В╤М jar, ╨░╤Б╤Б╨╡╤В╤Л, ╨╛╤В╤З╤С╤В╤Л, `.local/`.
- ╨Э╨╡ ╨┐╨╛╨┤╨╝╨╡╨╜╤П╤В╤М ╨┐╨╕╨╜ 26.3 ╨╕ ╨╜╨╡ ╨╝╨╡╨╜╤П╤В╤М `applicationId`.
- ╨Э╨╡ ╤З╨╕╨╜╨╕╤В╤М ┬л╨║╨░╨╝╨╡╨╜╤М┬╗ ╨┤╨╛╨┐╨╕╤Б╤Л╨▓╨░╨╜╨╕╨╡╨╝ `BLOCK_STATE_UP`: ╤Н╤В╨╛ ╨┐╤Г╤В╤М ╨│╨╕╨▒╤А╨╕╨┤╨░.
- ╨Э╨╡ ╨╖╨░╨┐╤Г╤Б╨║╨░╤В╤М ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╤Л 26.3 ╨╜╨░ jar 1.21.11.

## ╨а╨░╤Б╨┐╤А╨╡╨┤╨╡╨╗╨╡╨╜╨╕╨╡ ╨╜╨░ ╤В╤А╨╕ ╨▓╨╡╤В╨║╨╕ (╨┐╨░╤А╨░╨╗╨╗╨╡╨╗╤М╨╜╨░╤П ╤А╨░╨▒╨╛╤В╨░)

- **main** (`master`, ╨┐╨░╨┐╨║╨░ `1.21.11`): ╤Н╤В╨░╨┐╤Л 1, 2, 4. ╨Я╨╛╤А╤В ╤Б╨╡╤А╨▓╨╡╤А╨░ 25566.
- **net** (`lane-net`, ╨┐╨░╨┐╨║╨░ `1.21.11-net`): ╤Н╤В╨░╨┐╤Л 3, 5. ╨Я╨╛╤А╤В 25567.
- **qa** (`lane-qa`, ╨┐╨░╨┐╨║╨░ `1.21.11-qa`): ╤Н╤В╨░╨┐ 6, ╤В╨╡╤Б╤В╤Л, ╨┐╨╛╤З╨╕╨╜╨║╨░ ╤Б╨▒╨╛╤А╨║╨╕, ╤А╨╡╨▓╤М╤О. ╨Я╨╛╤А╤В 25568.

╨Ъ╨░╨╢╨┤╨░╤П ╨▓╨╡╤В╨║╨░ ╨▓ ╨╜╨░╤З╨░╨╗╨╡ ╨┐╤А╨╛╨│╨╛╨╜╨░ ╤Б╨╗╨╕╨▓╨░╨╡╤В ╨▓ ╤Б╨╡╨▒╤П ╨┤╨▓╨╡ ╨┤╤А╤Г╨│╨╕╨╡. `.local/` ╨╛╨▒╤Й╨╕╨╣ (junction).

## ╨Я╤А╨╛╨│╤А╨╡╤Б╤Б main

- ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (1bccb83) ╨▓╨╗╨╕╤В, `lane-qa` ╤Б╨╛╨▓╨┐╨░╨┤╨░╨╗ ╤Б master ╨╜╨░ ╨╝╨╛╨╝╨╡╨╜╤В ╨┐╤А╨╛╨│╨╛╨╜╨░.
  ╨Т `lane-net` ╨╜╨░╤И╨╗╨░╤Б╤М ╨╛╤И╨╕╨▒╨║╨░ ╤Б╨▒╨╛╤А╨║╨╕: `v1_21_11/native.rs:305` тАФ `let ... else`
  ╨▓ `else` ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╗ ╨║╨╛╤А╤В╨╡╨╢, ╨░ ╨╜╨╡ ╤А╨░╤Б╤Е╨╛╨┤╨╕╨╗╤Б╤П (E0308), ╨╕ ╨╗╨╕╤И╨╜╨╕╨╣ ╨╕╨╝╨┐╨╛╤А╤В
  `packets::configuration`. ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛ ╨╝╨╕╨╜╨╕╨╝╨░╨╗╤М╨╜╨╛ (match + ╤З╨╕╤Б╤В╨║╨░ ╨╕╨╝╨┐╨╛╤А╤В╨░),
  ╨╕╨╜╨░╤З╨╡ ╨▓╨╡╤В╨║╨░ ╨╜╨╡ ╤Б╨╛╨▒╨╕╤А╨░╨╗╨░╤Б╤М.
- ╨н╤В╨░╨┐ 1/4: `model-states.json` ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ╨╛╨▒╤П╨╖╨░╤В╨╡╨╗╨╡╨╜. ╨Х╤Б╨╗╨╕ ╤Д╨░╨╣╨╗╨░ ╨╜╨╡╤В,
  ╨┤╨╛╨║╤Г╨╝╨╡╨╜╤В ╨▓╤Л╨▓╨╛╨┤╨╕╤В╤Б╤П ╨╕╨╖ ╤Б╨░╨╝╨╛╨│╨╛ ╤А╨╡╨╡╤Б╤В╤А╨░
  (`models/catalog.rs::derive_model_states`, `load_model_states`): ╤Б╤Е╨╡╨╝╨░
  ╤Б╨▓╨╛╨╣╤Б╤В╨▓ (named-╨╖╨╜╨░╤З╨╡╨╜╨╕╤П ╨╗╨╕╨▒╨╛ integer-╨┤╨╕╨░╨┐╨░╨╖╨╛╨╜ ╨┤╨╗╤П ╨┐╨╛╨┤╤А╤П╨┤ ╨╕╨┤╤Г╤Й╨╕╤Е ╤З╨╕╤Б╨╡╨╗) ╨╕
  ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П ╨▓ ╨╜╨░╤В╨╕╨▓╨╜╨╛╨╝ ╨┐╨╛╤А╤П╨┤╨║╨╡. ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨╜╨░ 26.3: ╨▓╤Л╨▓╨╛╨┤ ╤Б╨╛╨▓╨┐╨░╨╗ ╤Б ╨│╨╛╤В╨╛╨▓╤Л╨╝
  `model-states.json` ╨┤╨╗╤П ╨▓╤Б╨╡╤Е 1286 ╨▒╨╗╨╛╨║╨╛╨▓ ╤А╨╡╨╡╤Б╤В╤А╨░ (0 ╤А╨░╤Б╤Е╨╛╨╢╨┤╨╡╨╜╨╕╨╣; ╨▓ ╤Д╨░╨╣╨╗╨╡
  ╨╡╤Й╤С 2 ╨▒╨╗╨╛╨║╨░ ╨▓╨╜╨╡ ╤А╨╡╨╡╤Б╤В╤А╨░ тАФ item_frame/glow_item_frame). ╨Ф╨╗╤П 1.21.11 ╨▓╤Л╨▓╨╛╨┤
  ╨┤╨░╤С╤В 1166 ╨▒╨╗╨╛╨║╨╛╨▓. ╨С╨╗╨╛╨║╤Б╤В╨╡╨╣╤В╤Л ╨╕ ╨╝╨╛╨┤╨╡╨╗╨╕ ╨┐╨╡╨║╤Г╤В╤Б╤П ╨╕╨╖ `assets/` ╤Н╤В╨╛╨╣ ╨┐╨░╨┐╨║╨╕.
- ╨н╤В╨░╨┐ 4 (╨╖╨░╨│╨╛╤В╨╛╨▓╨║╨░): ╨┐╤А╨╕ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 ╨▒╨╡╨╖ `occlusion.nbt` ╤Б╨▓╨╡╤В╨╛╨▓╤Л╨╡
  ╤В╨░╨▒╨╗╨╕╤Ж╤Л ╤Б╤В╤А╨╛╤П╤В╤Б╤П ╨╕╨╖ ╤Д╨░╨║╤В╨╛╨▓ (`LightTables::new`), ╨▒╨╡╨╖ ╨┐╨░╨╜╨╕╨║╨╕ ╨╕ ╨▒╨╡╨╖ 26.3.
- ╨Ы╨╛╨║╨░╨╗╤М╨╜╨╛ (╨╜╨╡ ╨▓ git) ╨╕╨╖ `server.jar` (╨▓╨╜╤Г╤В╤А╨╡╨╜╨╜╨╕╨╣ `server-1.21.11.jar`)
  ╤А╨░╤Б╨┐╨░╨║╨╛╨▓╨░╨╜ `data/` (7557 ╤Д╨░╨╣╨╗╨╛╨▓) ╨▓ `.local/horizon-client/1.21.11`:
  ╨▒╨╕╨╛╨╝╤Л, `dimension_type`, ╤А╨╡╤Ж╨╡╨┐╤В╤Л, ╤В╨╡╨│╨╕, worldgen/╤Б╤В╤А╤Г╨║╤В╤Г╤А╤Л. ╨н╤В╨╛ ╨╖╨░╨║╤А╤Л╨▓╨░╨╡╤В
  `Biomes::load` ╨╕ `Environment::load` ╨▒╨╡╨╖ ╨┐╨░╨┐╨║╨╕ 26.3.
- ╨Я╤А╨╛╨│╨╛╨╜ (╤Б╤В╨░╤А╤Л╨╣ ╨▒╨╕╨╜╨░╤А╤М, headless, ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11): ╨┐╨╛╤Б╨╗╨╡ ╨┐╨╛╤П╨▓╨╗╨╡╨╜╨╕╤П
  ╨▓╤Л╨▓╨╡╨┤╨╡╨╜╨╜╨╛╨│╨╛ `model-states.json` ╨╖╨░╨│╤А╤Г╨╖╨║╨░ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В ╤А╨╡╨╡╤Б╤В╤А ╨╕ ╨┐╨╡╤З╤С╤В ╨╝╨╛╨┤╨╡╨╗╨╕
  (1122 ╤Б╨╗╨╛╤П ╤Б╨┐╤А╨░╨╣╤В╨╛╨▓ 32 px), ╨╖╨░╤В╨╡╨╝ ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╤Б╨╗╨╡╨┤╤Г╤О╤Й╨╡╨╡ ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╨╕╨╡:
  `block-behaviours.json` / `gameplay-facts.json` (`BlockFacts`). ╨н╤В╨╛
  ╤А╨╛╨▓╨╜╨╛ ╤Г╨┐╨╛╤А ╨╕╨╖ ╨┐╨╗╨░╨╜╨░.
- ╨б╨╗╨╡╨┤╤Г╤О╤Й╨╕╨╡ ╤Г╨┐╨╛╤А╤Л (╨┐╨╛ ╨║╨╛╨┤╤Г ╨╖╨░╨│╤А╤Г╨╖╨║╨╕): `occlusion.nbt` тЖТ ╨╖╨░╨║╤А╤Л╤В ╤Д╨╛╨╗╨▒╤Н╨║╨╛╨╝;
  `cached-collision.nbt` (╨╜╤Г╨╢╨╡╨╜ ╨┐╤Г╤Б╤В╨╛╨╣ ╤А╨╡╨╡╤Б╤В╤А ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╣), `movement-properties.nbt`
  + `attributes.json` (`MotionResources`), `items.json`, `entity-models.json`,
  ╨╖╨▓╤Г╨║╨╕ ╨╕ ╨┐╨░╨╜╨╛╤А╨░╨╝╨░. `gameplay-facts.json` тАФ ╨┐╨╛-╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╣╨╜╤Л╨╣ ╤Н╨║╤Б╨┐╨╛╤А╤В ╨╕╨╖
  ╨╛╨▒╤К╨╡╨║╤В╨╛╨▓ ╨▒╨╗╨╛╨║╨╛╨▓, ╨╕╨╖ `--reports` ╨╜╨╡ ╨▓╤Л╨▓╨╛╨┤╨╕╤В╤Б╤П; ╨┐╤Г╤В╤М ╤Н╤В╨░╨┐╨░ 2 тАФ ╨┐╨╛╤Б╤В╤А╨╛╨╕╤В╤М
  ╤В╨░╨▒╨╗╨╕╤Ж╤Г ╨┐╨╛╨▓╨╡╨┤╨╡╨╜╨╕╤П ╨╕╨╖ `blocks.json` (`definition.type`/`properties`/`states`)
  ╨╗╨╕╨▒╨╛ ╨╛╤В╨┤╨╡╨╗╤М╨╜╤Л╨╣ ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А ╨┐╨╛╨┤ jar 1.21.11, ╨╜╨╡ ╨╖╨░╨┐╤Г╤Б╨║╨░╤П ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╤Л 26.3.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░: `cargo check -p horizon-client-render -p horizon-protocol --lib`
  ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В. ╨Ы╨╕╨╜╨║╨╛╨▓╨║╨░ lib-╤В╨╡╤Б╤В╨╛╨▓ ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ ╨╝╨░╤И╨╕╨╜╤Л
  (`rustc-LLVM ERROR: out of memory`, `STATUS_STACK_BUFFER_OVERRUN`), ╨╜╨╡ ╨┐╨╛
  ╨║╨╛╨┤╤Г; ╨┐╤А╨╛╨│╨╜╨░╤В╤М ╤В╨╡╤Б╤В `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  ╤Б╤В╨╛╨╕╤В ╨╜╨░ qa, ╨║╨╛╨│╨┤╨░ ╨┐╨░╨╝╤П╤В╤М ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨░.
- ╨Я╤А╨╛╨│╨╛╨╜ 2. ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (d545466, ╤Д╨╕╨║╤Б serverbound ╨▓
  `v1_21_11/native.rs`) ╨╕ `lane-qa` (af5ecda) ╨▓╨╗╨╕╤В╤Л; ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В ╨▓
  `v1_21_11/native.rs` ╤А╨╡╤И╤С╨╜ ╨▓ ╨┐╨╛╨╗╤М╨╖╤Г ╨▓╨╡╤А╤Б╨╕╨╕ net.
- ╨в╨░╨▒╨╗╨╕╤Ж╤Л, ╨║╨╛╤В╨╛╤А╤Л╤Е ╤Г 1.21.11 ╨╜╨╡ ╨▒╤Л╨╗╨╛, ╤В╨╡╨┐╨╡╤А╤М ╨▓╤Л╨▓╨╛╨┤╤П╤В╤Б╤П ╨╕╨╖ ╨╗╨╛╨║╨░╨╗╤М╨╜╤Л╤Е ╨╛╤В╤З╤С╤В╨╛╨▓ ╨╕
  ╨╝╨╛╨┤╨╡╨╗╨╡╨╣: `tools/gen_1211_tables.py` ╨┐╨╕╤И╨╡╤В `gameplay-facts.json` (29671
  ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡, ╨┐╨╛-state ╤Д╨░╨║╤В╤Л ╨╕╨╖ blockstates/models: ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒, ╨╛╨║╨║╨╗╤О╨╖╨╕╤П,
  ╨╢╨╕╨┤╨║╨╛╤Б╤В╤М, ╤Б╨▓╨╡╤В, ╨║╨╛╨╗╨╗╨╕╨╖╨╕╤П), `block-behaviours.json` (╤Ж╨╡╨┐╨╛╤З╨║╨╕ ╨║╨╗╨░╤Б╤Б╨╛╨▓ ╨╕╨╖
  `definition.type`, per-state sturdy/solid), `movement-properties.nbt`
  (friction/speed/jump/bounce ╨┐╨╛ ╨╕╨╝╨╡╨╜╨╕ ╨▒╨╗╨╛╨║╨░), `cached-collision.nbt`
  (╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒ ╨╗╨╕╨▒╨╛ ╨┐╤Г╤Б╤В╨╛ ╤З╨╡╤А╨╡╨╖ ╨║╨░╨╜╨╛╨╜╨╕╤З╨╡╤Б╨║╨╕╨╡ ╤Д╨╛╤А╨╝╤Л), `landing-definitions.json`,
  `damage-catalog.json`, `player-float-ids.json`, `items.json` (╨┐╨╗╨╛╤Б╨║╨╕╨╡
  ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨╕╨╖ ╨╛╤В╤З╤С╤В╨░) ╨╕ `attributes.json` (╤А╨╡╨╡╤Б╤В╤А ╨░╤В╤А╨╕╨▒╤Г╤В╨╛╨▓ ╨╕ ╨▒╨░╨╖╤Л ╨╕╨│╤А╨╛╨║╨░).
  ╨Т git ╨╜╨╕╤З╨╡╨│╨╛ ╨╕╨╖ ╤Н╤В╨╛╨│╨╛ ╨╜╨╡ ╨┐╨╛╨┐╨░╨┤╨░╨╡╤В тАФ ╤В╨╛╨╗╤М╨║╨╛ ╤Б╨║╤А╨╕╨┐╤В.
- ╨Т╨╡╤А╤Б╨╕╤П ╤В╨░╨▒╨╗╨╕╤Ж: `GameProfile::accepts_data_version` (pin 5023 ╨╗╨╕╨▒╨╛ ╨▓╨╡╤А╤Б╨╕╤П
  ╨▓╤Л╨▒╤А╨░╨╜╨╜╨╛╨│╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П). ╨Х╤С ╤З╨╕╤В╨░╤О╤В `movement_properties`, `collision`,
  `block_properties`, ╨║╨░╤В╨░╨╗╨╛╨│ ╨░╤В╤А╨╕╨▒╤Г╤В╨╛╨▓ ╨╕ ╨║╨░╤В╨░╨╗╨╛╨│ ╤Г╤А╨╛╨╜╨░; 26.3 ╨▒╨╡╨╖ ╨┐╨╡╤А╨╡╨╝╨╡╨╜╨╜╨╛╨╣
  ╨┐╤А╨╛╤Д╨╕╨╗╤П ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В ╤В╨╛╨╗╤М╨║╨╛ 5023 (╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛ ╤В╨╡╤Б╤В╨╛╨╝).
- ╨Ш╨╖ ╨╗╨╛╨║╨░╨╗╤М╨╜╨╛╨│╨╛ client jar ╨┤╨╛╨▒╤А╨░╨╜╤Л `textures/colormap` (╤В╤А╨░╨▓╨░/╨╗╨╕╤Б╤В╨▓╨░),
  `textures/font`, `gui`, `misc`, `particle`, `entity`, `environment`,
  `painting`, `map`, `mob_effect`, `font/` тАФ ╨▓ `.local`, ╨╜╨╡ ╨▓ git.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╤В╨░╨▒╨╗╨╕╤Ж ╨▒╨╡╨╖ ╨╛╨║╨╜╨░: `cargo test -p horizon-items --lib
  blocks::decode::tests::one_twenty -- --ignored` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В (╤А╨╡╨╡╤Б╤В╤А 29671,
  ╤В╤А╨░╨▓╨░ тАФ MODEL+╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒, ╨▓╨╛╨┤╨░ тАФ INVISIBLE/fluid, ╨╗╨╕╤Б╤В╨▓╨░ ╨╛╨║╨║╨╗╤О╨┤╨╕╤А╤Г╨╡╤В,
  ╨║╨╛╤А╨╛╤В╨║╨░╤П ╤В╤А╨░╨▓╨░ ╨┐╤А╨╛╨┐╤Г╤Б╨║╨░╨╡╤В ╨╜╨╡╨▒╨╛); ╨┐╤А╨╛╨▒╨╜╨╕╨║ ╨╜╨░ `horizon-world` ╨┐╤А╨╛╤З╨╕╤В╨░╨╗
  movement/collision/attributes/damage/landing (╤Г╨┤╨░╨╗╤С╨╜ ╨┐╨╛╤Б╨╗╨╡ ╨┐╤А╨╛╨│╨╛╨╜╨░).
- ╨г╨┐╨╛╤А: ╤Б╨▒╨╛╤А╨║╨░ `horizon-client-render` ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ (`STATUS_STACK_BUFFER_OVERRUN`,
  LLVM OOM) ╨┐╤А╨╕ ╤В╤А╤С╤Е ╨┐╨░╤А╨░╨╗╨╗╨╡╨╗╤М╨╜╤Л╤Е lane-╤Б╨▒╨╛╤А╨║╨░╤Е; `cargo check` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В.
  ╨Я╤А╨╕╤З╨╕╨╜╨░ ╤В╨╛╤З╨╜╨╡╨╡: ╨╜╨░ ╨╝╨░╤И╨╕╨╜╨╡ ╨╜╨╡╤В ╤Д╨░╨╣╨╗╨░ ╨┐╨╛╨┤╨║╨░╤З╨║╨╕ (`commit limit` = 32 ╨У╨С, ╨▒╨╡╨╖
  pagefile), ╨░ ╤В╤А╨╕ lane ╨╛╨┤╨╜╨╛╨▓╤А╨╡╨╝╨╡╨╜╨╜╨╛ ╨┤╨╡╤А╨╢╨░╤В ╨║╨╛╨╝╨╝╨╕╤В; `memory allocation of
  50855952 bytes failed` ╨┐╤А╨╕ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╤Л╤Е ~7 ╨У╨С RAM. ╨Ю╨▒╤Е╨╛╨┤: ╤Б╨▒╨╛╤А╨║╨░ ╤Б
  `CARGO_PROFILE_DEV_DEBUG=0`, `-j 1` ╨▓ ╨╝╨╛╨╝╨╡╨╜╤В, ╨║╨╛╨│╨┤╨░ ╨┤╤А╤Г╨│╨╕╨╡ lane ╨╜╨╡ ╤Б╨╛╨▒╨╕╤А╨░╤О╤В.
- ╨в╨╡╨│╨╕: `block-tags.json` ╤В╨╡╨┐╨╡╤А╤М ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В╤Б╤П ╤Б╨║╤А╨╕╨┐╤В╨╛╨╝ ╨╕╨╖ `data/*/tags/block`
  (207 ╤В╨╡╨│╨╛╨▓) ╨┐╨╗╤О╤Б ╨╜╨╡╨┤╨╛╤Б╤В╨░╤О╤Й╨╕╨╡ ╨▓ 1.21.11 `blocks_motion*`,
  `blocks_fluid_flow`, `causes_suffocation`, `suppresses_bounce`. ╨Ш╨╖ client jar
  ╨┤╨╛╨▒╤А╨░╨╜╤Л `atlases`, `items`, `particles`, `equipment`, `texts`,
  `waypoint_style`, `post_effect` ╨╕ `textures/item`, ╤З╤В╨╛╨▒╤Л ╨░╤В╨╗╨░╤Б ╨╕ ╨╝╨╛╨┤╨╡╨╗╨╕
  ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓ ╤З╨╕╤В╨░╨╗╨╕╤Б╤М; `sounds.json` ╨╕ ╨╖╨▓╤Г╨║╨╕ ╨▓ jar ╨╜╨╡╤В тАФ ╨╛╨╜╨╕ ╨▓ ╨╕╨╜╨┤╨╡╨║╤Б╨╡ 29,
  ╨▒╨╡╨╖ ╨╜╨╕╤Е ╨╖╨▓╤Г╨║ ╨╝╨╛╨╗╤З╨╕╤В, ╨╖╨░╨│╤А╤Г╨╖╨║╨░ ╨╜╨╡ ╨┐╨░╨┤╨░╨╡╤В.
- ╨б╨╗╨╡╨┤╤Г╤О╤Й╨╕╨╡ ╤Г╨┐╨╛╤А╤Л (╨┐╨╛ ╨║╨╛╨┤╤Г ╨╖╨░╨│╤А╤Г╨╖╨║╨╕): `entity-types.json` (╨╛╨▒╤П╨╖╨░╤В╨╡╨╗╨╡╨╜ ╨┤╨╗╤П
  `MobData::load`, ╨╜╤Г╨╢╨╜╤Л ╤А╨░╨╖╨╝╨╡╤А╤Л/╨║╨░╤В╨╡╨│╨╛╤А╨╕╨╕/╨░╤В╤А╨╕╨▒╤Г╤В╤Л ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣ 1.21.11 тАФ
  ╨╕╨╖ ╨╛╤В╤З╤С╤В╨╛╨▓ ╨╜╨╡ ╨▓╤Л╨▓╨╛╨┤╤П╤В╤Б╤П), ╨╖╨░╤В╨╡╨╝ ╨╖╨▓╤Г╨║╨╕ ╨╕╨╖ ╨╕╨╜╨┤╨╡╨║╤Б╨░ 29.
- ╨б╨╗╨╡╨┤╤Г╤О╤Й╨╡╨╡: ╨╖╨░╨┐╤Г╤Б╤В╨╕╤В╤М ╨╛╨║╨╜╨╛ ╤Б ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝ 1.21.11 ╨╜╨░ `.local/horizon-client/1.21.11`
  ╨╕ ╨╖╨░╨║╤А╤Л╨▓╨░╤В╤М ╨┐╨╛ ╨╛╨┤╨╜╨╛╨╝╤Г ╤Б╨╗╨╡╨┤╤Г╤О╤Й╨╕╨╡ ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╨╕╤П, ╨╖╨░╤В╨╡╨╝ ╤Н╤В╨░╨┐ 4 тАФ ╨┤╨╜╨╡╨▓╨╜╨╛╨╣ ╤Б╨║╤А╨╕╨╜╤И╨╛╤В
  ╤А╨░╨▓╨╜╨╕╨╜╤Л.
- ╨Я╤А╨╛╨│╨╛╨╜ 3. ╨а╨╡╤Б╤Г╤А╤Б╤Л ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11 ╨│╤А╤Г╨╖╤П╤В╤Б╤П ╤Ж╨╡╨╗╨╕╨║╨╛╨╝ ╨▒╨╡╨╖ ╨┐╨░╨┐╨║╨╕ 26.3:
  ┬лresources loaded in 1.8s; 29671 block states, 1505 items, 65 biomes┬╗,
  ╨░╤В╨╗╨░╤Б 1122 ╤Б╨╗╨╛╤П, ┬лlive features ready┬╗. ╨Ф╨░╨╗╤М╤И╨╡ ╨╛╤В╨║╤А╤Л╤В╨╕╨╡ ╨╝╨╕╤А╨░ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В
  ╨║╨░╤А╨▓╨╡╤А╤Л/╤И╤Г╨╝/╨┐╨╗╨╛╤В╨╜╨╛╤Б╤В╨╕; ╨╜╨░╨╣╨┤╨╡╨╜╤Л ╨╕ ╨╖╨░╨║╤А╤Л╤В╤Л ╤А╨░╨╖╨╗╨╕╤З╨╕╤П ╤Д╨╛╤А╨╝╨░╤В╨░ ╨┤╨░╨╜╨╜╤Л╤Е ╨╝╨╡╨╢╨┤╤Г
  1.21.11 ╨╕ 26.3:
  - `block-behaviours.json` ╤В╨╡╨┐╨╡╤А╤М ╤Б `fluids` (╨┐╨╛╤А╤П╨┤╨╛╨║ ╤А╨╡╨╡╤Б╤В╤А╨░ ╨╕╨╖
    `registries.json`), `items` ╨╕ `fire`, ╨▒╨╗╨╛╨║╨╕ тАФ ╨▓ ╨┐╨╛╤А╤П╨┤╨║╨╡ ╤А╨╡╨╡╤Б╤В╤А╨░;
    ╤Б╨╕╨╜╤В╨╡╤В╨╕╤З╨╡╤Б╨║╨╕╨╣ ╤В╨╡╨│ `minecraft:uncarvable` (bedrock).
  - `landing-definitions.json`: volume/pitch тАФ 8 hex-╤Ж╨╕╤Д╤А f32, ╨╜╨╡ f64
    (╨╕╨╜╨░╤З╨╡ `number too large to fit in target type`).
  - `worldgen/`: ╨▒╨░╨╜╨┤╨╗╤Л ╤Б╨╛╨▒╨╕╤А╨░╤О╤В╤Б╤П ╨╕╨╖ `data/` (block_flags, block_tags,
    biomes, biome_tags, carvers, features, placed_features, noises, densities,
    settings, structures, structure_sets, template_pools, world_presets;
    rules/conditions ╨┐╤Г╤Б╤В╤Л), ╨┐╨╗╤О╤Б `biome_parameters` ╨╕╨╖ ╨╛╤В╤З╤С╤В╨░ ╨╕ ╤Б╤В╤А╤Г╨║╤В╤Г╤А╤Л
    ╨╕╨╖ `data/minecraft/structure`.
  - ╨Я╨╡╤А╨╡╨╕╨╝╨╡╨╜╨╛╨▓╨░╨╜╨╕╤П ╨▓ ╨┐╨╗╨╛╤В╨╜╨╛╤Б╤В╤П╤Е: `argument1/2`тЖТ`left/right`,
    `argument`тЖТ`input`, `end_islands`тЖТ`end_outer_islands`,
    `cache_once`/`cache_all_in_cell`/`flat_cache`/`cache_2d`тЖТ`cache`,
    `y_clamped_gradient`тЖТ`gradient` (+axis/from_y/to_y),
    `invert`тЖТ`reciprocal`, `shift_a/b` inputтЖТnoise; 26.3-╨╜╨╡╤Б╨╛╨▓╨╝╨╡╤Б╤В╨╕╨╝╤Л╨╡
    `shifted_noise`/`weird_scaled_sampler` ╨╖╨░╨╝╨╡╨╜╨╡╨╜╤Л ╨║╨╛╨╜╤Б╤В╨░╨╜╤В╨╛╨╣ 0 (╨┐╨╡╤Й╨╡╤А╨╜╤Л╨╡
    ┬л╨╗╨░╨┐╤И╨╕┬╗ ╨▓ 1.21.11 ╨╜╨╡ ╨▓╤Л╤А╨╡╨╖╨░╤О╤В╤Б╤П); `noise_settings`: `firstOctave`тЖТ
    `base_octave`, `amplitudes`тЖТ`amplitude_modifiers`+`octave_count`,
    `preliminary_surface_level`тЖТ`chunk_surface_level`, ╨▓╨╗╨╛╨╢╨╡╨╜╨╜╤Л╨╡ ╨┐╨╗╨╛╤В╨╜╨╛╤Б╤В╨╕
    ╤А╨╛╤Г╤В╨╡╤А╨░ ╤В╤А╨░╨╜╤Б╤Д╨╛╤А╨╝╨╕╤А╤Г╤О╤В╤Б╤П ╤В╨░╨║ ╨╢╨╡.
  - ╨Ъ╨╛╨┤╨╡╨║╨╕: ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П ╨▒╨╗╨╛╨║╨╛╨▓ ╨▓ JSON ╨┐╤А╨╕╨╜╨╕╨╝╨░╤О╤В╤Б╤П ╨╕ ╨▓ NBT-╨╜╨░╨┐╨╕╤Б╨░╨╜╨╕╨╕
    (`Name`/`Properties`), ╨║╨░╨║ ╨▓ ╨┤╨░╤В╨░╨┐╨░╨║╨╡ 1.21.11; ╨║╨░╤А╨▓╨╡╤А `nether_cave`
    ╤З╨╕╤В╨░╨╡╤В╤Б╤П ╨║╨░╨║ ╨┐╨╡╤Й╨╡╤А╨╜╤Л╨╣, ╤Г ╨┐╨╡╤Й╨╡╤А╤Л 1.21.11 ╨╜╨╡╤В `count`/`thickness`/
    `room_vertical_radius_multiplier` (╨╜╨╡╨╣╤В╤А╨░╨╗╤М╨╜╤Л╨╡ ╨╖╨╜╨░╤З╨╡╨╜╨╕╤П), ╤Г ╨║╨░╨╜╤М╨╛╨╜╨░ ╨╜╨╡╤В
    `y_scale` (╨▓╨╡╤А╤В╨╕╨║╨░╨╗╤М╨╜╤Л╨╣ ╤А╨░╨┤╨╕╤Г╤Б = ╨│╨╛╤А╨╕╨╖╨╛╨╜╤В╨░╨╗╤М╨╜╤Л╨╣); ╤Г ╨╕╨╜╤В╨╡╤А╨┐╨╛╨╗╨╕╤А╨╛╨▓╨░╨╜╨╜╨╛╨╣
    ╨┐╨╗╨╛╤В╨╜╨╛╤Б╤В╨╕ ╤А╨░╨╖╨╝╨╡╤А╤Л ╤П╤З╨╡╨╣╨║╨╕ ╨╜╨╡╨╛╨▒╤П╨╖╨░╤В╨╡╨╗╤М╨╜╤Л (4/8).
- ╨в╨╡╨║╤Г╤Й╨╕╨╣ ╤Г╨┐╨╛╤А: `invalid generator resources: unknown material density`.
  ╨Т 1.21.11 ╨┐╨╛╨▓╨╡╤А╤Е╨╜╨╛╤Б╤В╨╜╤Л╨╡ ╨┐╤А╨░╨▓╨╕╨╗╨░ (`surface_rule`) тАФ ╨║╨╛╨┤ ╨▓╨╜╤Г╤В╤А╨╕ jar ╨╕
  ╤Б╤Б╤Л╨╗╨░╤О╤В╤Б╤П ╨╜╨░ material rules, ╨║╨╛╤В╨╛╤А╤Л╤Е ╨▓ ╨┤╨░╤В╨░╨┐╨░╨║╨╡ 1.21.11 ╨╜╨╡╤В
  (`minecraft:surface`, `minecraft:patch`, `minecraft:netherrack`, ...).
  26.3 ╨┤╨╡╤А╨╢╨╕╤В ╨╕╤Е ╨▓ `data/minecraft/worldgen/material_rule/`. ╨Ъ╨╛╨┐╨╕╤А╨╛╨▓╨░╤В╤М
  ╨┐╨░╨┐╨║╤Г 26.3 ╨╜╨╡╨╗╤М╨╖╤П; ╨╜╤Г╨╢╨╜╨╛ ╨╗╨╕╨▒╨╛ ╨┐╨╛╤А╤В╨╕╤А╨╛╨▓╨░╤В╤М ╤Н╤В╨╕ ╨┐╤А╨░╨▓╨╕╨╗╨░ ╨▓ ╨┤╨░╨╜╨╜╤Л╨╡ ╨┤╨╗╤П
  1.21.11, ╨╗╨╕╨▒╨╛ ╤А╨░╤Б╤И╨╕╤А╨╕╤В╤М ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А 1.21.11 (jar ╨╛╨▒╤Д╤Г╤Б╤Ж╨╕╤А╨╛╨▓╨░╨╜ тАФ ╤Г╨┐╨╛╤А ╨╕╨╖
  ╤Н╤В╨░╨┐╨░ 1). ╨Я╨╛╨║╨░ ╨╝╨╕╤А ╨╜╨╡ ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П; ╨▓╤Б╤С ╨┤╨╛ material rules ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨╕: `cargo test -p horizon-world --lib worldgen::density|registry|
  carver` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В; `cargo test -p horizon-items --lib blocks::decode::
  tests::one_twenty -- --ignored` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В; ╨╛╨║╨╜╨╛ ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В╤Б╤П (debug).
- ╨Ю╨▒╤Й╨╕╨╣ ╤А╨░╨╖╨▒╨╗╨╛╨║╨╕╤А╤Г╤О╤Й╨╕╨╣ ╨┐╤Г╤В╤М ╨┤╨╗╤П ╤Н╤В╨╛╨│╨╛ ╨╕ ╤Б╨╗╨╡╨┤╤Г╤О╤Й╨╕╤Е ╤Г╨┐╨╛╤А╨╛╨▓ (material rules,
  entity-types/entity-models, creative tabs, sounds.json): ╨┐╨╛╨╗╤Г╤З╨╕╤В╤М
  ╨╛╤Д╨╕╤Ж╨╕╨░╨╗╤М╨╜╤Л╨╡ mappings 1.21.11 ╨╕╨╖ version_manifest_v2.json (╨▓
  `%APPDATA%\.minecraft`), ╤А╨╡╨╝╨░╨┐╨╜╤Г╤В╤М client/server jar ╨╕ ╨╛╨┤╨╕╨╜ ╤А╨░╨╖ ╨┐╤А╨╛╨│╨╜╨░╤В╤М
  ╤Б╤Г╤Й╨╡╤Б╤В╨▓╤Г╤О╤Й╨╕╨╡ ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╤Л ╨┐╨╛╨┤ 1.21.11. ╨н╤В╨╛ ╨╛╤В╨┤╨╡╨╗╤М╨╜╨░╤П ╨╖╨░╨┤╨░╤З╨░ ╨▓╨╜╨╡ ╨╝╨╛╨╡╨╣ ╨╖╨╛╨╜╤Л
  (╤Б╨╡╤В╤М/╨╕╨╜╤Б╤В╤А╤Г╨╝╨╡╨╜╤В╤Л); ╨┐╨╛╤Б╨╗╨╡ ╨╜╨╡╤С ╨┐╨░╨┐╨║╨░ 1.21.11 ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В╤Б╤П ╨║╨░╨║ 26.3, ╨╕
  ╨╛╨▒╤Е╨╛╨┤╨╜╤Л╨╡ ╤Б╨╕╨╜╤В╨╡╤В╨╕╤З╨╡╤Б╨║╨╕╨╡ ╤В╨░╨▒╨╗╨╕╤Ж╤Л ╨╝╨╛╨╢╨╜╨╛ ╨▓╤Л╨▒╤А╨╛╤Б╨╕╤В╤М.
- ╨Я╤А╨╛╨│╨╛╨╜ 4. ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (549e62d) ╨╕ `lane-qa` (f7933fd) ╨▓╨╗╨╕╤В╤Л; ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В
  ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Н╤В╨╛╨╝ ╤Д╨░╨╣╨╗╨╡, ╤А╨░╨╖╨┤╨╡╨╗╤Л net/qa ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╤Л.
- ╨Ь╨╕╤А 1.21.11 ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П. ╨Ч╨░╨║╤А╤Л╤В╤Л ╤В╤А╨╕ ╤Г╨┐╨╛╤А╨░ ╨┐╨╛ ╨┐╤Г╤В╨╕ ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А╨░:
  - `spawn_target` 1.21.11 ╨╜╨░╨╖╤Л╨▓╨░╨╡╤В ╨║╨╗╨╕╨╝╨░╤В╨╕╤З╨╡╤Б╨║╨╕╨╡ ╨┐╨╛╨╗╤П ╤А╨╛╤Г╤В╨╡╤А╨░
    (`temperature`, `humidity`, `continentalness`, `erosion`, `depth`,
    `weirdness`); ╨┐╤А╨╕ ╨╖╨░╨│╤А╤Г╨╖╨║╨╡ ╨╛╨╜╨╕ ╨▒╨╡╤А╤Г╤В╤Б╤П ╨╕╨╖ `RouterField`, `offset`
    ╨┐╤А╨╛╨┐╤Г╤Б╨║╨░╨╡╤В╤Б╤П (╨▓ ╨▓╨░╨╜╨╕╨╗╨╡ ╨╛╨╜ ╨╜╨╡ ╤Б╤Н╨╝╨┐╨╗╨╕╤А╤Г╨╡╤В╤Б╤П ╨╕ ╨▓╤Б╨╡╨│╨┤╨░ 0). 26.3 ╨╕╨╝╨╡╨╜╨░
    ╤А╨╡╨│╨╕╤Б╤В╤А╨╛╨▓ ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╕╨┤╤Г╤В ╤З╨╡╤А╨╡╨╖ `library.named_density`.
  - ╨╛╤В╤З╤С╤В╤Л `biome_parameters` ╨╗╨╡╨╢╨░╤В ╨┐╨╛╨┤ `minecraft/`; ╤Б╨║╤А╨╕╨┐╤В ╤В╨╡╨┐╨╡╤А╤М ╨║╨╛╨┐╨╕╤А╤Г╨╡╤В
    ╨╕╤Е ╨╜╨░ ╨▓╨╡╤А╤Е╨╜╨╕╨╣ ╤Г╤А╨╛╨▓╨╡╨╜╤М, ╨║╨░╨║ ╤З╨╕╤В╨░╨╡╤В ╨╖╨░╨│╤А╤Г╨╖╤З╨╕╨║. ╨Я╨╗╨╛╤Б╨║╨╕╨╡ ╨┐╤А╨╡╤Б╨╡╤В╤Л
    (`flat_level_generator_preset`) ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ╨┐╨╕╤И╤Г╤В╤Б╤П ╨▓ ╨▒╨░╨╜╨┤╨╗ `presets`
    (╨╕╨╝╤П `minecraft:overworld` ╨╖╨░╤В╨╕╤А╨░╨╗╨╛ ╨╝╤Г╨╗╤М╤В╨╕-╨╜╨╛╨╣╨╖╨╜╤Л╨╣ ╨┐╤А╨╡╤Б╨╡╤В ╤В╨╛╨│╨╛ ╨╢╨╡ ╨╕╨╝╨╡╨╜╨╕).
  - ╤Б╨╛╨▒╤А╨░╨╜ `worldgen/blocks/`: `block-properties.nbt` (╤Д╨╗╨░╨│╨╕ ╨╕╨╖ ╨╛╨┐╤А╨╡╨┤╨╡╨╗╨╡╨╜╨╕╤П
    ╨▒╨╗╨╛╨║╨░, ╨╛╨║╨║╨╗╤О╨╖╨╕╤П ╨╕╨╖ ╨┐╨╛╨╗╨╜╨╛╨│╨╛ ╨║╤Г╨▒╨░), `cached-collision.nbt` ╨╕
    `cached-support.nbt` (╨║╨░╨╜╨╛╨╜╨╕╤З╨╡╤Б╨║╨╕╨╡ ╨┐╤Г╤Б╤В╨╛╨╣/╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒, Kind block_support),
    `survival-rules.json` (╤В╨░╨▒╨╗╨╕╤Ж╨░ ╤В╨╕╨┐-╨▒╨╗╨╛╨║╨░ тЖТ ╨┐╤А╨░╨▓╨╕╨╗╨╛ + ╨╕╤Б╨║╨╗╤О╤З╨╡╨╜╨╕╤П ╨┤╨╗╤П
    ╤Б╤В╨╡╨▒╨╗╨╡╨╣/╨│╤А╨╕╨▒╨╛╨▓/╨║╨╛╤А╨╜╨╡╨╣), `survival-extra-definitions.json` (╨║╨░╨╗╨╕╤В╨║╨╕,
    ignition 0), `placement-definitions.json` (╨┤╨▓╨╛╨╣╨╜╤Л╨╡ ╤А╨░╤Б╤В╨╡╨╜╨╕╤П, ╨╝╤И╨╕╤Б╤В╤Л╨╣
    ╨║╨╛╨▓╤С╤А). ╨Т╤Б╤С ╨▓╤Л╨▓╨╛╨┤╨╕╤В╤Б╤П `tools/gen_1211_tables.py` ╨╕╨╖ ╨╛╤В╤З╤С╤В╨░
    `blocks.json`, ╨╜╨╡ ╨╕╨╖ 26.3.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨▒╨╡╨╖ ╨╛╨║╨╜╨░: `world_probe spawn_origin` тЖТ ╤Б╨╕╨┤ 1 ╨┤╨░╤С╤В 0 0;
  `world_probe chunk_dump .local/horizon-client/1.21.11 1 overworld
  0,0,0,0` (╤Б `HORIZON_GAME_VERSION=1.21.11`) ╨│╨╡╨╜╨╡╤А╨╕╤А╤Г╨╡╤В ╤З╨░╨╜╨║ ╤З╨╡╤А╨╡╨╖ ╨▒╨╕╨╛╨╝╤Л,
  ╤А╨╡╨╗╤М╨╡╤Д, ╨║╨░╤А╨▓╨╡╤А╤Л ╨╕ ╨┤╨╡╨║╨╛╤А╨░╤Ж╨╕╨╕ ╨▒╨╡╨╖ ╨╛╤И╨╕╨▒╨╛╨║.
- ╨Ф╨░╨╗╤М╤И╨╡: ╨╛╨║╨╜╨╛ ╨╜╨░ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 (╤Н╤В╨░╨┐ 4) тАФ ╤Б╨▒╨╛╤А╨║╨░ ╨╕╨┤╤С╤В, ╨╖╨░╤В╨╡╨╝ ╤Б╨║╤А╨╕╨╜╤И╨╛╤В.

- ╨Я╤А╨╛╨│╨╛╨╜ 5. ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-qa` (`3a11f52`) ╨▓╨╗╨╕╤В; `lane-net` (`ea383af`) ╤Г╨╢╨╡ ╨▒╤Л╨╗
  ╨┐╤А╨╡╨┤╨║╨╛╨╝ master. ╨Ъ╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В (╤В╨╛╨╗╤М╨║╨╛ ╤Н╤В╨╛╤В ╨┐╨╗╨░╨╜). `cargo check -p
  horizon-client --lib` ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣ ╨╕ ╨┐╤А╨░╨▓╨╛╨║ ╨╜╨╕╨╢╨╡ тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╣.
- **╨н╤В╨░╨┐╤Л 1, 2 ╨╕ 4 ╨╖╨░╨║╤А╤Л╤В╤Л ╨╕ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨▓ ╨╛╨║╨╜╨╡.** ╨Ю╨║╨╜╨╛ (dev-╤Б╨▒╨╛╤А╨║╨░ 13:59,
  `--no-default-features`, `debug=0`) ╤Б `HORIZON_GAME_VERSION=1.21.11` ╨╕
  `--resources .local/horizon-client/1.21.11` ╨▓╨╛╤И╨╗╨╛ ╨╜╨░ ╨╜╨░╤Б╤В╨╛╤П╤Й╨╕╨╣ ╤Б╨╡╤А╨▓╨╡╤А 1.21.11
  (`.local/vanilla-1.21.11`, Java 21, offline, creative, ╨┐╨╛╤А╤В 25566): ╨║╨╗╨╕╨╡╨╜╤В
  ╨┐╨╕╤И╨╡╤В ┬лresources loaded in 1.8s; 29671 block states, 1505 items, 65 biomes┬╗,
  ┬лblock sprites: 1122 layers at 32 px┬╗, ┬лJoining 127.0.0.1:25566 as a 1.21.11
  server┬╗; ╤Б╨╡╤А╨▓╨╡╤А тАФ ┬лMainWin joined the game┬╗. ╨Э╨╕ `adapt()`, ╨╜╨╕ ╨┐╨░╨┐╨║╨╕ ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓
  26.3 ╨▓ ╨┐╤А╨╛╨│╨╛╨╜╨╡ ╨╜╨╡╤В.
- ╨н╤В╨░╨┐ 4, ╨┤╨╡╨╜╤М: `/time set 6000`, `/weather clear`, ╨╖╨░╤В╨╡╨╝ `horizon-ctl
  screenshot` (1280x720). `.local/main-plains-oak3.png` тАФ ╤А╨░╨▓╨╜╨╕╨╜╨░ ╤Г ╨▓╨╛╨┤╤Л:
  ╤В╤А╨░╨▓╨░, ╨║╨╛╤А╨╛╤В╨║╨░╤П ╤В╤А╨░╨▓╨░, ╨┤╤Г╨▒ (╤Б╤В╨▓╨╛╨╗ ╨╕ ╨╗╨╕╤Б╤В╨▓╨░) ╨╕ ╨▓╨╛╨┤╨░ ╤А╨░╨╖╨╗╨╕╤З╨╕╨╝╤Л;
  `.local/main-forest1.png` тАФ ╨╗╨╡╤Б: ╨┤╤Г╨▒╤Л, ╤В╤А╨░╨▓╨░ ╨╕ ╤А╨╡╨║╨░. ╨Ь╨╛╨┤╨╡╨╗╨╕ ╨╕ ╤В╨╡╨║╤Б╤В╤Г╤А╤Л ╨╕╨╖
  `.local/horizon-client/1.21.11/assets` (client jar), ╨╜╨╡ ╨╕╨╖ ╨░╤В╨╗╨░╤Б╨░ 26.3
  (╨░╤В╨╗╨░╤Б 1122 ╤Б╨╗╨╛╤П, 29671 ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡).
- ╨н╤В╨░╨┐ 2: `cargo test -j 1 -p horizon-items --lib
  one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В
  ╨╜╨░ ╤Н╤В╨╛╨╝ ╨┤╨╡╤А╨╡╨▓╨╡: 29671 ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡, ╤В╤А╨░╨▓╨░ MODEL+╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒, ╨▓╨╛╨┤╨░
  INVISIBLE/fluid ╨╕ ╨▒╨╡╨╖ ╨┐╨╛╨╗╨╜╨╛╨╣ ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╕, ╨╗╨╕╤Б╤В╨▓╨░ ╨╛╨║╨║╨╗╤О╨┤╨╕╤А╤Г╨╡╤В, ╨║╨╛╤А╨╛╤В╨║╨░╤П ╤В╤А╨░╨▓╨░
  ╨┐╤А╨╛╨┐╤Г╤Б╨║╨░╨╡╤В ╨╜╨╡╨▒╨╛.
- ╨Я╤А╨░╨▓╨║╨╕ ╨┐╤А╨╛╨│╨╛╨╜╨░ (╨╖╨╛╨╜╨░ main):
  - `GameProfile::accepts_data_version` ╤В╨╡╨┐╨╡╤А╤М ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В ╤В╨╛╨╗╤М╨║╨╛ ╨▓╨╡╤А╤Б╨╕╤О
    ╨╕╨│╤А╨░╤О╤Й╨╡╨│╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П (`value == self.data_version()`). ╨а╨░╨╜╤М╤И╨╡ ╨┐╤А╨╛╤Д╨╕╨╗╤М
    1.21.11 ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╗ ╨╕ ╨┐╨╕╨╜ 5023, ╤В.╨╡. ╤В╨░╨▒╨╗╨╕╤Ж╨░ 26.3 ╤А╤П╨┤╨╛╨╝ ╤Б ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝ ╨┐╤А╨╛╤И╨╗╨░ ╨▒╤Л
    ╨╝╨╛╨╗╤З╨░ (╨╖╨░╨╝╨╡╤В╨║╨░ qa). ╨Ф╨╗╤П 26.3 ╨┐╨╛╨▓╨╡╨┤╨╡╨╜╨╕╨╡ ╨┐╤А╨╡╨╢╨╜╨╡╨╡: Pinned ╨╕ ╤В╨░╨║ ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╗
    ╤В╨╛╨╗╤М╨║╨╛ 5023. ╨в╨╡╤Б╤В `only_the_playing_profile_versions_are_accepted`
    ╨╛╨▒╨╜╨╛╨▓╨╗╤С╨╜ (1.21.11 ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В 5023).
  - `--screenshot-after N` ╨┤╨╛╤А╨╡╨░╨╗╨╕╨╖╨╛╨▓╨░╨╜ (╨╛╨┐╤Ж╨╕╤П ╤А╨░╨╖╨▒╨╕╤А╨░╨╗╨░╤Б╤М ╨╕ ╨╜╨╕╨│╨┤╨╡ ╨╜╨╡
    ╨╕╤Б╨┐╨╛╨╗╤М╨╖╨╛╨▓╨░╨╗╨░╤Б╤М, ╨╖╨░╨╝╨╡╤В╨║╨░ qa): ╨┐╨╛╨╗╤П `Game::world_since` ╨╕
    `screenshot_after_taken`, ╨╛╨┤╨╕╨╜ ╤Б╨╜╨╕╨╝╨╛╨║ ╤З╨╡╤А╨╡╨╖ N ╤Б╨╡╨║╤Г╨╜╨┤ ╨┐╨╛╤Б╨╗╨╡ ╨┐╨╡╤А╨▓╨╛╨│╨╛ ╨║╨░╨┤╤А╨░
    ╨╝╨╕╤А╨░, ╨┐╤Г╤В╤М ╨▓ ╨╗╨╛╨│; ╤Б╤В╤А╨╛╨║╨░ ╨▓ `--help`.
  - `tools/gen_1211_tables.py`: `yScale` ╨║╨░╨╜╤М╨╛╨╜╨░ 1.21.11 (camelCase ╨╜╨░ ╨▓╨╡╤А╤Е╨╜╨╡╨╝
    ╤Г╤А╨╛╨▓╨╜╨╡) ╨┐╨╡╤А╨╡╨╜╨╛╤Б╨╕╤В╤Б╤П ╨▓ `shape.y_scale`, ╨║╨╛╤В╨╛╤А╤Л╨╣ ╤З╨╕╤В╨░╨╡╤В ╨┤╨╡╨║╨╛╨┤╨╡╤А (╨╖╨░╨╝╨╡╤В╨║╨░ qa
    ╨┐╨╛ carver).
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨║╨╛╨┤╨░: `cargo check -p horizon-client --lib -j 1` тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╣;
  `cargo test -p horizon-core --lib profile` тАФ 2/2.
- ╨г╨┐╨╛╤А: `cargo build -p horizon-client` (dev, `-j 1`, ╨┐╤А╨╛╨▒╨╛╨▓╨░╨╜╤Л ╨╕
  `--no-default-features`, ╨╕ `CARGO_INCREMENTAL=0`) ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ ╨╝╨░╤И╨╕╨╜╤Л
  (`memory allocation ... failed`, `rustc-LLVM ERROR: out of memory`): ╨╜╨╡╤В
  ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░, ╨║╨╛╨╝╨╝╨╕╤В ╨╖╨░╨╜╤П╤В ╤З╤Г╨╢╨╕╨╝╨╕ ╨╛╨║╨╜╨░╨╝╨╕ ╨╕ ╤Б╨▒╨╛╤А╨║╨░╨╝╨╕. ╨б╨╜╨╕╨╝╨║╨╕ ╤Н╤В╨░╨┐╨░ 4
  ╤Б╨╜╤П╤В╤Л ╨▒╨╕╨╜╨░╤А╨╜╨╕╨║╨╛╨╝ 13:59 (╨┤╨╛ ╤Н╤В╨╕╤Е ╨┐╤А╨░╨▓╨╛╨║), ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤Б╨╜╨╕╨╝╨╛╨║ ╨╜╨╛╨▓╨╛╨╣ ╨╛╨┐╤Ж╨╕╨╕
  `--screenshot-after` ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨╜╨░ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╤Г╤О ╨╝╨░╤И╨╕╨╜╤Г; ╨┐╤А╨░╨▓╨║╨╕ ╨╜╨╡ ╤В╤А╨╛╨│╨░╤О╤В ╨▒╨░╨╣╤В╤Л
  ╨┐╨░╨║╨╡╤В╨╛╨▓ ╨╕ ╤В╨░╨▒╨╗╨╕╤Ж, `check` ╨╖╨╡╨╗╤С╨╜╤Л╨╣.
- ╨д╨░╨╣╨╗╤Л: `crates/horizon-core/src/profile.rs`,
  `crates/horizon-client/src/game.rs`,
  `crates/horizon-client/src/game/launch_options.rs`,
  `tools/gen_1211_tables.py`, ╤Н╤В╨╛╤В ╨┐╨╗╨░╨╜.
- ╨Я╨╛╤Б╨╗╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨░ ╨╛╨▒╨╡ ╨▓╨╡╤В╨║╨╕ ╤Г╤И╨╗╨╕ ╨▓╨┐╨╡╤А╤С╨┤: `lane-qa` (`899328e` тАФ ╤В╨╡╤Б╤В╤Л ╨┤╨░╤В╨░╨┐╨░╨║-╤Д╨╛╤А╨╝
  ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П ╨▒╨╗╨╛╨║╨░ ╨╕ ╨╕╨╜╤В╨╡╤А╨┐╨╛╨╗╨╕╤А╨╛╨▓╨░╨╜╨╜╨╛╨╣ ╨┐╨╗╨╛╤В╨╜╨╛╤Б╤В╨╕) ╨╕ `lane-net` (`746e5b0` тАФ
  ╨╜╨░╤Б╤В╨╛╤П╤Й╨╕╨╣ stop ╨▓ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡ break) ╨▓╨╗╨╕╤В╤Л ╨▓ master. ╨Ъ╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨▓ ╨║╨╛╨┤╨╡ ╨╜╨╡╤В
  (╨┐╤А╨░╨▓╨║╨╕ main ╨▓╤Л╤И╨╡ ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╤Л); `cargo check -p horizon-world -p
  horizon-protocol --lib --tests --examples -j 1` тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╣.

- ╨Я╤А╨╛╨│╨╛╨╜ 6 (╤Н╤В╨░╨┐ 7, ╨┐╤Г╨╜╨║╤В╤Л 1тАУ4). ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (`7c542af`) ╨╕ `lane-qa`
  (`24801f8`) ╨▓╨╗╨╕╤В╤Л ╨▓ master fast-forward'╨╛╨╝, ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В (lane-qa ╤Г╨╢╨╡
  ╤Б╨╛╨┤╨╡╤А╨╢╨░╨╗ lane-net); ╨▓ ╨┐╨╗╨░╨╜╨╡ ╨╛╤Б╤В╨░╨╗╨░╤Б╤М ╨▓╨╡╤А╤Б╨╕╤П lane-qa.
- ╨Ю╨║╨╜╨╛ 1.21.11 ╨╜╨░ ╤Б╨╡╤А╨▓╨╡╤А╨╡ 25566 (Java 21, offline, creative, `.local/vanilla-1.21.11`,
  `HORIZON_GAME_VERSION=1.21.11`, `--resources .local/horizon-client/1.21.11`,
  dev-╤Б╨▒╨╛╤А╨║╨░ `--no-default-features`, `-j 1`, `debug=0`) ╨│╤А╤Г╨╖╨╕╤В ╤А╨╡╤Б╤Г╤А╤Б╤Л ╨╕ ╨▓╤Е╨╛╨┤╨╕╤В.
- **╨Я╤Г╨╜╨║╤В 2 (╨┤╤Л╤А╤Л ╨▓ ╤А╨╡╨╗╤М╨╡╤Д╨╡) тАФ ╨┐╤А╨╕╤З╨╕╨╜╨░ ╨╜╨░╨╣╨┤╨╡╨╜╨░ ╨╕ ╨╕╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨░.** `gen_1211_tables.py`
  ╨▒╤А╨░╨╗ `PLANT_TYPES = NON_FULL_TYPES`, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤Б╨╗╤Г╤З╨░╨╣╨╜╤Л╨╣ `OffsetType` ╨┐╨╛╨╗╤Г╤З╨░╨╗╨╕ ╨▓╤Б╨╡
  ╨╜╨╡╨┐╨╛╨╗╨╜╤Л╨╡ ╤В╨╕╨┐╤Л: `minecraft:grass` тАФ ╤Н╤В╨╛ ╤В╨╕╨┐ GrassBlock, ╨░ ╨╡╤Й╤С `slab`, `stair`,
  `wall`, `fence`, `door`, `rail`, ╨┤╨░╨╢╨╡ `air` (20813 ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╣). ╨С╨╗╨╛╨║╨╕ ╤Б╨┤╨▓╨╕╨│╨░╨╗╨╕╤Б╤М
  ╨┤╨╛ ┬▒0.25 ╨┐╨╛ X/Z, ╨╕ ╨╝╨╡╨╢╨┤╤Г ╨╜╨╕╨╝╨╕ ╨╛╤Б╤В╨░╨▓╨░╨╗╨╕╤Б╤М ╤Й╨╡╨╗╨╕ ╨┤╨╛ ╨╜╨╡╨▒╨░ (╨╜╨░ ╨┐╨╗╨╛╤Б╨║╨╛╨╣ ╨┐╨╗╨╛╤Й╨░╨┤╨║╨╡
  ╤В╤А╨░╨▓╤Л ╨▓╨╕╨┤╨╜╤Л ╨┐╨╛╨╗╨╛╤Б╤Л, ╨╜╨░ ╨║╨░╨╝╨╜╨╡/╨╖╨╡╨╝╨╗╨╡ ╨╕╤Е ╨╜╨╡╤В тАФ ╤Г ╤В╨╡╤Е offset false).
  - ╨Т ╤Б╨║╤А╨╕╨┐╤В ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜ `OFFSET_TYPES` тАФ ╤В╨╛╨╗╤М╨║╨╛ ╨╜╨░╤Б╤В╨╛╤П╤Й╨╕╨╡ ╤А╨░╤Б╤В╨╡╨╜╨╕╤П ╤Б offset
    (flower, tall_flower, flower_bed, sapling, tall_grass, double_plant, mushroom,
    fungus, roots, nether_sprouts, coral*, sea_pickle, mangrove_propagule, azalea,
    bush, cactus_flower, eyeblossom, dry_grass, dry_vegetation, firefly_bush,
    waterlily), ╨╕ `offset = kind in OFFSET_TYPES and not is_full`.
  - `plant = kind in PLANT_TYPES and not is_full` ╤В╨╡╨┐╨╡╤А╤М ╨╖╨░╨┤╨░╤С╤В `replaceable`,
    `random_ticks`, default hardness ╨╕ survival-╤Д╨╗╨░╨│: ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒ (grass_block)
    ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ┬л╤А╨░╤Б╤В╨╡╨╜╨╕╨╡┬╗.
  - ╨Я╨╛╤Б╨╗╨╡ ╤А╨╡╨│╨╡╨╜╨╡╤А╨░╤Ж╨╕╨╕: grass_block offset=false, ╤Б╤В╨╡╨╜╤Л/╤Б╤В╤Г╨┐╨╡╨╜╨╕/air false,
    ╨║╨╛╤А╨╛╤В╨║╨░╤П ╤В╤А╨░╨▓╨░/╤Б╨░╨╢╨╡╨╜╨╡╤Ж/╤Ж╨▓╨╡╤В╨╛╨║ true. ╨Ю╨║╨╜╨╛ ╨╜╨░ ╨┐╨╗╨╛╤Б╨║╨╛╨╣ ╨┐╨╗╨╛╤Й╨░╨┤╨║╨╡ ╤В╤А╨░╨▓╤Л: ╤Й╨╡╨╗╨╡╨╣ ╨╜╨╡╤В
    (`%TEMP%\opencode\main-s7c\grass_fixed4.png`); ╨║╨░╨╝╨╡╨╜╤М ╨╕ ╨╖╨╡╨╝╨╗╤П ╤Б╨┐╨╗╨╛╤И╨╜╤Л╨╡.
- **╨Т╨╜╨╕╨╝╨░╨╜╨╕╨╡ ╨┐╨╛ `.local` (╨┤╨╗╤П ╨▓╤Б╨╡╤Е ╨▓╨╡╤В╨╛╨║):** ╤В╨░╨▒╨╗╨╕╤Ж╤Л `.local/horizon-client/1.21.11`
  ╨╛╨▒╤Й╨╕╨╡. ╨Я╨╛╨║╨░ ╤И╤С╨╗ ╨┐╤А╨╛╨│╨╛╨╜, ╨┤╤А╤Г╨│╨░╤П ╨▓╨╡╤В╨║╨░ ╨┐╨╡╤А╨╡╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╨╗╨░ `gameplay-facts.json`
  (18:31) **╤Б╤В╨░╤А╤Л╨╝** ╤Б╨║╤А╨╕╨┐╤В╨╛╨╝, ╨▓╨╡╤А╨╜╤Г╨▓ offset=true, ╨╕ ╤Й╨╡╨╗╨╕ ╨▓╨╡╤А╨╜╤Г╨╗╨╕╤Б╤М ╨┤╨╛ ╤А╨╡╨│╨╡╨╜╨╡╤А╨░╤Ж╨╕╨╕
  ╨╝╨╛╨╕╨╝ ╤Б╨║╤А╨╕╨┐╤В╨╛╨╝. ╨Я╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П ╤Н╤В╨░╨┐╨░ ╨║╨░╨╢╨┤╤Л╨╣, ╨║╤В╨╛ ╤Б╤В╤А╨╛╨╕╤В 1.21.11, ╨┤╨╛╨╗╨╢╨╡╨╜ ╨┐╤А╨╛╨│╨╜╨░╤В╤М
  `python tools/gen_1211_tables.py --reports .local/1.21.11-datagen/server-reports/reports --root .local/horizon-client/1.21.11`
  (╨╕ ╨╜╨╡ ╨╖╨░╨┐╤Г╤Б╨║╨░╤В╤М ╤Б╤В╨░╤А╤Г╤О ╨▓╨╡╤А╤Б╨╕╤О ╨╕╨╖ ╨┤╤А╤Г╨│╨╛╨╣ ╨▓╨╡╤В╨║╨╕). `horizon-data.bin`, ╨╡╤Б╨╗╨╕ ╨╡╤Б╤В╤М,
  ╤Г╨┤╨░╨╗╤П╤В╤М: ╨╕╨│╤А╨░ ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В ╨╡╨│╨╛ ╨╕╨╖ JSON.
- **╨Я╤Г╨╜╨║╤В 3 (╨▒╨╗╨╛╨║╨╕ ╨▒╨╡╨╖ ╤В╨╡╨║╤Б╤В╤Г╤А).** ╨Т ╨╗╨╛╨│╨╡ ╨▒╤Л╨╗╨╕ ╨╛╨┤╨╜╨╕ ╨╕ ╤В╨╡ ╨╢╨╡ ┬лmissing texture┬╗:
  `block/destroy_oit_stage_*` (╨╜╨░╨▒╨╛╤А 26.3 ╨┤╨╗╤П improved transparency; ╤Г 1.21.11
  ╤В╨╛╨╗╤М╨║╨╛ `destroy_stage_*`) ╨╕ ╨╜╨╡ ╨│╤А╤Г╨╖╨╕╨╗╨╕╤Б╤М ╨╛╨┐╤А╨╡╨┤╨╡╨╗╨╡╨╜╨╕╤П ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓ `*_bed`
  (`unknown special model type`) ╨╕ `filled_map` (`unknown item tint source`).
  - `assets.rs` ╨▓╤Б╤В╨░╨▓╨╗╤П╨╡╤В OIT-╤Б╤В╨░╨┤╨╕╨╕ ╤З╨╡╤А╨╡╨╖ `try_insert` (╨╜╨╡╤В ╤В╨╡╨║╤Б╤В╤Г╤А╤Л тАФ ╨╜╨╡╤В
    missing-texture), `crack_stage_names`/`crumbling_sprite` ╨▒╨╡╤А╤Г╤В OIT ╤В╨╛╨╗╤М╨║╨╛ ╨╡╤Б╨╗╨╕
    ╨░╤В╨╗╨░╤Б ╨╡╨│╨╛ ╤Б╨╛╨┤╨╡╤А╨╢╨╕╤В, ╨╕╨╜╨░╤З╨╡ ╨╛╨▒╤Л╤З╨╜╤Л╨╡ `destroy_stage_*`.
  - 1.21.11 `minecraft:special`/`minecraft:bed` тАФ ╤Н╤В╨╛ 3D-╨╝╨╛╨┤╨╡╨╗╤М ╤Б ╨┐╤Г╤Б╤В╤Л╨╝
    display-╤И╨░╨▒╨╗╨╛╨╜╨╛╨╝ ╨▓ `base`; ╨┤╨╡╨║╨╛╨┤╨╡╤А ╤В╨╡╨┐╨╡╤А╤М ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В ╨║╨╛╨╝╨┐╨╛╨╖╨╕╤В ╨╕╨╖ block-╨╝╨╛╨┤╨╡╨╗╨╡╨╣
    `<╤Ж╨▓╨╡╤В>_bed_head`/`_foot` (╨║╨░╨║ 26.3 `items/<╤Ж╨▓╨╡╤В>_bed.json`), ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨║╤А╨╛╨▓╨░╤В╤М
    ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П ╨╕ ╨▓ ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╨╡.
  - ╨Ф╨╛╨▒╨░╨▓╨╗╨╡╨╜ tint `minecraft:map_color` (╨▒╨╡╤А╤С╤В╤Б╤П `default`), `filled_map`
    ╨│╤А╤Г╨╖╨╕╤В╤Б╤П ╨╕ ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П (╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛ ╨▓ ╤Е╨╛╤В╨▒╨░╤А╨╡).
  - ╨Э╨╛╨▓╤Л╤Е ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╣ ╨╛ ╤В╨╡╨║╤Б╤В╤Г╤А╨░╤Е/╨╛╨┐╤А╨╡╨┤╨╡╨╗╨╡╨╜╨╕╤П╤Е ╨▓ ╨╛╨║╨╜╨╡ ╨╜╨╡╤В; ╨░╤В╨╗╨░╤Б 1112 ╤Б╨╗╨╛╤С╨▓
    (1122 тИТ 10 OIT-╤Б╤В╨░╨┤╨╕╨╣).
- **╨Я╤Г╨╜╨║╤В 4 (╨╝╨╡╨╜╤О ╨┐╨░╤Г╨╖╤Л).** 1.21.11 ╨╜╨╡ ╤Б╨╛╨┤╨╡╤А╨╢╨╕╤В ╨╜╨╕ `options.worldOptions.button`,
  ╨╜╨╕ ╤Б╨┐╤А╨░╨╣╤В╨╛╨▓ `gui/sprites/pause_menu/*` ╨╕ `friends/friends`.
  - ╨Ъ╨╜╨╛╨┐╨║╨░ ┬лWorld Options...┬╗ ╤В╨╡╨┐╨╡╤А╤М ╨▒╨╡╤А╤С╤В Horizon-╨║╨╗╤О╤З
    `horizon.pause.world_options` (╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜ ╨▓ `assets/horizon/lang/en_us.json`),
    ╤Б╤Л╤А╨╛╨╣ ╨║╨╗╤О╤З ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ╨┐╨╛╨║╨░╨╖╤Л╨▓╨░╨╡╤В╤Б╤П (╨╜╨░ 26.3 ╤В╨╡╨║╤Б╤В ╤В╨╛╤В ╨╢╨╡).
  - ╨а╤П╨┤ ╨╕╨╖ ╤З╨╡╤В╤Л╤А╤С╤Е ╨╕╨║╨╛╨╜╨╛╨║ ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П ╤В╨╛╨╗╤М╨║╨╛ ╨╡╤Б╨╗╨╕ ╨░╤В╨╗╨░╤Б ╤Б╨╛╨┤╨╡╤А╨╢╨╕╤В
    `gui/sprites/pause_menu/bug`; ╨╜╨░ 1.21.11 ╨╡╨│╨╛ ╨╜╨╡╤В, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨┐╤Г╤Б╤В╤Л╤Е ╨║╨╜╨╛╨┐╨╛╨║ ╨╜╨╡╤В
    (╨╝╤Л╤И╤М, Tab/╤Б╤В╤А╨╡╨╗╨║╨╕ ╨╕ ╤Д╨╛╨║╤Г╤Б ╨║╨╛╨╜╤В╤А╨╛╨╗╨╗╨╡╤А╨░ ╨╕╤Е ╤В╨╛╨╢╨╡ ╨╜╨╡ ╨▓╨╕╨┤╤П╤В).
  - ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨▓ ╨╛╨║╨╜╨╡: ╨╝╨╡╨╜╤О ╨┐╨░╤Г╨╖╤Л тАФ ┬лBack to Game / Advancements / Statistics /
    OptionsтАж / World OptionsтАж / Disconnect┬╗, ╨▒╨╡╨╖ ╨┐╤Г╤Б╤В╤Л╤Е ╨╕╨║╨╛╨╜╨╛╨║.
- **╨Я╤Г╨╜╨║╤В 1 (╨╛╨║╤А╨░╤Б╨║╨░ ╨▒╨╕╨╛╨╝╨╛╨▓) тАФ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛, ╤З╤В╨╛ ╤А╨░╨▒╨╛╤В╨░╨╡╤В.** ╨Э╨░ ╨┐╨╗╨╛╤Й╨░╨┤╨║╨╡ ╨▓ plains
  ╤В╤А╨░╨▓╨░ ╨╖╨╡╨╗╤С╨╜╨░╤П `#91BD59` (colormap 1.21.11), ╨▓ savanna тАФ ╨╛╨╗╨╕╨▓╨║╨╛╨▓╨░╤П `#BFB755`;
  ╨╗╨╕╤Б╤В╨▓╨░ тАФ foliage-colormap (`#77AB2F` ╨┤╨╗╤П plains). ╨б╨╡╤А╤Л╤Е/╨▒╨╡╤Б╤Ж╨▓╨╡╤В╨╜╤Л╤Е ╨┐╨╛╨▓╨╡╤А╤Е╨╜╨╛╤Б╤В╨╡╨╣
  ╨▓ ╨╛╨║╨╜╨╡ ╨╜╨╡╤В; ╨┐╤А╨╡╨╢╨╜╨╕╨╡ ┬л╤Б╨╡╤А╤Л╨╡┬╗ ╨┐╤П╤В╨╜╨░ ╨▒╤Л╨╗╨╕ ╤В╨╡╨╝╨╕ ╨╢╨╡ ╤Й╨╡╨╗╤П╨╝╨╕ ╨╛╤В offset. ╨б╨║╤А╨╕╨╜╤И╨╛╤В╤Л:
  `%TEMP%\opencode\main-s7c\grass_fixed4.png`, `...\bed_icon.png`.
- ╨д╨░╨╣╨╗╤Л: `tools/gen_1211_tables.py`, `crates/horizon-client-render/src/assets.rs`,
  `crates/horizon-client/src/game/frame_geometry.rs`,
  `crates/horizon-client/src/game/screens.rs`,
  `crates/horizon-client/assets/horizon/lang/en_us.json`,
  `crates/horizon-assets/src/item_model.rs`, `.../item_model/special.rs`,
  `.../item_model/tests.rs`, `crates/horizon-client/src/item_render/special.rs`.
  ╨Ъ╨╛╨╝╨╝╨╕╤В `4ae214c`.
- ╨б╨▒╨╛╤А╨║╨░: `horizon-assets`/`horizon-client-render` check тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╡; ╨┐╨╛╨╗╨╜╤Л╨╣
  `cargo build -p horizon-client --no-default-features --bin horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_INCREMENTAL=0`, `RUSTFLAGS=-C debuginfo=0`)
  ╤Б╨╛╨▒╤А╨░╨╗╤Б╤П ╨╖╨░ 15╨╝ ╨╕ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜ ╨▓ ╨╛╨║╨╜╨╡. ╨Я╨╛╨▓╤В╨╛╤А╨╜╨░╤П ╤Б╨▒╨╛╤А╨║╨░ ╨┐╨╛╤Б╨╗╨╡ ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜╨╕╤П ╨║╨╛╨╝╨┐╨╛╨╖╨╕╤В╨░
  ╨║╤А╨╛╨▓╨░╤В╨╕ ╨╜╨╡ ╨╗╨╕╨╜╨║╤Г╨╡╤В╤Б╤П: ╤Г ╨╝╨░╤И╨╕╨╜╤Л ╨╜╨╡╤В ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░, ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╤Л╨╣ ╨║╨╛╨╝╨╝╨╕╤В ╨┐╨░╨┤╨░╨╗ ╨┤╨╛
  2.7 ╨У╨С, ╨┐╨╛╨║╨░ ╨┤╤А╤Г╨│╨╕╨╡ lane ╨┤╨╡╤А╨╢╨░╨╗╨╕ ~29 ╨У╨С (`Allocation failed`).
  `cargo check -p horizon-assets --lib` ╨┤╨╗╤П ╤Н╤В╨╛╨│╨╛ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╤П тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╣; ╨┐╤А╨╛╨│╨╛╨╜
  ╨║╨╗╨╕╨╡╨╜╤В╨░ ╤Б╨╛ ╤Б╤В╨░╤А╤Л╨╝ exe ╨╜╨╡ ╨▓╨╕╨┤╨╕╤В ╨╛╨▒╨╜╨╛╨▓╨╗╤С╨╜╨╜╨╛╨│╨╛ ╨║╨╛╨╝╨┐╨╛╨╖╨╕╤В╨░ ╨║╤А╨╛╨▓╨░╤В╨╕ (╨┐╤Г╤Б╤В╨╛╨╣ ╤Б╨╗╨╛╤В,
  ╨╜╨╡ missing texture).
- **╨Я╤Г╨╜╨║╤В 9 (TNT, ╨┐╤А╨╛╨╕╨╖╨▓╨╛╨┤╨╕╤В╨╡╨╗╤М╨╜╨╛╤Б╤В╤М) тАФ ╤Г╨┐╨╛╤А ╨▓ ╨╝╨░╤И╨╕╨╜╤Г.** ╨Э╤Г╨╢╨╡╨╜
  `cargo build --release` ╨╕ ╨╖╨░╨╝╨╡╤А ╨╝╨░╤Б╤Б╨╛╨▓╤Л╤Е ╨▓╨╖╤А╤Л╨▓╨╛╨▓; ╨┐╤А╨╕ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╝ ╨║╨╛╨╝╨╝╨╕╤В╨╡ 2тАУ3 ╨У╨С
  release-╤Б╨▒╨╛╤А╨║╨░ (╤В╤П╨╢╨╡╨╗╨╡╨╡ dev) ╨╜╨╡╨▓╨╛╨╖╨╝╨╛╨╢╨╜╨░, ╨░ ╤З╤Г╨╢╨╕╨╡ ╤Б╨▒╨╛╤А╨║╨╕/╤Б╨╡╤А╨▓╨╡╤А╤Л ╨┤╨╡╤А╨╢╨░╤В ╨┐╨░╨╝╤П╤В╤М.
  ╨Ю╨▒╤Е╨╛╨┤: ╨║╨░╨║ ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╨╕╤В╤Б╤П ╨╝╨░╤И╨╕╨╜╨░ тАФ release-╤Б╨▒╨╛╤А╨║╨░, ╤Б╤Ж╨╡╨╜╨░ ╤Б N TNT
  (╨┐╤А╨░╨╣╨╝╨╕╨╜╨│/╤Д╨╕╨╖╨╕╨║╨░/╤З╨░╤Б╤В╨╕╤Ж╤Л/╨┐╨╡╤А╨╡╤Б╨▒╨╛╤А╨║╨░ ╤З╨░╨╜╨║╨╛╨▓), `horizon-ctl bench`/`stats`; ╤Ж╨╡╨╗╤М тАФ
  ╨║╨░╨║ 26.3. ╨Ъ╨╛╨┤ ╨▓╨╖╤А╤Л╨▓╨╛╨▓ ╨┐╨╛╨║╨░ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗, ╤З╤В╨╛╨▒╤Л ╨╜╨╡ ╨│╨░╨┤╨░╤В╤М ╨▒╨╡╨╖ ╨╖╨░╨╝╨╡╤А╨░.
- ╨Я╨╛╤Б╨╗╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨░ ╨▓╨╡╤В╨║╨╕ ╤Г╤И╨╗╨╕ ╨▓╨┐╨╡╤А╤С╨┤: `lane-net` (`2f8a425`) ╨╕ `lane-qa`
  (`93a98da`) ╨▓╨╗╨╕╤В╤Л ╨▓ master, ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В. ╨Ш╤Е ╤Б╨╗╨╕╤П╨╜╨╕╨╡ ╨┤╨╛╨▒╨░╨▓╨╕╨╗╨╛ ╨▓ ╤Б╨║╤А╨╕╨┐╤В
  per-state `is_full` (╨╜╨╕╨╢╨╜╤П╤П ╨┐╨╗╨╕╤В╨░ ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ┬л╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒┬╗ ╨┤╨╗╤П ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╣); ╨╛╨╜
  ╤Б╨╛╨▓╨╝╨╡╤Б╤В╨╕╨╝ ╤Б `OFFSET_TYPES`, `python -m unittest tests.test_gen_1211_tables` тАФ
  14/14. ╨в╨░╨▒╨╗╨╕╤Ж╤Л `.local/horizon-client/1.21.11` ╨┐╨╡╤А╨╡╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╨╜╤Л ╤Г╨╢╨╡ ╤Б╨╗╨╕╤В╤Л╨╝
  ╤Б╨║╤А╨╕╨┐╤В╨╛╨╝ (18:54): grass_block ╨╕ ╨┐╨╗╨╕╤В╤Л offset=false.
- ╨б╨▒╨╛╤А╨║╨░ ╤Б╨╛ ╤Б╨╗╨╕╤П╨╜╨╕╤П╨╝╨╕ ╨┐╤А╨╛╤И╨╗╨░ (5╨╝20╤Б, ╤В╨╛╤В ╨╢╨╡ dev-╨┐╤А╨╛╤Д╨╕╨╗╤М), ╨╛╨║╨╜╨╛ ╨┐╨╛╨┤╨╜╤П╤В╨╛ ╨╕
  ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛: ╨▓ ╨╗╨╛╨│╨╡ ╨╜╨╡╤В ╨╜╨╕ `not loaded`, ╨╜╨╕ `missing texture`; `filled_map`
  ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П ╨▓ ╤Е╨╛╤В╨▒╨░╤А╨╡; ╨║╨╛╨╝╨┐╨╛╨╖╨╕╤В ╨║╤А╨╛╨▓╨░╤В╨╕ ╨│╤А╤Г╨╖╨╕╤В╤Б╤П ╨▒╨╡╨╖ ╨╛╤И╨╕╨▒╨╛╨║.
- **╨Ю╤Б╤В╨░╤В╨╛╨║ ╨┐╤Г╨╜╨║╤В╨░ 3 (╨║╤А╨╛╨▓╨░╤В╨╕):** ╨▓ 1.21.11 `models/block/bed.json` ╨┐╤Г╤Б╤В (╤В╨╛╨╗╤М╨║╨╛
  `particle`), ╨░ ╤Ж╨▓╨╡╤В ╨┐╤А╨╕╤Е╨╛╨┤╨╕╤В ╨╕╨╖ `definition.color`; ╤В╨╡╨║╤Б╤В╤Г╤А╨░ ╨╡╤Б╤В╤М ╤В╨╛╨╗╤М╨║╨╛
  `textures/entity/bed/<╤Ж╨▓╨╡╤В>.png` (╨▒╨╗╨╛╤З╨╜╤Л╤Е `*_bed_head_*`, ╨║╨░╨║ ╨▓ 26.3, ╨╜╨╡╤В).
  ╨Я╨╛╤Н╤В╨╛╨╝╤Г ╨║╤А╨╛╨▓╨░╤В╤М ╨▓ ╨╝╨╕╤А╨╡/╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╨╡ ╨┐╨╛╨║╨░ ╨╜╨╡╨▓╨╕╨┤╨╕╨╝╨░ (╨┐╤Г╤Б╤В╨╛╨╣ ╤Б╨╗╨╛╤В, ╨╜╨╡ missing
  texture): ╨╜╤Г╨╢╨╡╨╜ ╨▓╤Б╤В╤А╨╛╨╡╨╜╨╜╤Л╨╣ ╤А╨╡╨╜╨┤╨╡╤А ╨║╤А╨╛╨▓╨░╤В╨╕ ╨┐╨╛ `entity/bed/<╤Ж╨▓╨╡╤В>.png` (╨║╨░╨║
  special-renderer), ╤Н╤В╨╛ ╨╛╤В╨┤╨╡╨╗╤М╨╜╤Л╨╣ ╨║╤Г╤Б╨╛╨║. ╨Я╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╣ ╨╛╨╜ ╨╜╨╡ ╨┤╨░╤С╤В.

## ╨Я╤А╨╛╨│╤А╨╡╤Б╤Б net

- ╨б╨╗╨╕╤П╨╜╨╕╤П: master ╨╕ lane-qa ╨╜╨░ `3a37d5b` (╨╛╨▒╨░ ╨┐╤А╨╡╨┤╨║╨░ `lane-net`), ╤Б╨╗╨╕╨▓╨░╤В╤М ╨▒╤Л╨╗╨╛ ╨╜╨╡╤З╨╡╨│╨╛.
- ╨Т╨╡╤В╨║╨░ ╤Г╨╢╨╡ ╤Б╨╛╨┤╨╡╤А╨╢╨╕╤В ╨┐╤А╨╛╤И╨╗╤Л╨╣ ╤Б╨╗╨╛╨╣ `crates/horizon-protocol/src/v1_21_11/native.rs`
  (id 774, ╨┐╨╡╤А╨╡╨▓╨╛╨┤ ╤В╨╛╨╗╤М╨║╨╛ ╤В╨╡╤Е ╤А╨░╤Б╨║╨╗╨░╨┤╨╛╨║, ╤З╤В╨╛ ╨╛╤В╨╗╨╕╤З╨░╤О╤В╤Б╤П ╨╛╤В ╨┐╨╕╨╜╨░) ╨╕ ╨▓╤Е╨╛╨┤ ╨╛╨║╨╜╨░
  ╤З╨╡╤А╨╡╨╖ `c.native_774()` ╨▓ `net.rs`, ╨╜╨╡ ╤З╨╡╤А╨╡╨╖ `adapt()`. ╨Ф╨╛╨▓╨╡╨┤╨╡╨╜╨╛ ╨┤╨╛ ╤Б╨▒╨╛╤А╨║╨╕:
  ╤Б╨╡╤А╨▓╨╡╤А╨╜╤Л╨╣ ╨┐╨╡╤А╨╡╨▓╨╛╨┤ (`serverbound`) ╨╕ ╤В╨╡╤Б╤В ╤Б╨╡╨║╤Ж╨╕╨╕ ╤З╨░╨╜╨║╨░ ╨╜╨╡ ╨║╨╛╨╝╨┐╨╕╨╗╨╕╤А╨╛╨▓╨░╨╗╨╕╤Б╤М/╨┐╨░╨┤╨░╨╗╨╕
  (╨╛╤И╨╕╨▒╨║╨░: `let-else` ╤Б ╨╜╨╡╨┐╤Г╤Б╤В╤Л╨╝ else ╨╕ ╨╗╨╕╤И╨╜╨╕╨╡ 8192 ╨▒╨░╨╣╤В╨░ ╨▓ ╤В╨╡╤Б╤В╨╡ ╤Б╨╡╨║╤Ж╨╕╨╕).
- ╨Ц╨╕╨▓╨╛╨╣ ╤Б╨╡╤А╨▓╨╡╤А 1.21.11: `v1_21_11_login` ╨▓╤Е╨╛╨┤╨╕╤В ╨┐╨╛ ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗╤Г 774, 30689 ╨┐╨░╨║╨╡╤В╨╛╨▓,
  ╤З╨░╨╜╨║╨╕, keep-alive, batch тАФ ╨▓╤Б╤С ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В╤Б╤П. ╨Я╨╛╤А╤В 25567 ╨╖╨░╨╜╤П╤В ╤З╤Г╨╢╨╕╨╝ java
  (`26344`, ╨┤╤А╤Г╨│╨╛╨╣ worktree) ╨▓ ╨╝╨╛╨╝╨╡╨╜╤В ╨┐╤А╨╛╨│╨╛╨╜╨░, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨╗╨╛╨║╨░╨╗╤М╨╜╤Л╨╣ ╤Б╨╡╤А╨▓╨╡╤А ╨┐╨╛╨┤╨╜╤П╤В
  ╨╜╨░ 25569 (`.local/1.21.11-net-server`, ╤Б╨▓╨╛╨╣ ╨╝╨╕╤А).
- ╨а╨░╤Б╨║╨╗╨░╨┤╨║╨╕: ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜ ╤В╨╡╤Б╤В ┬л╨╖╨░╨┐╨╕╤Б╨░╨╜╨╜╤Л╨╣ play-╨┐╨╛╤В╨╛╨║ ╨┤╨╡╨║╨╛╨┤╨╕╤А╤Г╨╡╤В╤Б╤П ╤В╨░╨║, ╨║╨░╨║ ╨╡╨│╨╛ ╤З╨╕╤В╨░╨╡╤В
  ╨┐╨╕╨╜┬╗ ╨╜╨░ `.local/1.21.11-capture-5m/play.jsonl` тАФ 57 774 ╨║╨╗╨╕╨╡╨╜╤В╤Б╨║╨╕╤Е ╨┐╨░╨║╨╡╤В╨╛╨▓,
  0 ╨╛╤И╨╕╨▒╨╛╨║. ╨Ю╨╜ ╨╢╨╡ ╨╜╨░╤И╤С╨╗ ╨╜╨░╤Б╤В╨╛╤П╤Й╤Г╤О ╨┤╤Л╤А╤Г: 1.21.11 ╨┐╤А╨╕╤Б╤Л╨╗╨░╨╡╤В ╤В╨╕╨┐╤Л `slot_display`
  ╨▓ ╤Б╨▓╨╛╨╡╨╣ ╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╨╕ (tag=4), ╨╕ ╨▒╨╡╨╖ ╨┐╤А╨░╨▓╨║╨╕ `recipe_book_add` ╨╜╨╡ ╤З╨╕╤В╨░╨╗╤Б╤П.
- ╨Э╤Г╨╝╨╡╤А╨░╤Ж╨╕╤П: ╤Г `adapter::ids` ╨┐╨╛╤П╨▓╨╕╨╗╤Б╤П ╤А╨╡╨╢╨╕╨╝ `Way::Native` тАФ ╨║╨▓╨╕╤А╨║╨╕ 1.21.11
  ╨▓╨║╨╗╤О╤З╨╡╨╜╤Л, id ╨║╨╛╨╜╤В╨╡╨╜╤В╨░ (╨┐╤А╨╡╨┤╨╝╨╡╤В╤Л, block states, ╨╖╨▓╤Г╨║╨╕, ╨░╤В╤А╨╕╨▒╤Г╤В╤Л, ╤В╨╕╨┐╤Л ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣)
  ╨╛╤Б╤В╨░╤О╤В╤Б╤П 1.21.11-╨╜╤Л╨╝╨╕ (╤В╨░╨▒╨╗╨╕╤Ж╤Л ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨╕╨╖ ╨╛╤В╤З╤С╤В╨░), ╨░ enum-╤А╨╡╨│╨╕╤Б╤В╤А╤Л ╨║╨╛╨┤╨╡╨║╨░
  (╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л, ╤З╨░╤Б╤В╨╕╤Ж╤Л, slot display, ╤Б╨╡╤А╨╕╨░╨╗╨╕╨╖╨░╤В╨╛╤А╤Л entity data, ╨┐╨░╤А╤Б╨╡╤А╤Л ╨║╨╛╨╝╨░╨╜╨┤)
  ╨┐╨╡╤А╨╡╨▓╨╛╨┤╤П╤В╤Б╤П ╨▓ ╨╜╨╛╨╝╨╡╤А╨░ ╨┐╨╕╨╜╨░; `Way::NativeWrite` ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В ╨╕╤Е ╨╛╨▒╤А╨░╤В╨╜╨╛ ╨┤╨╗╤П
  ╤Б╨╛╨▒╤Б╤В╨▓╨╡╨╜╨╜╤Л╤Е ╨┐╨╡╤А╨╡╨┐╨╕╤Б╤Л╨▓╨░╨╜╨╕╨╣ native-╤Б╨╗╨╛╤П (entity data, ╤З╨░╤Б╤В╨╕╤Ж╤Л, advancement-╨╕╨║╨╛╨╜╨║╨╕).
  ╨Ъ╨╛╨╜╤В╨╡╨║╤Б╤В ╤Б╤В╨░╨▓╨╕╤В╤Б╤П ╨▓ `Native774::clientbound` ╨╕ ╨╢╨╕╨▓╤С╤В ╨╜╨░ ╨┐╨╛╤В╨╛╨║╨╡ ╤Б╨╡╤В╨╕.
- ╨Ф╨░╨╗╤М╤И╨╡: ╤Б╨▒╨╛╤А╨║╨░ ╨╛╨║╨╜╨░ ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕ ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╨╛╨▒╤Й╨╕╨╣ ╨╗╨╕╨╝╨╕╤В ╨┐╨░╨╝╤П╤В╨╕ ╨╝╨░╤И╨╕╨╜╤Л
  (╨╜╨╡╤В pagefile: commit limit ~32 ╨У╨С, ╤В╤А╨╕ ╨░╨│╨╡╨╜╤В╨░ ╤Б╨╛╨▒╨╕╤А╨░╤О╤В ╨╛╨┤╨╜╨╛╨▓╤А╨╡╨╝╨╡╨╜╨╜╨╛);
  ╤Б╨╛╨▒╨╕╤А╨░╤О `--no-default-features`, `-j 1`, `debug=0` ╨▓ ╤Д╨╛╨╜╨╡, ╨╖╨░╤В╨╡╨╝ ╨▓╤Е╨╛╨┤ ╨╛╨║╨╜╨░
  ╨╜╨░ 25569 ╨╕ ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╤З╨░╨╜╨║╨╛╨▓/╨┐╨╛╨╖╨╕╤Ж╨╕╨╕/╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╤П/╤З╨░╤В╨░. `serverbound`-╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜╨╕╨╡
  ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓ ╨╜╨░ ╨┐╨╛╤В╨╛╨║╨╡ ╨╕╨│╤А╤Л ╨║╨▓╨╕╤А╨║╨╕ ╨┐╨╕╨╜╨░ ╨┐╨╛╨║╨░ ╨╜╨╡ ╨┐╨╡╤А╨╡╨║╨╗╤О╤З╨░╨╡╤В (╤В╨╛╨╗╤М╨║╨╛ ╨║╨╛╨┤╨╡╨║╨╕ native).
- ╨Ю╨║╨╜╨╛: `horizon-client.exe` (dev, `--no-default-features`, `debug=0`) ╤Б╨╛╨▒╤А╨░╨╗╤Б╤П
  (`target/debug`, 343 ╨Ь╨С). ╨Ч╨░╨┐╤Г╤Б╨║ ╤Б ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝ 1.21.11 ╨┐╨░╨┤╨░╨╡╤В **╨▓ ╨╖╨░╨│╤А╤Г╨╖╨║╨╡
  ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓**, ╨┤╨╛ ╤Б╨╡╤В╨╕: ╨▓ ╤И╨░╨│╨╡ `render` ╨┐╨╛╤Б╨╗╨╡ ┬лblock sprites┬╗ ╨╕ item definitions
  ╨╛╤В╨┤╨░╤С╤В╤Б╤П ╨│╨╛╨╗╤Л╨╣ `os error 2` ╨▒╨╡╨╖ ╨╕╨╝╨╡╨╜╨╕ ╤Д╨░╨╣╨╗╨░. ╨н╤В╨╛ ╨╖╨╛╨╜╨░ main (╤Н╤В╨░╨┐ 1), ╨╜╨╡ ╤Б╨╡╤В╨╕.
  ╨з╤В╨╛ ╨▓╤Л╤П╤Б╨╜╨╡╨╜╨╛ ╨┤╨╗╤П main: `.local/horizon-client/1.21.11` ╤Б╨╡╨│╨╛╨┤╨╜╤П ╨▒╨╡╨╖
  `entity-models.json` (╨╡╨│╨╛ ╤З╨╕╤В╨░╨╡╤В `block_entity_render` ╤З╨╡╤А╨╡╨╖ `?`, ╨┐╨░╨┤╨╡╨╜╨╕╨╡ ╨▒╨╡╨╖
  ╨┐╤Г╤В╨╕), ╨░ 26.3-╨╜╤Л╨╡ `render-definitions.json`/`occlusion.nbt` ╨╜╨╡ ╨┐╨╛╨┤╤Е╨╛╨┤╤П╤В тАФ
  `occlusion.nbt: table registry size mismatch`; ╨╡╤Б╨╗╨╕ ╨┐╨╛╨┤╨╗╨╛╨╢╨╕╤В╤М ╤В╨╛╨╗╤М╨║╨╛ 26.3-╨╜╤Л╨╣
  `entity-models.json`, ╤И╨░╨│ `render` ╨▓╤Б╤С ╤А╨░╨▓╨╜╨╛ ╨┐╨░╨┤╨░╨╡╤В ╨╜╨░ `os error 2` (╨▓╨╡╤А╨╛╤П╤В╨╜╨╛,
  ╤В╨╡╨║╤Б╤В╤Г╤А╤Л ╨╝╨╛╨┤╨╡╨╗╨╡╨╣ 26.3, ╨║╨╛╤В╨╛╤А╤Л╤Е ╨╜╨╡╤В ╨▓ 1.21.11-╨░╤В╨╗╨░╤Б╨╡). ╨Э╤Г╨╢╨╡╨╜ ╤Н╨║╤Б╨┐╨╛╤А╤В
  entity-models/╨▓╨╕╨┤╨╕╨╝╨╛╤Б╤В╨╕ ╨╕╨╖ jar 1.21.11. ╨б╨╡╤В╤М ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨░ ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛ (╨╜╨╕╨╢╨╡) ╨╕ ╨╛╤В
  ╤Н╤В╨╛╨│╨╛ ╨╜╨╡ ╨╖╨░╨▓╨╕╤Б╨╕╤В.
- ╨б╨▒╨╛╤А╨║╨░ `horizon-ctl` ╨▓ ╤В╨╛╨╣ ╨╢╨╡ ╨║╨╛╨┐╨╕╨╕ ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ (`rustc-LLVM ERROR: out
  of memory`); ╨┐╨╛╨▓╤В╨╛╤А╤О, ╨║╨╛╨│╨┤╨░ ╨┤╤А╤Г╨│╨╕╨╡ ╨░╨│╨╡╨╜╤В╤Л ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╤П╤В commit.

- ╨Я╤А╨╛╨│╨╛╨╜ 3. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (a95b2c8: ╤В╨░╨▒╨╗╨╕╤Ж╤Л ╨╕ ╤В╨╡╨│╨╕ 1.21.11 ╨╕╨╖ ╨╛╤В╤З╤С╤В╨╛╨▓,
  `tools/gen_1211_tables.py`) ╨╕ lane-qa (c2abb37); ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В ╨▒╤Л╨╗ ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Н╤В╨╛╨╝
  ╤Д╨░╨╣╨╗╨╡, ╤А╨░╨╖╨┤╨╡╨╗╤Л main/net/qa ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╤Л ╤Ж╨╡╨╗╨╕╨║╨╛╨╝.
- ╨н╤В╨░╨┐╤Л 3 ╨╕ 5 ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╤Б╨║╨▓╨╛╨╖╤М ╤В╨╛╤В ╨╢╨╡ ╤Б╨╗╨╛╨╣, ╤З╤В╨╛ ╨╕ ╨╛╨║╨╜╨╛: ╨╜╨╛╨▓╤Л╨╣ ╨┐╤А╨╛╨▒╨╜╨╕╨║
  `crates/horizon-protocol/examples/native_774_join.rs` ╨▓╤Е╨╛╨┤╨╕╤В ╤З╨╡╤А╨╡╨╖
  `Connection::native_774()` (╨░ ╨╜╨╡ `hold_play` ╨╜╨░╨┐╤А╤П╨╝╤Г╤О) ╨╕ ╨┐╨╛╨▓╤В╨╛╤А╤П╨╡╤В ╨┐╤Г╤В╤М
  `net.rs`: handshake тЖТ login тЖТ configuration тЖТ play. ╨Ц╨╕╨▓╨╛╨╣ ╤Б╨╡╤А╨▓╨╡╤А 1.21.11
  ╨┐╤А╨╕╨╜╤П╨╗ ╨▓╤Е╨╛╨┤ ╨┐╨╛ 774, 24 ╤А╨╡╨╡╤Б╤В╤А╨░, 9 ╤З╨░╨╜╨║╨╛╨▓, keep-alive ╨╕ 2 ╤В╨╡╨╗╨╡╨┐╨╛╤А╤В╨░, 0 ╨╛╤И╨╕╨▒╨╛╨║
  ╨┤╨╡╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜╨╕╤П ╨┐╨░╨║╨╡╤В╨╛╨▓.
- ╨Ф╨╡╨╣╤Б╤В╨▓╨╕╤П ╤В╨╡╨╝ ╨╢╨╡ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╛╨╝: creative-╤Б╨╗╨╛╤В 36 (╨║╨░╨╝╨╡╨╜╤М, id 1) ╨╕ hotbar,
  `UseItemOn` (╤Б╨╡╤А╨▓╨╡╤А ╨┐╨╛╨┤╤В╨▓╨╡╤А╨┤╨╕╨╗ `horizon-place-ok`), `PlayerAction` start/stop
  (`horizon-break-ok`), `MovePlayerPos`, `/list` (╨║╨╛╨╝╨░╨╜╨┤╨░ ╨▒╨╡╨╖ ╨▓╨╡╨┤╤Г╤Й╨╡╨│╨╛ ╤Б╨╗╨╡╤И╨░),
  `Chat` ╨▒╨╡╨╖ ╨┐╨╛╨┤╨┐╨╕╤Б╨╕ (`[Not Secure] <NetProbe> horizon native 774`). ╨Т ╨╗╨╛╨│╨╡
  ╤Б╨╡╤А╨▓╨╡╤А╨░ ╨╜╨╡╤В `moved wrongly` ╨╕ ╨╛╤И╨╕╨▒╨╛╨║ ╨┐╨░╨║╨╡╤В╨╛╨▓.
- ╨Я╨╛╤А╤В: 25567 ╤Б╨╜╨╛╨▓╨░ ╨┤╨╡╤А╨╢╨╕╤В ╤З╤Г╨╢╨╛╨╣ java (pid 26344), 25569 тАФ ╤З╤Г╨╢╨╛╨╣ java
  (pid 7836), ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤Б╨▓╨╛╨╣ ╤Б╨╡╤А╨▓╨╡╤А ╨┐╨╛╨┤╨╜╤П╤В ╨╜╨░ 25570
  (`.local/1.21.11-net-25567`, offline, ops NetProbe) ╨╕ ╨┐╨╛╤Б╨╗╨╡ ╨┐╤А╨╛╨│╨╛╨╜╨░ ╨╖╨░╨║╤А╤Л╤В.
  ╨Т╨╡╤А╨╜╤Г╤В╤М 25567, ╨║╨╛╨│╨┤╨░ ╤З╤Г╨╢╨╕╨╡ ╤Б╨╛╨║╨╡╤В╤Л ╤Г╨╣╨┤╤Г╤В.
- ╨Ю╨║╨╜╨╛ ╨▓╤Б╤С ╨╡╤Й╤С ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╨╖╨░╨│╤А╤Г╨╖╨║╤Г ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ (╨╖╨╛╨╜╨░ main, ╤Н╤В╨░╨┐ 1):
  `.local/horizon-client/1.21.11` ╨▒╨╡╨╖ `entity-models.json`,
  `entity-types.json` ╨╕ ╨╖╨▓╤Г╨║╨╛╨▓ ╨╕╨╖ ╨╕╨╜╨┤╨╡╨║╤Б╨░ 29. ╨б╨╡╤В╤М ╨╛╤В ╤Н╤В╨╛╨│╨╛ ╨╜╨╡ ╨╖╨░╨▓╨╕╤Б╨╕╤В.
- ╨Я╤А╨╛╤Д╨╕╨╗╤М ╨▓╤Л╨▒╨╕╤А╨░╨╡╤В ╨║╨╛╨┤╨╡╨║: `net.rs` ╨╖╨╛╨▓╤С╤В `native_774()` ╤В╨╛╨╗╤М╨║╨╛ ╨║╨╛╨│╨┤╨░ ╨▓╤Л╨▒╤А╨░╨╜
  ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11; ╨┐╨╕╨╜, ╨┐╨╛╨╣╨╝╨░╨▓╤И╨╕╨╣ ╨┐╨╕╨╜╨│ 774, ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨╜╨░ ╨░╨┤╨░╨┐╤В╨╡╤А╨╡ (╨╡╨│╨╛ ╤В╨░╨▒╨╗╨╕╤Ж╤Л тАФ
  26.3, ╨░╨┤╨░╨┐╤В╨╡╤А ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨╕╤В id). ╨в╨░╨║ 1.21.11-╤Б╨╡╤В╤М ╨╜╨╡ ╤Б╨╝╨╡╤И╨╕╨▓╨░╨╡╤В╤Б╤П ╤Б 26.3-╤А╨╡╤Б╤Г╤А╤Б╨░╨╝╨╕,
  ╨░ ╨┐╤А╨╡╨╢╨╜╨╕╨╣ ╨░╨▓╤В╨╛╨┐╨╛╨┤╤Е╨╛╨┤ ╨┐╨╕╨╜╨░ ╤Б╨╛╤Е╤А╨░╨╜╤С╨╜.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░: `cargo test -p horizon-protocol --lib native::tests` тАФ 11/11,
  ╨▓╨║╨╗╤О╤З╨░╤П ╨╖╨░╨┐╨╕╤Б╤М 5 ╨╝╨╕╨╜╤Г╤В (57 774 ╨║╨╗╨╕╨╡╨╜╤В╤Б╨║╨╕╤Е ╨┐╨░╨║╨╡╤В╨░) ╨╕ 328 ╤Б╨╡╤А╨▓╨╡╤А╨╜╤Л╤Е;
  `cargo build -p horizon-protocol --example native_774_join` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В.
  `cargo clippy` ╨╜╨░ ╨┐╤А╨╕╨╝╨╡╤А ╨┐╨░╨┤╨░╨╡╤В ╨╝╨░╤И╨╕╨╜╨╜╨╛ (STATUS_STACK_BUFFER_OVERRUN ╨╜╨░
  `horizon-world`), ╨║╨░╨║ ╨╕ ╨╖╨░╨┐╨╕╤Б╨░╨╜╨╛ ╤Г main; ╤Н╤В╨╛ ╨╜╨╡ ╨║╨╛╨┤.

- ╨Я╤А╨╛╨│╨╛╨╜ 4. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (a95b2c8) ╨╕ lane-qa (c0e1611) ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨║╨╕
  `lane-net`, ╤Б╨╗╨╕╨▓╨░╤В╤М ╨▒╤Л╨╗╨╛ ╨╜╨╡╤З╨╡╨│╨╛.
- ╨Ч╨░╨║╤А╤Л╤В╤Л ╤В╤А╨╕ ╨╖╨░╨╝╨╡╤В╨║╨╕ ╤А╨╡╨▓╤М╤О qa ╨┐╨╛ ╨║╨╛╨┤╨╡╨║╨░╨╝ 774:
  1. Serverbound-╤Б╤В╨╡╨║╨╕ ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓. `SET_CREATIVE_MODE_SLOT` ╨╕
     `CONTAINER_CLICK` ╤В╨╡╨┐╨╡╤А╤М ╨┤╨╡╨║╨╛╨┤╨╕╤А╤Г╤О╤В╤Б╤П ╨║╨░╨║ ╨┐╨╕╨╜╨╛╨▓╤Л╨╡ (╨┐╨╛╨┤ `ids::pinned()`,
     ╤З╤В╨╛╨▒╤Л ╨╛╤Б╤В╨░╨▓╤И╨╕╨╣╤Б╤П ╨╜╨░ ╨┐╨╛╤В╨╛╨║╨╡ ╨║╨╛╨╜╤В╨╡╨║╤Б╤В ╨╜╨╡ ╨┐╨╡╤А╨╡╤З╨╕╤В╨░╨╗ ╨┐╤А╨╕╤Б╨╗╨░╨╜╨╜╤Л╨╡ ╨║╨╗╨╕╨╡╨╜╤В╨╛╨╝
     ╨▒╨░╨╣╤В╤Л) ╨╕ ╨┐╨╕╤И╤Г╤В╤Б╤П ╨┐╨╛╨┤ `native_write()` (`Way::NativeWrite`): enum-╤А╨╡╨│╨╕╤Б╤В╤А╤Л
     (╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л, slot display) ╤Г╤Е╨╛╨┤╤П╤В ╨▓ ╨╜╨╛╨╝╨╡╤А╨░ 1.21.11, ╨║╨╛╨╜╤В╨╡╨╜╤В╨╜╤Л╨╡ id
     (╨┐╤А╨╡╨┤╨╝╨╡╤В╤Л, block states) ╨╛╤Б╤В╨░╤О╤В╤Б╤П ╨║╨░╨║ ╨╡╤Б╤В╤М. ╨а╨░╨╜╤М╤И╨╡ ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨▓ ╤Б╤В╨╡╨║╨╡
     ╤Г╤Е╨╛╨┤╨╕╨╗╨╕ ╨┐╨╕╨╜╨╛╨▓╤Л╨╝╨╕ ╨╜╨╛╨╝╨╡╤А╨░╨╝╨╕ (╨╜╨░╨┐╤А╨╕╨╝╨╡╤А, dyed_color 47 ╨▓╨╝╨╡╤Б╤В╨╛ 42).
  2. `net.rs::ping` ╨╛╨▒╤К╤П╨▓╨╗╤П╨╡╤В ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗ ╨┐╤А╨╛╤Д╨╕╨╗╤П: 774 ╨┐╤А╨╕
     `HORIZON_GAME_VERSION=1.21.11`, ╨╕╨╜╨░╤З╨╡ 777. ╨Я╨╛╤А╤В ╨╜╨╡ ╨▓╤Е╨╛╨┤╨╕╤В ╨▓ ╨┐╨╡╤А╨╡╨▓╨╛╨┤ ╨▓ 777.
  3. `adapter::ids::reset()` ╨╛╤З╨╕╤Й╨░╨╡╤В ╨║╨╛╨╜╤В╨╡╨║╤Б╤В ╨▓╨╡╤А╤Б╨╕╨╕ ╨╜╨░ ╨┐╨╛╤В╨╛╨║╨╡ ╤Б╨╛╨╖╨┤╨░╨╜╨╕╤П
     ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╤П (`Connection::over`), ╤В╨░╨║ ╤З╤В╨╛ Native, ╨╛╤Б╤В╨░╨▓╨╗╨╡╨╜╨╜╤Л╨╣ `keep()`
     ╨┐╤А╨╡╨┤╤Л╨┤╤Г╤Й╨╕╨╝ ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╨╡╨╝, ╨╜╨╡ ╨┐╨╡╤А╨╡╤З╨╕╤В╤Л╨▓╨░╨╡╤В 26.3-╨┐╨░╨║╨╡╤В╤Л ╤З╤Г╨╢╨╛╨╣ ╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╨╡╨╣.
- ╨в╨╡╤Б╤В╤Л: `a_creative_slot_carries_its_components_in_the_1_21_11_numbers`
  (dyed_color 47 тЖТ 42 ╨╜╨░ ╨┐╤А╨╛╨▓╨╛╨┤╨╡ ╨╕ ╨╛╨▒╤А╨░╤В╨╜╨╛) ╨╕
  `a_new_connection_clears_the_version_an_earlier_one_left`. ╨Я╨╛╨╗╨╜╤Л╨╣
  `cargo test -p horizon-protocol --lib` тАФ 496 passed, 1 ignored;
  `cargo clippy -p horizon-protocol --lib --examples -D warnings` ╤З╨╕╤Б╤В;
  `rustfmt --check` ╨╜╨░ ╨╖╨░╤В╤А╨╛╨╜╤Г╤В╤Л╤Е ╤Д╨░╨╣╨╗╨░╤Е ╤З╨╕╤Б╤В.
- ╨Ц╨╕╨▓╤М╤С╨╝ (╤Б╨╡╤А╨▓╨╡╤А 1.21.11, offline, creative): ╨┐╤А╨╛╨▒╨╜╨╕╨║
  `native_774_join` ╤В╨╡╨┐╨╡╤А╤М ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В gamemode creative, ╨║╨╗╨░╨┤╤С╤В ╨▓ ╤Б╨╗╨╛╤В 36
  filled_map (id 1104 ╨▓ 1.21.11, 1238 ╨▓ 26.3) ╤Б `minecraft:dyed_color`
  (-6265536), ╨┐╤А╨╛╨▓╨╡╤А╤П╨╡╤В ╨┐╤А╨╡╨┤╨╝╨╡╤В (`execute if items`) ╨╕ ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В
  (`execute if data`), ╨┤╨╡╨╗╨░╨╡╤В ╨╜╨░╤Б╤В╨╛╤П╤Й╨╕╨╣ pickup `CONTAINER_CLICK` ╤Б
  hashed-╤Б╤В╨╡╨║╨╛╨╝, ╤Б╤В╨░╨▓╨╕╤В/╨╗╨╛╨╝╨░╨╡╤В ╨▒╨╗╨╛╨║ ╨╕ ╤И╨╗╤С╤В ╤З╨░╤В. ╨Т ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░:
  `horizon-item-ok`, `horizon-component-ok` (╨┐╤А╨╡╨┤╨╝╨╡╤В ╨┐╤А╨╛╤И╤С╨╗ ╨▒╨╡╨╖
  ╨┐╨╡╤А╨╡╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╨╕, ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В ╨┐╤А╨╕╨╜╤П╤В ╨┐╨╛╨┤ id 1.21.11 тАФ 42),
  `horizon-click-ok` (╤Й╨╡╨╗╤З╨╛╨║ ╤Б hashed-╤Б╤В╨╡╨║╨╛╨╝ ╨┐╤А╨╕╨╜╤П╤В, ╤Б╨╗╨╛╤В ╨╛╤З╨╕╤Б╤В╨╕╨╗╤Б╤П),
  `horizon-place-ok`, `horizon-break-ok`, ╤З╨░╤В `[Not Secure]`; 0 ╨╛╤И╨╕╨▒╨╛╨║
  ╨┤╨╡╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜╨╕╤П, ╨╜╨╡╤В `moved wrongly`. ╨б╨╡╤А╨▓╨╡╤А ╨╖╨░╨║╤А╤Л╤В ╨┐╨╛ PID, ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П
  ╨╜╨╡ ╨╛╤Б╤В╨░╨╗╨╛╤Б╤М.
- ╨Ъ╨╛╨╜╤В╤А╨░╨║╤В ╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╨╕ ╨┤╨╗╤П ╤Б╤В╨╡╨║╨╛╨▓ (╨╖╨░╨┐╨╕╤Б╨░╨╜, ╤З╤В╨╛╨▒╤Л ╨╜╨╡ ╨┐╨╛╤В╨╡╤А╤П╨╗╤Б╤П): ╨▓ ╨┐╨░╨╝╤П╤В╨╕
  Horizon ╨┤╨╡╤А╨╢╨╕╤В `Stack` ╤Б ╨┐╨╕╨╜╨╛╨▓╤Л╨╝╨╕ id ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╨╛╨▓ (╨║╨░╨║
  `guest::network_stack`) ╨╕ ╨║╨╛╨╜╤В╨╡╨╜╤В╨╜╤Л╨╝╨╕ id ╨┐╤А╨╛╤Д╨╕╨╗╤П (╨┐╤А╨╡╨┤╨╝╨╡╤В╤Л, block
  states, ╨╖╨░╤З╨░╤А╨╛╨▓╨░╨╜╨╕╤П ╨╕╨╖ ╤А╨╡╨╡╤Б╤В╤А╨░ ╤Б╨╡╤А╨▓╨╡╤А╨░); ╨┐╨╛╤Н╤В╨╛╨╝╤Г `Way::NativeWrite`
  (╨┐╨╕╨╜╨╛╨▓╤Л╨╡ ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л тЖТ 1.21.11, ╨║╨╛╨╜╤В╨╡╨╜╤В ╨▒╨╡╨╖ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╨╣) тАФ ╨▓╨╡╤А╨╜╨╛╨╡
  ╨╜╨░╨┐╤А╨░╨▓╨╗╨╡╨╜╨╕╨╡ ╨┤╨╗╤П `SET_CREATIVE_MODE_SLOT`/`CONTAINER_CLICK`. ╨Ъ╨░╤Б╤В╨╛╨╝╨╜╤Л╨╡
  ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨╕╨╖ `d.other` ╨▒╨╡╤А╤Г╤В id ╨╕╨╖ ╨┤╨╕╨╜╨░╨╝╨╕╤З╨╡╤Б╨║╨╛╨│╨╛ ╤А╨╡╨╡╤Б╤В╤А╨░ ╤Б╨╡╤А╨▓╨╡╤А╨░
  (`synced_id`), ╤В.╨╡. ╤Г╨╢╨╡ 1.21.11; ╨╜╨░ ╨╜╨░╤В╨╕╨▓╨╜╨╛╨╝ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ ╨╕╤Е ╨▒╤Л ╤Б╤В╨╛╨╕╨╗╨╛
  ╨╕╤Б╨║╨╗╤О╤З╨╕╤В╤М ╨╕╨╖ ╨┐╨╡╤А╨╡╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╨╕ тАФ ╨┐╤А╨╛╨▓╨╡╤А╤П╤В╤М, ╨║╨╛╨│╨┤╨░ ╨╛╨║╨╜╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11
  ╨╜╨░╤З╨╜╤С╤В ╨▓╤Е╨╛╨┤╨╕╤В╤М (╤Б╨╡╨╣╤З╨░╤Б ╨╜╨╡╤В `registries.json` ╨▓
  `.local/horizon-client/1.21.11`, ╨╖╨╛╨╜╨░ main).
- ╨Ч╨░╨╝╨╡╤В╨║╨░ ╨┤╨╗╤П main (╨╜╨╡ ╨┐╤А╨░╨▓╨╕╨╗, ╤З╤Г╨╢╨░╤П ╨╖╨╛╨╜╨░): ╨┐╨╛ ╤В╨╛╨╝╤Г ╨╢╨╡ ╨║╨╛╨╜╤В╤А╨░╨║╤В╤Г
  `builtin` (`registries.json` ╨┐╤А╨╛╤Д╨╕╨╗╤П) ╨┤╨╗╤П enum-╤А╨╡╨╡╤Б╤В╤А╨╛╨▓
  (`particle_type`, `data_component_type`, `slot_display`,
  `entity_data_serializer`, `command_argument_type`) ╨┤╨╛╨╗╨╢╨╡╨╜ ╨╛╤В╨┤╨░╨▓╨░╤В╤М
  ╨┐╨╕╨╜╨╛╨▓╤Л╨╡ id тАФ ╨╕╨╜╨░╤З╨╡ `lan_particles::received_particle` ╨╕╤Й╨╡╤В ╨╕╨╝╤П ╤З╨░╤Б╤В╨╕╤Ж╤Л
  ╨┐╨╛ ╨┐╨╕╨╜╨╛╨▓╨╛╨╝╤Г `p.id` ╨▓ ╤А╨╡╨╡╤Б╤В╤А╨╡ 1.21.11 ╨╕ ╨┐╤А╨╛╨╝╨░╤Е╨╕╨▓╨░╨╡╤В╤Б╤П. ╨Ъ╨╛╨╜╤В╨╡╨╜╤В╨╜╤Л╨╡
  ╤А╨╡╨╡╤Б╤В╤А╤Л (item, block, menu, sound, attribute, entity_type) ╨╜╨░╨╛╨▒╨╛╤А╨╛╤В тАФ
  1.21.11-╨╜╤Л╨╡.
- ╨Я╨╛╤А╤В: 25567 ╨┤╨╡╤А╨╢╨╕╤В ╤Б╨╛╨║╨╡╤В `CLOSED` ╤З╤Г╨╢╨╛╨│╨╛ java (pid 26344) тАФ bind ╨┐╨░╨┤╨░╨╡╤В
  ╤Б `Address already in use`; 25569/25570 ╤В╨╛╨╢╨╡ ╨╖╨░╨╜╤П╤В╤Л ╤З╤Г╨╢╨╕╨╝╨╕ ╨┐╤А╨╛╨│╨╛╨╜╨░╨╝╨╕,
  ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤Б╨▓╨╛╨╣ ╤Б╨╡╤А╨▓╨╡╤А ╨┐╨╛╨┤╨╜╤П╤В ╨╜╨░ 25571 (`.local/1.21.11-net-25567`).
  ╨Т╨╡╤А╨╜╤Г╤В╤М 25567, ╨║╨╛╨│╨┤╨░ ╤З╤Г╨╢╨╛╨╣ ╤Б╨╛╨║╨╡╤В ╤Г╨╣╨┤╤С╤В.
- ╨Ю╨║╨╜╨╛ ╨▓╤Б╤С ╨╡╤Й╤С ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╨╖╨░╨│╤А╤Г╨╖╨║╤Г ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ 1.21.11 (╨╖╨╛╨╜╨░ main, ╤Н╤В╨░╨┐ 1):
  ╨╜╨╡╤В `entity-models.json`, `entity-types.json` ╨╕ ╨╖╨▓╤Г╨║╨╛╨▓ ╨╕╨╖ ╨╕╨╜╨┤╨╡╨║╤Б╨░ 29.
  ╨б╨╡╤В╤М ╨╛╤В ╤Н╤В╨╛╨│╨╛ ╨╜╨╡ ╨╖╨░╨▓╨╕╤Б╨╕╤В.

- ╨Я╤А╨╛╨│╨╛╨╜ 5. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`1e301f6`) ╨╕ lane-qa (`7c47e89`) ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨║╨╕
  `lane-net`, ╤Б╨╗╨╕╨▓╨░╤В╤М ╨▒╤Л╨╗╨╛ ╨╜╨╡╤З╨╡╨│╨╛.
- **╨н╤В╨░╨┐╤Л 3 ╨╕ 5 ╤В╨╡╨┐╨╡╤А╤М ╤А╨░╨▒╨╛╤В╨░╤О╤В ╨▓ ╨╜╨░╤Б╤В╨╛╤П╤Й╨╡╨╝ ╨╛╨║╨╜╨╡, ╨╜╨╡ ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡.**
  ╨б╨▒╨╛╤А╨║╨░ `horizon-client.exe` + `horizon-ctl.exe` (`--no-default-features -j 1`,
  dev) ╨┐╤А╨╛╤И╨╗╨░; ╨╛╨║╨╜╨╛ ╤Б `HORIZON_GAME_VERSION=1.21.11` ╨╕
  `--resources .local/horizon-client/1.21.11` ╨│╤А╤Г╨╖╨╕╤В ╤А╨╡╤Б╤Г╤А╤Б╤Л 1.21.11
  (29671 ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡, 1505 ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓, 65 ╨▒╨╕╨╛╨╝╨╛╨▓) ╨╕ ╨▓╤Е╨╛╨┤╨╕╤В ╨╜╨░ ╨╢╨╕╨▓╨╛╨╣ ╤Б╨╡╤А╨▓╨╡╤А
  ╤З╨╡╤А╨╡╨╖ `native_774()`.
- ╨Ф╨▓╨░ ╨┐╤А╨╛╨▒╨╡╨╗╨░ ╨▓ ╨╗╨╛╨║╨░╨╗╤М╨╜╤Л╤Е ╤А╨╡╤Б╤Г╤А╤Б╨░╤Е 1.21.11 ╨▓╤Б╨┐╨╗╤Л╨╗╨╕ ╤В╨╛╨╗╤М╨║╨╛ ╨╜╨░ ╨▓╤Е╨╛╨┤╨╡ ╨╛╨║╨╜╨░
  (╨╖╨░╨╝╨╡╤В╨║╨╕ ╨┤╨╗╤П main, ╤Б╨░╨╝ ╤З╤Г╨╢╨╕╨╡ ╤В╨░╨▒╨╗╨╕╤Ж╤Л ╨╜╨╡ ╨┐╨╡╤А╨╡╨┐╨╕╤Б╤Л╨▓╨░╨╗):
  1. ╨Э╨╡╤В `registries.json` тАФ `remote.rs::builtin_registries` ╨╛╤В╨║╨░╨╖╤Л╨▓╨░╨╗ ╨▓ ╨▓╤Е╨╛╨┤╨╡
     ╨╡╤Й╤С ╨┤╨╛ ╤Б╨╡╤В╨╕. ╨Ю╨▒╤Е╨╛╨┤: ╨┐╨╛╨╗╨╛╨╢╨╕╨╗ ╨╛╤В╤З╤С╤В
     `.local/1.21.11-datagen/out/reports/registries.json` ╨▓
     `.local/horizon-client/1.21.11/registries.json` (╨╗╨╛╨║╨░╨╗╤М╨╜╨╛, ╨╜╨╡ ╨▓ git).
     ╨д╨╛╤А╨╝╨░╤В ╨╛╤В╤З╤С╤В╨░ `--reports` ╨╕ ╨╡╤Б╤В╤М ╤В╨╛╤В, ╤З╤В╨╛ ╤З╨╕╤В╨░╨╡╤В `Builtin::parse`, ╤В╨░╨║ ╤З╤В╨╛
     main ╨╝╨╛╨╢╨╡╤В ╨┐╤А╨╛╤Б╤В╨╛ ╨┐╨╕╤Б╨░╤В╤М ╨╡╨│╨╛ ╨╕╨╖ `gen_1211_tables.py`/prepare.
  2. `attributes.json` ╨┐╤А╨╛╤Д╨╕╨╗╤П тАФ ╤Н╤В╨╛ ╤А╨╡╨╡╤Б╤В╤А ╨░╤В╤А╨╕╨▒╤Г╤В╨╛╨▓ 1.21.11 (35), ╨░ ╨▓ ╨╜╤С╨╝ ╨╜╨╡╤В
     ╤З╨╡╤В╤Л╤А╤С╤Е ╨░╤В╤А╨╕╨▒╤Г╤В╨╛╨▓, ╨║╨╛╤В╨╛╤А╤Л╨╡ movement/╤Д╨╕╨╖╨╕╨║╨░ 26.3 ╤В╤А╨╡╨▒╤Г╨╡╤В ╨▒╨╡╨╖╤Г╤Б╨╗╨╛╨▓╨╜╨╛:
     `minecraft:air_drag_modifier`, `minecraft:bounciness`,
     `minecraft:friction_modifier` (╨╕ ╨╡╤Й╤С `below_name_distance`,
     `name_tag_distance` ╨┤╨╗╤П ╤В╨░╨▒╨╗╨╕╤З╨╡╨║). ╨Ю╨║╨╜╨╛ ╨┐╨░╨┤╨░╨╗╨╛
     `missing movement attribute ...` ╨▓ event loop. ╨Т╨░╨╜╨╕╨╗╤М 1.21.11 ╤Н╤В╨╕╤Е
     ╨░╤В╤А╨╕╨▒╤Г╤В╨╛╨▓ ╨╜╨╡ ╨╖╨╜╨░╨╡╤В, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨╕╤Е ╨▓╨║╨╗╨░╨┤ тАФ ╨╡╨┤╨╕╨╜╨╕╤З╨╜╤Л╨╣/╨╜╤Г╨╗╨╡╨▓╨╛╨╣.
     ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛ ╨▓ `motion.rs` (╤В╤А╨╕ ╨╝╨╡╤Б╤В╨░, `MotionWorld`): ╨┐╤А╨╕ ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╨╕╨╕
     ╨░╤В╤А╨╕╨▒╤Г╤В╨░ `air_drag_modifier`/`friction_modifier` ╨▒╨╡╤А╤С╤В╤Б╤П 1.0, ╤Г
     `bounciness` тАФ 0.0 (╤Н╤В╨╛ ╨╕ ╨╡╤Б╤В╤М ╨┐╨╛╨▓╨╡╨┤╨╡╨╜╨╕╨╡ 1.21.11). ╨Ф╨╗╤П 26.3 ╨░╤В╤А╨╕╨▒╤Г╤В╤Л
     ╨╡╤Б╤В╤М, ╨╖╨╜╨░╤З╨╡╨╜╨╕╤П ╤В╨╡ ╨╢╨╡, ╤З╤В╨╛ ╤А╨░╨╜╤М╤И╨╡.
- ╨н╤В╨░╨┐ 3 ╨▓ ╨╛╨║╨╜╨╡ (╤Б╨╡╤А╨▓╨╡╤А 1.21.11, offline, creative, ╨┐╨╛╤А╤В 25572 тАФ 25567 ╨┤╨╡╤А╨╢╨╕╤В
  ╤З╤Г╨╢╨╛╨╣ java pid 26344, 25569тАУ25575 ╨╖╨░╨╜╤П╤В╤Л ╨┤╤А╤Г╨│╨╕╨╝╨╕ lane): ╤Б╨╡╤А╨▓╨╡╤А
  `NetWin joined the game`; `horizon-ctl state` тАФ `screen playing`, ╨┐╨╛╨╖╨╕╤Ж╨╕╤П
  (-25.5, 75.0, 8.5), creative, ╤З╨░╨╜╨║╨╕ ╨╖╨░╨│╤А╤Г╨╢╨╡╨╜╤Л (crosshair ╨┐╨╛
  `spruce_leaves`/`flowering_azalea_leaves`), keep-alive ╨┤╨╡╤А╨╢╨╕╤В╤Б╤П ╨╝╨╕╨╜╤Г╤В╨░╨╝╨╕.
  ╨Т ╨╗╨╛╨│╨╡ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨╜╨╡╤В ╨╛╤И╨╕╨▒╨╛╨║ ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨░ ╨┐╨░╨║╨╡╤В╨╛╨▓, ╨┤╨╡╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜╨╕╤П ╨╕╨╗╨╕
  `disconnected`; ╨▓ ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░ тАФ ╨╜╨╕ `moved wrongly`, ╨╜╨╕ ╨╛╤И╨╕╨▒╨╛╨║ ╨┐╨░╨║╨╡╤В╨╛╨▓.
- ╨н╤В╨░╨┐ 5 ╨▓ ╨╛╨║╨╜╨╡ ╤З╨╡╤А╨╡╨╖ `horizon-ctl` ╨╜╨░ ╤В╨╛╨╝ ╨╢╨╡ ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╨╕:
  - ╤Е╨╛╨┤╤М╨▒╨░: `move forward 2` тАФ `MovePlayerPos` ╨┐╤А╨╕╨╜╤П╤В, ╨┐╤А╨╛╤И╤С╨╗ 9.26 ╨▒╨╗╨╛╨║╨░;
  - ╨╗╨╛╨╝╨░╨╜╨╕╨╡: `break` ╨┐╨╛ ╨╗╨╕╤Б╤В╨▓╨╡ ╨╕ ╨┐╨╛ ╨┐╨╛╤Б╤В╨░╨▓╨╗╨╡╨╜╨╜╨╛╨╝╤Г ╨║╨░╨╝╨╜╤О тАФ `PlayerAction`
    ╨┐╤А╨╕╨╜╤П╤В, ╨▒╨╗╨╛╨║ ╤Б╤В╨░╨╗ ╨▓╨╛╨╖╨┤╤Г╤Е╨╛╨╝;
  - ╤Г╤Б╤В╨░╨╜╨╛╨▓╨║╨░: `place` ╨║╨░╨╝╨╜╤П ╨╜╨░ ╨▓╨╕╨┤╨╕╨╝╤Г╤О ╨│╤А╨░╨╜╤М тАФ `UseItemOn` ╨┐╤А╨╕╨╜╤П╤В, ╤Б╨╡╤А╨▓╨╡╤А
    ╨┐╨╛╨┤╤В╨▓╨╡╤А╨┤╨╕╨╗ `minecraft:stone` (╤Б╨╡╤А╨▓╨╡╤А╨╜╤Л╤Е ╨╛╤И╨╕╨▒╨╛╨║ ╨╜╨╡╤В);
  - ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╤М: `give minecraft:filled_map 3` (id 1104 ╨▓ 1.21.11, ╨╜╨╡ ╨┐╨╕╨╜╨╛╨▓╤Л╨╣) тАФ
    `SET_CREATIVE_MODE_SLOT` ╤Б ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╨░╨╝╨╕/╨╕╨┤ 1.21.11 ╨┐╤А╨╕╨╜╤П╤В ╨╕ ╤Б╨╛╤Е╤А╨░╨╜╨╕╨╗╤Б╤П ╨▓
    ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╨╡;
  - ╤З╨░╤В: `<NetWin> hello native 774 from NetWin`; `/list` ╨▓╨╡╤А╨╜╤Г╨╗
    ┬лThere are 1 of a max of 5 players online: NetWin┬╗.
- ╨Я╨╛ ╨╖╨░╨╝╨╡╤З╨░╨╜╨╕╤О qa ╨╛ `Mismatch in destroy block pos: is{0,0,0} is{...}`:
  ╤Н╤В╨╛ ╨╜╨╡ ╨▒╨░╨│ ╨║╨╛╨┤╨╡╨║╨░. ╨Т creative `START_DESTROY_BLOCK` ╨╗╨╛╨╝╨░╨╡╤В ╨▒╨╗╨╛╨║ ╤Б╤А╨░╨╖╤Г ╨╕ ╨╜╨╡
  ╨╛╤Б╤В╨░╨▓╨╗╤П╨╡╤В `destroyPos`, ╨░ ╤Б╨╗╨╡╨┤╤Г╤О╤Й╨╕╨╣ `STOP` ╨▓ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡ ╨┐╤А╨╕╤Е╨╛╨┤╨╕╤В ╨╜╨░ ╨┤╤А╤Г╨│╤Г╤О
  ╨┐╨╛╨╖╨╕╤Ж╨╕╤О, ╨╕ ╨▓╨░╨╜╨╕╨╗╤М ╨╗╨╛╨│╨╕╤А╤Г╨╡╤В ╤А╨░╤Б╤Е╨╛╨╢╨┤╨╡╨╜╨╕╨╡ ╤Б ╨╜╤Г╨╗╨╡╨▓╨╛╨╣ ╤Б╤В╨░╤А╨╛╨╣ ╨┐╨╛╨╖╨╕╤Ж╨╕╨╡╨╣
  (`isDestroyingBlock` ╤Г╨╢╨╡ ╤Б╨▒╤А╨╛╤И╨╡╨╜). ╨Я╤А╨╛╨▒╨░ ╤И╨╗╤С╤В ╨║╨╛╤А╤А╨╡╨║╤В╨╜╤Г╤О ╨┐╨░╤А╤Г start/stop
  (26.3 0тЖТ0, 2тЖТ1), ╨╗╨╛╨╝╨░╨╜╨╕╨╡ ╨┐╨╛╨┤╤В╨▓╨╡╤А╨╢╨┤╨░╨╡╤В╤Б╤П (`horizon-break-ok`). ╨Ю╤Б╤В╨░╨▓╨╕╨╗ ╨║╨░╨║
  ╨╡╤Б╤В╤М.
- ╨Я╤А╨╛╤Ж╨╡╤Б╤Б╤Л ╨┐╨╛╤Б╨╗╨╡ ╨┐╤А╨╛╨│╨╛╨╜╨░ ╨╖╨░╨║╤А╤Л╤В╤Л ╨┐╨╛ PID (`taskkill /T /F`): ╤Б╨╡╤А╨▓╨╡╤А ╨╕ ╨║╨╗╨╕╨╡╨╜╤В
  ╤Н╤В╨╛╨│╨╛ lane; ╤З╤Г╨╢╨╕╨╡ java/horizon-client ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗. ╨Я╨╛╤А╤В 25567 ╨▓╤Б╤С ╨╡╤Й╤С ╨╖╨░╨╜╤П╤В
  ╤З╤Г╨╢╨╕╨╝ java pid 26344.
- ╨д╨░╨╣╨╗╤Л: `crates/horizon-client/src/motion.rs` (╤В╤А╨╕ ╤Д╨╛╨╗╨▒╤Н╨║╨░ ╨░╤В╤А╨╕╨▒╤Г╤В╨╛╨▓).
  `rustfmt --check motion.rs` ╤З╨╕╤Б╤В; `cargo build` ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨╕ `horizon-ctl`
  ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В. `cargo fmt -p horizon-client --check` ╨║╤А╨░╤Б╨╜╤Л╨╣ ╨╜╨░ ╤З╤Г╨╢╨╛╨╝
  `game/android_ime.rs` тАФ ╤Н╤В╨╛ ╤Б╤В╨░╤А╤Л╨╣ ╨┤╨╛╨╗╨│, ╨╜╨╡ ╨╝╨╛╨╣ ╤Д╨░╨╣╨╗.
- ╨Я╨╛╤Б╨╗╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨░ ╨┤╨╛╨│╨╜╨░╨╗ lane-qa (`f7933fd`, ╨▓ ╨╜╤С╨╝ `c36ef3d` ╨╕ `2f24c62`):
  ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╤П ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Н╤В╨╛╨╝ ╨┐╨╗╨░╨╜╨╡, ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В.

- ╨Я╤А╨╛╨│╨╛╨╜ 6. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`1e301f6`) ╨╕ lane-qa (`f7933fd`) ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨║╨╕
  `lane-net`, ╤Б╨╗╨╕╨▓╨░╤В╤М ╨▒╤Л╨╗╨╛ ╨╜╨╡╤З╨╡╨│╨╛; ╨║╨╛╨┤ ╨▓╨╡╤В╨║╨╕ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╤Б╤П, ╤Б╨▒╨╛╤А╨║╨░ ╨╕╨╖ ╨┐╤А╨╛╨│╨╛╨╜╨░ 5
  (546 ╨Ь╨С `horizon-client.exe`, 389 ╨Ь╨С `horizon-ctl.exe`) ╨│╨╛╨┤╨╜╨░.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨║╨╛╨┤╨╡╨║╨╛╨▓: `cargo test -p horizon-protocol --lib native::` тАФ 12/12,
  ╨▓╨║╨╗╤О╤З╨░╤П ╨╖╨░╨┐╨╕╤Б╤М play-╨┐╨╛╤В╨╛╨║╨░.
- **╨н╤В╨░╨┐ 3 ╨▓ ╨╛╨║╨╜╨╡ ╨┐╨╛╨▓╤В╨╛╤А╤С╨╜, ╤В╨╡╨┐╨╡╤А╤М ╤Б ╤Б╤Г╤Й╨╜╨╛╤Б╤В╤П╨╝╨╕.** ╨б╨╡╤А╨▓╨╡╤А 1.21.11 (Java 21,
  `.local/1.21.11-net-25567`, offline, creative, `--port 25572`: 25567 ╨┤╨╡╤А╨╢╨╕╤В
  ╤З╤Г╨╢╨╛╨╣ java pid 26344; 25577 ╨╖╨░╨╜╤П╤В ╤З╤Г╨╢╨╕╨╝ RCON, ╨┐╨╛╤Н╤В╨╛╨╝╤Г RCON ╤Б╨╡╤А╨▓╨╡╤А╨░ ╨╜╨╡
  ╨┐╨╛╨┤╨╜╤П╨╗╤Б╤П тАФ ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╡, ╨╜╨░ ╨▓╤Е╨╛╨┤ ╨╜╨╡ ╨▓╨╗╨╕╤П╨╡╤В). ╨Ю╨║╨╜╨╛ ╤Б
  `HORIZON_GAME_VERSION=1.21.11` ╨╕ `--resources .local/horizon-client/1.21.11`
  ╨▓╨╛╤И╨╗╨╛ ╨║╨░╨║ NetWin (`screen playing`, 213 ╤З╨░╨╜╨║╨╛╨▓, `decode_errors:0`).
  `status.server.entities` ╨┐╨╛╤Б╨╗╨╡ ╨▓╤Е╨╛╨┤╨░: 15 ╨▓╨╕╨┤╨╛╨▓ ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣ ╨╛╨┤╨╜╨╕╨╝ ╨┐╨░╨║╨╡╤В╨╜╤Л╨╝
  ╨┐╨╛╤В╨╛╨║╨╛╨╝ (axolotl, bat, chest_minecart, cod, creeper, drowned, glow_squid,
  item, salmon, skeleton, spider, squid, zombie, zombie_villager), ╤В.╨╡. ╤Б╨┐╨░╨▓╨╜,
  ╨╝╨╡╤В╨░╨┤╨░╨╜╨╜╤Л╨╡ ╨╕ ╨┤╨▓╨╕╨╢╨╡╨╜╨╕╨╡ ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣ 774 ╤З╨╕╤В╨░╤О╤В╤Б╤П. ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ add/remove:
  `/summon minecraft:armor_stand` тЖТ ╤Б╤З╤С╤В╤З╨╕╨║ `minecraft:armor_stand` ╤Б╤В╨░╨╗ 1,
  `/kill @e[tag=net774,type=minecraft:armor_stand]` тЖТ ╨╖╨░╨┐╨╕╤Б╤М ╨╕╤Б╤З╨╡╨╖╨╗╨░.
- ╨н╤В╨░╨┐ 5 ╨▓ ╨╛╨║╨╜╨╡, ╨▓╤Б╤С serverbound ╤З╨╡╤А╨╡╨╖ ╨║╨╛╨┤╨╡╨║╨╕ 774:
  - ╤Е╨╛╨┤╤М╨▒╨░: `move back 2` тАФ `MovePlayerPos` ╨┐╤А╨╕╨╜╤П╤В, 7.85 ╨▒╨╗╨╛╨║╨░ (╨┐╨╡╤А╨▓╤Л╨╣
    `move forward 2` ╨┤╨░╨╗ 0.0 тАФ ╨╕╨│╤А╨╛╨║ ╤Б╤В╨╛╤П╨╗ ╨▓ ╤Й╨╡╨╗╨╕ ╨╝╨╡╨╢╨┤╤Г mossy cobblestone,
    ╨╜╨╡ ╨▒╨░╨│ ╨║╨╛╨┤╨╡╨║╨░);
  - ╤Г╤Б╤В╨░╨╜╨╛╨▓╨║╨░: `/give` ╨║╨░╨╝╨╜╤П ╨╕ ╤Б╤В╨╛╨╗╨░, `place 314 65 -681` тАФ `UseItemOn`
    ╨┐╤А╨╕╨╜╤П╤В, ╨▒╨╗╨╛╨║ ╤Б╤В╨░╨╗ `crafting_table`; ╨╗╨╛╨╝╨░╨╜╨╕╨╡ `break 319 64 -684` тАФ
    `PlayerAction` ╨┐╤А╨╕╨╜╤П╤В, ╨▒╨╗╨╛╨║ ╤Б╤В╨░╨╗ ╨▓╨╛╨╖╨┤╤Г╤Е╨╛╨╝;
  - ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╤М: `/give` (clientbound `ContainerSetContent`) тАФ ╨┐╤А╨╡╨┤╨╝╨╡╤В╤Л
    1.21.11-╨╜╤Л╤Е id (diamond/stone/crafting_table) ╨╗╨╡╨│╨╗╨╕ ╨▓ ╤Б╨╗╨╛╤В╤Л; `interact`
    ╨┐╨╛ ╤Б╤В╨╛╨╗╤Г ╨╛╤В╨║╤А╤Л╨╗ ╨╝╨╡╨╜╤О ┬лCrafting┬╗ (3├Ч3), `click-slot` 0тЖТ100тЖТ0 ╨┐╤А╨╛╨▓╤С╨╗
    `CONTAINER_CLICK` ╤Б hashed-╤Б╤В╨╡╨║╨╛╨╝: ╤Б╨╡╤А╨▓╨╡╤А ╨┐╤А╨╕╨╜╤П╨╗, 5 ╨░╨╗╨╝╨░╨╖╨╛╨▓ ╨▓╨╡╤А╨╜╤Г╨╗╨╕╤Б╤М ╨▓
    ╤Е╨╛╤В╨▒╨░╤А, ╨╛╤И╨╕╨▒╨╛╨║ ╨▓ ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░ ╨╜╨╡╤В;
  - ╤З╨░╤В: `/data get`, `/summon`, `/kill`, `/tp`, `/give` тАФ `ChatCommand`
    ╨┐╤А╨╕╨╜╤П╤В; ╨╛╤В╨▓╨╡╤В╤Л ╤Б╨╡╤А╨▓╨╡╤А╨░ (translatable-╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╤Б hover-╤Б╨╛╨▒╤Л╤В╨╕╤П╨╝╨╕)
    ╨┐╤А╨╛╤З╨╕╤В╨░╨╜╤Л ╨║╨░╨║ `SystemChat` (┬лZombie has the following entity dataтАж┬╗,
    ┬лSummoned new Zombie┬╗, ┬лKilled Zombie┬╗).
- ╨б╨╜╨╕╨╝╨╛╨║ `horizon-ctl screenshot` (1280├Ч720) ╨┐╨╛╨║╨░╨╖╤Л╨▓╨░╨╡╤В ╨┐╨╛╤Б╤В╨░╨▓╨╗╨╡╨╜╨╜╤Л╨╣ ╤Б╤В╨╛╨╗,
  ╤Е╨╛╤В╨▒╨░╤А ╤Б ╨░╨╗╨╝╨░╨╖╨╛╨╝/╨║╨░╨╝╨╜╨╡╨╝/╤Б╤В╨╛╨╗╨╛╨╝, ╨┐╨╛╨┤╨╖╨╛╨╗, ╨╝╤И╨╕╤Б╤В╤Л╨╣ ╨▒╤Г╨╗╤Л╨╢╨╜╨╕╨║ ╨╕ ╨╗╨╕╤Б╤В╨▓╤Г ╨╕╨╖
  ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ 1.21.11 ╨╕ ╤Б╤В╤А╨╛╨║╨╕ ╤З╨░╤В╨░ тАФ ╨╛╨║╨╜╨╛ ╤А╨╕╤Б╤Г╨╡╤В ╨╝╨╕╤А, ╨░ ╨╜╨╡ ╨╖╨░╨│╨╗╤Г╤И╨║╤Г. ╨Р╤В╨╗╨░╤Б
  ╨╢╨░╨╗╤Г╨╡╤В╤Б╤П ╤В╨╛╨╗╤М╨║╨╛ ╨╜╨░ ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╤Г╤О╤Й╨╕╨╡ ╨▓ 1.21.11 `block/destroy_oit_stage_*`
  (╨╖╨╛╨╜╨░ main: ╤В╨╡╨║╤Б╤В╤Г╤А╤Л), ╤Б╨╡╤В╤М ╨╛╤В ╤Н╤В╨╛╨│╨╛ ╨╜╨╡ ╨╖╨░╨▓╨╕╤Б╨╕╤В.
- ╨Т ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░: ╨╜╨╕ `moved wrongly`, ╨╜╨╕ ╨╛╤И╨╕╨▒╨╛╨║ ╨┐╨░╨║╨╡╤В╨╛╨▓; ╨╡╨┤╨╕╨╜╤Б╤В╨▓╨╡╨╜╨╜╨╛╨╡
  `moved too quickly` тАФ ╨╛╤В `horizon-ctl tp`, ╨║╨╛╤В╨╛╤А╤Л╨╣ ╤И╨╗╤С╤В ╨║╨╗╨╕╨╡╨╜╤В╤Б╨║╤Г╤О ╨┐╨╛╨╖╨╕╤Ж╨╕╤О
  ╨▒╨╡╨╖ ╤Б╨╡╤А╨▓╨╡╤А╨╜╨╛╨│╨╛ `/tp` (╤В╨╡╤Б╤В-╨░╤А╤В╨╡╤Д╨░╨║╤В, ╨╜╨╡ ╨║╨╛╨┤╨╡╨║). ╨Т ╨╗╨╛╨│╨╡ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨╜╨╡╤В
  `disconnected`/╨╛╤И╨╕╨▒╨╛╨║ ╨┤╨╡╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜╨╕╤П.
- ╨Ч╨░╨╝╨╡╤В╨║╨░ (╨╜╨╡ ╨╝╨╛╤П ╨╖╨╛╨╜╨░): `horizon-ctl entities` ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В `tracked.mobs: 0`
  ╨╜╨░ ╨╗╤О╨▒╨╛╨╝ ╤Г╨┤╨░╨╗╤С╨╜╨╜╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡ тАФ `agent.rs::entities_value` ╤З╨╕╤В╨░╨╡╤В
  `self.mobs`, ╨░ ╤Г ╨║╨╗╨╕╨╡╨╜╤В╨░ ╤Б╨╡╤А╨▓╨╡╤А╨░ ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╕ ╨╢╨╕╨▓╤Г╤В ╨▓ remote-╤В╤А╨╡╨║╨╕╨╜╨│╨╡ (╤Н╤В╨╛ ╨╢╨╡
  ╨▒╤Л╨╗╨╛ ╨▒╤Л ╨╕ ╨╜╨░ 26.3, ╨╜╨╡ ╤Б╨▓╤П╨╖╨░╨╜╨╛ ╤Б 774). ╨Я╤А╨╛╨▓╨╡╤А╤П╤В╤М ╤Н╤В╨░╨┐ 3 ╨┐╤А╨╕╤И╨╗╨╛╤Б╤М ╤З╨╡╤А╨╡╨╖
  `status.server.entities` ╨╕ ╤Б╤З╤С╤В╤З╨╕╨║ armor_stand.
- ╨Я╤А╨╛╤Ж╨╡╤Б╤Б╤Л ╨╖╨░╨║╤А╤Л╤В╤Л: ╨║╨╗╨╕╨╡╨╜╤В `horizon-ctl quit`, ╤Б╨╡╤А╨▓╨╡╤А `taskkill /PID тАж /T /F`;
  ╤З╤Г╨╢╨╕╨╡ java (`26344`) ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗. ╨Я╨╛╤А╤В 25572 ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╤С╨╜.
- ╨н╤В╨░╨┐╤Л 3 ╨╕ 5 ╨▓ ╨╝╨╛╨╡╨╣ ╨╖╨╛╨╜╨╡ ╨╖╨░╨║╤А╤Л╤В╤Л ╨╕ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨▓ ╨╛╨║╨╜╨╡; ╨╛╤В╨║╤А╤Л╤В╤Л╤Е ╨╖╨░╨┤╨░╤З net ╨╜╨╡╤В.
- ╨Я╨╛╤Б╨╗╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨░ ╨┤╨╛╨│╨╜╨░╨╗ master (`265ea46`: ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А ╨╝╨╕╤А╨░ ╨╕ ╤А╨╡╨╡╤Б╤В╤А╤Л 1.21.11,
  `gen_1211_tables.py`): ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨▓ ╨║╨╛╨┤╨╡ ╨╜╨╡╤В, ╤Н╤В╨╛╤В ╨┐╨╗╨░╨╜ ╤Б╨╗╨╕╤В ╨░╨▓╤В╨╛╨╝╨░╤В╨╕╤З╨╡╤Б╨║╨╕.
  ╨Я╤А╨╛╨▓╨╡╤А╨║╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П: `cargo check -p horizon-world -p horizon-protocol
  --lib` ╨╕ `cargo check -p horizon-client --lib -j 1` тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╡ (2╨╝55╤Б).

- ╨Я╤А╨╛╨│╨╛╨╜ 7. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`265ea46`) ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨╛╨║ `lane-net`; lane-qa
  (`badfdfd`) ╨▓╨╗╨╕╤В тАФ ╤В╨╛╨╗╤М╨║╨╛ `worldgen/carver.rs` ╨╕ ╤Н╤В╨╛╤В ╨┐╨╗╨░╨╜, ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В.
- ╨б╨▒╨╛╤А╨║╨░ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П: `cargo check -p horizon-protocol --lib -j 1` тАФ ok;
  `cargo check -p horizon-client --lib -j 1` тАФ ok (4╨╝42╤Б, ╤В╨╛╨╗╤М╨║╨╛ ╤З╤Г╨╢╨╕╨╡
  ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╤П `game/touch.rs`/`window_handler.rs`).
- ╨в╨╡╤Б╤В╤Л: `cargo test -p horizon-protocol --lib` тАФ 496 passed, 1 ignored;
  ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛ `... native::` тАФ 12/12, ╨▓╨║╨╗╤О╤З╨░╤П ╨╖╨░╨┐╨╕╤Б╤М play-╨┐╨╛╤В╨╛╨║╨░ ╨╕ serverbound.
- **╨н╤В╨░╨┐╤Л 3 ╨╕ 5 ╨┐╨╡╤А╨╡╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨╜╨░ ╨╢╨╕╨▓╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣.** ╨б╨╡╤А╨▓╨╡╤А 1.21.11
  (Java 21, `.local/1.21.11-net-25567`, offline, creative, ╨┐╨╛╤А╤В **25572**:
  25567 ╨┤╨╡╤А╨╢╨╕╤В ╤З╤Г╨╢╨╛╨╣ java pid 26344 ╤Б ╨╖╨░╨║╤А╤Л╤В╤Л╨╝ ╤Б╨╛╨║╨╡╤В╨╛╨╝, 25569 тАФ ╤З╤Г╨╢╨╛╨╣ java
  pid 7836). ╨Я╤А╨╛╨▒╨╜╨╕╨║ `native_774_join` (╨┐╨╡╤А╨╡╤Б╨╛╨▒╤А╨░╨╜ ╨╕╨╖ ╤В╨╡╨║╤Г╤Й╨╡╨╣ ╨▓╨╡╤В╨║╨╕):
  `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
  acks:2 block_updates:8 steps:13 decode_errors:0`. ╨Т ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░:
  `NetProbe joined`, `horizon-item-ok`, `horizon-component-ok`,
  `horizon-click-ok`, `horizon-place-ok`, `horizon-break-ok`, ╤З╨░╤В
  `[Not Secure] <NetProbe> horizon native 774`; ╨╜╨╕ `moved wrongly`, ╨╜╨╕ ╨╛╤И╨╕╨▒╨╛╨║
  ╨┐╨░╨║╨╡╤В╨╛╨▓.
- ╨Я╤А╨╛╤Ж╨╡╤Б╤Б╤Л ╨╖╨░╨║╤А╤Л╤В╤Л ╨┐╨╛ PID (`taskkill /T /F`); ╤З╤Г╨╢╨╕╨╡ java (`26344`, `7836`) ╨╕
  ╤З╤Г╨╢╨╛╨╣ `horizon-client` (pid 11588) ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗. ╨Я╨╛╤А╤В 25572 ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╤С╨╜;
  25567 ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╖╨░╨╜╤П╤В ╤З╤Г╨╢╨╕╨╝ ╤Б╨╛╨║╨╡╤В╨╛╨╝.
- ╨Ч╨░╨╝╨╡╤В╨║╨╕ ╨▒╨╡╨╖ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╨╣: `uses_adapter()` ╨▓ `horizon-core` ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨╝╤С╤А╤В╨▓╤Л╨╝
  (`false` ╨┤╨╗╤П ╨╛╨▒╨╛╨╕╤Е ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╣) тАФ ╤Г╨▒╨╡╤А╤Г/╨▓╨╡╤А╨╜╤Г ╨▓ ╨║╨╛╨╜╤В╤А╨░╨║╤В ╨┐╤А╨╕ ╤Б╨▓╨╡╨┤╨╡╨╜╨╕╨╕ ╨▓ master;
  enum-╤А╨╡╨╡╤Б╤В╤А╤Л `Builtin` ╨┤╨╗╤П ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11 тАФ ╨╖╨╛╨╜╨░ main (╨╖╨░╨┐╨╕╤Б╨░╨╜╨╛ ╨▓ ╨┐╤А╨╛╨│╨╛╨╜╨╡ 4).

- ╨Я╤А╨╛╨│╨╛╨╜ 8. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`24b65cb`: ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А ╨╝╨╕╤А╨░ 1.21.11 ╨▒╨╡╨╖ ╨▓╤Л╤Е╨╛╨┤╨╛╨▓
  ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╨╛╨▓) ╨▓╨╗╨╕╤В; lane-qa (`badfdfd`) ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨╛╨║. ╨Ъ╨╛╨╜╤Д╨╗╨╕╨║╤В ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Н╤В╨╛╨╝
  ╤Д╨░╨╣╨╗╨╡, ╤А╨░╨╖╨┤╨╡╨╗╤Л main/net/qa ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╤Л. ╨Я╤А╨╛╤В╨╛╨║╨╛╨╗╤М╨╜╤Л╨╣ ╨║╨╛╨┤ ╤Б╨╗╨╕╤П╨╜╨╕╨╡ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╨╛.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П: `cargo test -p horizon-protocol --lib` тАФ 496 passed,
  1 ignored.
- ╨б╨▒╨╛╤А╨║╨░ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П ╤Б╨╜╨╛╨▓╨░ ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╨┐╨░╨╝╤П╤В╤М:
  `cargo build -p horizon-client --no-default-features -j 1` тАФ OOM ╨╜╨░
  `horizon-client-lib`; ╤Б `CARGO_PROFILE_DEV_DEBUG=0` ╨┤╨╛╤Е╨╛╨┤╨╕╤В ╨┤╨╛
  `horizon-client` ╨╕ ╨┐╨░╨┤╨░╨╡╤В `STATUS_STACK_BUFFER_OVERRUN`/`Allocation failed`
  ╨┐╤А╨╕ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ ~6тАУ10 ╨У╨С (╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░ ╨╜╨╡╤В). ╨Ф╨╗╤П ╨┐╤А╨╛╨│╨╛╨╜╨░ ╨▓╨╖╤П╤В╨░
  dev-╤Б╨▒╨╛╤А╨║╨░ ╨╛╤В 13:20 ╨╕╨╖ ╨┐╤А╨╛╨│╨╛╨╜╨░ 6 (╨║╨╛╨┤╨╡╨║ 774 ╤Б ╤В╨╡╤Е ╨┐╨╛╤А ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╤Б╤П; ╤Б╨╗╨╕╤П╨╜╨╕╨╡
  master ╨╖╨░╤В╤А╨╛╨╜╤Г╨╗╨╛ ╤В╨╛╨╗╤М╨║╨╛ `horizon-world/worldgen`).
- **╨н╤В╨░╨┐╤Л 3 ╨╕ 5 ╨┐╨╡╤А╨╡╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣, ╨▓ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡ ╨╕ ╨▓ ╨╜╨░╤Б╤В╨╛╤П╤Й╨╡╨╝ ╨╛╨║╨╜╨╡.**
  ╨б╨╡╤А╨▓╨╡╤А 1.21.11 (Java 21, `.local/1.21.11-net-25567`, offline, creative, ╨┐╨╛╤А╤В
  **25572**: 25567 ╨┤╨╡╤А╨╢╨╕╤В ╤З╤Г╨╢╨╛╨╣ java pid 26344).
  - ╨Я╤А╨╛╨▒╨╜╨╕╨║ `native_774_join 127.0.0.1 25572 NetProbe 30`:
    `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
    acks:2 block_updates:7 steps:13 decode_errors:0`; ╨▓ ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░
    `horizon-item-ok`, `horizon-component-ok`, `horizon-click-ok`,
    `horizon-place-ok`, `horizon-break-ok`, ╤З╨░╤В `[Not Secure]`.
  - ╨Ю╨║╨╜╨╛ (`HORIZON_GAME_VERSION=1.21.11` ╨╕
    `--resources .local/horizon-client/1.21.11`, ╤Б╨▓╨╡╨╢╨╕╨╡ `HORIZON_HOME`,
    `game-dir`, `XDG_*`): ╤А╨╡╤Б╤Г╤А╤Б╤Л 1.21.11 ╨╖╨░╨│╤А╤Г╨╢╨╡╨╜╤Л (`29671 block states,
    1505 items, 65 biomes`), ╨╛╨║╨╜╨╛ ╨▓╨╛╤И╨╗╨╛ ╨║╨░╨║ NetWin (`screen playing`,
    213 ╤З╨░╨╜╨║╨╛╨▓, `decode_errors:0`), keep-alive ╨┤╨╡╤А╨╢╨╕╤В╤Б╤П.
  - ╨н╤В╨░╨┐ 5 ╨▓ ╨╛╨║╨╜╨╡: `move forward 2` (+3.15 ╨▒╨╗╨╛╨║╨░, `MovePlayerPos`),
    `break`/`place` ╨╗╨╕╤Б╤В╨▓╤Л ╨╕ ╨┐╨╛╤Б╤В╨░╨▓╨╗╨╡╨╜╨╜╨╛╨│╨╛ ╨║╨░╨╝╨╜╤П (`PlayerAction`/`UseItemOn`,
    ╨▒╨╗╨╛╨║ ╨╝╨╡╨╜╤П╨╗╤Б╤П), `give filled_map 3` (clientbound ╨║╨╛╨╜╤В╨╡╨╜╤В 1.21.11 ╤З╨╕╤В╨░╨╡╤В╤Б╤П),
    `chat` ╨╕ `/list` (╨╛╤В╨▓╨╡╤В╤Л тАФ translatable ╤Б hover-╤Б╨╛╨▒╤Л╤В╨╕╤П╨╝╨╕),
    `/summon armor_stand` (AddEntity+metadata) ╨╕ `/kill` (RemoveEntities).
  - **╨Э╨╛╨▓╨╛╨╡: ╤Б╨╝╨╡╨╜╨░ ╨╕╨╖╨╝╨╡╤А╨╡╨╜╨╕╤П ╨╕ ╤Б╨╝╨╡╤А╤В╤М/╤А╨╡╤Б╨┐╨░╨▓╨╜ ╨╜╨░╤В╨╕╨▓╨╜╤Л╨╝ ╨║╨╛╨┤╨╡╨║╨╛╨╝.**
    `/execute in minecraft:the_nether run tp NetWin 0 70 0` тЖТ `dimension:
    the_nether`, ╤З╨░╨╜╨║ ╨░╨┤╨░ ╨┤╨╡╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜ (netherrack/lava), `decode_errors:0`;
    ╨▓╨╛╨╖╨▓╤А╨░╤В ╨▓ overworld; `/kill NetWin` тЖТ ╤Н╨║╤А╨░╨╜ `dead` ╤Б ╨║╨╜╨╛╨┐╨║╨╛╨╣ Respawn;
    `horizon-ctl respawn` тЖТ `screen playing`, ╨╖╨┤╨╛╤А╨╛╨▓╤М╨╡ 20, ╨╝╨╕╤А╨╛╨▓╨░╤П ╤В╨╛╤З╨║╨░
    ╤Б╨┐╨░╨▓╨╜╨░ (-10.5, 72, 20.5), `decode_errors:0`. ╨Ч╨╜╨░╤З╨╕╤В 774-╨╜╤Л╨╡
    `respawn`/`game event`/╤А╨╡╤Б╨┐╨░╨▓╨╜ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨┐╤А╨╛╤Е╨╛╨┤╤П╤В ╨▓ ╨╛╨▒╨╡ ╤Б╤В╨╛╤А╨╛╨╜╤Л.
  - ╨Т ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░: ╨╜╨╕ `moved wrongly`, ╨╜╨╕ ╨╛╤И╨╕╨▒╨╛╨║ ╨┐╨░╨║╨╡╤В╨╛╨▓; ╨▓ ╨╗╨╛╨│╨╡ ╨║╨╗╨╕╨╡╨╜╤В╨░ тАФ
    ╤В╨╛╨╗╤М╨║╨╛ ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╤Г╤О╤Й╨╕╨╡ ╨▓ 1.21.11 ╤В╨╡╨║╤Б╤В╤Г╤А╤Л `block/destroy_oit_stage_*`
    (╨╖╨╛╨╜╨░ main).
  - ╨б╨╜╨╕╨╝╨╛╨║ `.local/net-run8.png` (1280├Ч720): ╨╗╨╕╤Б╤В╨▓╨░, ╨╖╨╡╨╝╨╗╤П, ╨▓╨╛╨┤╨░ ╨╕ ╤Е╨╛╤В╨▒╨░╤А ╤Б
    ╨║╨░╨╝╨╜╨╡╨╝ ╨╕ ╨║╨░╤А╤В╨╛╨╣ ╨╕╨╖ ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ 1.21.11.
- `horizon-ctl entities` ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╛╤В╨┤╨░╤С╤В `tracked.mobs: 0` (╨╛╨▒╤К╨╡╨║╤В╤Л ╨▓╨╕╨┤╨╜╤Л
  ╨▓ `status.objects`); ╤Н╤В╨╛ ╨┐╤А╨╡╨╢╨╜╨╡╨╡ ╨╖╨░╨╝╨╡╤З╨░╨╜╨╕╨╡, ╨╜╨╡ ╤Б╨▓╤П╨╖╨░╨╜╨╛ ╤Б 774.
- ╨Я╤А╨╛╤Ж╨╡╤Б╤Б╤Л ╨╖╨░╨║╤А╤Л╤В╤Л ╨┐╨╛ PID (`taskkill /T /F`), ╨┐╨╛╤А╤В 25572 ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╤С╨╜; ╤З╤Г╨╢╨╕╨╡
  java (`26344`, `7836`) ╨╕ ╤З╤Г╨╢╨╛╨╣ `horizon-client` (11588) ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨Ю╤В╨║╤А╤Л╤В╤Л╤Е ╨╖╨░╨┤╨░╤З net ╨╜╨╡╤В: ╤Н╤В╨░╨┐╤Л 3 ╨╕ 5 ╨╖╨░╨║╤А╤Л╤В╤Л ╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨╕ ╨▓
  ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡, ╨╕ ╨▓ ╨╛╨║╨╜╨╡.
- ╨Ч╨░╨╝╨╡╤З╨░╨╜╨╕╨╡ qa ╨┐╤А╨╛ `Mismatch in destroy block pos` ╨╖╨░╨║╤А╤Л╤В╨╛: ╨┐╤А╨╛╨▒╨╜╨╕╨║ ╨▓ ╤И╨░╨│╨╡
  break ╤Б╨╗╨░╨╗ 26.3 action 2 (╤Н╤В╨╛ ABORT, ╨░ ╨╜╨╡ STOP), ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤Б╨╡╤А╨▓╨╡╤А ╨┐╨╕╤Б╨░╨╗
  ╤А╨░╤Б╤Е╨╛╨╢╨┤╨╡╨╜╨╕╨╡. ╨в╨╡╨┐╨╡╤А╤М ╨┐╨░╤А╨░ `(2, 0), (3, 3)` тАФ start ╨╕ ╨╜╨░╤Б╤В╨╛╤П╤Й╨╕╨╣ stop;
  ╨║╨╛╨┤╨╡╨║ 774 ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨╕╤В 3тЖТ2. ╨Я╨╡╤А╨╡╤Б╨╛╨▒╤А╨░╨╜╨╜╤Л╨╣ ╨┐╤А╨╛╨▒╨╜╨╕╨║ ╨╜╨░ ╨╢╨╕╨▓╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡
  (╨┐╨╛╤А╤В 25572): `horizon-break-ok`, ╨▓ ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░ ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡╤В
  `Mismatch in destroy block pos`, `decode_errors:0`. ╨Я╤А╨╛╤Ж╨╡╤Б╤Б ╤Б╨╡╤А╨▓╨╡╤А╨░ ╨╖╨░╨║╤А╤Л╤В
  ╨┐╨╛ PID, ╨┐╨╛╤А╤В ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╤С╨╜.

- ╨Я╤А╨╛╨│╨╛╨╜ 9. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`ed80c8a`) ╨╕ lane-qa (`b11ccb3`) ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨║╨╕
  `lane-net`, ╤Б╨╗╨╕╨▓╨░╤В╤М ╨╜╨╡╤З╨╡╨│╨╛; ╨║╨╛╨┤ ╨▓╨╡╤В╨║╨╕ ╤Б ╨┐╤А╨╛╤И╨╗╨╛╨│╨╛ ╨┐╤А╨╛╨│╨╛╨╜╨░ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╤Б╤П.
- ╨б╨▒╨╛╤А╨║╨░ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣: `cargo check -p horizon-client --lib -j 1` ╤Б
  `CARGO_PROFILE_DEV_DEBUG=0` тАФ ok (4╨╝21╤Б; 5 ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╣ ╨▓
  `game/touch.rs`/`window_handler.rs`, ╨╜╨╡ ╨╜╨░╤И╨╕). ╨С╨╡╨╖ `DEBUG=0` ╨┐╨╡╤А╨▓╤Л╨╣ ╨┐╤А╨╛╨│╨╛╨╜
  ╤Б╨╜╨╛╨▓╨░ ╤Г╨┐╨░╨╗ ╨╜╨░ `wgpu-core` (`STATUS_STACK_BUFFER_OVERRUN`, ╨░╨╗╨╗╨╛╨║╨░╤Ж╨╕╨╕) ╨┐╤А╨╕
  ~4,4 ╨У╨С ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ тАФ ╨╝╨░╤И╨╕╨╜╨╜╤Л╨╣ ╤Г╨┐╨╛╤А (╨╜╨╡╤В ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░), ╨╜╨╡ ╨║╨╛╨┤.
- ╨в╨╡╤Б╤В╤Л: `cargo test -p horizon-protocol --lib` тАФ 496 passed, 1 ignored;
  ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛ `... native::` тАФ 12/12 (╨╖╨░╨┐╨╕╤Б╤М play-╨┐╨╛╤В╨╛╨║╨░, serverbound,
  ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨▓ ╤Б╤В╨╡╨║╨░╤Е, ╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╤П action, handshake 774).
- **╨н╤В╨░╨┐╤Л 3 ╨╕ 5 ╨┐╨╡╤А╨╡╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨╜╨░ ╨╢╨╕╨▓╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡ 1.21.11.** ╨Я╨╛╤А╤В 25567 ╨╛╨┐╤П╤В╤М
  ╨╖╨░╨╜╤П╤В ╤З╤Г╨╢╨╕╨╝ ╤Б╨╛╨║╨╡╤В╨╛╨╝ (java pid 26344 ╨▒╨╡╨╖ ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П: bind ╨┐╨░╨┤╨░╨╡╤В
  `Address already in use`), 25569 ╨┤╨╡╤А╨╢╨╕╤В ╤З╤Г╨╢╨╛╨╣ java pid 7836, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤Б╨▓╨╛╨╣
  ╤Б╨╡╤А╨▓╨╡╤А (Java 21, `.local/1.21.11-net-25567`, offline, creative) ╨┐╨╛╨┤╨╜╤П╤В ╨╜╨░
  **25572** ╤В╨╛╨╣ ╨╢╨╡ ╨║╨╛╨╝╨░╨╜╨┤╨╛╨╣ classpath (39 jar + `versions/1.21.11`).
  - ╨Я╤А╨╛╨▒╨╜╨╕╨║ `native_774_join 127.0.0.1 25572 NetProbe 30`:
    `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
    acks:2 block_updates:7 steps:13 decode_errors:0`; ╨▓ ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░
    `horizon-item-ok`, `horizon-component-ok`, `horizon-click-ok`,
    `horizon-place-ok`, `horizon-break-ok`, ╤З╨░╤В `[Not Secure]`; ╨╜╨╕
    `Mismatch in destroy block pos`, ╨╜╨╕ `moved wrongly`, ╨╜╨╕ ╨╛╤И╨╕╨▒╨╛╨║ ╨┐╨░╨║╨╡╤В╨╛╨▓.
  - ╨Ю╨║╨╜╨╛ (`HORIZON_GAME_VERSION=1.21.11`,
    `--resources .local/horizon-client/1.21.11`, ╤Б╨▓╨╡╨╢╨╕╨╡
    `HORIZON_HOME`/`game-dir`/`XDG_*`): ╤А╨╡╤Б╤Г╤А╤Б╤Л 1.21.11 ╨╖╨░╨│╤А╤Г╨╢╨╡╨╜╤Л
    (`29671 block states, 1505 items, 65 biomes`), `NetWin` ╨▓╨╛╤И╤С╨╗
    (`screen playing`, 213 ╤З╨░╨╜╨║╨╛╨▓, `decode_errors:0`), keep-alive ╨┤╨╡╤А╨╢╨╕╤В╤Б╤П.
  - ╨н╤В╨░╨┐ 5 ╨▓ ╨╛╨║╨╜╨╡: `move forward 2` (+1.2 ╨▒╨╗╨╛╨║╨░, `MovePlayerPos`), `place`
    ╨║╨░╨╝╨╜╤П ╨╜╨░ ╨▓╨╕╨┤╨╕╨╝╤Г╤О ╨│╤А╨░╨╜╤М ╨╕ `break` (`UseItemOn`/`PlayerAction`, ╨▒╨╗╨╛╨║
    ╨╝╨╡╨╜╤П╨╗╤Б╤П), `give filled_map 3` (id 1.21.11 ╨╗╤С╨│ ╨▓ ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╤М: filled_map 3 +
    stone 16), `chat`, `/list` (┬лThere are 1 of a max of 5 players online:
    NetWin┬╗), `summon armor_stand` тЖТ `status.server.entities` ╨┤╨░╤С╤В
    `minecraft:armor_stand:1` ╨╕ `status.objects` (AddEntity+metadata),
    `kill` тЖТ ╨╖╨░╨┐╨╕╤Б╤М ╨╕╤Б╤З╨╡╨╖╨╗╨░.
  - ╨б╨╜╨╕╨╝╨╛╨║ `%TEMP%\opencode\net-run9\net-run9.png` (1280├Ч720): ╨╡╨╗╨╛╨▓╤Л╨╣ ╨╗╨╡╤Б,
    ╤В╤А╨░╨▓╨░, ╨┐╨╛╤Б╤В╨░╨▓╨╗╨╡╨╜╨╜╤Л╨╣ ╨║╨░╨╝╨╡╨╜╤М, ╤Е╨╛╤В╨▒╨░╤А (╨║╨░╨╝╨╡╨╜╤М 16, ╨║╨░╤А╤В╨░ 3), ╤Б╤В╤А╨╛╨║╨╕ ╤З╨░╤В╨░ тАФ
    ╨╝╨╕╤А ╨╕╨╖ ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ 1.21.11, ╨░ ╨╜╨╡ ╨╖╨░╨│╨╗╤Г╤И╨║╨░.
  - ╨Т ╨╗╨╛╨│╨╡ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╤В╨╛╨╗╤М╨║╨╛ ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╤Г╤О╤Й╨╕╨╡ ╨▓ 1.21.11 ╤В╨╡╨║╤Б╤В╤Г╤А╤Л
    `block/destroy_oit_stage_*` (╨╖╨╛╨╜╨░ main); `disconnected`/╨╛╤И╨╕╨▒╨╛╨║
    ╨┤╨╡╨║╨╛╨┤╨╕╤А╨╛╨▓╨░╨╜╨╕╤П ╨╜╨╡╤В.
  - ╨Я╤А╨╛╤Ж╨╡╤Б╤Б╤Л ╨╖╨░╨║╤А╤Л╤В╤Л ╨┐╨╛ PID (`taskkill /T /F`), ╨┐╨╛╤А╤В 25572 ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╤С╨╜;
    ╤З╤Г╨╢╨╕╨╡ java (`26344`, `7836`) ╨╕ ╤З╤Г╨╢╨╛╨╣ `horizon-client` (11588) ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨Ч╨░╨╝╨╡╤З╨░╨╜╨╕╨╡ ╨┤╨╗╤П main ╨▒╨╡╨╖ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╨╣: `uses_adapter()` ╨▓ `horizon-core`
  ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨╝╤С╤А╤В╨▓╤Л╨╝ (╤В╨╛╨╗╤М╨║╨╛ ╨╛╨┐╤А╨╡╨┤╨╡╨╗╨╡╨╜╨╕╨╡ ╨╕ ╤В╨╡╤Б╤В), native-╨┐╤Г╤В╤М ╨╡╤С ╨╜╨╡ ╨▓╤Л╨╖╤Л╨▓╨░╨╡╤В.

## ╨Я╤А╨╛╨│╤А╨╡╤Б╤Б qa

- ╨б╨╗╨╕╤П╨╜╨╕╤П master ╨╕ lane-net: ╨╛╨▒╨╡ ╨▓╨╡╤В╨║╨╕ ╨╜╨░ 75da121, ╨╛╨▒╤К╨╡╨┤╨╕╨╜╤П╤В╤М ╨╜╨╡╤З╨╡╨│╨╛.
- ╨б╨▒╨╛╤А╨║╨░ ╨▒╤Л╨╗╨░ ╤Б╨╗╨╛╨╝╨░╨╜╨░ ╨╝╨░╤И╨╕╨╜╨╜╨╛: `time-macros 0.2.32` ╨╜╨╡ ╨║╨╛╨╝╨┐╨╕╨╗╨╕╤А╤Г╨╡╤В╤Б╤П ╤Б rustc
  1.100 (E0223, `Self::Target` ╨▓ `Deref::deref` ╤Б╤В╨░╨╗ ╨┤╨▓╤Г╤Б╨╝╤Л╤Б╨╗╨╡╨╜╨╜╤Л╨╝).
  ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛: ╨▓╨╡╨╜╨┤╨╛╤А╨╜╤Л╨╣ ╨┐╨░╤В╤З `third_party/time-macros` (╨╛╨┤╨╜╨░ ╤Б╤В╤А╨╛╨║╨░: `-> &T`)
  ╨╕ ╨╖╨░╨┐╨╕╤Б╤М ╨▓ `[patch.crates-io]` ╨║╨╛╤А╨╜╨╡╨▓╨╛╨│╨╛ Cargo.toml тАФ ╨┐╨╛╨╝╨╛╨╢╨╡╤В ╨▓╤Б╨╡╨╝ ╨▓╨╡╤В╨║╨░╨╝.
- ╨Ю╨║╤А╤Г╨╢╨╡╨╜╨╕╨╡ ╨╝╨░╤И╨╕╨╜╤Л: MSVC link.exe ╨╜╨╡ ╨╜╨░╨╣╨┤╨╡╨╜ (╨┐╨░╨┐╨║╨░ VS 18 ╨┐╤Г╤Б╤В╨░), ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕
  ╨▓╨║╨╗╤О╤З╤С╨╜ `rustup override set stable-x86_64-pc-windows-gnu`. ╨б╤В╤А╨░╨╜╨╕╤З╨╜╤Л╨╣ ╤Д╨░╨╣╨╗
  ╨╝╨░╨╗: ╨┐╨╛╨╗╨╜╤Л╨╣ `cargo check --workspace` ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ (os error 1455).
  ╨б╨╛╨▒╨╕╤А╨░╤В╤М ╤Б `-j 2` ╨╕ ╤В╨╛╨╗╤М╨║╨╛ ╨╜╤Г╨╢╨╜╤Л╨╡ ╨║╤А╨╡╨╣╤В╤Л; ╨┐╨╛╨╗╨╜╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ workspace ╨╖╨░╨╜╤П╨╗╨░
  >2 ╤З ╨╕ ╨╜╨╡ ╨┤╨╛╨╢╨╕╨╗╨░ ╨┤╨╛ ╨║╨╛╨╜╤Ж╨░.
- ╨Т╤В╨╛╤А╨╛╨╣ ╨┐╤А╨╛╨│╨╛╨╜: ╤Б╨╗╨╕╤В╤Л master `1bccb83` (╨║╨╛╨┤╨╡╨║ 774 тАФ `v1_21_11/native.rs`,
  `connection.rs`, `net.rs`) ╨╕ lane-net `d545466` (╨┐╤А╨░╨▓╨║╨░ serverbound ╨╕ ╤В╨╡╤Б╤В╨░
  ╤Б╨╡╨║╤Ж╨╕╨╕). `cargo check -p horizon-client` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В; ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡ ╨▒╤Л╨╗╨╛.
- ╨в╤А╨╡╤В╨╕╨╣ ╨┐╤А╨╛╨│╨╛╨╜: ╤Б╨╗╨╕╤В master `ebeab0d` (╨▓╤Л╨▓╨╛╨┤ `model-states.json` ╨╕╨╖ ╤А╨╡╨╡╤Б╤В╤А╨░,
  ╨║╨░╤В╨░╨╗╨╛╨│ ╨╝╨╛╨┤╨╡╨╗╨╡╨╣, ╤Б╨▓╨╡╤В ╨╕╨╖ ╤Д╨░╨║╤В╨╛╨▓). ╨Я╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П ╨┐╤А╨╛╤Е╨╛╨┤╤П╤В
  `cargo check -p horizon-client`, `cargo check -p horizon-client-render`.
  ╨Ч╨░╨┐╤А╨╛╤И╨╡╨╜╨╜╤Л╨╣ main ╤В╨╡╤Б╤В
  `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  ╨┐╤А╨╛╨│╨╜╨░╨╜ ╨╕ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В, ╨║╨░╨║ ╨╕ `assets::tests::resources_of_another_data_version_are_rejected`.
- ╨в╨╡╤Б╤В╤Л 1.21.11, ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜╨╛ ╨▓ lane-qa:
  - `assets::tests::resources_of_another_data_version_are_rejected` тАФ ╨╝╨░╨╜╨╕╤Д╨╡╤Б╤В
    ╤Б `data_version` 4671 ╨╜╨╡ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В ╨╖╨░╨│╤А╤Г╨╖╤З╨╕╨║ ╨┐╤А╨╛╤Д╨╕╨╗╤П 26.3.
  - `registry_counts` тАФ ╨╜╨╡╨┐╤А╨╡╤А╤Л╨▓╨╜╤Л╨╡ protocol_id ╨╕ ╨╛╤В╨║╨░╨╖ ╨┐╤А╨╕ ╨┤╤Л╤А╨╡/╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╤Г╤О╤Й╨╡╨╝
    ╤А╨╡╨╡╤Б╤В╤А╨╡; `load_reports` тАФ ╤Б╤Г╨╝╨╝╨░ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╣ ╨╕ ╤Б╨▓╨╡╤А╨║╨░ ╤З╨╕╤Б╨╗╨░ ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓ ╤Б
    `registries.json`. ╨Ф╨░╨╜╨╜╤Л╨╡ ╤Б╨╕╨╜╤В╨╡╤В╨╕╤З╨╡╤Б╨║╨╕╨╡, `.local` ╨╜╨╡ ╨╜╤Г╨╢╨╡╨╜.
  - `cargo test -p horizon-protocol --lib`: 488 passed (╨▓╨║╨╗╤О╤З╨░╤П native.rs).
  - `cargo test -p horizon-core --lib`: 162 passed.
  - `worldgen::generator::tests` тАФ 20 passed ╨┐╤А╨╕ `--test-threads=1`; ╨┐╤А╨╕
    ╨┐╨░╤А╨░╨╗╨╗╨╡╨╗╤М╨╜╨╛╨╝ ╨╖╨░╨┐╤Г╤Б╨║╨╡ ╤З╨░╤Б╤В╤М ╤В╨╡╤Б╤В╨╛╨▓ ╨┐╨░╨┤╨░╨╗╨░ ╨╜╨╡ ╨┐╨╛ ╨╗╨╛╨│╨╕╨║╨╡, ╨░ ╨┐╨╛ ╨╜╨╡╤Е╨▓╨░╤В╨║╨╡
    ╨┐╨░╨╝╤П╤В╨╕ (`memory allocation ... failed`, STATUS_STACK_BUFFER_OVERRUN).
- ╨а╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╤Н╤В╨░╨┐ 6) ╨┐╤А╨╛╨╣╨┤╨╡╨╜╨░ ╨▓╨╢╨╕╨▓╤Г╤О ╨╜╨░ ╨┐╨╛╤А╤В╤Г 25568:
  `.local/vanilla-26.3-qa` (╤Б╨▓╨╛╨╣ `server.properties`, junction ╨╜╨░ libraries ╨╕
  versions, Java 25), ╨║╨╗╨╕╨╡╨╜╤В ╨▓╨╛╤И╤С╨╗ ╨║╨░╨║ HorizonQA, 9 ╤З╨░╨╜╨║╨╛╨▓, 36 ╨╝╨╛╨▒╨╛╨▓, ╤Б╤В╨░╤В╤Г╤Б
  `playing`; PNG 1280x720 ╨┐╨╛╨║╨░╨╖╤Л╨▓╨░╨╡╤В ╨╗╨╡╤Б, ╤В╤А╨░╨▓╤Г ╨╕ ╨┤╤Г╨▒╤Л. ╨б╨╡╤А╨▓╨╡╤А ╨╕ ╨║╨╗╨╕╨╡╨╜╤В
  ╨┐╨╛╨┤╨╜╤П╤В╤Л ╤З╨╡╤А╨╡╨╖ `Win32_Process Create`, ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╜╤П╤В╨╕╤П ╨║╨░╨┤╤А╨░ ╨║╨╗╨╕╨╡╨╜╤В ╨╖╨░╨║╤А╤Л╤В
  ╨║╨╛╨╝╨░╨╜╨┤╨╛╨╣ `quit`, ╤Б╨╡╤А╨▓╨╡╤А тАФ `taskkill /PID ... /T /F`.
  ╨Ъ╨╗╨╕╨╡╨╜╤В ╨╖╨░╨┐╤Г╤Б╨║╨░╨╗╤Б╤П debug-╤Б╨▒╨╛╤А╨║╨╛╨╣ ╨╕╨╖ ╨╛╨▒╤Й╨╡╨╣ ╨▒╨░╨╖╤Л (`1.21.11/target/debug`,
  ╨║╨╛╨╝╨╝╨╕╤В ╨┤╨╛ ╨▓╨╡╨╜╨┤╨╛╤А╨╜╨╛╨│╨╛ ╨┐╨░╤В╤З╨░): ╤Б╨▓╨╛╤П ╤Б╨▒╨╛╤А╨║╨░ `naga` ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕ ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛
  ╨┐╨░╨╝╤П╤В╨╕, ╨┐╨╛╨║╨░ ╨╜╨░ ╨╝╨░╤И╨╕╨╜╨╡ ╨╛╨┤╨╜╨╛╨▓╤А╨╡╨╝╨╡╨╜╨╜╨╛ ╨║╨╛╨╝╨┐╨╕╨╗╨╕╤А╤Г╤О╤В ╨┤╤А╤Г╨│╨╕╨╡ ╨▓╨╡╤В╨║╨╕.
- ╨г╨┐╨╛╤А: `cargo build -p horizon-client` (dev ╨╕ fast) ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓
  `rustc-LLVM ERROR: out of memory` тАФ ╨╜╨░ `naga`, ╨░ ╨┐╨╛╤Б╨╗╨╡ ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╨╡╨╜╨╕╤П ╨┐╨░╨╝╤П╤В╨╕
  ╨╜╨░ `horizon-world`; ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ ~4,7 ╨У╨С ╨┐╤А╨╕ 31,7 ╨У╨С ╨▒╨╡╨╖ ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛
  ╤Д╨░╨╣╨╗╨░. ╨Ю╨▒╤Е╨╛╨┤ ╨┤╨╗╤П ╨┐╤А╨╛╨│╨╛╨╜╨░: ╨│╨╛╤В╨╛╨▓╨░╤П ╤Б╨▒╨╛╤А╨║╨░ ╨╛╨▒╤Й╨╡╨╣ ╨▒╨░╨╖╤Л; ╨┐╨╛╤Б╨╗╨╡ ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╨╡╨╜╨╕╤П
  ╨┐╨░╨╝╤П╤В╨╕ ╨┐╨╛╨▓╤В╨╛╤А╨╕╤В╤М ╤Б╨▓╨╛╤О ╤Б╨▒╨╛╤А╨║╤Г. `CARGO_PROFILE_TEST_DEBUG=0` ╨┐╨╛╨╖╨▓╨╛╨╗╤П╨╡╤В
  ╤Б╨╗╨╕╨╜╨║╨╛╨▓╨░╤В╤М ╤В╨╡╤Б╤В╨╛╨▓╤Л╨╣ ╨▒╨╕╨╜╨░╤А╨╜╨╕╨║ `horizon-client-render` (╤В╨░╨║ ╨╕ ╨┐╤А╨╛╨│╨╜╨░╨╜ ╤В╨╡╤Б╤В
  ╨║╨░╤В╨░╨╗╨╛╨│╨░ ╨╝╨╛╨┤╨╡╨╗╨╡╨╣).
- ╨а╨╡╨▓╤М╤О ╨║╨╛╨╝╨╝╨╕╤В╨░ `5234547` (native 774):
  - `connection::tests::native_774_spans_login_configuration_and_play` тАФ
    ╨╜╨╛╨▓╤Л╨╣ ╤Б╨║╨▓╨╛╨╖╨╜╨╛╨╣ ╤В╨╡╤Б╤В `Connection::native_774`: handshake 774, login
    `finished` ╤Б ╨┤╨╛╨┐╨╕╤Б╨░╨╜╨╜╤Л╨╝ id ╤Б╨╡╤Б╤Б╨╕╨╕, `login_acknowledged` ╨╕
    `finish_configuration` ╨▓ 774-id, ╨▓╤Б╤В╨░╨▓╨║╨░ world clocks ╨┐╨╡╤А╨╡╨┤ ╤Д╨╕╨╜╨░╨╗╤М╨╜╤Л╨╝
    ╨┐╨░╨║╨╡╤В╨╛╨╝ ╨║╨╛╨╜╤Д╨╕╨│╤Г╤А╨░╤Ж╨╕╨╕, keep-alive ╨▓ ╨╛╨▒╨╡ ╤Б╤В╨╛╤А╨╛╨╜╤Л (pinned 28 тЖФ 774 27,
    774 43 тЖТ pinned 45). ╨Я╤А╨╛╤Е╨╛╨┤╨╕╤В; ╨┐╨╛╨╗╨╜╤Л╨╣ `horizon-protocol --lib` тАФ
    488 passed.
  - `Native774` ╤Г╨╢╨╡ ╨│╨╛╨▓╨╛╤А╨╕╤В ╨╜╨░ ╨┐╤А╨╛╨▓╨╛╨┤╨╡ 774, ╨╜╨╛ id ╨┐╨░╨║╨╡╤В╨╛╨▓ ╨▓╤Б╤С ╨╡╤Й╤С
    ╨┐╨╡╤А╨╡╨▓╨╛╨┤╤П╤В╤Б╤П ╤З╨╡╤А╨╡╨╖ ╤В╨░╨▒╨╗╨╕╤Ж╤Л `ServerVersion` (`VERSION.clientbound_id` /
    `serverbound_id`) ╨▓ pinned-id: ╤Н╤В╨╛ ╨┐╨╡╤А╨╡╤Е╨╛╨┤╨╜╨╛╨╡ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡, ╨┐╨╛╨║╨░ ╤Н╤В╨░╨┐ 2
    ╨╜╨╡ ╨╖╨░╨╝╨╡╨╜╨╕╤В ╤В╨░╨▒╨╗╨╕╤Ж╤Л ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨╜╨░ 1.21.11. ╨Ф╨╗╤П ╤Н╤В╨░╨┐╨░ 3 ╤Н╤В╨╛ ╨┤╨╛╤Б╤В╨░╤В╨╛╤З╨╜╨╛, ╨┤╨╗╤П
    ┬л╨╜╨░╤В╨╕╨▓╨╜╨╛╤Б╤В╨╕┬╗ ╨▒╨╡╨╖ pinned-╤В╨░╨▒╨╗╨╕╤Ж тАФ ╨╜╨╡╤В.
  - `net.rs::ping` (╤Б╨┐╨╕╤Б╨╛╨║ ╤Б╨╡╤А╨▓╨╡╤А╨╛╨▓) ╨▓╤Б╨╡╨│╨┤╨░ ╨╛╤В╨┐╤А╨░╨▓╨╗╤П╨╡╤В
    `PROTOCOL_VERSION` 777, ╨┤╨░╨╢╨╡ ╨║╨╛╨│╨┤╨░ ╨▓╤Л╨▒╤А╨░╨╜ ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11. Vanilla
    ╨╛╤В╨▓╨╡╤З╨░╨╡╤В ╨╜╨░ status ╨╜╨╡╨╖╨░╨▓╨╕╤Б╨╕╨╝╨╛ ╨╛╤В ╨╖╨░╤П╨▓╨╗╨╡╨╜╨╜╨╛╨│╨╛ ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗╨░, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨▓╤Е╨╛╨┤
    ╨╜╨╡ ╨╗╨╛╨╝╨░╨╡╤В╤Б╤П, ╨╜╨╛ ╨┐╨╛ ╨┐╨╗╨░╨╜╤Г ╨┐╨╕╨╜╨│ ╨┐╤А╨╛╤Д╨╕╨╗╤П ╨┤╨╛╨╗╨╢╨╡╨╜ ╨╛╨▒╤К╤П╨▓╨╗╤П╤В╤М 774. ╨Ч╨░╨╝╨╡╤В╨║╨░
    ╨┤╨╗╤П lane-net: `ping` ╨╝╨╛╨╢╨╡╤В ╨▓╨╖╤П╤В╤М `GameProfile::selected().wire_protocol(None)`.
- ╨Ф╨░╨╗╤М╤И╨╡: ╨┤╨╛╨╢╨░╤В╤М ╤Б╨▓╨╛╤О ╤Б╨▒╨╛╤А╨║╤Г ╨║╨╗╨╕╨╡╨╜╤В╨░, ╨┐╨╛╨╗╨╜╤Л╨╣ ╨┐╤А╨╛╨│╨╛╨╜ `horizon-world` ╤Б
  `--test-threads=1`, ╨╖╨░╤В╨╡╨╝ ╤А╨╡╨▓╤М╤О ╤Н╤В╨░╨┐╨╛╨▓ 1тАУ5 ╨┐╨╛ ╨╝╨╡╤А╨╡ ╨┐╨╛╤П╨▓╨╗╨╡╨╜╨╕╤П ╨║╨╛╨╝╨╝╨╕╤В╨╛╨▓.
- ╨з╨╡╤В╨▓╤С╤А╤В╤Л╨╣ ╨┐╤А╨╛╨│╨╛╨╜: master ╨▒╤Л╨╗ ╤Г╨╢╨╡ ╨▓╨╗╨╕╤В (master ╤Б╨╛╨┤╨╡╤А╨╢╨╕╤В merge lane-qa),
  ╤Б╨╗╨╕╤В lane-net `116eeb7` (┬лRead 1.21.11 nativelyтАж┬╗) тАФ ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В.
  `cargo check -p horizon-protocol --lib` ╨╕ `cargo test -p horizon-protocol
  --lib` ╨┐╤А╨╛╤Е╨╛╨┤╤П╤В: 490 passed, 1 ignored (╨▒╤Л╨╗╨╛ 488; +2 ╨╜╨╛╨▓╤Л╤Е ╤В╨╡╤Б╤В╨░
  lane-net). `recorded_play_packets_decode_as_the_pinned_client_reads_them`
  ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В ╨╜╨░ ╨╖╨░╨┐╨╕╤Б╨╕ `.local/1.21.11-capture-5m/play.jsonl` (>1000
  clientbound-╨┐╨░╨║╨╡╤В╨╛╨▓ play ╨┤╨╡╨║╨╛╨┤╨╕╤А╤Г╤О╤В╤Б╤П pinned-╨║╨╗╨╕╨╡╨╜╤В╨╛╨╝ ╤З╨╡╤А╨╡╨╖ `Native`).
- ╨а╨╡╨▓╤М╤О `116eeb7` (native `Native`/`NativeWrite`):
  - ╨Ш╨┤╨╡╤П ╨▓╨╡╤А╨╜╨░╤П: ╨┐╤А╨╕ ╤З╤В╨╡╨╜╨╕╨╕ 1.21.11 ╨║╨╛╨╜╤В╨╡╨╜╤В╨╜╤Л╨╡ ╤В╨░╨▒╨╗╨╕╤Ж╤Л (items, blocks, sound,
    entity_type, attribute) ╨╕╨┤╤Г╤В ╨▒╨╡╨╖ ╨┐╨╡╤А╨╡╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╨╕ (`Way::Native` тЖТ identity),
    ╨░ enum-╤А╨╡╨╡╤Б╤В╤А╤Л ╨║╨╛╨┤╨╡╨║╨╛╨▓ (component, particle, slot_display, serializer,
    argument parser) тАФ ╨▓ pinned ╤З╨╡╤А╨╡╨╖ `apply_up`. ╨н╤В╨╛ ╤В╤А╨╡╨▒╤Г╨╡╤В, ╤З╤В╨╛╨▒╤Л ╤В╨░╨▒╨╗╨╕╤Ж╤Л
    ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨▒╤Л╨╗╨╕ ╤Г╨╢╨╡ 1.21.11 (╤Н╤В╨░╨┐ 2 main); ╨┤╨╛ ╤Н╤В╨╛╨│╨╛ ╨║╨╛╨╜╤В╨╡╨╜╤В╨╜╤Л╨╡ id ╨▒╤Г╨┤╤Г╤В
    ╨╜╨╡╨▓╨╡╤А╨╜╤Л.
  - **╨Э╨░╨╣╨┤╨╡╨╜╨╛: ╨╛╨▒╤А╨░╤В╨╜╨╛╨╡ ╨╜╨░╨┐╤А╨░╨▓╨╗╨╡╨╜╨╕╨╡ (serverbound) ╨╜╨╡ ╨┐╨╡╤А╨╡╨╜╤Г╨╝╨╡╤А╨╛╨▓╤Л╨▓╨░╨╡╤В
    ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨▓ ╤Б╤В╨╡╨║╨░╤Е ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓.** `Native774::serverbound`
    (`crates/horizon-protocol/src/v1_21_11/native.rs:261`) ╨╝╨╡╨╜╤П╨╡╤В ╤В╨╛╨╗╤М╨║╨╛ id
    ╨┐╨░╨║╨╡╤В╨░ ╨╕ ╤А╨░╤Б╨║╨╗╨░╨┤╨║╤Г ╨╛╤В╨┤╨╡╨╗╤М╨╜╤Л╤Е ╨┐╨░╨║╨╡╤В╨╛╨▓, ╨░ payload ╨║╨╗╨╕╨╡╨╜╤В ╨║╨╛╨┤╨╕╤А╤Г╨╡╤В ╤Б╨░╨╝
    (`net.rs` `NetWriter::send`, ╤Б╤В╤А╨╛╨║╨░ ~402, `packet.encode()`) ╨▒╨╡╨╖ guard'╨░.
    ╨Р╨┤╨░╨┐╤В╨╡╤А ╨╖╨░╨║╤А╤Л╨▓╨░╨╡╤В ╤А╨╛╨▓╨╜╨╛ ╤Н╤В╨╛╤В ╤Б╨╗╤Г╤З╨░╨╣ ╨║╨╛╨╜╨║╤А╨╡╤В╨╜╤Л╨╝╨╕ ╨▓╨╡╤В╨║╨░╨╝╨╕: `SET_CREATIVE_MODE_SLOT
    | CONTAINER_CLICK` ╨┤╨╡╨║╨╛╨┤╨╕╤А╤Г╤О╤В╤Б╤П ╨╕ ╨┐╨╡╤А╨╡╨║╨╛╨┤╨╕╤А╤Г╤О╤В╤Б╤П ╨┐╨╛╨┤ `ids::renumbering(ids,
    Way::Down)` (`adapter/translate.rs:547-554`); ╨▓ ╨╜╨░╤В╨╕╨▓╨╜╨╛╨╝ `serverbound`
    ╤В╨░╨║╨╕╤Е ╨▓╨╡╤В╨╛╨║ ╨╜╨╡╤В. ╨Ч╨╜╨░╤З╨╕╤В ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨▓ ╤Б╤В╨╡╨║╨░╤Е (╨░ ╨▒╨╡╨╖ ╤Н╤В╨░╨┐╨░ 2 ╨╕ id ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓)
    ╤Г╤Е╨╛╨┤╤П╤В ╨╜╨░ 1.21.11-╤Б╨╡╤А╨▓╨╡╤А pinned-╨╜╨╛╨╝╨╡╤А╨░╨╝╨╕. ╨Ч╨░╨╝╨╡╤В╨║╨░ ╨┤╨╗╤П lane-net: ╨┤╨╛╨▒╨░╨▓╨╕╤В╤М ╨▓
    `Native774::serverbound` ╤В╨╡ ╨╢╨╡ ╨┤╨▓╨╡ ╨▓╨╡╤В╨║╨╕, ╨┤╨╡╨║╨╛╨┤╨╕╤А╤Г╤П pinned ╨╕ ╨║╨╛╨┤╨╕╤А╤Г╤П ╨┐╨╛╨┤
    `native_write()` (`Way::NativeWrite`), тАФ ╤Н╤В╨╛ `.down()` ╨┤╨╗╤П enum-╤А╨╡╨╡╤Б╤В╤А╨╛╨▓ ╨╕
    identity ╨┤╨╗╤П ╨║╨╛╨╜╤В╨╡╨╜╤В╨░, ╤З╤В╨╛ ╨┤╨╗╤П ╨╜╨░╤В╨╕╨▓╨╜╨╛╨│╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П ╨╕ ╨╜╤Г╨╢╨╜╨╛. ╨Ю╤Б╤В╨░╨╗╤М╨╜╤Л╨╡
    serverbound-╨┐╨░╨║╨╡╤В╤Л ╨╜╨╡╤Б╤Г╤В ╨╗╨╕╨▒╨╛ ╤З╨╕╤Б╤В╤Л╨╡ ╨┐╨╛╨╖╨╕╤Ж╨╕╨╕/╨┤╨╡╨╣╤Б╤В╨▓╨╕╤П, ╨╗╨╕╨▒╨╛ id ╨┐╨░╨║╨╡╤В╨░, ╨╕
    ╨▒╨░╨╣╤В-╨▓-╨▒╨░╨╣╤В ╨┐╤А╨╛╤Е╨╛╨┤╤П╤В, ╨║╨░╨║ ╨▓ ╨░╨┤╨░╨┐╤В╨╡╤А╨╡.
  - `recorded_play_packets_...` ╤З╨╕╤В╨░╨╡╤В 26 ╨Ь╨С ╨╕╨╖ `.local` ╨╕ ╨▒╨╡╨╖ ╤Д╨░╨╣╨╗╨░ ╨╝╨╛╨╗╤З╨░
    ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В╤Б╤П (`return`), ╤В.╨╡. ╤Н╤В╨╛ dev-╨┐╤А╨╛╨▓╨╡╤А╨║╨░, ╨░ ╨╜╨╡ ╤В╨╡╤Б╤В ╤Б ╤Б╨╕╨│╨╜╨░╨╗╨╛╨╝ ╨▒╨╡╨╖
    ╨┤╨░╨╜╨╜╤Л╤Е; ╨┤╨╗╤П CI ╤В╨░╨║╨╛╨╣ ╤Д╨░╨╣╨╗ ╨╜╨╡╨┤╨╛╤Б╤В╤Г╨┐╨╡╨╜. ╨Э╨╡ ╨▒╨╗╨╛╨║╨╡╤А (╤Д╨░╨╣╨╗ ╨╡╤Б╤В╤М ╨╗╨╛╨║╨░╨╗╤М╨╜╨╛),
    ╨╜╨╛ ╨┐╨╛ ╨┐╤А╨░╨▓╨╕╨╗╨░╨╝ ┬л╤В╨╡╤Б╤В╨╛╨▓ ╤Б ╤Б╨╕╨│╨╜╨░╨╗╨╛╨╝┬╗ ╤Н╤В╨╛ ╨▒╨╗╨╕╨╢╨╡ ╨║ harness.
  - `clientbound` ╤Б╤В╨░╨▓╨╕╤В `Way::Native` ╤З╨╡╤А╨╡╨╖ `Guard::keep()`, ╤В.╨╡. ╨┐╨╛╤В╨╛╨║╨╛╨▓╤Л╨╣
    thread-local ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨▓╤Л╤Б╤В╨░╨▓╨╗╨╡╨╜╨╜╤Л╨╝ ╨╜╨░╤Б╨╛╨▓╤Б╨╡╨╝. ╨Ф╨╗╤П ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛╨│╨╛ ╤Б╨╡╤В╨╡╨▓╨╛╨│╨╛
    ╨┐╨╛╤В╨╛╨║╨░ ╤Н╤В╨╛ ╨╕ ╨╜╤Г╨╢╨╜╨╛, ╨╜╨╛ ╨╡╤Б╨╗╨╕ ╤В╨╛╤В ╨╢╨╡ ╨┐╨╛╤В╨╛╨║ ╨┐╨╛╤В╨╛╨╝ ╨╛╤В╨║╤А╨╛╨╡╤В ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╨╡ 26.3
    (╨┐╨╡╤А╨╡╨┐╨╛╨┤╨║╨╗╤О╤З╨╡╨╜╨╕╨╡ ╨╕╨╖ ╨╛╨║╨╜╨░), `ACTIVE` ╨╛╤Б╤В╨░╨╜╨╡╤В╤Б╤П `Native` ╨╕ 26.3-╨┐╨░╨║╨╡╤В╤Л
    ╨┐╤А╨╛╤З╤В╤Г╤В╤Б╤П ╤Б ╤З╤Г╨╢╨╕╨╝╨╕ enum-╤А╨╡╨╡╤Б╤В╤А╨░╨╝╨╕. ╨а╨╕╤Б╨║ ╨╜╨╡╨▓╨╡╨╗╨╕╨║ (╤Г play ╤Б╨▓╨╛╨╣ ╨┐╨╛╤В╨╛╨║), ╨╜╨╛
    ╤Б╤В╨╛╨╕╤В ╤Б╨▒╤А╨░╤Б╤Л╨▓╨░╤В╤М ╨║╨╛╨╜╤В╨╡╨║╤Б╤В ╨▓ `Connection::native_774`-╤Н╨║╨▓╨╕╨▓╨░╨╗╨╡╨╜╤В╨╡ ┬л╨▓╤Л╨║╨╗┬╗
    ╨╕╨╗╨╕ ╨┐╤А╨╕ ╤Б╤В╨░╤А╤В╨╡ ╨╜╨╛╨▓╨╛╨│╨╛ ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╤П тАФ ╨╖╨░╨╝╨╡╤В╨║╨░ lane-net.
- ╨в╨╡╤Б╤В╤Л ╨║╨╛╨┤╨╡╨║╨╛╨▓ 774, ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜╨╛ ╨▓ lane-qa (`v1_21_11/native.rs`):
  - `a_player_action_loses_the_destroy_direction_of_26_3` тАФ 26.3 action 0тЖТ0,
    2тЖТ1, 5тЖТ4, ╨░ 1 ╨╕ 8 ╨╜╨╡ ╨╛╤В╨┐╤А╨░╨▓╨╗╤П╤О╤В╤Б╤П ╨▓╨╛╨▓╤Б╨╡; ╤Е╨▓╨╛╤Б╤В payload ╤Б╨╛╤Е╤А╨░╨╜╤П╨╡╤В╤Б╤П.
  - `a_teleport_acknowledgement_drops_the_position_26_3_echoes` тАФ ╨╜╨░╤В╨╕╨▓╨╜╤Л╨╣
    `accept_teleportation` ╨╜╨╡╤Б╤С╤В ╤В╨╛╨╗╤М╨║╨╛ id ╤В╨╡╨╗╨╡╨┐╨╛╤А╤В╨░.
  - `the_intention_states_774_and_moves_both_directions_on` тАФ handshake
    ╨┐╨╕╤И╨╡╤В 774, ╤В╨╛╤В ╨╢╨╡ ╤Е╨╛╤Б╤В/╨┐╨╛╤А╤В/intent, ╨╕ ╨╛╨▒╨░ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П ╤Г╤Е╨╛╨┤╤П╤В ╨▓ Login.
  ╨Т╤Б╨╡ 10 ╤В╨╡╤Б╤В╨╛╨▓ `v1_21_11::native` ╨┐╤А╨╛╤Е╨╛╨┤╤П╤В.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣ ╨▓ ╤Н╤В╨╛╨╝ ╨┐╤А╨╛╨│╨╛╨╜╨╡:
  - `cargo test -p horizon-protocol --lib` тАФ 490 passed, 1 ignored.
  - `cargo test -p horizon-core --lib` тАФ 162 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` тАФ ╤Б╨╜╨╛╨▓╨░
    `memory allocation ... failed`/STATUS_STACK_BUFFER_OVERRUN ╨╜╨░ ╤Б╨▒╨╛╤А╨║╨╡
    lib test: ╨▓ ╤Н╤В╨╛ ╨▓╤А╨╡╨╝╤П ╨╜╨░ ╨╝╨░╤И╨╕╨╜╨╡ ╤И╨╗╨╕ ╤З╤Г╨╢╨╕╨╡ `rustc` (~2,4 ╨У╨С) ╨╕ ╨┐╤П╤В╤М
    `opencode`; ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ ╨▒╤Л╨╗╨╛ ~2,8 ╨У╨С. ╨Э╨╡ ╨║╨╛╨┤.
  - `cargo check -p horizon-client-render --lib --tests` тАФ ╤В╨╛ ╨╢╨╡ (OOM ╨╜╨░
    ╤Б╨░╨╝╨╛╨╣ `horizon-client-render`), `cargo check -p horizon-client` ╨┤╨╛╤Е╨╛╨┤╨╕╤В
    ╨┤╨╛ `horizon-client-lib` ╨╕ ╨┐╨░╨┤╨░╨╡╤В ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ ╤В╨░╨╝. ╨Ъ╨╛╨┤ ╨┤╨╛ ╤Н╤В╨╛╨│╨╛ ╨╝╨╡╤Б╤В╨░
    (╨▓╨║╨╗╤О╤З╨░╤П `horizon-client-render`, `horizon-protocol`, `horizon-world`)
    ╨║╨╛╨╝╨┐╨╕╨╗╨╕╤А╤Г╨╡╤В╤Б╤П.
- ╨а╨╡╨▓╤М╤О `309e2f2` (main, ╨╝╨╛╨┤╨╡╨╗╨╕ ╨╕╨╖ ╤А╨╡╨╡╤Б╤В╤А╨░):
  - `models/catalog.rs::derive_model_states` ╤Б╤В╤А╨╛╨╕╤В ╤Б╤Е╨╡╨╝╤Г ╨╕╨╖ ╤Б╨╛╨▒╤А╨░╨╜╨╜╤Л╤Е
    ╨┤╨╛╨╝╨╡╨╜╨╛╨▓: ╨┐╨╛╨┤╤А╤П╨┤ ╨╕╨┤╤Г╤Й╨╕╨╡ ╤З╨╕╤Б╨╗╨░ тЖТ `integer [min,max]`, ╨╕╨╜╨░╤З╨╡ ╤Б╨╛╤А╤В╨╕╤А╨╛╨▓╨░╨╜╨╜╤Л╨╡
    `named`; ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П тАФ ╨▓ ╨┐╨╛╤А╤П╨┤╨║╨╡ ╤А╨╡╨╡╤Б╤В╤А╨░. ╨в╨╡╤Б╤В ╨╜╨░ ╤Б╨╕╨╜╤В╨╡╤В╨╕╨║╨╡ ╨┐╤А╨╛╨▓╨╡╤А╤П╨╡╤В
    integer/named/╨┐╤Г╤Б╤В╨╛╨╡.
  - `light.rs` ╨┐╤А╨╕ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 ╨▒╨╡╨╖ `occlusion.nbt` ╨▒╨╡╤А╤С╤В `LightTables::new`
    (╨┐╨╛╨╗╨╜╤Л╨╡ ╨│╤А╨░╨╜╨╕), ╨▒╨╡╨╖ ╨┐╨░╨╜╨╕╨║╨╕; ╨┤╨╗╤П 26.3 ╤Д╨░╨╣╨╗ ╨╡╤Б╤В╤М тАФ ╨┐╤Г╤В╤М ╨╜╨╡ ╨╝╨╡╨╜╤П╨╡╤В╤Б╤П.
  - `models.rs` ╤В╨╡╨┐╨╡╤А╤М ╨▓╤Б╨╡╨│╨┤╨░ ╨╕╨┤╤С╤В ╤З╨╡╤А╨╡╨╖ `load_model_states`: ╨┤╨╗╤П 26.3
    `model-states.json` ╨╡╤Б╤В╤М, ╨┐╨╛╨▓╨╡╨┤╨╡╨╜╨╕╨╡ ╨┐╤А╨╡╨╢╨╜╨╡╨╡.
- ╨Ф╨░╨╗╤М╤И╨╡: ╨║╨░╨║ ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╨╕╤В╤Б╤П ╨┐╨░╨╝╤П╤В╤М тАФ `horizon-client-render`/`horizon-world`
  lib tests ╨╕ ╤Б╨▓╨╛╤П ╤Б╨▒╨╛╤А╨║╨░ ╨║╨╗╨╕╨╡╨╜╤В╨░; ╨╖╨░╤В╨╡╨╝ ╨╢╨╕╨▓╨╛╨╣ ╨▓╤Е╨╛╨┤ ╨╜╨░ 26.3 (╨┐╨╛╤А╤В 25568).
  ╨С╨╗╨╛╨║╨╡╤А ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╝╨░╤И╨╕╨╜╨╜╤Л╨╣ (╨╜╨╡╤В ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░ + ╤З╤Г╨╢╨╕╨╡ ╤Б╨▒╨╛╤А╨║╨╕), ╨╜╨╡ ╨║╨╛╨┤.
- `cargo fmt -p horizon-protocol -- --check` ╨║╤А╨░╤Б╨╜╤Л╨╣ ╨╡╤Й╤С ╨┤╨╛ ╨╜╨░╤Б: ╨╜╨░ master 29
  ╤А╨░╤Б╤Е╨╛╨╢╨┤╨╡╨╜╨╕╨╣, ╨╜╨░ lane-qa 31 (╨╝╨╛╨╕ ╨┤╨▓╨░ ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜╨╜╤Л╤Е ╨║╤Г╤Б╨║╨░ ╨▓ ╤В╨╡╤Б╤В╨░╤Е ╤П ╨▓╤Л╤А╨╛╨▓╨╜╤П╨╗
  ╤А╤Г╨║╨░╨╝╨╕). ╨н╤В╨╛ ╤Д╨░╨╣╨╗╤Л 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`, ╨┐╤А╨╕╨╝╨╡╤А╤Л,
  `adapter.rs`) ╨╛╤В ╨┐╤А╨╛╤И╨╗╤Л╤Е ╨┐╤А╨╛╨│╨╛╨╜╨╛╨▓. ╨Ь╨░╤Б╤Б╨╛╨▓╤Л╨╣ `cargo fmt` ╤Б╨╡╨╣╤З╨░╤Б ╨┤╨░╤Б╤В
  ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╤Л ╤Б master/lane-net, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨╛╤Б╤В╨░╨▓╨╗╤П╤О ╤Д╨╕╨╜╨░╨╗╤М╨╜╤Л╨╣ fmt-╨┐╤А╨╛╨│╨╛╨╜ ╨╜╨░
  ╨╝╨╛╨╝╨╡╨╜╤В, ╨║╨╛╨│╨┤╨░ ╨▓╤Б╨╡ ╤Н╤В╨░╨┐╤Л ╤Б╨╛╨╣╨┤╤Г╤В╤Б╤П ╨▓ master.
- ╨Ц╨╕╨▓╨░╤П ╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╤Н╤В╨░╨┐ 6) тАФ ╨┐╤А╨╛╨╣╨┤╨╡╨╜╨░ ╤Б╨╜╨╛╨▓╨░ ╨▓ ╤Н╤В╨╛╨╝ ╨┐╤А╨╛╨│╨╛╨╜╨╡, ╨┐╨╛╤А╤В 25568:
  - ╨б╨╡╤А╨▓╨╡╤А 26.3 ╨┐╨╛╨┤╨╜╤П╤В ╨╕╨╖ `.local/vanilla-26.3-qa` (Java 25) ╤З╨╡╤А╨╡╨╖
    `Win32_Process Create`: `-cp` ╨╕╨╖ 39 jar `libraries/` +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`
    (`java -jar` ╨╜╨╡ ╨│╨╛╨┤╨╕╤В╤Б╤П: ╤Н╤В╨╛ ╨╜╨╡ bundler, ╨▒╨╡╨╖ classpath ╨┐╨░╨┤╨░╨╡╤В ╨╜╨░
    `joptsimple`). `Done (0.330s)`, `*:25568`.
  - ╨Ъ╨╗╨╕╨╡╨╜╤В тАФ debug-╤Б╨▒╨╛╤А╨║╨░ lane-net `1.21.11-net/target/debug/horizon-client.exe`
    (╤Б╨▓╨╛╤П ╤Б╨▒╨╛╤А╨║╨░ ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕ ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕ ╨╜╨╡ ╨╗╨╕╨╜╨║╤Г╨╡╤В╤Б╤П, ╤Б╨╝. ╨╜╨╕╨╢╨╡), ╤Б╨▓╨╡╨╢╨╕╨╡
    `HORIZON_HOME`/`game-dir`/`player-dir` ╨▓ `%TEMP%\opencode\qa26`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --world-frames 240 --render-distance 6`.
  - ╨Ш╤В╨╛╨│: ╤Б╨╡╤А╨▓╨╡╤А `HorizonQA logged in тАж joined the game`; smoke-report
    `chunks 213, meshed_sections 3772, frames 241, player (-16.5,66,7.5),
    error null`; ╤А╨╡╤Б╤Г╤А╤Б╤Л `35723 block states, 1658 items, 67 biomes` тАФ ╤Н╤В╨╛
    26.3 (╨┐╨╕╨╜ ╤Ж╨╡╨╗). ╨б╨╡╤А╨▓╨╡╤А ╨╖╨░╨║╤А╤Л╤В ╨┐╨╛ PID, ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П ╨╜╨░ 25568 ╨╜╨╡ ╨╛╤Б╤В╨░╨╗╨╛╤Б╤М;
    ╤З╤Г╨╢╨╕╨╡ `horizon-client`/`java` ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
  - ╨Ю╨│╨╛╨▓╨╛╤А╨║╨░: ╨┐╤А╨╛╤Д╨╕╨╗╤М 26.3 ╨╝╨╛╨╕╨╝ ╤Б╨╗╨╕╤П╨╜╨╕╨╡╨╝ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╤Б╤П (╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜╤Л ╤В╨╛╨╗╤М╨║╨╛ ╤В╨╡╤Б╤В╤Л
    774 ╨╕ ╨╖╨░╨╝╨╡╤В╨║╨╕), ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨╜╨╛╤А╨╝╨░╨╗╤М╨╜╤Л╨╣ ╨▓╤Е╨╛╨┤ ╨┤╨╛╤Б╤В╨░╤В╨╛╤З╨╜╨╛ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜ ╤Н╤В╨╕╨╝
    ╨┐╤А╨╛╨│╨╛╨╜╨╛╨╝ ╨╜╨░ ╨│╨╛╤В╨╛╨▓╨╛╨╝ ╨▒╨╕╨╜╨░╤А╨╡; ╤Б╤Б╤Л╨╗╨║╤Г ╨╜╨░ ┬л╤Б╨▓╨╛╤О┬╗ ╤Б╨▒╨╛╤А╨║╤Г ╨┤╨░╨╝, ╨║╨╛╨│╨┤╨░ ╨╛╨╜╨░
    ╤Б╨╛╨▒╨╡╤А╤С╤В╤Б╤П.
- ╨Э╨░╨╣╨┤╨╡╨╜ ╨╡╤Й╤С ╨╛╨┤╨╕╨╜ ╨╝╨░╤И╨╕╨╜╨╜╤Л╨╣ ╤Г╨┐╨╛╤А: ╨┐╨╛╨┤ `RUSTFLAGS=-C debuginfo=0`/`-C
  strip=debuginfo` mingw `ld` 16.1.0 ╨╜╨╡ ╨╗╨╕╨╜╨║╤Г╨╡╤В cdylib `horizon-perf`
  (`bfd_close ... error reading horizon_perf_dll_*.o: invalid operation`),
  ╤В╨╛╨│╨┤╨░ ╨║╨░╨║ ╨▒╨╡╨╖ strip `cargo build -p horizon-perf` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В. ╨в.╨╡.
  `CARGO_PROFILE_*_DEBUG=0` ╤Б╨┐╨░╤Б╨░╨╡╤В ╨╛╤В ╤А╨░╨╖╨╝╨╡╤А╨░, ╨╜╨╛ ╨╗╨╛╨╝╨░╨╡╤В ╨╗╨╕╨╜╨║╨╛╨▓╨║╤Г cdylib ╨╜╨░
  ╤Н╤В╨╛╨╣ ╨╝╨░╤И╨╕╨╜╨╡. `horizon-client-render` lib test ╨┐╤А╨╕ ╤Н╤В╨╛╨╝ ╨▓╤Б╤С ╤А╨░╨▓╨╜╨╛ ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П
  ╨▓ ╨┐╨░╨╝╤П╤В╤М (╨░╨╗╨╗╨╛╨║╨░╤Ж╨╕╤П 9,4 ╨Ь╨С ╨╜╨╡ ╤Г╨┤╨░╨╗╨░╤Б╤М) ╨┤╨░╨╢╨╡ ╨║╨╛╨│╨┤╨░ ╤З╤Г╨╢╨╕╤Е `rustc` ╨╜╨╡╤В
  (╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ ~4,9 ╨У╨С, ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░ ╨╜╨╡╤В).
- ╨Я╤П╤В╤Л╨╣ ╨┐╤А╨╛╨│╨╛╨╜. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`a95b2c8`) ╤Г╨╢╨╡ ╨▒╤Л╨╗ ╨┐╤А╨╡╨┤╨║╨╛╨╝; lane-net
  (`c0e1611`) ╨▓╨╗╨╕╤В fast-forward'╨╛╨╝ тАФ ╤Б╨▓╨╛╨╕ ╨┐╤А╨╡╨╢╨╜╨╕╨╡ ╤В╨╡╤Б╤В╤Л ╨╕ ╨╖╨░╨╝╨╡╤В╨║╨╕ ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╤Л,
  ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В.
- ╨а╨╡╨▓╤М╤О `c0e1611` (╨┐╤А╨╛╤Д╨╕╨╗╤М ╨▓╤Л╨▒╨╕╤А╨░╨╡╤В ╨║╨╛╨┤╨╡╨║): ╨▓ `net.rs:819` `native_774()`
  ╤В╨╡╨┐╨╡╤А╤М ╤В╨╛╨╗╤М╨║╨╛ ╨┐╤А╨╕ `GameProfile::selected()==V1_21_11`, ╨╕╨╜╨░╤З╨╡ `adapt(version)`.
  ╨н╤В╨╛ ╤Б╨╛╤Е╤А╨░╨╜╤П╨╡╤В ╨┐╤А╨╡╨╢╨╜╨╕╨╣ ╨░╨▓╤В╨╛╨┐╨╛╨┤╤Е╨╛╨┤ ╨┐╨╕╨╜╨░ ╨║ ╤Б╨╡╤А╨▓╨╡╤А╤Г 774 (╨╡╨│╨╛ ╤В╨░╨▒╨╗╨╕╤Ж╤Л тАФ 26.3,
  ╨░╨┤╨░╨┐╤В╨╡╤А ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨╕╤В id) ╨╕ ╨╜╨╡ ╨┐╤Г╤Б╨║╨░╨╡╤В 1.21.11-╨║╨╛╨┤╨╡╨║ ╨╜╨░ 26.3-╤А╨╡╤Б╤Г╤А╤Б╤Л. ╨Ы╨╛╨│╨╕╨║╨░
  ╤Б╨╛╨│╨╗╨░╤Б╤Г╨╡╤В╤Б╤П ╤Б `server_profile`: ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11 ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В V1_21_11 ╨╡╤Й╤С ╨┤╨╛
  ╨┐╨╕╨╜╨│╨░, ╨┐╨╕╨╜ тАФ ╨┐╨╛ ╤Б╤В╨░╤В╤Г╤Б╤Г 774. ╨Ч╨░╨╝╨╡╤З╨░╨╜╨╕╨╡: `net.rs::ping` (╤Б╤В╤А╨╛╨║╨░ ~1402)
  ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╛╨▒╤К╤П╨▓╨╗╤П╨╡╤В 777 ╨┐╤А╨╕ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 (╨┤╨╗╤П ╤Б╨┐╨╕╤Б╨║╨░ ╤Б╨╡╤А╨▓╨╡╤А╨╛╨▓); ╨╜╨░ ╨▓╤Е╨╛╨┤
  ╨╜╨╡ ╨▓╨╗╨╕╤П╨╡╤В. `uses_adapter()` ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨╝╤С╤А╤В╨▓╤Л╨╝ (`false` ╨┤╨╗╤П ╨╛╨▒╨╛╨╕╤Е ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╣) тАФ
  ╨╗╨╕╨▒╨╛ ╤Г╨▒╤А╨░╤В╤М, ╨╗╨╕╨▒╨╛ ╨▓╨╡╤А╨╜╤Г╤В╤М ╨▓ ╨║╨╛╨╜╤В╤А╨░╨║╤В (╨╖╨░╨╝╨╡╤В╨║╨░ main/net).
- ╨а╨╡╨▓╤М╤О `f07242d` (╨┐╤А╨╛╨▒╨╜╨╕╨║ `native_774_join`): ╨▓╤Е╨╛╨┤╨╕╤В ╤З╨╡╤А╨╡╨╖
  `Connection::native_774`, ╨│╨╛╨╜╤П╨╡╤В login/configuration/play, ╤З╨░╨╜╨║╨╕, ╨┐╨╛╨╖╨╕╤Ж╨╕╤О,
  keep-alive, creative-╤Б╨╗╨╛╤В, hotbar, `UseItemOn`, `PlayerAction`,
  `MovePlayerPos`, `ChatCommand`, `Chat`. ╨н╤В╨╛ dev-╨┐╤А╨╛╨▒╨░, ╨╜╨╡ ╤В╨╡╤Б╤В: ╨┤╨╡╤Д╨╛╨╗╤В╨╜╤Л╨╣
  ╨┐╨╛╤А╤В 25567 (╤З╤Г╨╢╨░╤П ╨╖╨╛╨╜╨░) ╨╕ ╨╖╨░╨┐╨╕╤Б╤М ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╨║╨╛╨╜╤Б╨╛╨╗╤М. ╨Ю╤И╨╕╨▒╨╛╨║ ╨▓ ╤А╨░╨╖╨▒╨╛╤А╨╡ ╨╜╨╡╤В,
  `cargo build -p horizon-protocol --example native_774_join` ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В.
- ╨а╨╡╨▓╤М╤О main `8cf1bf8`/`def260c`/`a95b2c8` (╤В╨░╨▒╨╗╨╕╤Ж╤Л 1.21.11):
  - `GameProfile::accepts_data_version` ╨┐╨╛╨┤ V1_21_11 ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В ╨╕ 4671, ╨╕ ╨┐╨╕╨╜
    5023 (`value == version::DATA_VERSION || value == self.data_version()`).
    ╨б╨╡╨│╨╛╨┤╨╜╤П ╤Н╤В╨╛ ╨╜╨╡ ╤Б╨╝╨╡╤И╨╕╨▓╨░╨╡╤В ╨▓╨╡╤А╤Б╨╕╨╕: ╨▓ `.local/horizon-client/1.21.11`
    `cached-collision.nbt`/`movement-properties.nbt` ╨╕╨╝╨╡╤О╤В 4671, ╨░ 26.3-╨╜╤Л╨╡
    ╨╗╨╡╨╢╨░╤В ╨▓ ╤Б╨▓╨╛╨╡╨╣ ╨┐╨░╨┐╨║╨╡. ╨Э╨╛ ╨║╨╛╨╜╤В╤А╨░╨║╤В ╤А╨░╨╖╤А╨╡╤И╨░╨╡╤В ╤З╨╕╤В╨░╤В╤М 26.3-╤В╨░╨▒╨╗╨╕╤Ж╤Г ╨┐╨╛╨┤
    ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝ 1.21.11 тАФ ╨╡╤Б╨╗╨╕ ╤Д╨░╨╣╨╗ ╨║╨╛╨│╨┤╨░-╨╜╨╕╨▒╤Г╨┤╤М ╨╛╨║╨░╨╢╨╡╤В╤Б╤П ╤А╤П╨┤╨╛╨╝, ╨│╨╕╨▒╤А╨╕╨┤ ╨┐╤А╨╛╨╣╨┤╤С╤В
    ╨╝╨╛╨╗╤З╨░; ╤Б╤В╨╛╨╕╤В ╨╗╨╕╨▒╨╛ ╨┐╤А╨╕╨╜╨╕╨╝╨░╤В╤М ╤Б╤В╤А╨╛╨│╨╛ `self.data_version()`, ╨╗╨╕╨▒╨╛ ╤П╨▓╨╜╨╛
    ╨╛╨│╤А╨░╨╜╨╕╤З╨╕╤В╤М ╨╕╤Б╨║╨╗╤О╤З╨╡╨╜╨╕╨╡╨╝. ╨Ч╨░╨╝╨╡╤В╨║╨░ main.
  - `registry.rs:99` ╨╕ `chunk.rs:282` ╨▓╤Б╤С ╨╡╤Й╤С ╤Б╨▓╨╡╤А╤П╤О╤В `DataVersion` ╤Б ╨┐╨╕╨╜╨╛╨╝
    5023 ╨╜╨░╨┐╤А╤П╨╝╤Г╤О. ╨Ф╨╗╤П 1.21.11 ╤Н╤В╨╛ ╨┐╨╛╨║╨░ ╨╜╨╡ ╨╝╨╡╤И╨░╨╡╤В (╤А╨╡╨╡╤Б╤В╤А ╨▒╨╡╤А╤С╤В╤Б╤П ╨╕╨╖
    `facts.json`, ╤Б╨╡╨╣╨▓╨╛╨▓ 1.21.11 ╨╜╨╡╤В), ╨╜╨╛ ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╨╕╨╡/╨╖╨░╨│╤А╤Г╨╖╨║╨░ ╨╝╨╕╤А╨░ 1.21.11
    (╤Н╤В╨░╨┐ 4+) ╨╜╨░ ╤Н╤В╨╛╨╝ ╨╛╤В╨║╨░╨╢╨╡╤В. ╨Ч╨░╨╝╨╡╤В╨║╨░ main.
  - `gen_1211_tables.py` ╨┐╨╕╤И╨╡╤В ╤В╨╛╨╗╤М╨║╨╛ ╨▓ `--root`, ╤И╤В╨░╨╝╨┐╤Г╨╡╤В 4671, 26.3 ╨╜╨╡
    ╤З╨╕╤В╨░╨╡╤В; ╤В╨╡╨│╨╕ 1.21.11 (207) ╨┐╨╗╤О╤Б ╤И╨╡╤Б╤В╤М ╤Б╨╕╨╜╤В╨╡╨╖╨╕╤А╨╛╨▓╨░╨╜╨╜╤Л╤Е motion/fluid/
    suffocation тАФ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨┐╨╛ ╤Д╨░╨╣╨╗╤Г.
  - ╨Я╤А╨╛╨╕╨╖╨▓╨╛╨┤╨╜╤Л╨╡ ╤Д╨░╨║╤В╤Л тАФ ╨┐╤А╨╕╨▒╨╗╨╕╨╢╨╡╨╜╨╕╨╡ (╤В╨░╨║ ╨╕ ╨╜╨░╨┐╨╕╤Б╨░╨╜╨╛): `hardness` ╨┐╨╛ ╤Г╨╝╨╛╨╗╤З╨░╨╜╨╕╤О
    0.6 (╤Г ╨▓╨╛╨╖╨┤╤Г╤Е╨░ 0.6, ╤Г ╨│╤А╨░╨╜╨╕╤В╨░/╨┐╨╛╨╗╨╕╤А╨╛╨▓╨░╨╜╨╜╨╛╨│╨╛ ╨│╤А╨░╨╜╨╕╤В╨░ 0.6 ╨▓╨╝╨╡╤Б╤В╨╛ 1.5),
    `requires_tool` ╨▓╤Б╨╡╨│╨┤╨░ False. ╨Ф╨╗╤П ╨╖╨░╨│╤А╤Г╨╖╨║╨╕ ╨╕ ╨╛╤В╤А╨╕╤Б╨╛╨▓╨║╨╕ ╨│╨╛╨┤╨╕╤В╤Б╤П; ╨╡╤Б╨╗╨╕
    ╨║╨╗╨╕╨╡╨╜╤В ╨╜╨░╤З╨╜╤С╤В ╨┐╤А╨╡╨┤╤Б╨║╨░╨╖╤Л╨▓╨░╤В╤М ╨▓╤А╨╡╨╝╤П ╨┤╨╛╨▒╤Л╤З╨╕, ╤Н╤В╨╛ ╨▒╤Г╨┤╨╡╤В ╤А╨░╤Б╤Е╨╛╨┤╨╕╤В╤М╤Б╤П ╤Б
    ╤Б╨╡╤А╨▓╨╡╤А╨╛╨╝ тАФ ╨╖╨░╨╝╨╡╤В╨║╨░ main.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╤П (╤Б╨▒╨╛╤А╨║╨░ ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕):
  - `cargo check -p horizon-protocol --lib` тАФ ok;
    `cargo test -p horizon-protocol --lib` тАФ 494 passed, 1 ignored (╨╜╨░ ╨┐╤А╨╛╤И╨╗╨╛╨╝
    ╨┐╤А╨╛╨│╨╛╨╜╨╡ ╨▒╤Л╨╗╨╛ 490); ╨┐╤А╨╕╨╝╨╡╤А ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В╤Б╤П.
  - `cargo fmt -p horizon-core -- --check` тАФ ╤З╨╕╤Б╤В╨╛. `-p horizon-protocol` тАФ
    28 ╤А╨░╤Б╤Е╨╛╨╢╨┤╨╡╨╜╨╕╨╣, ╨▓╤Б╨╡ ╨▓ ╤Б╤В╨░╤А╤Л╤Е ╤Д╨░╨╣╨╗╨░╤Е 1.21.11 (`v1_21_11.rs`,
    `v1_21_11_ids.rs`, `v1_21_11/native.rs`, `adapter.rs`, ╨┤╨▓╨░ ╤Б╤В╨░╤А╤Л╤Е
    ╨┐╤А╨╕╨╝╨╡╤А╨░); ╨╜╨╛╨▓╤Л╨╣ ╨┐╤А╨╕╨╝╨╡╤А ╨╛╤В╤Д╨╛╤А╨╝╨░╤В╨╕╤А╨╛╨▓╨░╨╜. ╨д╨╕╨╜╨░╨╗╤М╨╜╤Л╨╣ fmt тАФ ╨┐╤А╨╕ ╤Б╨▓╨╡╨┤╨╡╨╜╨╕╨╕ ╨▓╤Б╨╡╤Е
    ╤Н╤В╨░╨┐╨╛╨▓ ╨▓ master.
  - ╨Ь╨░╤И╨╕╨╜╨╜╤Л╨╣ ╤В╤Г╨┐╨╕╨║ ╤Б╨▒╨╛╤А╨║╨╕ ╨┐╨╛╨▓╤В╨╛╤А╨╕╨╗╤Б╤П: ╨┐╨╡╤А╨▓╤Л╨╣ `cargo build -p horizon-client
    --no-default-features -j 1` ╤Г╨┐╨░╨╗ `rustc-LLVM ERROR: out of memory` ╨╜╨░
    `horizon-client` (lib) ╨┐╤А╨╕ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ ~1,8 ╨У╨С (╨╛╤Б╤В╨░╨╗╤М╨╜╤Л╨╡ lane
    ╤Б╨╛╨▒╨╕╤А╨░╨╗╨╕). ╨Я╨╛╨▓╤В╨╛╤А, ╨║╨╛╨│╨┤╨░ lane ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╨╕╨╗╨╕ commit, ╤Б╨╛╨▒╤А╨░╨╗╤Б╤П ╨╖╨░ 2╨╝06╤Б;
    `horizon-client.exe` 546 ╨Ь╨С. `horizon-ctl` ╤Б╨╛╨▒╤А╨░╨╗╤Б╤П ╨╖╨░ 5╨╝45╤Б. 5
    ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╣ тАФ ╨▓ `game/touch.rs` ╨╕ `window_handler.rs`, ╨╜╨╡ ╨╜╨░╤И╨╕.
- ╨а╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╤Н╤В╨░╨┐ 6) тАФ ╨┐╤А╨╛╨╣╨┤╨╡╨╜╨░ ╨▓╨╢╨╕╨▓╤Г╤О ╨╜╨░ ╤Б╨▓╨╛╨╡╨╣ ╤Б╨▒╨╛╤А╨║╨╡ ╨╕╨╖ ╤Н╤В╨╛╨╣ ╨▓╨╡╤В╨║╨╕,
  ╨┐╨╛╤А╤В 25568:
  - ╤Б╨╡╤А╨▓╨╡╤А 26.3 ╨╕╨╖ `.local/vanilla-26.3-qa` (Java 25, `-cp` 39 jar +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`) ╨┐╨╛╨┤╨╜╤П╤В
    ╤З╨╡╤А╨╡╨╖ `Win32_Process Create`, `Done (0.378s)`, `*:25568`;
  - ╨║╨╗╨╕╨╡╨╜╤В `target/debug/horizon-client.exe` (╤Н╤В╨░ ╨▓╨╡╤В╨║╨░, ╨┐╤А╨╛╤Д╨╕╨╗╤М ╨┐╨╛ ╤Г╨╝╨╛╨╗╤З╨░╨╜╨╕╤О,
    ╨▒╨╡╨╖ `HORIZON_GAME_VERSION`), ╤Б╨▓╨╡╨╢╨╕╨╡ `HORIZON_HOME`/`game-dir`/`player-dir`
    ╨▓ `%TEMP%\opencode\qa-reg5`, `--server 127.0.0.1:25568 --name HorizonQA
    --offscreen --resources ...\horizon-client\26.3 --render-distance 6
    --control --control-socket ...`; ╤Б╨╡╤А╨▓╨╡╤А: `HorizonQA ... joined the game`;
  - `horizon-ctl state` тАФ `screen playing`, ╨┐╨╛╨╖╨╕╤Ж╨╕╤П (-16.5,66,7.5); ╤Б╨╜╨╕╨╝╨╛╨║
    ╤Н╨║╤А╨░╨╜╨░ 1280x720 ╤З╨╡╤А╨╡╨╖ `horizon-ctl screenshot`: ╨╗╨╡╤Б, ╤В╤А╨░╨▓╨░, ╨┤╤Г╨▒╤Л, HUD тАФ
    ╨║╨░╨║ 26.3 (`client26.png`); smoke-report `chunks 213, meshed_sections 3981,
    frames 2520, error null`;
  - ╨║╨╗╨╕╨╡╨╜╤В ╨╖╨░╨║╤А╤Л╤В `horizon-ctl quit`, ╤Б╨╡╤А╨▓╨╡╤А тАФ `taskkill /PID тАж /T /F`;
    ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П ╨╜╨░ 25568 ╨╜╨╡ ╨╛╤Б╤В╨░╨╗╨╛╤Б╤М, ╤З╤Г╨╢╨╕╨╡ java/horizon-client ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨╜╨░╤В╨╕╨▓╨╜╨╛╨│╨╛ 774-╨▓╤Е╨╛╨┤╨░ ╤Н╤В╨╛╨╣ ╤Б╨▒╨╛╤А╨║╨╕ (╤Н╤В╨░╨┐╤Л 3 ╨╕ 5), ╨┐╨╛╤А╤В 25568:
  ╤Б╨╡╤А╨▓╨╡╤А 1.21.11 (Java 21, `.local/1.21.11-qa-25568`, offline, ops QAProbe)
  ╨┐╤А╨╕╨╜╤П╨╗ `native_774_join.exe 127.0.0.1 25568 QAProbe 30`:
  `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:1 chats:5
  acks:2 block_updates:20 steps:9 decode_errors:0`; ╨▓ ╨╗╨╛╨│╨╡ ╤Б╨╡╤А╨▓╨╡╤А╨░
  `QAProbe joined`, `horizon-place-ok`, `horizon-break-ok`, `/list`.
  ╨Э╨░╨▒╨╗╤О╨┤╨╡╨╜╨╕╨╡ ╨┤╨╗╤П net: ╨┐╤А╨╕ ╨┐╨░╤А╨╡ `PlayerAction` (26.3 action 0 ╨╕ 2) ╤Б╨╡╤А╨▓╨╡╤А
  ╨╛╨┤╨╕╨╜ ╤А╨░╨╖ ╨┐╨╕╤И╨╡╤В `Mismatch in destroy block pos: is{0,0,0} is{0,69,6}`, ╤Е╨╛╤В╤П
  ╨▒╨╗╨╛╨║ ╨▓ creative ╨╗╨╛╨╝╨░╨╡╤В╤Б╤П; ╨┐╨╛╤Е╨╛╨╢╨╡ ╨╜╨░ creative-╨╝╨│╨╜╨╛╨▓╨╡╨╜╨╜╨╛╨╡ ╤А╨░╨╖╤А╤Г╤И╨╡╨╜╨╕╨╡ ╨┐╨╗╤О╤Б
  abort/stop ╨▓ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡, ╨╜╨╛ ╤Б╤В╨╛╨╕╤В ╤Б╨▓╨╡╤А╨╕╤В╤М, ╤З╤В╨╛ ╨┐╤А╨╛╨▒╨░ ╤И╨╗╤С╤В stop (26.3 3 тЖТ 1.21.11 2),
  ╨░ ╨╜╨╡ abort, ╨╕ ╨╛╤В╨║╤Г╨┤╨░ ╨▒╨╡╤А╤С╤В╤Б╤П 0,0,0.
- ╨Э╨░╨╣╨┤╨╡╨╜╨╛ ╨┐╨╛ ╤Е╨╛╨┤╤Г: ╨╛╨┐╤Ж╨╕╤П `--screenshot-after` (`launch_options.rs:317`)
  ╤А╨░╨╖╨▒╨╕╤А╨░╨╡╤В╤Б╤П, ╨╜╨╛ ╨╜╨╕╨│╨┤╨╡ ╨╜╨╡ ╨╕╤Б╨┐╨╛╨╗╤М╨╖╤Г╨╡╤В╤Б╤П (╨│╤А╨╡╨┐╨╛╨╝ ╨┐╨╛ `crates/` тАФ ╤В╨╛╨╗╤М╨║╨╛
  ╨╛╨▒╤К╤П╨▓╨╗╨╡╨╜╨╕╨╡/╨┐╨░╤А╤Б╨╕╨╜╨│). ╨Ф╨╗╤П ╤Н╤В╨░╨┐╨░ 4 ╤Б╨╜╨╕╨╝╨╛╨║ ╤Б╨╡╨╣╤З╨░╤Б ╨▒╨╡╤А╤С╤В╤Б╤П ╤З╨╡╤А╨╡╨╖
  `horizon-ctl screenshot`; ╨╛╨┐╤Ж╨╕╤О ╨╗╨╕╨▒╨╛ ╨┤╨╛╤А╨╡╨░╨╗╨╕╨╖╨╛╨▓╨░╤В╤М (main), ╨╗╨╕╨▒╨╛ ╤Г╨▒╤А╨░╤В╤М.
- ╨Ю╨║╤А╤Г╨╢╨╡╨╜╨╕╨╡ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕: `RUSTUP_HOME`/`CARGO_HOME` ╨╜╨╡ ╨┐╨╛╨┐╨░╨┤╨░╤О╤В ╨▓ ╤И╨╡╨╗╨╗
  ╨░╨│╨╡╨╜╤В╨░, cargo/rustc ╨╖╨╛╨▓╤Г╤В╤Б╤П ╨╕╨╖ `C:\Users\Rayan\scoop\persist\rustup\...`
  ╤Б `stable-x86_64-pc-windows-gnu` (override ╨╜╨░ ╨┐╨░╨┐╨║╤Г already set).
- ╨Я╨╛╨╗╨╜╤Л╨╣ ╤В╨╡╤Б╤В╨╛╨▓╤Л╨╣ ╨┐╤А╨╛╨│╨╛╨╜ ╨╜╨░ ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╨╕╨▓╤И╨╡╨╣╤Б╤П ╨╝╨░╤И╨╕╨╜╨╡:
  - `cargo test -p horizon-core --lib` тАФ 163 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` тАФ 503 passed,
    3 ignored ╨╖╨░ 218 ╤Б (╨┐╤А╨╡╨╢╨╜╨╕╨╡ ╨┐╤А╨╛╨│╨╛╨╜╤Л ╨┐╨░╨┤╨░╨╗╨╕ ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕; ╤В╨╡╨┐╨╡╤А╤М ╨┐╤А╨╛╤И╨╗╨╛).
  - `cargo test -p horizon-items --lib` тАФ 128 passed, 2 ignored; ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛
    `one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored`
    ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В ╨╕ ╨┐╨╛╨┤ ╨┐╤А╨╛╤Д╨╕╨╗╨╡╨╝ ╨┐╨╛ ╤Г╨╝╨╛╨╗╤З╨░╨╜╨╕╤О: `gameplay-facts.json` 29671
    ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╣, `facts.json` 1166 ╨▒╨╗╨╛╨║╨╛╨▓, 1505 ╨┐╤А╨╡╨┤╨╝╨╡╤В╨╛╨▓, ╤В╤А╨░╨▓╨░/╨▓╨╛╨┤╨░/╨╗╨╕╤Б╤В╨▓╨░/
    ╨║╨╛╤А╨╛╤В╨║╨░╤П ╤В╤А╨░╨▓╨░ ╨┤╨░╤О╤В ╨╛╨╢╨╕╨┤╨░╨╡╨╝╤Л╨╡ ╤Д╨░╨║╤В╤Л. ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ main ╨╖╨░╤Б╤З╨╕╤В╨░╨╜╨░.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` тАФ ╤З╨╕╤Б╤В╨╛.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1` (╤Б
    `CARGO_PROFILE_TEST_DEBUG=0`, ╨╕╨╜╨░╤З╨╡ ╨╜╨╡ ╨╗╨╕╨╜╨║╤Г╨╡╤В╤Б╤П ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕) тАФ 2274 passed,
    3 failed, 69 ignored. ╨Ъ╤А╨░╤Б╨╜╤Л╨╡ ╤З╤Г╨╢╨╕╨╡: ╨┤╨▓╨░ `crash::tests::*` ╨┐╨░╨┤╨░╤О╤В ╤В╨╛╨╗╤М╨║╨╛
    ╨┐╨╛╤В╨╛╨╝╤Г, ╤З╤В╨╛ `DEBUG=0` ╤Г╨▒╨╕╤А╨░╨╡╤В ╤Б╨╕╨╝╨▓╨╛╨╗╤Л ╨╕╨╖ ╨╛╤В╤З╤С╤В╨░ (╨▓ ╨╛╨▒╤Л╤З╨╜╨╛╨╣ ╤Б╨▒╨╛╤А╨║╨╡ ╨╕╨╝ ╨╜╤Г╨╢╨╡╨╜
    debuginfo), ╨╕ `gfx::hdr::tests::the_menu_blur_keeps_the_light_it_blurs`
    ╨┤╨░╤С╤В 3.988 ╨▓╨╝╨╡╤Б╤В╨╛ 4.0 ╨╜╨░ Intel UHD/Vulkan. `crash.rs` ╨╕ `gfx/hdr.rs` ╨╜╨╡
    ╨╝╨╡╨╜╤П╨╗╨╕╤Б╤М ╨╜╨╕ ╨▓ ╨╛╨┤╨╜╨╛╨╣ ╨╕╨╖ ╤В╤А╤С╤Е ╨▓╨╡╤В╨╛╨║ ╤Б ╨▒╨░╨╖╨╛╨▓╨╛╨│╨╛ ╨║╨╛╨╝╨╝╨╕╤В╨░ тАФ ╤Н╤В╨╛ ╨╜╨╡ ╨╜╨░╤И ╨║╨╛╨┤.
- ╨Ф╨░╨╗╤М╤И╨╡: ╤Б╨╗╨╡╨┤╨╕╤В╤М ╨╖╨░ ╤Б╨▒╨╛╤А╨║╨╛╨╣ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨╜╨░ 1.21.11 (╤Г╨┐╨╛╤А ╤Н╤В╨░╨┐╨░ 1, ╨╖╨╛╨╜╨░ main),
  ╨╖╨░╤В╨╡╨╝ ╤А╨╡╨▓╤М╤О ╤Н╤В╨░╨┐╨░ 4 (╨╝╨╛╨┤╨╡╨╗╨╕/╨╝╨╡╤И) ╨╕ ╨┐╨╛╨▓╤В╨╛╤А╨╜╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ fmt ╨┐╨╡╤А╨╡╨┤ ╤Б╨▓╨╡╨┤╨╡╨╜╨╕╨╡╨╝
  ╨▓ master.
- ╨и╨╡╤Б╤В╨╛╨╣ ╨┐╤А╨╛╨│╨╛╨╜. ╨б╨╗╨╕╤П╨╜╨╕╤П: master (`1e301f6`, ╨╝╨╕╤А 1.21.11 ╨▒╨╡╨╖ ╨▓╤Л╤Е╨╛╨┤╨╛╨▓
  ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╨╛╨▓ 26.3) ╨╕ lane-net (`8b7d1f8`, `24c3fd7`, `d488df2`) тАФ ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓
  ╨╜╨╡╤В. `cargo check -p horizon-protocol|horizon-client|horizon-client-render
  --lib` тАФ ok.
- ╨в╨╡╤Б╤В╤Л ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣:
  - `cargo test -p horizon-protocol --lib` тАФ 496 passed, 1 ignored (+2 ╨║
    ╨┐╤А╨╛╤И╨╗╨╛╨╝╤Г ╨┐╤А╨╛╨│╨╛╨╜╤Г, ╨╖╨░ ╤Б╤З╤С╤В ╤Б╨╗╨╕╤П╨╜╨╕╨╣ lane-net).
  - `cargo test -p horizon-core --lib` тАФ 163 passed, 4 ignored.
  - `cargo test -p horizon-items --lib` тАФ 128 passed, 2 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` тАФ 506 passed
    (503 ╨┐╤А╨╡╨╢╨╜╨╕╤Е + 5 ╨╜╨╛╨▓╤Л╤Е carver-╤В╨╡╤Б╤В╨╛╨▓; ╨▓ ╤Б╤Г╨╝╨╝╨╡ 508, ╨╜╨╛ ╨┤╨▓╨░ ╤Д╨╕╨╗╤М╤В╤А╤Г╤О╤В╤Б╤П
    ╨┐╤А╨╕ ╨╛╨▒╤Л╤З╨╜╨╛╨╝ ╨┐╤А╨╛╨│╨╛╨╜╨╡ ╨║╨░╨║ ignored... ╤Д╨░╨║╤В╨╕╤З╨╡╤Б╨║╨╕: 506 passed, 3 ignored),
    225 ╤Б.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1`
    (`CARGO_PROFILE_TEST_DEBUG=0`) тАФ 2274 passed, 3 failed, 69 ignored:
    ╤В╨╡ ╨╢╨╡ ╤В╤А╨╕ ╨╝╨░╤И╨╕╨╜╨╜╤Л╤Е (`crash::tests::*` ╨▒╨╡╨╖ debuginfo, HDR-╤А╨░╨╖╨╝╤Л╤В╨╕╨╡ 3.988
    ╨╜╨░ Intel UHD/Vulkan). ╨Э╨╡ ╨╜╨░╤И╨╕ ╤Д╨░╨╣╨╗╤Л.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` тАФ ╤З╨╕╤Б╤В╨╛.
  - `cargo fmt -p horizon-protocol -- --check` тАФ ╤А╨░╤Б╤Е╨╛╨╢╨┤╨╡╨╜╨╕╤П ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г
    ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Б╤В╨░╤А╤Л╤Е ╤Д╨░╨╣╨╗╨░╤Е 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`,
    `adapter.rs`, ╨┤╨▓╨░ ╤Б╤В╨░╤А╤Л╤Е ╨┐╤А╨╕╨╝╨╡╤А╨░). ╨Э╨╛╨▓╤Л╨╣ ╨║╨╛╨┤ lane-net
    (`connection.rs`, `native.rs`, `ids.rs`, ╨┐╤А╨╕╨╝╨╡╤А) ╨╛╤В╤Д╨╛╤А╨╝╨░╤В╨╕╤А╨╛╨▓╨░╨╜.
    ╨д╨╕╨╜╨░╨╗╤М╨╜╤Л╨╣ fmt тАФ ╨┐╤А╨╕ ╤Б╨▓╨╡╨┤╨╡╨╜╨╕╨╕ ╤Н╤В╨░╨┐╨╛╨▓ ╨▓ master.
- ╨а╨╡╨▓╤М╤О `1e301f6` (master, ╨╝╨╕╤А 1.21.11 ╨▒╨╡╨╖ ╨▓╤Л╤Е╨╛╨┤╨╛╨▓ ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╨╛╨▓):
  - ╨д╨╛╨╗╨▒╤Н╨║ ╤Б╤Г╤Й╨╜╨╛╤Б╤В╨╡╨╣ ╨┐╤А╨╛╤Д╨╕╨╗╤М╨╜╨╛-╨╖╨░╤Й╨╕╤Й╤С╨╜ (`native_profile_without_mobs()`):
    ╨▒╨╡╨╖ `entity-types.json`/`entity-models.json` ╤Г 1.21.11 ╨╝╨╕╤А ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П
    ╨▒╨╡╨╖ ╨╝╨╛╨▒╨╛╨▓; ╨╛╤Б╤В╨░╨╗╤М╨╜╤Л╨╡ ╨┐╤А╨╛╤Д╨╕╨╗╨╕ ╨╛╨▒╨░ ╤Д╨░╨╣╨╗╨░ ╤В╤А╨╡╨▒╤Г╤О╤В, ╨║╨░╨║ ╤А╨░╨╜╤М╤И╨╡.
  - ╨Ю╤И╨╕╨▒╨║╨╕ ╨╖╨░╨│╤А╤Г╨╖╨║╨╕ ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ ╤В╨╡╨┐╨╡╤А╤М ╨╜╨░╨╖╤Л╨▓╨░╤О╤В ╤И╨░╨│ (`light:`, `motion:`,
    `ui:`, `mesh tables:`, тАж) тАФ ╤А╨░╨╜╤М╤И╨╡ ╨▒╤Л╨╗ ╨│╨╛╨╗╤Л╨╣ `os error 2` ╨▒╨╡╨╖ ╨╕╨╝╨╡╨╜╨╕
    ╤Д╨░╨╣╨╗╨░, ╤А╨╛╨▓╨╜╨╛ ╤В╨╛, ╨╜╨░ ╤З╤С╨╝ ╨▓╤П╨╖╨╗╨░ ╨▓╨╡╤В╨║╨░ net.
  - ╨Я╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛ ╨┐╨╛ ╨╢╨╕╨▓╨╛╨╝╤Г `carvers.json` 1.21.11: ╤Г cave ╨┤╨╡╨╣╤Б╤В╨▓╨╕╤В╨╡╨╗╤М╨╜╨╛ ╨╜╨╡╤В
    `count`/`thickness`/`room_vertical_radius_multiplier`, ╨┤╨╡╤Д╨╛╨╗╤В╤Л ╨╜╨╡╨╣╤В╤А╨░╨╗╤М╨╜╤Л.
    ╨Т `worldgen::carver::tests` ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜╨╛ 5 ╤В╨╡╤Б╤В╨╛╨▓: 1.21.11-╤Д╨╛╤А╨╝╨░ (╨╜╨╡╨╣╤В╤А╨░╨╗╤М╨╜╤Л╨╡
    ╨║╨╛╨╜╤Б╤В╨░╨╜╤В╤Л), ╤Д╨╛╤А╨╝╨░ ╤Б ╨┐╨╛╨╗╤П╨╝╨╕ (╤З╨╕╤В╨░╤О╤В╤Б╤П ╨║╨░╨║ ╨╜╨░╨┐╨╕╤Б╨░╨╜╤Л), ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ probability,
    ╨║╨░╨╜╤М╨╛╨╜ ╨▒╨╡╨╖ `y_scale` (╨╜╨╡╨╣╤В╤А╨░╨╗╤М), ╨║╨░╨╜╤М╨╛╨╜ ╤Б `y_scale` (╤З╨╕╤В╨░╨╡╤В╤Б╤П).
  - **╨Э╨░╨╣╨┤╨╡╨╜╨╛: ╨╖╨░╨╝╨╡╤В╨║╨░ ┬л╤Г ╨║╨░╨╜╤М╨╛╨╜╨░ 1.21.11 ╨╜╨╡╤В y scale┬╗ ╨╜╨╡ ╤Б╨╛╨╛╤В╨▓╨╡╤В╤Б╤В╨▓╤Г╨╡╤В
    ╨┤╨░╨╜╨╜╤Л╨╝.** ╨Т `carvers.json` 1.21.11 ╤Г ╨║╨░╨╜╤М╨╛╨╜╨░ ╨╡╤Б╤В╤М `yScale: 3.0` тАФ ╨╜╨░
    ╨▓╨╡╤А╤Е╨╜╨╡╨╝ ╤Г╤А╨╛╨▓╨╜╨╡ ╨╕ ╨▓ camelCase, ╨░ ╨┤╨╡╨║╨╛╨┤╨╡╤А ╤З╨╕╤В╨░╨╡╤В `shape.y_scale` (╨╖╨░╨┐╨╕╤Б╤М
    ╨┐╨╛╨┤╨│╨╛╤В╨╛╨▓╨╗╨╡╨╜╨╜╨╛╨│╨╛ 26.3). ╨а╨╡╨░╨╗╤М╨╜╤Л╨╡ ╨┤╨░╨╜╨╜╤Л╨╡ ╤Г╤Е╨╛╨┤╤П╤В ╨▓ ╤Д╨╛╨╗╨▒╤Н╨║ 1.0 ╨▓╨╝╨╡╤Б╤В╨╛ 3.0.
    ╨Ч╨░╨╝╨╡╤В╨║╨░ main: ╨╜╨╛╤А╨╝╨░╨╗╨╕╨╖╨╛╨▓╨░╤В╤М `yScale` ╨▓ `shape.y_scale` ╨▓
    `tools/gen_1211_tables.py` (╨╛╨┤╨╜╨╛ ╨╝╨╡╤Б╤В╨╛, ╤Б╨║╤А╨╕╨┐╤В ╤Г╨╢╨╡ ╨┐╨╡╤А╨╡╨┐╨╕╤Б╤Л╨▓╨░╨╡╤В ╨▒╨░╨╜╨┤╨╗)
    ╨╕╨╗╨╕ ╨┐╤А╨╕╨╜╤П╤В╤М ╨░╨╗╨╕╨░╤Б ╨▓ `CanyonCarver::from_json`. ╨Э╨╡ ╨▒╨╗╨╛╨║╨╡╤А: ╨╝╨░╤В╨╡╨╝╨░╤В╨╕╨║╨░
    ╨▓╤Л╤Б╨╡╨║╨░╨╜╨╕╤П ╨╡╤Й╤С ╨╜╨╡ ╨┐╨╡╤А╨╡╨╜╨╡╤Б╨╡╨╜╨░.
  - ╨в╨░╨║╨╢╨╡: cave 1.21.11 ╨╜╨╡╤Б╤С╤В `yScale` (uniform 0.1тАУ0.9), ╨┐╨╛╨╗╤П ╨┤╨╗╤П ╨║╨╛╤В╨╛╤А╨╛╨│╨╛
    ╨▓ `CaveCarver` ╨╜╨╡╤В ╨▓╨╛╨▓╤Б╨╡; ╤Г ╨┐╨╛╨┤╨│╨╛╤В╨╛╨▓╨╗╨╡╨╜╨╜╨╛╨│╨╛ 26.3 ╨╡╨│╨╛ ╤В╨╛╨╢╨╡ ╨╜╨╡╤В тАФ ╤Н╤В╨╛
    ╨┐╤А╨╡╨╢╨╜╨╕╨╣ ╤А╨░╨╖╤А╤Л╨▓ ╨┐╨░╤А╨╕╤В╨╡╤В╨░, ╨╜╨╡ ╤Н╤В╨░ ╨▓╨╡╤В╨║╨░.
- ╨а╨╡╨▓╤М╤О `bf0abde`/`24c3fd7` (lane-net, serverbound-╨┐╨╡╤А╨╡╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╤П): ╨╛╨▒╨░
  ╨╖╨░╨╝╨╡╤З╨░╨╜╨╕╤П ╨╕╨╖ ╨╝╨╛╨╡╨│╨╛ ╨┐╤П╤В╨╛╨│╨╛ ╨┐╤А╨╛╨│╨╛╨╜╨░ ╨╖╨░╨║╤А╤Л╤В╤Л.
  - `Native774::serverbound` ╨┐╨╡╤А╨╡╨║╨╛╨┤╨╕╤А╤Г╨╡╤В `SET_CREATIVE_MODE_SLOT` ╨╕
    `CONTAINER_CLICK`: ╤З╤В╨╡╨╜╨╕╨╡ ╨┐╨╛╨┤ `pinned()`, ╨╖╨░╨┐╨╕╤Б╤М ╨┐╨╛╨┤
    `Way::NativeWrite` (╨│╨▓╨░╤А╨┤ scoped, ╨╜╨╡ `keep()`), ╨╜╨░╤А╤Г╨╢╤Г тАФ 774-id
    (`VERSION.serverbound_id`). ╨в╨╡╤Б╤В `a_creative_slot_carries_its_components
    _in_the_1_21_11_numbers` ╨╖╨░╨║╤А╨╡╨┐╨╗╤П╨╡╤В dyed_color 47 тЖТ 42 ╨╕ ╨╛╨▒╤А╨░╤В╨╜╨╛╨╡ ╤З╤В╨╡╨╜╨╕╨╡.
  - `ids::reset()` + ╨▓╤Л╨╖╨╛╨▓ ╨▓ `Connection::over`: ╨║╨╛╨╜╤В╨╡╨║╤Б╤В ╨┐╤А╨╛╤И╨╗╨╛╨╣ ╤Б╨▓╤П╨╖╨╕ ╨╜╨░
    ╨┐╨╛╤В╨╛╨║╨╡ ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡ ╤В╨╡╤З╤С╤В ╨▓ ╨╜╨╛╨▓╤Г╤О; ╤В╨╡╤Б╤В `a_new_connection_clears_the_version
    _an_earlier_one_left`. ╨Я╤А╨╛╨▒╨╜╨╕╨║ ╤Б╨▒╤А╨░╤Б╤Л╨▓╨░╨╡╤В ╨║╨╛╨╜╤В╨╡╨║╤Б╤В ╨┐╨╡╤А╨╡╨┤ ╨║╨░╨╢╨┤╤Л╨╝ send.
  - `net.rs::ping` ╨╛╨▒╤К╤П╨▓╨╗╤П╨╡╤В ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗ ╨▓╤Л╨▒╤А╨░╨╜╨╜╨╛╨│╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П (774 ╤Г 1.21.11),
    ╨║╨░╨║ ╨╕ ╨▒╤Л╨╗╨╛ ╨╖╨░╨╝╨╡╤З╨╡╨╜╨╛.
  - ╨Я╤А╨╛╨▒╨╜╨╕╨║ ╨┤╨╛╨║╨░╨╖╤Л╨▓╨░╨╡╤В ╨║╨╛╨╝╨┐╨╛╨╜╨╡╨╜╤В╤Л ╨╜╨░ ╨╢╨╕╨▓╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡:
    `execute if data entity @s Inventory[...].components."minecraft:dyed_color"`
    тЖТ `horizon-component-ok`; ╨║╨╗╨╕╨║ ╨║╤Г╤А╤Б╨╛╤А╨╛╨╝ ╤Б hashed-╤Б╤В╨╡╨║╨╛╨╝ тЖТ
    `horizon-click-ok`.
- ╨б╨▓╨╛╤П ╤Б╨▒╨╛╤А╨║╨░ `horizon-client` (dev, `-j 1`) ╨╛╨┐╤П╤В╤М ╤Г╨┐╨░╨╗╨░
  STATUS_STACK_BUFFER_OVERRUN ╨╜╨░ lib ╨┐╤А╨╕ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╤Л╤Е ~7,5 ╨У╨С commit тАФ ╨┐╨╛╤Б╤А╨╡╨┤╨╕
  ╤Б╨▒╨╛╤А╨║╨╕ ╤З╤Г╨╢╨╛╨╣ `rustc` ╨╖╨░╨╜╤П╨╗ ~2 ╨У╨С (╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛ ╨╛╤Б╤В╨░╨╗╨╛╤Б╤М 2 ╨У╨С). ╨Я╨╛╨▓╤В╨╛╤А╨╕╤В╤М, ╨║╨╛╨│╨┤╨░
  ╨╝╨░╤И╨╕╨╜╨░ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨░.
- ╨Ц╨╕╨▓╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╨╜╨░╤В╨╕╨▓╨╜╨╛╨│╨╛ 774-╨▓╤Е╨╛╨┤╨░ ╤Н╤В╨╛╨╣ ╨▓╨╡╤В╨║╨╕, ╨┐╨╛╤А╤В 25568: ╤Б╨╡╤А╨▓╨╡╤А 1.21.11
  (Zulu 25 ╨▓ `.local\1.21.11-qa-25568`, offline, ops QAProbe; classpath ╨╕╨╖ 39
  jar libraries + versions/1.21.11/server-1.21.11.jar, ╨┐╨╛╨┤╨╜╤П╤В ╤З╨╡╤А╨╡╨╖
  `Win32_Process Create`, `Done (0.617s)`, ╨╖╨░╨║╤А╤Л╤В ╨┐╨╛ PID) ╨┐╤А╨╕╨╜╤П╨╗ ╨┐╤А╨╛╨▒╨╜╨╕╨║
  ╤Н╤В╨╛╨╣ ╨▓╨╡╤В╨║╨╕: `logged_in:true registries:24 chunks:9 keep_alives:1
  teleports:1 chats:7 acks:2 block_updates:16 steps:13 decode_errors:0`; ╨▓
  ╨╗╨╛╨│╨╡ `horizon-item-ok`, `horizon-component-ok` (dyed_color ╨╜╨░ ╤Б╨╡╤А╨▓╨╡╤А╨╡),
  `horizon-click-ok`, `horizon-place-ok`, `horizon-break-ok`.
- **┬лMismatch in destroy block pos┬╗ ╨╛╨▒╤К╤П╤Б╨╜╤С╨╜ тАФ ╤Н╤В╨╛ ╨╜╨╡ ╨┐╨╡╤А╨╡╨▓╨╛╨┤, ╨░ ╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╤П ╨▓
  ╤Б╨░╨╝╨╛╨╝ ╨┐╤А╨╛╨▒╨╜╨╕╨║╨╡.** ╨Я╨╡╤А╨╡╤З╨╕╤В╨░╨╗ enum ╤З╨╡╤А╨╡╨╖ `javap` ╨┐╨╛ ╨╜╨╡╤В╤А╨╛╨╣╤Б╨║╨╛╨╝╤Г jar 26.3:
  26.3 ╨╜╤Г╨╝╨╡╤А╤Г╨╡╤В ╨┤╨╡╨╣╤Б╤В╨▓╨╕╤П `0=START, 1=CHANGE_DESTROY_DIRECTION, 2=ABORT,
  3=STOP, 4=DROP_ALL, 5=DROP_ITEM, 6=RELEASE, 7=SWAP, 8=STAB`, ╨░ 1.21.11 тАФ
  ╨║╨╗╨░╤Б╤Б╨╕╤З╨╡╤Б╨║╨╕ `0=START, 1=ABORT, 2=STOP, тАж`. ╨Я╨╡╤А╨╡╨▓╨╛╨┤ ╨▓ `Native774::serverbound`
  (`0тЖТ0, 1|8тЖТ╨╛╤В╨▒╤А╨╛╤Б╨╕╤В╤М, nтЖТn-1`) ╨║╨╛╤А╤А╨╡╨║╤В╨╡╨╜: 26.3 ABORT(2)тЖТ774 ABORT(1),
  26.3 STOP(3)тЖТ774 STOP(2). ╨Р ╨┐╤А╨╛╨▒╨╜╨╕╨║ ╨▓ ╤И╨░╨│╨╡ break ╤И╨╗╤С╤В 26.3 action **2**,
  ╤Б╤З╨╕╤В╨░╤П ╨╡╨│╨╛ STOP (╤Б╤В╨░╤А╨░╤П ╨╜╤Г╨╝╨╡╤А╨░╤Ж╨╕╤П), тАФ ╤А╨╡╨░╨╗╤М╨╜╨╛ ╤Н╤В╨╛ ABORT. ╨Т creative START
  ╨╗╨╛╨╝╨░╨╡╤В ╨▒╨╗╨╛╨║ ╨╝╨│╨╜╨╛╨▓╨╡╨╜╨╜╨╛ ╨╕ ╨╜╨╡ ╨┐╨╕╤И╨╡╤В `destroyPos` (╨╛╤Б╤В╨░╤С╤В╤Б╤П `BlockPos.ZERO`),
  ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨┐╨╛╤Б╨╗╨╡╨┤╤Г╤О╤Й╨╕╨╣ ABORT ╨┐╨╛ ╨┤╤А╤Г╨│╨╛╨╣ ╨┐╨╛╨╖╨╕╤Ж╨╕╨╕ ╨╗╨╛╨│╨╕╤А╤Г╨╡╤В
  `Mismatch in destroy block pos: is{0,0,0} is{тАж}` ╨╕╨╖ `abortDestroyBlock`.
  Harmless, ╨╜╨╛ ╨╖╨░╨╝╨╡╤В╨║╨░ lane-net: ╨▓ `native_774_join.rs` ╤И╨░╨│ break ╨┤╨╛╨╗╨╢╨╡╨╜ ╤Б╨╗╨░╤В╤М
  start(0) ╨╕ **stop(3)**, ╤З╤В╨╛╨▒╤Л ╨┤╨╡╨╣╤Б╤В╨▓╨╕╤В╨╡╨╗╤М╨╜╨╛ ╨╖╨░╨║╤А╤Л╤В╤М STOP-╨▓╨╡╤В╨║╤Г; STOP ╨▓
  creative ╨╜╨╕╨║╨░╨║╨╕╤Е ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╣ ╨╜╨╡ ╨┤╨░╤С╤В (╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛ ╨┐╨╛ ╨▒╨░╨╣╤В╨║╨╛╨┤╤Г
  `ServerPlayerGameMode`: `isDestroyingBlock` ╨▓ creative ╨╜╨╡ ╨▓╤Л╤Б╤В╨░╨▓╨╗╤П╨╡╤В╤Б╤П).
  ╨в╨╡╤Б╤В `a_player_action_loses_the_destroy_direction_of_26_3` ╨╖╨░╨║╤А╨╡╨┐╨╗╤П╨╡╤В
  ╨┐╤А╨░╨▓╨╕╨╗╤М╨╜╨╛╨╡ ╤Б╨╛╨╛╤В╨▓╨╡╤В╤Б╤В╨▓╨╕╨╡, ╨╝╨╡╨╜╤П╤В╤М ╨╡╨│╨╛ ╨╜╨╡ ╨╜╤Г╨╢╨╜╨╛.
- ╨б╨▓╨╛╤П ╤Б╨▒╨╛╤А╨║╨░ ╨║╨╗╨╕╨╡╨╜╤В╨░ ╨┐╤А╨╛╤И╨╗╨░: `cargo build -p horizon-client -j 1` тАФ 3╨╝19╤Б
  (5 ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╣ ╨▓ `game/touch.rs`/`window_handler.rs`, ╨╜╨╡ ╨╜╨░╤И╨╕). ╨б╨▒╨╛╤А╨║╨░
  `horizon-client-lib --bin horizon-ctl` ╤Б ╤В╨╡╨╝ ╨╢╨╡ ╤Д╨╗╨░╨│╨╛╨╝ ╤Г╨┐╨░╨╗╨░ ╨╝╨░╤И╨╕╨╜╨╜╨╛ ╨╜╨░
  `horizon-client-render` (STATUS_STACK_BUFFER_OVERRUN ╨┐╤А╨╕ ╤А╨░╨▒╨╛╤В╨╡ ╤З╤Г╨╢╨╕╤Е
  lane-╤Б╨▒╨╛╤А╨╛╨║); ╨┤╨╗╤П ╨┐╤А╨╛╨│╨╛╨╜╨░ ╨╕╤Б╨┐╨╛╨╗╤М╨╖╨╛╨▓╨░╨╜ ctl ╨┐╤А╨╛╤И╨╗╨╛╨╣ ╤Б╨▒╨╛╤А╨║╨╕ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕ тАФ
  ╨║╨╛╨╜╤В╤А╨╛╨╗╤М╨╜╤Л╨╣ ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╤Б╤П.
- ╨а╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╤Н╤В╨░╨┐ 6) тАФ ╨┐╤А╨╛╨╣╨┤╨╡╨╜╨░ ╨╜╨░ **╤Б╨▓╨╛╨╡╨╣ ╤Б╨▒╨╛╤А╨║╨╡ ╤Н╤В╨╛╨╣ ╨▓╨╡╤В╨║╨╕** (╨┐╨╛╤Б╨╗╨╡
  ╤Б╨╗╨╕╤П╨╜╨╕╨╣, ╨║╨╛╨╝╨╝╨╕╤В `1e301f6`-base), ╨┐╨╛╤А╤В 25568:
  - ╤Б╨╡╤А╨▓╨╡╤А 26.3 ╨╕╨╖ `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`, `Win32_Process Create`), `Done (0.731s)`, `*:25568`;
  - ╨║╨╗╨╕╨╡╨╜╤В `target/debug/horizon-client.exe` (╨▒╨╡╨╖ `HORIZON_GAME_VERSION`),
    ╤Б╨▓╨╡╨╢╨╕╨╡ `HORIZON_HOME`/`game-dir` ╨▓ `%TEMP%\opencode\qa-reg6`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - ╤Б╨╡╤А╨▓╨╡╤А: `HorizonQA logged in тАж joined the game`; `horizon-ctl state` тАФ
    `screen playing`, overworld, survival, ╨╕╨│╤А╨╛╨║ (-16.5,66,7.5), ╤В╨╕╨║╨╕ ╨╕╨┤╤Г╤В;
  - `horizon-ctl screenshot` 1280x720: ╨╗╨╡╤Б тАФ ╨┤╤Г╨▒╤Л, ╨▒╨╡╤А╤С╨╖╤Л, ╤В╤А╨░╨▓╨░, ╨┐╨╛╨┤╨║╨╛╤А╨╡╨╜╨╜╨░╤П
    ╨╖╨╡╨╝╨╗╤П, HUD (╤Б╨╡╤А╨┤╤Ж╨░, ╨╡╨┤╨░, ╤Е╨╛╤В╨▒╨░╤А, ╨┐╨╛╨┤╤Б╨║╨░╨╖╨║╨░ ╤Г╨┐╤А╨░╨▓╨╗╨╡╨╜╨╕╤П), ╤А╤Г╨║╨░ ╨╛╤В ╨┐╨╡╤А╨▓╨╛╨│╨╛
    ╨╗╨╕╤Ж╨░; ╤Б╨╛╨╛╤В╨▓╨╡╤В╤Б╤В╨▓╤Г╨╡╤В `client26.png`. ╨Я╨╕╨╜ ╨╕ prepare 26.3 ╨╜╨╡ ╤В╤А╨╛╨╜╤Г╤В╤Л.
  - ╨║╨╗╨╕╨╡╨╜╤В ╨╖╨░╨║╤А╤Л╤В `horizon-ctl quit`, ╤Б╨╡╤А╨▓╨╡╤А тАФ `taskkill /PID тАж /T /F`;
    ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П ╨╜╨░ 25568 ╨╜╨╡ ╨╛╤Б╤В╨░╨╗╨╛╤Б╤М, ╤З╤Г╨╢╨╕╨╡ ╨┐╤А╨╛╤Ж╨╡╤Б╤Б╤Л ╨╜╨╡ ╤В╤А╨╛╨╜╤Г╤В╤Л.
- ╨Ш╤В╨╛╨│ ╨┐╤А╨╛╨│╨╛╨╜╨░: ╤Н╤В╨░╨┐ 6 ╨┐╨╛╨┤╤В╨▓╨╡╤А╨╢╨┤╤С╨╜ ╨╡╤Й╤С ╤А╨░╨╖ ╨╜╨░ ╤Б╨▓╨╛╨╡╨╣ ╤Б╨▒╨╛╤А╨║╨╡; ╤В╨╡╤Б╤В╤Л ╨║╨╛╨┤╨╡╨║╨╛╨▓
  (496), carver-╤Д╨╛╤А╨╝ 1.21.11 (+5), ╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 ╨╕ ╤А╨╡╨▓╤М╤О ╨┤╨▓╤Г╤Е ╨╜╨╛╨▓╤Л╤Е
  ╨║╨╛╨╝╨╝╨╕╤В╨╛╨▓ тАФ ╨╖╨╡╨╗╤С╨╜╤Л╨╡. ╨б╨╗╨╡╨┤╤Г╤О╤Й╨╡╨╡: ╤А╨╡╨▓╤М╤О ╤Н╤В╨░╨┐╨░ 4 (╨╝╨╡╤И ╨╕╨╖ ╨╝╨╛╨┤╨╡╨╗╨╡╨╣ 1.21.11) ╨┐╨╛
  ╨╝╨╡╤А╨╡ ╨┐╨╛╤П╨▓╨╗╨╡╨╜╨╕╤П ╨║╨╛╨╝╨╝╨╕╤В╨╛╨▓ main, ╤Д╨╕╨╜╨░╨╗╤М╨╜╤Л╨╣ fmt ╨┐╤А╨╕ ╤Б╨▓╨╡╨┤╨╡╨╜╨╕╨╕ ╨▓ master.

- ╨Я╤А╨╛╨│╨╛╨╜ 7. ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (`b11ccb3`, ╨▓ ╨╜╤С╨╝ master `ed80c8a`) ╨▓╨╗╨╕╤В
  fast-forward'╨╛╨╝, `master` ╤Г╨╢╨╡ ╨▒╤Л╨╗ ╨┐╤А╨╡╨┤╨║╨╛╨╝; ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓ ╨╜╨╡╤В.
- ╨Ф╨╛╨▒╨░╨▓╨╗╨╡╨╜╤Л ╤В╨╡╤Б╤В╤Л ╨┐╨╛╨┤ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╤П ╤Н╤В╨░╨┐╨╛╨▓ 1тАУ2 ╨╕╨╖ main `34f6e95`, ╨║╨╛╤В╨╛╤А╤Л╤Е ╤Г main
  ╨╜╨╡ ╨▒╤Л╨╗╨╛ (╨╖╨╛╨╜╨░ qa тАФ ╤В╨╡╤Б╤В╤Л ╤А╨╡╨╡╤Б╤В╤А╨╛╨▓/╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓):
  - `registry::json::tests::a_data_pack_block_state_uses_name_and_properties`:
    ╨┤╨░╤В╨░╨┐╨░╨║-╨╜╨░╨┐╨╕╤Б╨░╨╜╨╕╨╡ `Name`/`Properties` ╨╕ ╨┐╨╛╨┤╨│╨╛╤В╨╛╨▓╨╗╨╡╨╜╨╜╨╛╨╡ `id`/`properties`
    ╨┤╨░╤О╤В ╨╛╨┤╨╜╨╛ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡ (cave_vines berries=true тЖТ id 1); ╤Б╤В╤А╨╛╨║╨░ ╨▒╨╡╨╖ `full`
    ╨┤╨░╤С╤В default-╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡. ╨б╨╕╨╜╤В╨╡╤В╨╕╤З╨╡╤Б╨║╨╕╨╣ ╤А╨╡╨╡╤Б╤В╤А ╨╕╨╖ NBT, `.local` ╨╜╨╡ ╨╜╤Г╨╢╨╡╨╜.
  - `worldgen::density::tests::a_data_pack_interpolated_node_keeps_vanillas_
    default_cell_sizes`: `interpolated` ╨▒╨╡╨╖ `cell_size_xz`/`cell_size_y`
    ╨║╨╛╨╝╨┐╨╕╨╗╨╕╤А╤Г╨╡╤В╤Б╤П ╤Б ╨▓╨░╨╜╨╕╨╗╤М╨╜╤Л╨╝╨╕ ╨┤╨╡╤Д╨╛╨╗╤В╨░╨╝╨╕ 4/8, ╤Б ╤П╨▓╨╜╤Л╨╝╨╕ ╤А╨░╨╖╨╝╨╡╤А╨░╨╝╨╕ тАФ ╤В╨╛╨╢╨╡;
    `cell_size_xz: 0` ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╛╤В╨▓╨╡╤А╨│╨░╨╡╤В╤Б╤П ╨┐╤А╨╡╨╢╨╜╨╕╨╝ ╤В╨╡╤Б╤В╨╛╨╝.
  - ╨Ю╨▒╨░ ╨┐╤А╨╛╤И╨╗╨╕ (`cargo test -p horizon-world --lib -j 1 ... --test-threads=1`,
    `CARGO_PROFILE_TEST_DEBUG=0`); `rustfmt --check` ╨╜╨░ ╤Д╨░╨╣╨╗╨░╤Е ╤З╨╕╤Б╤В.

  - `worldgen::carver::generation::tests::a_nether_cave_carver_decodes_as_
    the_cave_shape`: `nether_cave` ╨╕╨╖ 1.21.11 (╤А╨╡╨░╨╗╤М╨╜╨░╤П ╤Д╨╛╤А╨╝╨░: floor_level -0.7,
    ╨╝╨╜╨╛╨╢╨╕╤В╨╡╨╗╨╕ ╤З╨╕╤Б╨╗╨░╨╝╨╕, `y_scale` 0.5) ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В `WorldCarver::from_json` ╨║╨░╨║
    `Cave`, ╨░ ╨╜╨╡ ╨╛╤В╨▓╨╡╤А╨│╨░╨╡╤В╤Б╤П; 6/6 `worldgen::carver` ╨╖╨╡╨╗╤С╨╜╤Л╨╡.

- ╨б╨▒╨╛╤А╨║╨░ ╤Н╤В╨╛╨╣ ╨▓╨╡╤В╨║╨╕ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣: `cargo build -p horizon-client -j 1`
  ╤Б `CARGO_PROFILE_DEV_DEBUG=0` тАФ `Finished` ╨╖╨░ 7╨╝49╤Б (339 ╨Ь╨С exe).
  ╨Я╨╡╤А╨▓╤Л╨╣ ╨╖╨░╤Е╨╛╨┤ ╤Г╨┐╨░╨╗ ╨╜╨╡ ╨┐╨╛ ╨║╨╛╨┤╤Г: `naga` OOM/STATUS_STACK_BUFFER_OVERRUN, ╨┐╨╛╨║╨░
  ╤З╤Г╨╢╨░╤П lane ╤Б╨╛╨▒╨╕╤А╨░╨╗╨░; ╨┐╨╛╨▓╤В╨╛╤А ╨╜╨░ ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╨╕╨▓╤И╨╡╨╣╤Б╤П ╨┐╨░╨╝╤П╤В╨╕ ╨┐╤А╨╛╤И╤С╨╗.
- ╨Я╨╛╨╗╨╜╤Л╨╣ ╤В╨╡╤Б╤В╨╛╨▓╤Л╨╣ ╨┐╤А╨╛╨│╨╛╨╜ ╨╜╨░ ╤Н╤В╨╛╨╣ ╤Б╨▒╨╛╤А╨║╨╡/╨┤╨╡╤А╨╡╨▓╨╡:
  - `horizon-protocol --lib` тАФ 496 passed, 1 ignored;
  - `horizon-core --lib` тАФ 163 passed, 4 ignored;
  - `horizon-items --lib` тАФ 128 passed, 2 ignored; ignored-╤В╨╡╤Б╤В
    `one_twenty_one_eleven_tables_decode_in_registry_order` тАФ ok;
  - `horizon-world --lib -- --test-threads=1` тАФ 510 passed, 3 ignored
    (226 ╤Б; ╤Б╤О╨┤╨░ ╨▓╤Е╨╛╨┤╤П╤В ╤В╤А╨╕ ╨╜╨╛╨▓╤Л╤Е ╤В╨╡╤Б╤В╨░ ╨┐╤А╨╛╨│╨╛╨╜╨░ 7);
  - `worldgen::carver` тАФ 6/6 (╨▓╨║╨╗╤О╤З╨░╤П ╨╜╨╛╨▓╤Л╨╣ `nether_cave`).
- ╨а╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╤Н╤В╨░╨┐ 6) тАФ ╨┐╤А╨╛╨╣╨┤╨╡╨╜╨░ ╨╜╨░ **╤Б╨▓╨╛╨╡╨╣ ╤Б╨▒╨╛╤А╨║╨╡ ╤Н╤В╨╛╨╣ ╨▓╨╡╤В╨║╨╕** (HEAD
  `9c83d33`), ╨┐╨╛╤А╤В 25568:
  - ╤Б╨╡╤А╨▓╨╡╤А 26.3 ╨╕╨╖ `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`), ╨┐╨╛╨┤╨╜╤П╤В `Win32_Process Create` ╨┐╤А╤П╨╝╨╛ `java.exe`
    (╤З╨╡╤А╨╡╨╖ ╨▒╨░╤В╨╜╨╕╨║ ╤Б `set /p CP=<╤Д╨░╨╣╨╗` ╤Б╨╡╤А╨▓╨╡╤А ╨╜╨╡ ╤Б╤В╨░╤А╤В╨╛╨▓╨░╨╗ тАФ ╨┤╨╗╨╕╨╜╨╜╤Л╨╣
    classpath, ╤Г╤З╤В╤Г ╨╜╨░ ╨▒╤Г╨┤╤Г╤Й╨╡╨╡), `Done (0.278s)`, `*:25568`;
  - ╨║╨╗╨╕╨╡╨╜╤В `target/debug/horizon-client.exe` (╨▒╨╡╨╖ `HORIZON_GAME_VERSION`),
    ╤Б╨▓╨╡╨╢╨╕╨╡ `HORIZON_HOME`/`game-dir` ╨▓ `%TEMP%\opencode\qa-reg7`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - ╤Б╨╡╤А╨▓╨╡╤А: `HorizonQA logged in тАж joined the game`; `horizon-ctl state` тАФ
    `screen playing`, overworld, survival, ╨╕╨│╤А╨╛╨║ (-16.5,66,7.5), ╤В╨╕╨║╨╕ ╨╕╨┤╤Г╤В;
  - `horizon-ctl screenshot` 1280x720: ╨╗╨╡╤Б тАФ ╨┤╤Г╨▒╤Л, ╤В╤А╨░╨▓╨░, ╨┐╨╛╨┤╨║╨╛╤А╨╡╨╜╨╜╨░╤П ╨╖╨╡╨╝╨╗╤П,
    HUD (╤Б╨╡╤А╨┤╤Ж╨░, ╨╡╨┤╨░, ╤Е╨╛╤В╨▒╨░╤А, ╨┐╨╛╨┤╤Б╨║╨░╨╖╨║╨░ ╤Г╨┐╤А╨░╨▓╨╗╨╡╨╜╨╕╤П), ╤А╤Г╨║╨░ ╨╛╤В ╨┐╨╡╤А╨▓╨╛╨│╨╛ ╨╗╨╕╤Ж╨░;
    ╤Б╨╛╨╛╤В╨▓╨╡╤В╤Б╤В╨▓╤Г╨╡╤В `client26.png`. ╨Я╨╕╨╜ ╨╕ prepare 26.3 ╨╜╨╡ ╤В╤А╨╛╨╜╤Г╤В╤Л;
  - ╨║╨╗╨╕╨╡╨╜╤В ╨╖╨░╨║╤А╤Л╤В `horizon-ctl quit`, ╤Б╨╡╤А╨▓╨╡╤А тАФ `taskkill /PID тАж /T /F`;
    ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П ╨╜╨░ 25568 ╨╜╨╡ ╨╛╤Б╤В╨░╨╗╨╛╤Б╤М, ╤З╤Г╨╢╨╕╨╡ java (26344, 7836) ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨а╨╡╨▓╤М╤О main `34f6e95` ╨╕ `5d4a687`: ╨║╨╛╨┤╨╡╨║╨╕ `Name`/`Properties` ╨╕
  `nether_cave`, ╨╜╨╡╨╛╨▒╤П╨╖╨░╤В╨╡╨╗╤М╨╜╤Л╨╡ `cell_size_*` (4/8) ╨╕ ╨┐╨╡╤А╨╡╨╜╨╛╤Б `yScale` ╨▓
  `shape.y_scale` тАФ ╨┐╨╛ ╨┤╨░╨╜╨╜╤Л╨╝ ╤Б╨╛╨▓╨┐╨░╨┤╨░╤О╤В (canyon 3.0, cave uniform 0.1тАУ0.9,
  nether 0.5); ╨▓ `carvers.json` 1.21.11 ╨┐╨╛╤Б╨╗╨╡ ╤Б╨║╤А╨╕╨┐╤В╨░ `y_scale` ╨▓╨╜╤Г╤В╤А╨╕
  `shape`, ╨║╨░╨║ ╤З╨╕╤В╨░╨╡╤В ╨┤╨╡╨║╨╛╨┤╨╡╤А. ╨Ч╨░╨╝╨╡╤З╨░╨╜╨╕╨╡: ╤Г `nether_cave` ╨▓ ╤Б╨░╨╝╨╛╨╣ ╨╕╨│╤А╨╡
  ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╜╨╡╤В `y_scale`-╨┐╨╛╨╗╤П ╨▓ `CaveCarver` (╨┐╤А╨╡╨╢╨╜╨╕╨╣ ╤А╨░╨╖╤А╤Л╨▓ ╨┐╨░╤А╨╕╤В╨╡╤В╨░,
  ╨╜╨╡ ╤Н╤В╨░ ╨▓╨╡╤В╨║╨░).
- main ╨▓ `0b328a8` ╨╖╨░╨║╤А╤Л╨╗ ╤Н╤В╨░╨┐╤Л 1, 2 ╨╕ 4: ╨╛╨║╨╜╨╛ 1.21.11 ╨╜╨░ 25566, ╤Б╨║╤А╨╕╨╜╤И╨╛╤В╤Л
  `.local/main-plains-oak3.png` (╤А╨░╨▓╨╜╨╕╨╜╨░: ╤В╤А╨░╨▓╨░/╨┤╤Г╨▒/╨▓╨╛╨┤╨░) ╨╕
  `.local/main-forest1.png`; ╨░╤В╨╗╨░╤Б 1122 ╤Б╨╗╨╛╤П ╨╕╨╖ client jar, ╨╜╨╡ 26.3. ╨Ю╨╜ ╨╢╨╡
  ╤Г╨╢╨╡╤Б╤В╨╛╤З╨╕╨╗ `accepts_data_version` ╨┤╨╛ ╨▓╨╡╤А╤Б╨╕╨╕ ╨┐╤А╨╛╤Д╨╕╨╗╤П ╨╕ ╨┤╨╛╤А╨╡╨░╨╗╨╕╨╖╨╛╨▓╨░╨╗
  `--screenshot-after` (╨╛╨▒╨╡ тАФ ╨╖╨░╨╝╨╡╤В╨║╨╕ qa), ╨╖╨░╤В╨╡╨╝ ╨▓╨╗╨╕╨╗ `lane-qa` (`899328e`)
  ╨╕ `lane-net` (`746e5b0`) ╨╕ ╨┐╨╛╤Б╤В╨░╨▓╨╕╨╗ `╨Т╨б╨Б ╨У╨Ю╨в╨Ю╨Т╨Ю`. ╨Э╨╕╨╢╨╡ тАФ ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╤Н╤В╨╛╨│╨╛
  ╨┤╨╡╤А╨╡╨▓╨░ ╤Б╨▓╨╛╨╡╨╣ ╤Б╨▒╨╛╤А╨║╨╛╨╣ (╨┐╨╛╤А╤В 25568).

- ╨Я╤А╨╛╨│╨╛╨╜ 8 (╤Д╨╕╨╜╨░╨╗╤М╨╜╤Л╨╣). ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (`152bee5`, ╨▓ ╨╜╤С╨╝ `746e5b0`) ╨╕
  `master` (`6ea211e`, ╨▓ ╨╜╤С╨╝ main `0b328a8` ╨╕ ╤Б╨╗╨╕╤П╨╜╨╕╤П ╨╛╨▒╨╡╨╕╤Е ╨▓╨╡╤В╨╛╨║) тАФ ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В
  ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Н╤В╨╛╨╝ ╨┐╨╗╨░╨╜╨╡; ╤А╨░╨╖╨┤╨╡╨╗╤Л main/net/qa ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╤Л, `╨Т╨б╨Б ╨У╨Ю╨в╨Ю╨Т╨Ю` ╨╛╤Б╤В╨░╨▓╨╗╨╡╨╜╨╛
  ╨▓ ╨║╨╛╨╜╤Ж╨╡. ╨Ъ╨╛╨┤ ╤Б╨╗╨╕╤В ╨▒╨╡╨╖ ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓.
- ╨а╨╡╨▓╤М╤О `746e5b0`: ╨┐╤А╨╛╨▒╨╜╨╕╨║ `native_774_join` ╨▓ ╤И╨░╨│╨╡ break ╤В╨╡╨┐╨╡╤А╤М ╤И╨╗╤С╤В 26.3
  STOP (3), ╨║╨╛╤В╨╛╤А╤Л╨╣ `Native774::serverbound` ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨╕╤В ╨▓ 774 STOP (2), ╨░ ╨╜╨╡
  ABORT тАФ ╤А╨╛╨▓╨╜╨╛ ╨╖╨░╨╝╨╡╤З╨░╨╜╨╕╨╡ qa ╨╕╨╖ ╨┐╤А╨╛╨│╨╛╨╜╨░ 6; ╤В╨╡╤Б╤В ╤Б╨╛╨╛╤В╨▓╨╡╤В╤Б╤В╨▓╨╕╤П ╨┤╨╡╨╣╤Б╤В╨▓╨╕╨╣ ╨╜╨╡
  ╨╝╨╡╨╜╤П╨╗╤Б╤П.
- ╨а╨╡╨▓╤М╤О `0b328a8` (main): `accepts_data_version` ╤В╨╡╨┐╨╡╤А╤М ╨┐╤А╨╕╨╜╨╕╨╝╨░╨╡╤В ╤В╨╛╨╗╤М╨║╨╛
  ╨▓╨╡╤А╤Б╨╕╤О ╨╕╨│╤А╨░╤О╤Й╨╡╨│╨╛ ╨┐╤А╨╛╤Д╨╕╨╗╤П (26.3-╤В╨░╨▒╨╗╨╕╤Ж╨░ ╨┐╨╛╨┤ 1.21.11 ╨╕ ╨╜╨░╨╛╨▒╨╛╤А╨╛╤В ╨╛╤В╨▓╨╡╤А╨│╨░╨╡╤В╤Б╤П;
  ╤В╨╡╤Б╤В ╨╛╨▒╨╜╨╛╨▓╨╗╤С╨╜ тАФ ╤Н╤В╨╛ ╨╝╨╛╤П ╨╖╨░╨╝╨╡╤В╨║╨░ ╨┐╤А╨╛╨│╨╛╨╜╨░ 5). `--screenshot-after N`
  ╨┤╨╛╤А╨╡╨░╨╗╨╕╨╖╨╛╨▓╨░╨╜: ╨╛╨┤╨╕╨╜ ╤Б╨╜╨╕╨╝╨╛╨║ ╤З╨╡╤А╨╡╨╖ N ╤Б╨╡╨║╤Г╨╜╨┤ ╨┐╨╛╤Б╨╗╨╡ ╨┐╨╡╤А╨▓╨╛╨│╨╛ ╨║╨░╨┤╤А╨░ ╨╝╨╕╤А╨░, ╨┐╤Г╤В╤М ╨▓
  ╨╗╨╛╨│; ╨╛╨┐╤Ж╨╕╤П ╨▓ `--help`.
- ╨б╨▒╨╛╤А╨║╨░ ╤Б╨╗╨╕╤В╨╛╨│╨╛ ╨┤╨╡╤А╨╡╨▓╨░: `cargo build -p horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`) тАФ `Finished` ╨╖╨░ 1╨╝50╤Б.
- **╨н╤В╨░╨┐ 4 ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜ ╨╜╨░ ╤Н╤В╨╛╨╝ ╨┤╨╡╤А╨╡╨▓╨╡ ╤Б╨▓╨╛╨╡╨╣ ╤Б╨▒╨╛╤А╨║╨╛╨╣** (╨┐╨╛╤А╤В 25568, ╤Б╨╡╤А╨▓╨╡╤А
  1.21.11 ╨╕╨╖ `.local/1.21.11-qa-25568`, Java 21, offline, creative, `QAProbe`
  op; RCON 25577 ╨╖╨░╨╜╤П╤В ╤З╤Г╨╢╨╛╨╣ lane тАФ ╤В╨╛╨╗╤М╨║╨╛ ╨┐╤А╨╡╨┤╤Г╨┐╤А╨╡╨╢╨┤╨╡╨╜╨╕╨╡):
  - ╨║╨╗╨╕╨╡╨╜╤В ╤Б `HORIZON_GAME_VERSION=1.21.11` ╨╕
    `--resources .local/horizon-client/1.21.11`: ┬лresources loaded in 27.3s;
    29671 block states, 1505 items, 65 biomes┬╗, ┬лblock sprites: 1122 layers
    at 32 px┬╗, ┬лJoining 127.0.0.1:25568 as a 1.21.11 server┬╗; ╨╜╨╕ `adapt()`,
    ╨╜╨╕ ╨┐╨░╨┐╨║╨╕ 26.3;
  - `horizon-ctl state` тАФ `screen playing`, creative, 213 ╤З╨░╨╜╨║╨╛╨▓,
    `decode_errors:0`; `status.server.entities` тАФ 15 ╨▓╨╕╨┤╨╛╨▓ (armadillo, bat,
    chest_minecart, chicken, creeper, enderman, glow_squid, item, nautilus,
    pig, sheep, skeleton, spider, squid, zombie);
  - ╤Н╤В╨░╨┐ 5 ╨╜╨░ ╤Н╤В╨╛╨╝ ╨╢╨╡ ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╨╕: ╤З╨░╤В `<QAProbe> qa 774 window ok`, `/list`,
    `/give @s diamond 2` тАФ ╤Б╨╡╤А╨▓╨╡╤А ╨┤╨░╨╗ ┬лDiamonds!┬╗, ╨┐╤А╨╡╨┤╨╝╨╡╤В╤Л ╨▓ ╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╨╡
    (2 ╨░╨╗╨╝╨░╨╖╨░ + 64 ╨║╨░╨╝╨╜╤П); `place` ╨╜╨╡ ╨╜╨░╤И╤С╨╗ ╨▓╨╕╨┤╨╕╨╝╨╛╨╣ ╨│╤А╨░╨╜╨╕ ╨▓ ╤В╤А╨░╨▓╨╡ тАФ ╤Н╤В╨╛
    ╨│╨╡╨╛╨╝╨╡╤В╤А╨╕╤П ╨┐╨╗╨╛╤Й╨░╨┤╨║╨╕, ╨╜╨╡ ╨║╨╛╨┤╨╡╨║ (╤Г╤Б╤В╨░╨╜╨╛╨▓╨║╨░/╨╗╨╛╨╝╨░╨╜╨╕╨╡ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л net ╨▓ ╨╛╨║╨╜╨╡);
  - `--screenshot-after 15` ╤Б╤А╨░╨▒╨╛╤В╨░╨╗: `Horizon: screenshot after 15 s:
    тАжgame\screenshots\2026-11-16_15.04.16.png`; ╨║╨░╨┤╤А 1280x720 тАФ ╤В╤А╨░╨▓╨░,
    ╨▓╤Л╤Б╨╛╨║╨╕╨╣ ╨┤╤Г╨▒, ╨║╨░╨╝╨╡╨╜╤М ╨▓ ╤А╤Г╨║╨╡ ╨╕╨╖ ╤А╨╡╤Б╤Г╤А╤Б╨╛╨▓ 1.21.11 (╨╜╨╡ 26.3);
  - ╨╖╨░╨║╤А╤Л╤В╨╛: `quit`, ╤Б╨╡╤А╨▓╨╡╤А `taskkill /PID тАж /T /F`, ╤Б╨╗╤Г╤И╨░╤В╨╡╨╗╤П ╨╜╨░ 25568 ╨╜╨╡╤В.
- **╨н╤В╨░╨┐ 6 ╨┐╨╡╤А╨╡╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜ ╨╜╨░ ╤Н╤В╨╛╨╝ ╨╢╨╡ ╨▒╨╕╨╜╨░╤А╨╡**: ╤Б╨╡╤А╨▓╨╡╤А 26.3
  (`.local/vanilla-26.3-qa`, Zulu 25, 25568), ╨║╨╗╨╕╨╡╨╜╤В ╨▒╨╡╨╖
  `HORIZON_GAME_VERSION`: ┬лresources loaded in 3.3s; 35723 block states,
  1658 items, 67 biomes┬╗, `screen playing`, survival, `HorizonQA joined`;
  `--screenshot-after 12` ╨┤╨░╨╗ ╨║╨░╨┤╤А ╨╗╨╡╤Б╨░ (╨┤╤Г╨▒╤Л, ╤В╤А╨░╨▓╨░, HUD, ╤А╤Г╨║╨░) тАФ ╨║╨░╨║
  `client26.png`; ╨┐╨╕╨╜/prepare 26.3 ╨╜╨╡ ╤В╤А╨╛╨╜╤Г╤В╤Л. ╨б╨╡╤А╨▓╨╡╤А ╨╕ ╨║╨╗╨╕╨╡╨╜╤В ╨╖╨░╨║╤А╤Л╤В╤Л,
  ╤З╤Г╨╢╨╕╨╡ java (26344, 7836) ╨╕ ╤З╤Г╨╢╨╛╨╣ `horizon-client` (11588) ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨в╨╡╤Б╤В╤Л ╨┐╨╛╤Б╨╗╨╡ ╤Д╨╕╨╜╨░╨╗╤М╨╜╤Л╤Е ╤Б╨╗╨╕╤П╨╜╨╕╨╣: `horizon-protocol --lib` тАФ 496 passed,
  1 ignored; `horizon-core --lib` тАФ 163 passed, 4 ignored (╨▓╨║╨╗╤О╤З╨░╤П
  `profile::тАжonly_the_playing_profile_versions_are_accepted`); ╨┐╤А╨╕╨╝╨╡╤А
  `native_774_join` ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В╤Б╤П; ╨┐╤А╨╛╨│╨╛╨╜╤Л `world` (510 passed, 3 ignored) ╨╕
  `items` (128 passed, 2 ignored) тАФ ╤В╨╛╨│╨╛ ╨╢╨╡ ╨┤╨╡╤А╨╡╨▓╨░ ╨▓╤Л╤И╨╡; `rustfmt --check`
  ╨╜╨░ ╨╖╨░╤В╤А╨╛╨╜╤Г╤В╤Л╤Е ╤Д╨░╨╣╨╗╨░╤Е ╤З╨╕╤Б╤В (╤Г `game.rs` тАФ ╤В╨╛╨╗╤М╨║╨╛ ╤Б╤В╨░╤А╤Л╨╣ `android_ime.rs`).
- ╨Ш╤В╨╛╨│: ╤Н╤В╨░╨┐╤Л 1тАУ6 ╨╖╨░╨║╤А╤Л╤В╤Л ╨╕ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л; master `6ea211e` ╤Г╨╢╨╡ ╨╜╨╡╤Б╤С╤В
  `╨Т╨б╨Б ╨У╨Ю╨в╨Ю╨Т╨Ю`. ╨е╨▓╨╛╤Б╤В lane-qa (╤Н╤В╨╛╤В ╨║╨╛╨╝╨╝╨╕╤В тАФ ╤В╨╡╤Б╤В╤Л ╨╕ ╤Д╨╕╨╜╨░╨╗╤М╨╜╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░)
  ╨│╨╛╤В╨╛╨▓ ╨║ ╨┐╨╛╤Б╨╗╨╡╨┤╨╜╨╡╨╝╤Г ╤Б╨╗╨╕╤П╨╜╨╕╤О ╨▓ master.


- ╨Я╤А╨╛╨│╨╛╨╜ 9 (╤Н╤В╨░╨┐ 7, ╨┐╤Г╨╜╨║╤В 8 тАФ ╤Д╨╕╨╖╨╕╨║╨░). ╨б╨╗╨╕╤П╨╜╨╕╤П: `lane-net` (`b424ebc`) ╨╕ master
  (`5df19c2`) ╨▓╨╗╨╕╤В╤Л; ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Н╤В╨╛╨╝ ╨┐╨╗╨░╨╜╨╡ (╤Б╤В╤А╨╛╨║╨╕ ╤Н╤В╨░╨┐╨░ 7 ╤Б╨╛╨▓╨┐╨░╨┤╨░╨╗╨╕,
  ╨▓╨╖╤П╤В╨░ ╨▓╨╡╤А╤Б╨╕╤П master ╤Б ╨┐╤Г╨╜╨║╤В╨╛╨╝ 9). ╨Ъ╨╛╨┤ ╤Б╨╗╨╕╤В ╨▒╨╡╨╖ ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╨╛╨▓.
- ╨Ф╨╕╨░╨│╨╜╨╛╤Б╤В╨╕╨║╨░ ╨▓ ╨╛╨║╨╜╨╡ (╤Б╨╡╤А╨▓╨╡╤А 1.21.11, ╨┐╨╛╤А╤В 25568, ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11, ╤А╨╡╤Б╤Г╤А╤Б╤Л
  `.local/horizon-client/1.21.11`; ╨┐╨╛╤А╤В ╨┤╨╡╤А╨╢╨░╨╗ ╨╝╨╛╨╣ ╨╢╨╡ ╤Б╤В╨░╤А╤Л╨╣ java тАФ ╨╖╨░╨║╤А╤Л╤В ╨┐╨╛
  PID, ╨╖╨░╤В╨╡╨╝ ╤Б╨╡╤А╨▓╨╡╤А ╨┐╨╛╨┤╨╜╤П╨╗╤Б╤П):
  - ╤Б╨║╨╛╤А╨╛╤Б╤В╤М: `move forward 2` тАФ 8.38тАУ8.58 ╨▒╨╗╨╛╨║╨╛╨▓ ╨╖╨░ 2.11тАУ2.14 ╤Б (4.0тАУ4.3 ╨▒/╤Б),
    ╨║╨░╨║ ╨▓╨░╨╜╨╕╨╗╤М; `back`/`left` ╤В╨╡ ╨╢╨╡; ╤Б╨┐╤А╨╕╨╜╤В ╤Г╨┤╨╡╤А╨╢╨░╨╜╨╕╨╡╨╝ ControlLeft тАФ 13.34
    ╨▒╨╗╨╛╨║╨░ ╨╖╨░ 2.3 ╤Б (5.8 ╨▒/╤Б); ╨┐╤А╤Л╨╢╨╛╨║ тАФ ╨▓╨╡╤А╤И╨╕╨╜╨░ +1.252 (╨▓╨░╨╜╨╕╨╗╤М╨╜╤Л╨╡ 0.42/0.08/
    0.98), ╨│╤А╨░╨▓╨╕╤В╨░╤Ж╨╕╤П ╨╕ ╨┐╤А╨╕╨╖╨╡╨╝╨╗╨╡╨╜╨╕╨╡ ╨▓╨╡╤А╨╜╤Л╨╡. ╨в╨╛ ╨╡╤Б╤В╤М ╤Б╨║╨╛╤А╨╛╤Б╤В╤М, ╨┐╤А╤Л╨╢╨╛╨║ ╨╕
    ╨│╤А╨░╨▓╨╕╤В╨░╤Ж╨╕╤П ╤Б╨╛╨▓╨┐╨░╨┤╨░╤О╤В ╤Б ╨▓╨░╨╜╨╕╨╗╨╛╨╣ 1.21.11.
  - ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╕ ╨▒╤Л╨╗╨╕ ╨╜╨╡╨▓╨╡╤А╨╜╤Л╨╡, ╨╕ ╤Н╤В╨╛ ╨╕ ╨╡╤Б╤В╤М ┬л╨║╤А╨╕╨▓╤Л╨╡┬╗: ╤Б╤В╨░╤А╤Л╨╣
    `cached-collision.nbt` ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11 ╤Б╨╛╨┤╨╡╤А╨╢╨░╨╗ ╤В╨╛╨╗╤М╨║╨╛ ╨┤╨▓╨╡
    ╨║╨░╨╜╨╛╨╜╨╕╤З╨╡╤Б╨║╨╕╨╡ ╤Д╨╛╤А╨╝╤Л (╨┐╤Г╤Б╤В╨╛ ╨╕ ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒). ╨Т ╨╛╨┤╨╕╨╜╨╛╤З╨╜╨╛╨╣ ╨╕╨│╤А╨╡ (headless,
    ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11) ╨╕╨│╤А╨╛╨║ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╨╗ ╤Б╨║╨▓╨╛╨╖╤М ╨╖╨░╨▒╨╛╤А ╨╕ ╤Г╨┐╨╕╤А╨░╨╗╤Б╤П ╨▓ ╨┐╨╗╨╕╤В╤Г ╨║╨░╨║ ╨▓
    ╨┐╨╛╨╗╨╜╤Л╨╣ ╨▒╨╗╨╛╨║ (╨╜╨╡ ╨╖╨░╤Е╨╛╨┤╨╕╨╗ ╨╜╨░ ╨┐╨╛╨╗╨╛╨▓╨╕╨╜╨╜╤Г╤О ╨▓╤Л╤Б╨╛╤В╤Г), ╨░ ╨╜╨░ ╨▓╤Л╨┤╨╡╨╗╨╡╨╜╨╜╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡
    ╨║╨╗╨╕╨╡╨╜╤В╤Б╨║╨╛╨╡ ╨┐╤А╨╡╨┤╤Б╨║╨░╨╖╨░╨╜╨╕╨╡ ╤А╨░╤Б╤Е╨╛╨┤╨╕╨╗╨╛╤Б╤М ╤Б ╨╜╨░╤Б╤В╨╛╤П╤Й╨╡╨╣ ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╡╨╣ ╤Б╨╡╤А╨▓╨╡╤А╨░ тАФ
    ╨╛╤В╤Б╤О╨┤╨░ ╤А╤Л╨▓╨║╨╕/╨╖╨░╤Б╤В╤А╨╡╨▓╨░╨╜╨╕╤П ╨▓ ╨╛╨║╨╜╨╡.
- ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛ ╨▓ `tools/gen_1211_tables.py` (╨╖╨╛╨╜╨░ main, ╨╜╨╛ ╨┐╤Г╨╜╨║╤В 8 тАФ ╨╝╨╛╨╣;
  ╨┐╤А╨░╨▓╨║╨░ ╤В╨╛╨╗╤М╨║╨╛ ╨▓ ╤Б╨╡╨║╤Ж╨╕╨╕ ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╣, ╨╛╤Б╤В╨░╨╗╤М╨╜╤Л╨╡ ╨▓╤Л╤Е╨╛╨┤╤Л ╤Б╨║╤А╨╕╨┐╤В╨░ ╨╜╨╡ ╨╝╨╡╨╜╤П╤О╤В╤Б╤П):
  - `cached-collision.nbt` ╤В╨╡╨┐╨╡╤А╤М per-state: ╤Д╨╛╤А╨╝╨░ ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В╤Б╤П ╨╕╨╖ ╨│╨╡╨╛╨╝╨╡╤В╤А╨╕╨╕
    ╨╝╨╛╨┤╨╡╨╗╨╡╨╣ ╨▒╨╗╨╛╨║╨░ (`variants`/`multipart` ╤Б ╤Г╤Б╨╗╨╛╨▓╨╕╤П╨╝╨╕ ╨┐╨╛ ╤Б╨▓╨╛╨╣╤Б╤В╨▓╨░╨╝ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П,
    ╨┐╨╛╨▓╨╛╤А╨╛╤В╤Л `x`/`y` ╨╜╨░ ╤З╨╡╤В╨▓╨╡╤А╤В╤М), ╨║╨░╨║ ╨╡╤С ╨▓╤Л╨▒╨╕╤А╨░╨╡╤В `BlockStateModelLoader`;
    ╨┐╤Г╤Б╤В╨╛ ╨╕ ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒ ╨╛╤Б╤В╨░╤О╤В╤Б╤П ╨║╨░╨╜╨╛╨╜╨╕╤З╨╡╤Б╨║╨╕╨╝╨╕ ╤Д╨╛╤А╨╝╨░╨╝╨╕ 0/1, ╨╛╤Б╤В╨░╨╗╤М╨╜╤Л╨╡ тАФ
    ╨╜╨╡╨║╨░╨╜╨╛╨╜╨╕╤З╨╡╤Б╨║╨╕╨╡ mixed-grid 1/16 (`canonical: 0`, `occupied`, ╨║╨╛╨╛╤А╨┤╨╕╨╜╨░╤В╤Л).
  - `NO_COLLISION_TYPES` тАФ ╤Б╨╡╨╝╨╡╨╣╤Б╤В╨▓╨░, ╤Г ╨║╨╛╤В╨╛╤А╤Л╤Е `getCollisionShape` ╨┐╤Г╤Б╤В ╨┐╤А╨╕
    ╨╜╨░╤А╨╕╤Б╨╛╨▓╨░╨╜╨╜╨╛╨╣ ╨╝╨╛╨┤╨╡╨╗╨╕ (╤Ж╨▓╨╡╤В╤Л, ╤В╤А╨░╨▓╨░, ╤Б╨░╨╢╨╡╨╜╤Ж╤Л, ╤Д╨░╨║╨╡╨╗╤Л, ╨╗╨╕╨░╨╜╤Л, ╤А╨╡╨╗╤М╤Б╤Л,
    ╨┐╤А╨╛╨▓╨╛╨┤, ╨║╤Г╨╗╤М╤В╤Г╤А╤Л, ╨│╤А╨╕╨▒╤Л, ╨▓╨╛╨┤╨╛╤А╨╛╤Б╨╗╨╕ ╨╕ ╤В.╨┐.).
  - ╨Т ╨╕╤В╨╛╨│╨╡ 548 ╤Д╨╛╤А╨╝ ╨▓╨╝╨╡╤Б╤В╨╛ ╨┤╨▓╤Г╤Е: ╨┐╨╗╨╕╤В╤Л (╨╜╨╕╨╖/╨▓╨╡╤А╤Е/╨┤╨▓╨╛╨╣╨╜╨░╤П), ╤Б╤В╤Г╨┐╨╡╨╜╨╕ (24 ╤Д╨╛╤А╨╝╤Л),
    ╨╖╨░╨▒╨╛╤А╤Л ╨┐╨╛ ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╤П╨╝ (16), ╤Б╤В╨╡╨╜╤Л, ╨┐╨░╨╜╨╡╨╗╨╕, ╨┤╨▓╨╡╤А╨╕, ╨╗╤О╨║╨╕, ╤Б╨╗╨╛╨╕ ╤Б╨╜╨╡╨│╨░
    (1/16 ╨║╨░╨╢╨┤╤Л╨╣), ╨║╨╛╨▓╤А╤Л, ╨║╨░╨║╤В╤Г╤Б 15/16 ╨╕ ╤В.╨┤.
  - ╨д╨░╨╣╨╗ ╨┐╨╡╤А╨╡╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╨╜ ╨▓ `.local/horizon-client/1.21.11`
    (`cached-collision.nbt` ╨╕ `worldgen/blocks/cached-collision.nbt`,
    `cached-support.nbt`); ╤Н╤В╨╛ `.local`, ╨▓ git ╨╜╨╡ ╨┐╨╛╨┐╨░╨┤╨░╨╡╤В.
- ╨Я╤А╨╛╨▓╨╡╤А╨╡╨╜╨╛ ╨▓ ╨╛╨┤╨╕╨╜╨╛╤З╨╜╨╛╨╣ ╨╕╨│╤А╨╡ (headless, ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11, ╤А╨╡╤Б╤Г╤А╤Б╤Л ╤Б ╨╜╨╛╨▓╤Л╨╝
  ╤Д╨░╨╣╨╗╨╛╨╝): ╨╖╨░╨▒╨╛╤А ╨╛╤Б╤В╨░╨╜╨░╨▓╨╗╨╕╨▓╨░╨╡╤В ╨╜╨░ ╨│╤А╨░╨╜╨╕ ╤Б╤В╨╛╨╗╨▒╨░ (╤Ж╨╡╨╜╤В╤А z=3.07 ╤Г ╨▒╨╗╨╛╨║╨░ z=3),
  ╨╜╨╕╨╢╨╜╤П╤П ╨┐╨╗╨╕╤В╨░ ╨┐╨╛╨┤╨╜╨╕╨╝╨░╨╡╤В ╨╜╨░ y=101.5, ╨╜╨╕╨╢╨╜╤П╤П ╤Б╤В╤Г╨┐╨╡╨╜╤М тАФ 101 тЖТ 101.5 тЖТ 102,
  ╤Б╨╗╨╛╨╕ ╤Б╨╜╨╡╨│╨░ 1/16, ╤В╤А╨░╨▓╨░/╨║╨░╨╝╨╡╨╜╤М тАФ ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒, ╤А╨░╤Б╤В╨╡╨╜╨╕╤П ╨┐╤А╨╛╤Е╨╛╨┤╤П╤В╤Б╤П.
- `horizon-ctl move --sprint/--sneak` ╨╜╨╡ ╨┐╤А╨╕╨╝╨╡╨╜╤П╨╗ ╤Д╨╗╨░╨│╨╕: ╨░╨│╨╡╨╜╤В ╨╢╨╝╤С╤В
  ControlLeft/ShiftLeft, ╨░ `sync_toggle` ╤Б╨╜╨╕╨╝╨░╨╗ ╨╕╤Е ╨┐╤А╨╕ ╨╗╤О╨▒╨╛╨╝ ╤Б╨╛╨▒╤Л╤В╨╕╨╕
  ╨╝╨╛╨┤╨╕╤Д╨╕╨║╨░╤В╨╛╤А╨╛╨▓. ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛: `HeldKeys::remove_unless_held_by` (╤В╨╡╤Б╤В
  `a_mapping_latch_does_not_release_an_agents_key`) ╨╕ `sync_toggle` ╨╜╨╡
  ╨╛╤В╨┐╤Г╤Б╨║╨░╨╡╤В ╨║╨╗╤О╤З, ╨║╨╛╤В╨╛╤А╤Л╨╣ ╨┤╨╡╤А╨╢╨╕╤В `Source::Agent`. ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╤Б╨▒╨╛╤А╨║╨╕ ╨╛╤В╨╗╨╛╨╢╨╡╨╜╨░:
  ╨╝╨░╤И╨╕╨╜╨░ ╤Б╨╜╨╛╨▓╨░ ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╨┐╨░╨╝╤П╤В╤М (`horizon-world`: `memory allocation ...
  failed`).
- ╨Ф╨░╨╗╤М╤И╨╡: ╤Б╨╛╨▒╤А╨░╤В╤М ╨║╨╗╨╕╨╡╨╜╤В ╨┐╨╛╤Б╨╗╨╡ ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╨╡╨╜╨╕╤П ╨┐╨░╨╝╤П╤В╨╕, ╤Б╨╜╤П╤В╤М ╨╛╨║╨╜╨╛-╤Б╨║╤А╨╕╨╜╤И╨╛╤В
  ╨┐╤Г╨╜╨║╤В╨░ 8 (╨╖╨░╨▒╨╛╤А/╨┐╨╗╨╕╤В╨░/╤Б╤В╤Г╨┐╨╡╨╜╤М), ╨╖╨░╤В╨╡╨╝ ╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 ╨╕ ╨╛╨║╨╜╨╛-╨┐╤А╨╛╨▓╨╡╤А╨║╨╕
  ╨╛╤Б╤В╨░╨╗╤М╨╜╤Л╤Е ╨┐╤Г╨╜╨║╤В╨╛╨▓ 1тАУ7, 9, ╨║╨╛╨│╨┤╨░ main ╨╕ net ╨╖╨░╨║╤А╨╛╤О╤В ╤Б╨▓╨╛╨╕.


- ╨Я╤А╨╛╨│╨╛╨╜ 10 (╤Н╤В╨░╨┐ 7, ╨┐╤Г╨╜╨║╤В 8). ╨б╨╗╨╕╤П╨╜╨╕╤П: master `aa8de9b` (╨▓ ╨╜╤С╨╝ ╤В╨╛╨╗╤М╨║╨╛
  ╤Б╨╗╨╕╤П╨╜╨╕╤П ╨▓╨╡╤В╨╛╨║) ╨▓╨╗╨╕╤В; ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В ╨▒╤Л╨╗ ╨▓ ╤Н╤В╨╛╨╝ ╨┐╨╗╨░╨╜╨╡, ╨┐╨╛╤В╨╛╨╝╤Г ╤З╤В╨╛ master ╤В╨╡╨┐╨╡╤А╤М
  ╤Е╤А╨░╨╜╨╕╤В ╨╡╨│╨╛ ╨▓ UTF-16 (╨║╤В╨╛-╤В╨╛ ╨╖╨░╨┐╨╕╤Б╨░╨╗ ╤З╨╡╤А╨╡╨╖ PowerShell) тАФ git ╤Б╤З╨╕╤В╨░╨╡╤В ╤Д╨░╨╣╨╗
  ╨▒╨╕╨╜╨░╤А╨╜╤Л╨╝. ╨а╨░╨╖╤А╨╡╤И╨╡╨╜╨╛: ╤Б╨╛╨┤╨╡╤А╨╢╨╕╨╝╨╛╨╡ master ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╨╛, ╨╝╨╛╨╣ ╤А╨░╨╖╨┤╨╡╨╗ ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜, ╤Д╨░╨╣╨╗
  ╨╖╨░╨┐╨╕╤Б╨░╨╜ ╨╛╨▒╤А╨░╤В╨╜╨╛ ╨▓ UTF-8+CRLF (╨▓ git ╨╛╨╜ ╤Б╨╜╨╛╨▓╨░ ╤В╨╡╨║╤Б╤В╨╛╨▓╤Л╨╣). ╨Ч╨░╨╝╨╡╤В╨║╨░ main/net:
  ╨╜╨╡ ╨┐╨╕╤Б╨░╤В╤М ╨┐╨╗╨░╨╜ ╤З╨╡╤А╨╡╨╖ `Set-Content`/`Out-File` ╨▒╨╡╨╖ `-Encoding utf8`, ╨╕╨╜╨░╤З╨╡
  ╤Б╨╜╨╛╨▓╨░ UTF-16.
- ╨н╤В╨░╨┐ 6 (26.3) ╨┐╨╡╤А╨╡╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜ ╨╜╨░ ╤Н╤В╨╛╨╝ ╨┤╨╡╤А╨╡╨▓╨╡, ╨┐╨╛╤А╤В 25568: ╤Б╨╡╤А╨▓╨╡╤А 26.3
  (`.local/vanilla-26.3-qa`, Java 25, `-Xmx512M -XX:+UseSerialGC`,
  `ActiveProcessorCount=2` тАФ ╨┐╤А╨╕ ╨╛╨▒╤Л╤З╨╜╨╛╨╝ `-Xmx1G` JVM ╤Г╨╝╨╕╤А╨░╨╡╤В ╨╛╤В native OOM
  ╨╜╨░ ╤Н╤В╨╛╨╣ ╨╝╨░╤И╨╕╨╜╨╡), ╨║╨╗╨╕╨╡╨╜╤В ╨▒╨╡╨╖ `HORIZON_GAME_VERSION`: ┬лresources loaded in
  3.6s; 35723 block states, 1658 items, 67 biomes┬╗, ╨▓╤Е╨╛╨┤ `QAProbe`, survival;
  ╤Б╨╜╨╕╨╝╨╛╨║ тАФ ╨╗╨╡╤Б (╨┤╤Г╨▒╤Л, ╨╗╨╕╤Б╤В╨▓╨░, ╤В╤А╨░╨▓╨░), HUD (╤Б╨╡╤А╨┤╤Ж╨░, ╨╡╨┤╨░, ╤Е╨╛╤В╨▒╨░╤А), ╤А╤Г╨║╨░; ╨║╨░╨║
  `client26.png`. ╨Я╨╕╨╜ 26.3 ╨╜╨╡ ╤В╤А╨╛╨╜╤Г╤В.
- ╨Я╤Г╨╜╨║╤В 8, ╤З╤В╨╛ ╤Г╨╢╨╡ ╨▓╨╡╤А╨╜╨╛ (╨╖╨░╨╝╨╡╤А╤Л ╨▓ ╨╛╨║╨╜╨╡ ╨╕ headless, ╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11):
  ╤Е╨╛╨┤╤М╨▒╨░ 8.37тАУ8.58 ╨▒╨╗╨╛╨║╨░ ╨╖╨░ 2.1 ╤Б, ╨╜╨░╨╖╨░╨┤/╨▓╨╗╨╡╨▓╨╛ ╤В╨░╨║ ╨╢╨╡; ╤Б╨┐╤А╨╕╨╜╤В ╤Г╨┤╨╡╤А╨╢╨░╨╜╨╕╨╡╨╝
  ControlLeft 13.34 ╨╖╨░ 2.3 ╤Б; ╨┐╤А╤Л╨╢╨╛╨║ +1.252; ╨│╤А╨░╨▓╨╕╤В╨░╤Ж╨╕╤П/╨┐╤А╨╕╨╖╨╡╨╝╨╗╨╡╨╜╨╕╨╡ ╨║╨░╨║
  ╨▓╨░╨╜╨╕╨╗╤М. ╨Ъ╨╛╨╗╨╗╨╕╨╖╨╕╨╕: ╨┐╨╗╨╕╤В╤Л (╨╜╨╕╨╖/╨▓╨╡╤А╤Е/╨┤╨▓╨╛╨╣╨╜╨░╤П), ╤Б╤В╤Г╨┐╨╡╨╜╨╕ (24 ╤Д╨╛╤А╨╝╤Л), ╨╖╨░╨▒╨╛╤А╤Л ╨┐╨╛
  16 ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╨╕╤П╨╝, ╤Б╨╗╨╛╨╕ ╤Б╨╜╨╡╨│╨░ 1/16, ╤А╨░╤Б╤В╨╡╨╜╨╕╤П ╨┐╤Г╤Б╤В╤Л тАФ ╨▓╤Б╤С ╨╕╨╖ ╨╝╨╛╨┤╨╡╨╗╨╡╨╣ ╨▒╨╗╨╛╨║╨░
  (`tools/gen_1211_tables.py`, `cached-collision.nbt`: 548 ╤Д╨╛╤А╨╝ ╨▓╨╝╨╡╤Б╤В╨╛ ╨┤╨▓╤Г╤Е,
  ╨║╨╛╨╛╤А╨┤╨╕╨╜╨░╤В╤Л ╤Б╨╢╨░╤В╤Л ╨┤╨╛ ╨┐╨╗╨╛╤Б╨║╨╛╤Б╤В╨╡╨╣ ╨╕╨╖╨╝╨╡╨╜╨╡╨╜╨╕╤П).
- ╨Ю╤Б╤В╨░╤С╤В╤Б╤П ╨╛╨┤╨╕╨╜ ╨┤╨╡╤Д╨╡╨║╤В ╨┐╤Г╨╜╨║╤В╨░ 8: ╨╜╨░ **╨╜╨╕╨╢╨╜╤О╤О ╨┐╨╗╨╕╤В╤Г** ╨╕╨│╤А╨╛╨║ ╨╖╨░╤Е╨╛╨┤╨╕╤В (y=+0.5),
  ╨╜╨╛ ╤Г ╨║╤А╨░╤П ╨╛╤Б╤В╨░╨╜╨░╨▓╨╗╨╕╨▓╨░╨╡╤В╤Б╤П ╨╕ ╤Б╨┐╨╛╨╗╨╖╨░╨╡╤В ╨╜╨░╨╖╨░╨┤ (`z` 2.93 тЖТ 2.83 ╨╖╨░ 10 ╤В╨╕╨║╨╛╨▓ ╨┐╤А╨╕
  ╨╖╨░╨╢╨░╤В╨╛╨╝ W); ╤В╨░╨║ ╨╕ ╨╜╨░ ╨▓╤Л╨┤╨╡╨╗╨╡╨╜╨╜╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡ 1.21.11, ╨╕ ╨▓ ╨╛╨┤╨╕╨╜╨╛╤З╨╜╨╛╨╣ ╨╕╨│╤А╨╡. ╨Э╨░
  ╤В╨╛╨╝ ╨╢╨╡ ╤В╨╡╤Б╤В╨╡ 26.3 (╤В╨░ ╨╢╨╡ ╤Б╨▒╨╛╤А╨║╨░ ╨║╨╗╨╕╨╡╨╜╤В╨░, creative `QA263Phys`) ╨╕╨│╤А╨╛╨║
  ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В ╨┐╨╗╨╕╤В╤Г ╨╕ ╨╕╨┤╤С╤В ╨┤╨░╨╗╤М╤И╨╡ (y 101.5 тЖТ 101). ╨п╨┤╤А╨╛ ╨┤╨▓╨╕╨╢╨╡╨╜╨╕╤П
  (`resolve_step_movement`) ╨┤╨╗╤П ╨╛╨▒╨╛╨╕╤Е ╨▓╨░╤А╨╕╨░╨╜╤В╨╛╨▓ ╤Д╨╛╤А╨╝╤Л (26.3 cube-╨╝╨╡╤В╨░╨┤╨░╨╜╨╜╤Л╨╡
  `[0, 0.5, 1]` ╨╕ ╨╜╨░╤И ╤Б╨╢╨░╤В╤Л╨╣ `[0, 0.5]`) ╨┤╨░╤С╤В ╨╛╨┤╨╕╨╜╨░╨║╨╛╨▓╤Л╨╣ ╤А╨╡╨╖╤Г╨╗╤М╤В╨░╤В тАФ ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜
  ╤В╨╡╤Б╤В `a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  (`cargo test -p horizon-core --lib geometry::movement` тАФ 7/7). ╨Ч╨╜╨░╤З╨╕╤В
  ╤А╨░╨╖╨╜╨╕╤Ж╨░ ╨▓╨╜╨╡ ╤П╨┤╤А╨░: ╤И╨░╨│/╨╖╨░╨┐╤А╨╛╤Б ╤Д╨╛╤А╨╝╤Л ╤Г ╨┐╨╡╤А╨╡╨╝╨╡╤Й╤С╨╜╨╜╨╛╨╣ ╤Д╨╛╤А╨╝╤Л ╨▓ ╨╕╨│╤А╨╛╨▓╨╛╨╝ ╨┐╤Г╤В╨╕ ╨╕╨╗╨╕
  ╤Б╨▓╨╡╤А╨║╨░ ╤Б ╤Б╨╡╤А╨▓╨╡╤А╨╛╨╝. ╨б╨╗╨╡╨┤╤Г╤О╤Й╨╕╨╣ ╤И╨░╨│ тАФ ╨╕╨╜╤Б╤В╤А╤Г╨╝╨╡╨╜╤В╨╕╤А╨╛╨▓╨░╤В╤М `motion.rs` (╨╗╨╛╨│
  ╨║╨░╨╜╨┤╨╕╨┤╨░╤В╨╛╨▓ ╤И╨░╨│╨░ ╨╕ ╤Б╨╛╨▒╤А╨░╨╜╨╜╤Л╤Е ╤Д╨╛╤А╨╝) ╨╕ ╨┐╨╡╤А╨╡╤Б╨╛╨▒╤А╨░╤В╤М ╨║╨╗╨╕╨╡╨╜╤В; ╤Б╨▒╨╛╤А╨║╨░ ╤Б╨╡╨╣╤З╨░╤Б
  ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ ╨┐╨░╨╝╤П╤В╤М ╨╝╨░╤И╨╕╨╜╤Л (`horizon-world`/`horizon-client-render`, native
  OOM ╤Г rustc ╨╕ java ╨┐╤А╨╕ ╨╢╨╕╨▓╤Л╤Е ╤З╤Г╨╢╨╕╤Е ╤Б╨╡╤А╨▓╨╡╤А╨░╤Е).
- ╨Х╤Й╤С ╨╖╨░╨╝╨╡╤З╨╡╨╜╨╛ ╨▓ ╨╛╨┤╨╕╨╜╨╛╤З╨╜╨╛╨╣ ╨╕╨│╤А╨╡ 1.21.11 (╨╜╨╡ ╨╝╨╛╨╣ ╨║╨╛╨┤, ╨╖╨░╨╝╨╡╤В╨║╨╕):
  - ╤Б╨╡╤А╨▓╨╡╤А╨╜╤Л╨╣ ╨┐╨╛╤В╨╛╨║ ╨┐╨╕╤И╨╡╤В `Starting integrated minecraft server version 26.3`
    ╨┐╤А╨╕ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 тАФ ╨║╨╛╤Б╨╝╨╡╤В╨╕╤З╨╡╤Б╨║╨░╤П ╤Б╤В╤А╨╛╨║╨░ ╨╕╨╖ ╨┐╨╕╨╜╨░ (main);
  - `recipe_book_add: unknown slot display 16/40` тАФ ╨║╨╗╨╕╨╡╨╜╤В ╨╜╨╡ ╤З╨╕╤В╨░╨╡╤В enum
    `slot_display` ╨▓╤Б╤В╤А╨╛╨╡╨╜╨╜╨╛╨│╨╛ ╤Б╨╡╤А╨▓╨╡╤А╨░ (╨╜╤Г╨╢╨╜╤Л ╨┐╨╕╨╜╨╛╨▓╤Л╨╡ ╨╜╨╛╨╝╨╡╤А╨░ ╨┤╨╗╤П enum-╤А╨╡╨╡╤Б╤В╤А╨╛╨▓
    `Builtin`, ╨╖╨░╨╝╨╡╤В╨║╨░ net ╨╕╨╖ ╨┐╤А╨╛╨│╨╛╨╜╨░ 4); ╨╜╨░ ╨▓╤Л╨┤╨╡╨╗╨╡╨╜╨╜╨╛╨╝ ╤Б╨╡╤А╨▓╨╡╤А╨╡ 1.21.11 ╨╜╨╡
    ╨┐╤А╨╛╤П╨▓╨╗╤П╨╡╤В╤Б╤П;
  - `invalid world generation field: targets` ╤Г ╤А╤Г╨┤/╨╛╨╖╤С╤А 1.21.11 ╨▓ worldgen
    ╨▒╨░╨╜╨┤╨╗╨╡ (main): 158 placed features ╨┐╤А╨╛╨┐╤Г╤Б╨║╨░╤О╤В╤Б╤П, ╨╛╨▒╤Л╤З╨╜╤Л╨╣ ╨╝╨╕╤А ╨┐╤А╨╕ ╤Н╤В╨╛╨╝
    ╨│╨╡╨╜╨╡╤А╨╕╤А╤Г╨╡╤В╤Б╤П.
- ╨Я╨╛╤А╤В 25568: ╤Б╨╡╤А╨▓╨╡╤А 1.21.11 ╨╜╨░ ╤Н╤В╨╛╨╣ ╨╝╨░╤И╨╕╨╜╨╡ ╤Б╨╡╨╣╤З╨░╤Б ╨╜╨╡ ╨┐╨╛╨┤╨╜╨╕╨╝╨░╨╡╤В╤Б╤П (JVM
  native OOM, ╨║╨░╨║ ╤Г 26.3) тАФ ╨╛╨║╨╜╨╛-╤Б╨╜╨╕╨╝╨╛╨║ ╨┐╤Г╨╜╨║╤В╨░ 8 ╨╛╤В╨╗╨╛╨╢╨╡╨╜ ╨┤╨╛ ╨╛╤Б╨▓╨╛╨▒╨╛╨╢╨┤╨╡╨╜╨╕╤П
  ╨┐╨░╨╝╤П╤В╨╕; ╤З╨╕╤Б╨╗╨░ ╨▓╤Л╤И╨╡ ╤Б╨╜╤П╤В╤Л ╨┤╨╛ ╤Н╤В╨╛╨│╨╛, ╨╜╨░ ╤В╨╡╤Е ╨╢╨╡ ╨▒╨╕╨╜╨░╤А╨╜╨╕╨║╨╡ ╨╕ ╤В╨░╨▒╨╗╨╕╤Ж╨░╤Е.


- ╨е╨▓╨╛╤Б╤В ╨┐╤А╨╛╨│╨╛╨╜╨░ 10: ╨╛╨║╨╜╨╛-╤Б╨╜╨╕╨╝╨╛╨║ ╨┐╤Г╨╜╨║╤В╨░ 8 ╨╕ ╨┐╨╛╨▓╤В╨╛╤А╨╜╨░╤П ╨╢╨╕╨▓╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╨╜╨╡
  ╤Б╨╜╤П╤В╤Л тАФ ╨╝╨░╤И╨╕╨╜╨░ ╨╖╨░╨╜╤П╤В╨░ ╨╢╨╕╨▓╤Л╨╝╨╕ ╨║╨╗╨╕╨╡╨╜╤В╨░╨╝╨╕ main ╨╕ net (╨┐╨╛╤А╤В╤Л 25566/25572),
  JVM ╨╕ headless-╨║╨╗╨╕╨╡╨╜╤В ╨┐╨░╨┤╨░╤О╤В native OOM (`memory allocation ... failed`),
  `cargo build`/`cargo test` тАФ `STATUS_STACK_BUFFER_OVERRUN` ╨╜╨░
  `horizon-world`/`horizon-client-render`. ╨н╤В╨╛ ╨╝╨░╤И╨╕╨╜╨╜╤Л╨╣ ╤Г╨┐╨╛╤А, ╨╜╨╡ ╨║╨╛╨┤;
  `cargo test -p horizon-core --lib` тАФ 164 passed, 4 ignored; ╤В╨╡╤Б╤В
  `geometry::movement::a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  ╨▓ ╨╜╤С╨╝ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В. ╨У╨╡╨╜╨╡╤А╨░╤В╨╛╤А ╤Д╨╛╤А╨╝ ╨┐╨╛╨║╤А╤Л╤В `tests/test_gen_1211_tables.py`
  (12 ╤В╨╡╤Б╤В╨╛╨▓: ╨▓╤Л╨▒╨╛╤А ╨▓╨░╤А╨╕╨░╨╜╤В╨░/`multipart` ╨┐╨╛ ╤Б╨▓╨╛╨╣╤Б╤В╨▓╨░╨╝, ╨┐╨╛╨▓╨╛╤А╨╛╤В╤Л ╨╜╨░ ╤З╨╡╤В╨▓╨╡╤А╤В╤М,
  ╤Б╨╢╨░╤В╨╕╨╡ ╤Б╨╡╤В╨║╨╕ тАФ ╨┐╨╗╨╕╤В╨░ `[0, 0.5]`, ╤Б╤В╤Г╨┐╨╡╨╜╤М, ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒, ╨╛╨▒╤А╨╡╨╖╨║╨░ ╨┐╤Г╤Б╤В╤Л╤Е ╨║╤А╨░╤С╨▓,
  ╨┐╤Г╤Б╤В╨░╤П ╤Б╨╡╤В╨║╨░, ╤Б╨╡╨╝╨╡╨╣╤Б╤В╨▓╨░ ╨▒╨╡╨╖ ╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╕); `python -m unittest
  tests.test_gen_1211_tables` тАФ 12/12. ╨б╨▓╨╛╨╕╤Е ╨┐╤А╨╛╤Ж╨╡╤Б╤Б╨╛╨▓ ╨╜╨╡ ╨╛╤Б╤В╨░╨▓╨╕╨╗ (leftover
  `qa-phys1` client ╨╖╨░╨║╤А╤Л╤В ╨┐╨╛ PID); ╤З╤Г╨╢╨╕╨╡ java/╨║╨╗╨╕╨╡╨╜╤В╤Л ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨Ю╤В╨║╤А╤Л╤В╨╛ ╤Г qa: (1) ╤П╨┤╤А╨╛ ╤А╨░╨╖╨╛╨▒╤А╨░╤В╤М╤Б╤П ╤Б ╨╛╤Б╤В╨░╨╜╨╛╨▓╨║╨╛╨╣ ╨╜╨░ ╨║╤А╨░╤О ╨╜╨╕╨╢╨╜╨╡╨╣ ╨┐╨╗╨╕╤В╤Л
  (╨║╨░╨╜╨┤╨╕╨┤╨░╤В тАФ ╤И╨░╨│ ╨▓ ╨╕╨│╤А╨╛╨▓╨╛╨╝ ╨┐╤Г╤В╨╕ ╨╗╨╕╨▒╨╛ ╤Б╨▓╨╡╤А╨║╨░ ╤Б ╤Б╨╡╤А╨▓╨╡╤А╨╛╨╝; ╤З╨╕╤Б╨╗╨░ ╨▓╤Л╤И╨╡);
  (2) ╨╛╨║╨╜╨╛-╤Б╨╜╨╕╨╝╨║╨╕ ╨┐╤Г╨╜╨║╤В╨░ 8 ╨╕ ╨▓╤Б╨╡╤Е ╨┐╤Г╨╜╨║╤В╨╛╨▓ ╤Н╤В╨░╨┐╨░ 7 ╨┐╨╛╤Б╨╗╨╡ ╤В╨╛╨│╨╛, ╨║╨░╨║ main ╨╕ net
  ╨╖╨░╨║╤А╨╛╤О╤В 1тАУ7 ╨╕ 9; (3) `pr_ready.py` ╨╜╨░ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╨╝╨░╤И╨╕╨╜╨╡.


- ╨Я╤А╨╛╨│╨╛╨╜ 11 (╤Н╤В╨░╨┐ 7, ╨┐╤Г╨╜╨║╤В 8 тАФ ╨┤╨╡╤Д╨╡╨║╤В ╨╜╨╕╨╢╨╜╨╡╨╣ ╨┐╨╗╨╕╤В╤Л). ╨б╨╗╨╕╤П╨╜╨╕╤П: master
  `24801f8` ╨╕ lane-net `7c542af` ╤Г╨╢╨╡ ╨┐╤А╨╡╨┤╨║╨╕ lane-qa тАФ ╨▓╨╗╨╕╨▓╨░╤В╤М ╨╜╨╡╤З╨╡╨│╨╛.
- **╨Я╤А╨╕╤З╨╕╨╜╨░ ╨╜╨░╨╣╨┤╨╡╨╜╨░, ╤Н╤В╨╛ ╨╜╨╡ ╨┤╨▓╨╕╨╢╨╡╨╜╨╕╨╡ ╨╕ ╨╜╨╡ ╨║╨╛╨┤╨╡╨║, ╨░ ╤Д╨░╨║╤В╤Л ╨▒╨╗╨╛╨║╨░.** ╨Т
  `tools/gen_1211_tables.py` `classify()` ╤Б╤З╨╕╤В╨░╨╡╤В ╨▒╨╗╨╛╨║ ╨┐╨╛╨╗╨╜╤Л╨╝, ╨╡╤Б╨╗╨╕ **╨╗╤О╨▒╨╛╨╣**
  ╨╡╨│╨╛ ╨▓╨░╤А╨╕╨░╨╜╤В тАФ ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒. ╨г ╨┐╨╗╨╕╤В╤Л ╨╡╤Б╤В╤М ╨▓╨░╤А╨╕╨░╨╜╤В `type=double`, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨▓╤Б╨╡
  ╨╡╤С ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П (`bottom`, `top`, `double`) ╨┐╨╛╨╗╤Г╤З╨░╨╗╨╕ `full_collision: true` ╨╕
  `solid_render: true` ╨▓ `gameplay-facts.json`. `Game::closest_space_nudge`
  (`LocalPlayer.moveTowardsClosestSpace`) ╨▓╨╕╨┤╨╕╤В ╨┐╨╛ ╤Н╤В╨╕╨╝ ╤Д╨░╨║╤В╨░╨╝ ┬л╨│╨╛╨╗╨╛╨▓╨░ ╨▓
  ╤Г╨┤╤Г╤И╨░╤О╤Й╨╡╨╝ ╨▒╨╗╨╛╨║╨╡┬╗ ╨╕ ╨║╨░╨╢╨┤╤Л╨╣ ╤В╨╕╨║ ╨┤╨▓╨╕╨│╨░╨╡╤В ╨╕╨│╤А╨╛╨║╨░ ╨╜╨░ 0.1 ╨║ ╨▒╨╗╨╕╨╢╨░╨╣╤И╨╡╨╣ ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣
  ╤Б╤В╨╛╤А╨╛╨╜╨╡; ╨╕╨│╤А╨╛╨║╨░, ╨▓╤Б╤В╨░╨▓╤И╨╡╨│╨╛ ╨╜╨░ ╨╜╨╕╨╢╨╜╤О╤О ╨┐╨╗╨╕╤В╤Г (y ╤А╨╛╨▓╨╜╨╛ ╨╜╨░ ╨╡╤С ╨▓╨╡╤А╤Е╤Г), ╤Н╤В╨╛
  ╤Б╤В╨░╨╗╨║╨╕╨▓╨░╨╗╨╛ ╤Б ╨┐╨╗╨╕╤В╤Л ╨╕ ╤Б╨╜╨╛╨▓╨░ ╤А╨╛╨╜╤П╨╗╨╛ ╨╜╨░ ╨╖╨╡╨╝╨╗╤О тАФ ╤В╨╡ ╤Б╨░╨╝╤Л╨╡ `z 2.93 тЖТ 2.83` ╨╕
  ┬л╤Б╨┐╨╛╨╗╨╖╨░╨╡╤В ╨╜╨░╨╖╨░╨┤┬╗. ╨Т 26.3 ╤Д╨░╨║╤В╤Л ╨┐╨╡╤А-╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡ ╨╕╨╖ ╤Н╨║╤Б╨┐╨╛╤А╤В╤С╤А╨╛╨▓, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╤В╨░╨╝
  ╨┤╨╡╤Д╨╡╨║╤В╨░ ╨╜╨╡╤В.
- ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛: `state_geometry()` ╤Б╨╛╨▒╨╕╤А╨░╨╡╤В ╤П╤З╨╡╨╣╨║╨╕ ╨╕ ╨▒╨╛╨║╤Б╤Л **╨▓╤Л╨▒╤А╨░╨╜╨╜╤Л╤Е ╤Н╤В╨╕╨╝
  ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡╨╝** ╨╝╨╛╨┤╨╡╨╗╨╡╨╣ (╨▓╨░╤А╨╕╨░╨╜╤В/`multipart`), `state_is_full()` ╤А╨╡╤И╨░╨╡╤В ╨┐╨╛
  ╨│╨╡╨╛╨╝╨╡╤В╤А╨╕╨╕ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤П, ╨░ ╤Д╨╛╨╗╨▒╤Н╨║ ╨╜╨░ ╨▒╨╗╨╛╨║ тАФ ╤В╨╛╨╗╤М╨║╨╛ ╨╡╤Б╨╗╨╕ ╤Г ╨▒╨╗╨╛╨║╨░ ╨╜╨╡╤В
  blockstate-╤Д╨░╨╣╨╗╨░. ╨г ╨┐╨╗╨╕╤В╤Л `bottom` ╤В╨╡╨┐╨╡╤А╤М `full_collision: false`,
  `solid_render: false`, `shape_occlusion: false`, `dampening: 0`,
  ╨║╨╛╨╜╤В╤Г╤А `[0,0,0..1,0.5,1]`; `double` ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨┐╨╛╨╗╨╜╤Л╨╝ ╨║╤Г╨▒╨╛╨╝. ╨в╨╡ ╨╢╨╡ ╤Д╨░╨║╤В╤Л
  ╨┐╤А╨░╨▓╤П╤В ╨║╨╛╨╜╤В╤Г╤А/╨╛╨║╨║╨╗╤О╨╖╨╕╤О ╤Г ╤Б╤В╤Г╨┐╨╡╨╜╨╡╨╣ ╨╕ ╨┐╤А╨╛╤З╨╡╨╣ ╨╝╨╡╨▒╨╡╨╗╨╕ (╨▒╤Л╨╗ ╨╛╨▒╤Й╨╕╨╣ ╤Б╨╛╤О╨╖ ╨▒╨╛╨║╤Б╨╛╨▓
  ╨▓╤Б╨╡╤Е ╨▓╨░╤А╨╕╨░╨╜╤В╨╛╨▓). ╨Ч╨░╨╝╨╡╤В╨║╨░ main: ╤Н╤В╨╛ ╨╢╨╡ ╤З╨╕╨╜╨╕╤В ╨║╨╛╨╜╤В╤Г╤А ╨▓╤Л╨┤╨╡╨╗╨╡╨╜╨╕╤П ╨╕ ╨╖╨░╤В╨╡╨╜╨╡╨╜╨╕╨╡
  ╨┐╨╗╨╕╤В ╨▓ ╤Н╤В╨░╨┐╨░╤Е 1тАУ4.
- ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ (╨╛╨┤╨╕╨╜╨╛╤З╨╜╨░╤П ╨╕╨│╤А╨░ ╨┐╤А╨╛╤Д╨╕╨╗╤П 1.21.11, ╤Б╨▓╨╛╤П ╤Б╨▒╨╛╤А╨║╨░, ╨┐╨╛╤А╤В ╨╜╨╡ ╨╖╨░╨╜╤П╤В):
  ╨┐╨░╨┤╨╡╨╜╨╕╨╡ ╤Б╨▓╨╡╤А╤Е╤Г ╨╜╨░ ╨╜╨╕╨╢╨╜╤О╤О ╨┐╨╗╨╕╤В╤Г тАФ ╨┐╤А╨╕╨╖╨╡╨╝╨╗╨╡╨╜╨╕╨╡ ╨╜╨░ y=121.5 ╨┐╤А╨╕ x=0.5 (╨▒╤Л╨╗╨╛
  ╨┐╤А╨╛╨▓╨░╨╗╨╕╨▓╨░╨╜╨╕╨╡ ╨┤╨╛ 121 ╨╕ ╤Б╨┤╨▓╨╕╨│ ╨╜╨░ x=1.481); ╨╜╨░ ╨▓╨╡╤А╤Е╨╜╤О╤О тАФ y=122.0; ╨┐╤А╨╛╤Е╨╛╨┤ ╨┐╨╛
  ╨╗╨╕╨╜╨╕╨╕ ╨╜╨╕╨╢╨╜╨╕╤Е ╨┐╨╗╨╕╤В: y=121.5 ╨╜╨░ ╨▓╤Б╤С╨╝ ╤Г╤З╨░╤Б╤В╨║╨╡, z ╤Г╨╝╨╡╨╜╤М╤И╨░╨╡╤В╤Б╤П ╨║╨░╨╢╨┤╤Л╨╣ ╤В╨╕╨║ ╨▒╨╡╨╖
  ╨╛╤В╨║╨░╤В╨╛╨▓, ╨╖╨░╤В╨╡╨╝ ╤Б╤Е╨╛╨┤ ╨╜╨░ ╨╖╨╡╨╝╨╗╤О y=121 ╨╕ ╨┐╨░╨┤╨╡╨╜╨╕╨╡ ╤Б ╨║╤А╨░╤П ╨┐╨╗╨╛╤Й╨░╨┤╨║╨╕ тАФ ╨║╨░╨║ ╨╕ ╨┤╨╛╨╗╨╢╨╜╨╛
  ╨▒╤Л╤В╤М. ╨Ф╨╛ ╨┐╤А╨░╨▓╨║╨╕ ╤В╨╡ ╨╢╨╡ ╤И╨░╨│╨╕ ╨┤╨░╨▓╨░╨╗╨╕ ╨┐╤А╨╛╨▓╨░╨╗ ╨╕ ╤Б╨┤╨▓╨╕╨│.
- ╨в╨╡╤Б╤В╤Л: `python -m unittest tests.test_gen_1211_tables` тАФ 14 (╨▒╤Л╨╗╨╛ 12);
  ╨╜╨╛╨▓╤Л╨╡ `state_is_full`: ╨┐╨╛╨╗╨╛╨▓╨╕╨╜╨░ ╨┐╨╗╨╕╤В╤Л ╨╜╨╡ ╨┐╨╛╨╗╨╜╨░, ╨┤╨░╨╢╨╡ ╨╡╤Б╨╗╨╕ ╤Г ╨▒╨╗╨╛╨║╨░ ╨╡╤Б╤В╤М
  ╨┐╨╛╨╗╨╜╤Л╨╣ ╨▓╨░╤А╨╕╨░╨╜╤В; ╨▒╨╡╨╖ blockstate-╤Д╨░╨╣╨╗╨░ тАФ ╨╛╤В╨▓╨╡╤В ╨▒╨╗╨╛╨║╨░. `.local` ╨┐╨╡╤А╨╡╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╨╜
  (`states 29671, blocks 1166, full cubes 631`, `bottom` false / `double` true).
- ╨Ф╨╕╨░╨│╨╜╨╛╤Б╤В╨╕╨║╨░ ╨▓╤А╨╡╨╝╨╡╨╜╨╜╨░╤П ╨╕ ╤Г╨▒╤А╨░╨╜╨░: ╨╗╨╛╨│╨╕ `SCAN`/`COLLIDE` ╨▓
  `block_collision_scan.rs`/`motion.rs` ╨╕ `tmp_slab_debug.rs` ╨╛╤В╨║╨░╤В╨╕╨╗; ╨▓
  ╨║╨╛╨╝╨╝╨╕╤В╨╡ ╤В╨╛╨╗╤М╨║╨╛ ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А ╨╕ ╤В╨╡╤Б╤В (`3916fc3`). ╨б╨▒╨╛╤А╨║╨░ ╤Б ╨╗╨╛╨│╨░╨╝╨╕: ╤Б╨╜╨░╤З╨░╨╗╨░
  ╨┐╨░╨┤╨░╨╗╨░ 0xC0000409, ╨┐╤А╨╛╤И╨╗╨░ ╤Б `CARGO_INCREMENTAL=0` ╨╖╨░ 9╨╝31╤Б.
- ╨Ф╨░╨╗╤М╤И╨╡: ╤З╨╕╤Б╤В╨░╤П ╨┐╨╡╤А╨╡╤Б╨▒╨╛╤А╨║╨░, ╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╨┐╨╛╤А╤В 25568), `pr_ready.py`;
  ╨╛╨║╨╜╨╛-╤Б╨╜╨╕╨╝╨║╨╕ ╨┐╤Г╨╜╨║╤В╨░ 8 ╨╕ ╨▓╤Б╨╡╤Е ╨┐╤Г╨╜╨║╤В╨╛╨▓ ╤Н╤В╨░╨┐╨░ 7 тАФ ╨║╨╛╨│╨┤╨░ main ╨╕ net ╨╖╨░╨║╤А╨╛╤О╤В
  1тАУ7 ╨╕ 9. ╨Ь╨░╤И╨╕╨╜╨╜╤Л╨╣ ╤Г╨┐╨╛╤А ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г: ╨▒╨╡╨╖ ╤Б╤В╤А╨░╨╜╨╕╤З╨╜╨╛╨│╨╛ ╤Д╨░╨╣╨╗╨░ rustc ╨┐╨░╨┤╨░╨╡╤В
  0xC0000409 ╨╜╨░ `horizon-client`/`horizon-client-render`, ╨╡╤Б╨╗╨╕ ╤З╤Г╨╢╨╕╨╡ ╤Б╨▒╨╛╤А╨║╨╕
  ╨┤╨╡╤А╨╢╨░╤В ╨┐╨░╨╝╤П╤В╤М; ╨┐╨╛╨╝╨╛╨│╨░╨╡╤В `-j 1` + `CARGO_INCREMENTAL=0`.
- ╨б╨╗╨╕╤П╨╜╨╕╤П ╨┐╤А╨╛╨┤╨╛╨╗╨╢╨╡╨╜╨╕╤П ╨┐╤А╨╛╨│╨╛╨╜╨░ 11: master `4ae214c` ╨╕ lane-net `2f8a425`
  (╨▓ ╨╜╤С╨╝ `c3656ee` тАФ ╤В╨╛╨╗╤М╨║╨╛ ╤Б╨╗╨╕╤П╨╜╨╕╤П). ╨Т `tools/gen_1211_tables.py`
  ╨░╨▓╤В╨╛-╤Б╨╗╨╕╤П╨╜╨╕╨╡: ╨┐╤А╨░╨▓╨║╨╕ main (`OFFSET_TYPES`, `plant`) ╨╕ ╨╝╨╛╨╣ ╨┐╨╡╤А-╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡
  ╤А╨░╤Б╤З╤С╤В ╤Б╨╛╨╡╨┤╨╕╨╜╨╡╨╜╤Л; `plant` ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╤Б╤З╨╕╤В╨░╨╡╤В ╨┐╨╛╨╗╨╜╨╛╤В╤Г ╨▒╨╗╨╛╨║╨░ (╤В╤А╨░╨▓╨░-╨▒╨╗╨╛╨║ тАФ
  ╨┐╨╛╨╗╨╜╤Л╨╣ ╨║╤Г╨▒ ╨╕ ╨╜╨╡ ╤А╨░╤Б╤В╨╡╨╜╨╕╨╡), ╨░ `offset`/`full_collision`/╨║╨╛╨╜╤В╤Г╤А тАФ ╨┐╨╛
  ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╤О. `.local` ╨┐╨╡╤А╨╡╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╨╜, ╨┐╨╗╨╕╤В╨░ bottom false / double true,
  `python -m unittest tests.test_gen_1211_tables` тАФ 14/14.
- ╨а╨╡╨▓╤М╤О `4ae214c` (main, ╤Н╤В╨░╨┐ 7, ╨┐╤Г╨╜╨║╤В╤Л 2тАУ4): ╤В╤А╨░╨▓╨░ ╨╕ ╨╝╨╡╨▒╨╡╨╗╤М ╨▒╨╛╨╗╤М╤И╨╡ ╨╜╨╡
  ╨┐╨╛╨╗╤Г╤З╨░╤О╤В ╤Б╨╗╤Г╤З╨░╨╣╨╜╤Л╨╣ `OffsetType` (╨╕╨╜╨░╤З╨╡ ╤А╨▓╨░╨╗╨╕╤Б╤М ╨┤╤Л╤А╤Л ╨▓ ╤А╨╡╨╗╤М╨╡╤Д╨╡) тАФ ╤Н╤В╨╛ ╨╕
  ╨╡╤Б╤В╤М ╨┤╤Л╤А╤Л ╨┐╤Г╨╜╨║╤В╨░ 2; ╨║╤А╨╛╨▓╨░╤В╨╕ ╤А╨╕╤Б╤Г╤О╤В╤Б╤П ╨║╨╛╨╝╨┐╨╛╨╖╨╕╤В╨╛╨╝ ╨╕╨╖ block-╨╝╨╛╨┤╨╡╨╗╨╡╨╣
  `*_bed_head`/`*_bed_foot` (╨╜╨╛╨│╨░ ╤Б╨╛ ╤Б╨┤╨▓╨╕╨│╨╛╨╝ 1 ╨┐╨╛ z), `map_color` ╨┤╨░╤С╤В
  `default`-╤Ж╨▓╨╡╤В, ╨╛╤В╤Б╤Г╤В╤Б╤В╨▓╤Г╤О╤Й╨╕╨╡ `destroy_oit_stage_*` ╨╜╨╡ ╤Б╤В╨░╨╜╨╛╨▓╤П╤В╤Б╤П
  ┬лmissing┬╗-╤В╨╡╨║╤Б╤В╤Г╤А╨╛╨╣ ╨╕ ╤В╤А╨╡╤Й╨╕╨╜╤Л ╨┐╨░╨┤╨░╤О╤В ╨╜╨░ `destroy_stage_*` (╨╡╤Б╤В╤М ╤В╨╡╤Б╤В),
  ╨╕╨║╨╛╨╜╨║╨╕ ╨┐╨░╤Г╨╖╤Л ╨╜╨╡ ╤А╨╕╤Б╤Г╤О╤В╤Б╤П, ╨╡╤Б╨╗╨╕ ╨▓ ╨░╤В╨╗╨░╤Б╨╡ ╨╜╨╡╤В `gui/sprites/pause_menu/bug`,
  ╨░ ╨┐╨╛╨┤╨┐╨╕╤Б╤М World Options ╨▒╨╡╤А╤С╤В `horizon.pause.world_options` (╨║╨╗╤О╤З ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜
  ╨▓ `en_us.json`). ╨п╨▓╨╜╤Л╤Е ╨╛╤И╨╕╨▒╨╛╨║ ╨╜╨╡╤В; ╨╖╨░╨╝╨╡╤З╨░╨╜╨╕╤П: `pause_icons_shown` ╤Б╤Г╨┤╨╕╤В
  ╨┐╨╛ ╨╛╨┤╨╜╨╛╨╣ ╨╕╨║╨╛╨╜╨║╨╡ (╨┤╨╛╤Б╤В╨░╤В╨╛╤З╨╜╨╛), `try_insert` ╨│╨╗╤Г╤И╨╕╤В ╨╕ ╨┤╤А╤Г╨│╨╕╨╡ ╨╛╤И╨╕╨▒╨║╨╕ ╨░╤В╨╗╨░╤Б╨░
  (╨┐╤А╨╕╨╡╨╝╨╗╨╡╨╝╨╛, ╤Б╨┐╤А╨░╨╣╤В ╨╜╨╡ ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П). ╨Ю╨║╤А╨░╤Б╨║╨░ ╨▒╨╕╨╛╨╝╨╛╨▓ (╨┐╤Г╨╜╨║╤В 1) ╨▓ ╤Н╤В╨╛╨╝ ╨║╨╛╨╝╨╝╨╕╤В╨╡
  ╨╜╨╡ ╨╖╨░╨║╤А╤Л╤В╨░ тАФ ╨╖╨░ main.
- ╨б╨▒╨╛╤А╨║╨░ ╤З╨╕╤Б╤В╨╛╨│╨╛ ╨┤╨╡╤А╨╡╨▓╨░ ╨┐╨╛╨║╨░ ╨╢╨┤╤С╤В ╨┐╨░╨╝╤П╤В╤М: ╤Б╨▓╨╛╨▒╨╛╨┤╨╜╨╛╨╣ ╤Д╨╕╨║╤Б╨░╤Ж╨╕╨╕ 26 ╨Ь╨С, ╤З╤Г╨╢╨░╤П
  lane ╨┤╨╡╤А╨╢╨╕╤В `rustc` ~2 ╨У╨С. ╨Э╨░╤З╨╜╤Г, ╨║╨░╨║ ╨╛╤Б╨▓╨╛╨▒╨╛╨┤╨╕╤В╤Б╤П; ╤Б╨▒╨╛╤А╨║╨░ ╤Б ╨╗╨╛╨│╨░╨╝╨╕ ╨┤╨╗╤П
  ╨┤╨╕╨░╨│╨╜╨╛╤Б╤В╨╕╨║╨╕ ╤Г╨╢╨╡ ╨▒╤Л╨╗╨░, ╨┤╨╡╤А╨╡╨▓╨╛ ╨┐╨╛╤Б╨╗╨╡ ╨╛╤В╨║╨░╤В╨╛╨▓ ╨╕ ╤Б╨╗╨╕╤П╨╜╨╕╨╣ ╨╜╨╡ ╤Б╨╛╨▒╨╕╤А╨░╨╗╨╛╤Б╤М.
- **╨Ь╨░╤И╨╕╨╜╨╜╤Л╨╣ ╤Г╨┐╨╛╤А ╤Б╨▒╨╛╤А╨║╨╕ ╨╛╨▒╤К╤П╤Б╨╜╤С╨╜ ╨╕ ╨╛╨▒╨╛╨╣╨┤╤С╨╜.** `STATUS_STACK_BUFFER_OVERRUN`
  (0xC0000409) ╨╜╨░ `horizon-client`/`horizon-client-lib` тАФ ╤Н╤В╨╛ ╨┐╨╡╤А╨╡╨┐╨╛╨╗╨╜╨╡╨╜╨╕╨╡
  ╤Б╤В╨╡╨║╨░ ╨┐╨╛╤В╨╛╨║╨╛╨▓ rustc, ╨░ ╨╜╨╡ ╨┐╨░╨╝╤П╤В╤М: ╤Б `RUST_MIN_STACK=67108864` (64 ╨Ь╨С)
  `cargo build -p horizon-client -j 1` (`CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`) ╨┐╤А╨╛╤И╤С╨╗ ╨╖╨░ 3╨╝34╤Б; ╨▒╨╡╨╖ ╨┐╨╡╤А╨╡╨╝╨╡╨╜╨╜╨╛╨╣ ╨┐╨░╨┤╨░╨╗ ╨╜╨░ ╤В╨╛╨╝ ╨╢╨╡
  ╨┤╨╡╤А╨╡╨▓╨╡ ╤Б╤В╨░╨▒╨╕╨╗╤М╨╜╨╛. ╨Ч╨░╨╝╨╡╤В╨║╨░ main/net: ╨▓ ╤Н╤В╨╛╨╣ ╨║╨╛╨┐╨╕╨╕ ╤Н╨║╤Б╨┐╨╛╤А╤В╨╕╤А╨╛╨▓╨░╤В╤М
  `RUST_MIN_STACK` ╨┐╨╡╤А╨╡╨┤ cargo, ╨╕╨╜╨░╤З╨╡ ┬л╨┐╨░╨┤╨╡╨╜╨╕╨╡ ╨┐╨╛ ╨┐╨░╨╝╤П╤В╨╕┬╗ ╨╗╨╛╨╢╨╜╨╛.
- `cargo check -p horizon-client-render --lib` ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣ тАФ ok (main
  ╨┐╤А╨░╨▓╨╕╨╗ `assets.rs`); `cargo check -p horizon-client-lib` ╨▒╨╡╨╖ ╨┐╨╡╤А╨╡╨╝╨╡╨╜╨╜╨╛╨╣
  ╨┐╨░╨┤╨░╨╗ ╤В╨╡╨╝ ╨╢╨╡ ╤Б╤В╨╡╨║╨╛╨╝ ╨╕ ╨┤╨╛ ╨║╨╛╨┤╨░ ╨╜╨╡ ╨┤╨╛╤И╤С╨╗.
- **╨Э╨╛╨▓╨░╤П ╨╛╨▒╤П╨╖╨░╤В╨╡╨╗╤М╨╜╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╨┐╤Г╨╜╨║╤В╨░ 8** (╨┤╨╛╨┐╨╕╤Б╨░╨╜╨░ ╨▓ ╤Н╤В╨░╨┐ 7 ╨▓ `01d0ac1`):
  ╨┐╤А╤Л╨╢╨║╨╛╨╝ ╤Б ╨╖╨╡╨╝╨╗╨╕ ╨╜╨╡╨╗╤М╨╖╤П ╨╖╨░╨╗╨╡╨╖╤В╤М ╨╜╨░ ╨╖╨░╨▒╨╛╤А/╤Б╤В╨╡╨╜╤Г (╨║╨╛╨╗╨╗╨╕╨╖╨╕╤П 1.5), ╨╕╨│╤А╨╛╨║ ╨╜╨╡
  ╨▓╤Б╤В╨░╤С╤В ╨╜╨░ ╨▓╨╡╤А╤Е ╨╖╨░╨▒╨╛╤А╨░; ╤В╨░╨║╨╢╨╡ ╤Б╤В╨╡╨╜╨░, ╨║╨░╨╗╨╕╤В╨║╨░, ╨┐╨░╨╜╨╡╨╗╤М. ╨Э╨░╤И╤С╨╗ ╨╕ ╨┐╨╛╤З╨╕╨╜╨╕╨╗:
  - ╨Ь╨╛╨┤╨╡╨╗╤М ╨╖╨░╨▒╨╛╤А╨░/╤Б╤В╨╡╨╜╤Л/╨║╨░╨╗╨╕╤В╨║╨╕ тАФ 16 px (1.0), ╨╜╨╛ ╨║╨╛╨╗╨╗╨╕╨╖╨╕╤П ╨▓╨░╨╜╨╕╨╗╤Л тАФ **24 px
    (1.5)**: `FenceBlock`/`WallBlock` ╨┤╨░╤О╤В ╤Б╤В╨╛╨╗╨▒ 1.5 ╨╕ ╨┐╨╛╨╗╨╜╨╛╤А╨╛╤Б╤В╨╜╤Л╨╡ ╨┐╨╗╨╡╤З╨╕ ╨║
    ╨║╨░╨╢╨┤╨╛╨╣ ╤Б╨▓╤П╨╖╨╕, `FenceGateBlock` ╨╖╨░╨║╤А╤Л╤В тАФ ╨┐╨░╨╜╨╡╨╗╤М 0..1.5, ╨╛╤В╨║╤А╤Л╤В тАФ **╨┐╤Г╤Б╤В╨╛**.
    ╨У╨╡╨╜╨╡╤А╨░╤В╨╛╤А ╨▒╤А╨░╨╗ ╨║╨╛╨╗╨╗╨╕╨╖╨╕╤О ╨╕╨╖ ╨╝╨╛╨┤╨╡╨╗╨╕, ╨┐╨╛╤Н╤В╨╛╨╝╤Г ╨╜╨░ ╨╖╨░╨▒╨╛╤А/╤Б╤В╨╡╨╜╤Г/╨║╨░╨╗╨╕╤В╨║╤Г ╨╝╨╛╨╢╨╜╨╛
    ╨▒╤Л╨╗╨╛ ╨╖╨░╨┐╤А╤Л╨│╨╜╤Г╤В╤М. ╨Ю╤А╨░╨║╤Г╨╗ тАФ ╤Б╨╛╨▒╤Б╤В╨▓╨╡╨╜╨╜╤Л╨╣ ╤Н╨║╤Б╨┐╨╛╤А╤В 26.3
    (`.local/horizon-client/26.3/cached-collision.nbt`): ╨╖╨░╨▒╨╛╤А y [0,1.5],
    x/z [0.375,0.625] ╤Б╨╛ ╤Б╨▓╤П╨╖╤П╨╝╨╕ ╨┤╨╛ ╨║╤А╨░╤П; ╤Б╤В╨╡╨╜╨░ ╤Б╤В╨╛╨╗╨▒ [0.25,0.75]; ╨║╨░╨╗╨╕╤В╨║╨░
    ╨╖╨░╨║╤А╤Л╤В╨░ x [0,1], z [0.375,0.625], ╨╛╤В╨║╤А╤Л╤В╨░ тАФ shape 0; ╨┐╨░╨╜╨╡╨╗╤М y [0,1.0].
  - ╨Ш╤Б╨┐╤А╨░╨▓╨╗╨╡╨╜╨╛ ╨▓ `tools/gen_1211_tables.py`: `fence_collision`,
    `wall_collision`, `gate_collision` ╤Б╤В╤А╨╛╤П╤В ╨║╨╛╨╗╨╗╨╕╨╖╨╕╤О ╨┐╨╛ ╨┐╤А╨░╨▓╨╕╨╗╤Г ╨▓╨░╨╜╨╕╨╗╤Л
    (╤Б╨╡╤В╨║╨░ 16x24x16; `compressed_grid`/`_change_planes`/`_fill_cells`
    ╨╛╨▒╨╛╨▒╤Й╨╡╨╜╤Л ╨╜╨░ ╨▓╤Л╤Б╨╛╤В╤Г 24 ╨╕ ╨┤╤А╨╛╨▒╨╜╤Л╨╡ ╨▒╨╛╨║╤Б╤Л), `collision_cells` ╨▓╤Л╨▒╨╕╤А╨░╨╡╤В ╨╕╤Е ╨┐╨╛
    ╤В╨╕╨┐╤Г ╨▒╨╗╨╛╨║╨░. ╨Я╨░╨╜╨╡╨╗╤М/╨┐╤А╤Г╤В╤М╤П ╨╛╤Б╤В╨░╨╗╨╕╤Б╤М ╨╕╨╖ ╨╝╨╛╨┤╨╡╨╗╨╕: 26.3 ╤В╨╛╨╢╨╡ 1.0, ╨╕ ╨┐╤А╤Л╨╢╨╛╨║
    ╤З╨╡╤А╨╡╨╖ ╨╛╨┤╨╕╨╜╨╛╤З╨╜╤Г╤О ╨┐╨░╨╜╨╡╨╗╤М тАФ ╨▓╨░╨╜╨╕╨╗╤М╨╜╨╛╨╡ ╨┐╨╛╨▓╨╡╨┤╨╡╨╜╨╕╨╡ (╨▓ ╨╛╨║╨╜╨╡ ╨╕╨│╤А╨╛╨║ ╨╡╤С
    ╨┐╨╡╤А╨╡╨┐╤А╤Л╨│╨╕╨▓╨░╨╡╤В; ╤Н╤В╨╛ ╨╜╨╡ ╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П).
  - ╨б╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╨╜╨╜╤Л╨╣ `cached-collision.nbt` 1.21.11 ╤В╨╡╨┐╨╡╤А╤М ╤Б╨╛╨▓╨┐╨░╨┤╨░╨╡╤В ╤Б 26.3
    ╨┤╨╗╤П ╨╖╨░╨▒╨╛╤А╨░ (shape: x [0,0.375,0.625,1], y [0,1.5], z ╤В╨╛ ╨╢╨╡, occupied
    ╨║╤А╨╡╤Б╤В), ╤Б╤В╨╡╨╜╤Л (╤Б╤В╨╛╨╗╨▒ [0.25,0.75], y [0,1.5]) ╨╕ ╨║╨░╨╗╨╕╤В╨║╨╕ (╨╖╨░╨║╤А╤Л╤В╨░
    1.5/4 px, ╨╛╤В╨║╤А╤Л╤В╨░ ╨┐╤Г╤Б╤В╨░╤П). ╨в╨╡╤Б╤В╤Л ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А╨░ тАФ 18 (╨▒╤Л╨╗╨╛ 14): ╨▓╤Л╤Б╨╛╤В╤Л
    ╨╖╨░╨▒╨╛╤А╨░/╤Б╤В╨╡╨╜╤Л/╨║╨░╨╗╨╕╤В╨║╨╕, ╤В╨╛╨╜╨║╨╛╤Б╤В╤М ╨┐╨╛ ╨╛╤Б╨╕ `facing`, ╨┐╤Г╤Б╤В╨░╤П ╨╛╤В╨║╤А╤Л╤В╨░╤П ╨║╨░╨╗╨╕╤В╨║╨░.
- ╨Ю╨║╨╜╨╛-╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╤Н╤В╨╛╨╣ ╨┐╤А╨░╨▓╨║╨╕ (╨┐╤А╨╛╤Д╨╕╨╗╤М 1.21.11, ╨╜╨╡ `--offscreen`, ╨┐╨╛╤А╤В ╨╜╨╡
  ╨╖╨░╨╜╤П╤В): ╨┐╨╗╨╛╤Й╨░╨┤╨║╨░ y=120, ╨╖╨░╨▒╨╛╤А x[-1..1] z=-2, ╤Б╤В╨╡╨╜╨░ z=-4, ╨║╨░╨╗╨╕╤В╨║╨░ z=-6,
  ╨┐╨░╨╜╨╡╨╗╤М x=-3 z=-2, ╨┐╨╗╨╕╤В╨░ x=3 z=-2. ╨Я╤А╤Л╨╢╨╛╨║ ╤Б ╨╖╨░╨╢╨░╤В╤Л╨╝ W ╨▓ ╨╖╨░╨▒╨╛╤А: ╨┐╨╕╨║
  y=122.25 (╨▓╨╡╤А╤Е ╨╖╨░╨▒╨╛╤А╨░ 122.5), z ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П ╨▓ -1.07 ╨╕ ╨╜╨╡ ╨┐╤А╨╛╤Е╨╛╨┤╨╕╤В; ╤Б╤В╨╡╨╜╨░ тАФ
  ╨┐╤А╨╕╨╖╨╡╨╝╨╗╨╡╨╜╨╕╨╡ y=121.00, z=-2.95; ╨║╨░╨╗╨╕╤В╨║╨░ тАФ y=121.00, z=-5.07; ╨▓ ╨┐╨░╨╜╨╡╨╗╤М
  ╨┐╨╡╤И╨║╨╛╨╝ ╤Г╨┐╨╕╤А╨░╨╡╤В╤Б╤П (z=-1.14, ╤И╨░╨│ 0.6 ╨╡╤С ╨╜╨╡ ╨▒╨╡╤А╤С╤В), ╨┐╤А╤Л╨╢╨║╨╛╨╝ ╨┐╨╡╤А╨╡╨╗╨╡╤В╨░╨╡╤В
  (y=121 ╨┐╨╛ ╤В╤Г ╤Б╤В╨╛╤А╨╛╨╜╤Г) тАФ ╨║╨░╨║ ╨▓ ╨▓╨░╨╜╨╕╨╗╨╡. ╨б╨╜╨╕╨╝╨╛╨║
  `.local/qa-stage7-fence.png` (╨╖╨░╨▒╨╛╤А, ╤Б╤В╨╡╨╜╨░, ╨║╨░╨╗╨╕╤В╨║╨░, ╨┐╨░╨╜╨╡╨╗╤М, ╨┐╨╗╨╕╤В╨░).
- ╨а╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 (╤Н╤В╨░╨┐ 6) тАФ ╨╛╨║╨╜╨╛, ╤Б╨╡╤А╨▓╨╡╤А 26.3 ╨╜╨░ 25568 (Zulu 25,
  `-Xmx512M -XX:+UseSerialGC -XX:ActiveProcessorCount=2`, stdin ╨╛╤В NUL:
  ╨▒╨╡╨╖ ╨╜╨╡╨│╨╛ ╨▓ ╨║╨╛╨╜╤Б╨╛╨╗╤М ╤Б╨╡╤А╨▓╨╡╤А╨░ ╨┐╨╛╨┐╨░╨┤╨░╨╡╤В ╤З╤Г╨╢╨╛╨╣ ╨▓╨▓╨╛╨┤ ╨╕ ╨╛╨╜ ╨╖╨░╨▓╨╡╤А╤И╨░╨╡╤В╤Б╤П). ╨Ъ╨╗╨╕╨╡╨╜╤В
  ╨▒╨╡╨╖ ╨┐╤А╨╛╤Д╨╕╨╗╤П: `resources loaded in 3.6s; 35723 block states, 1658 items,
  67 biomes`, ╨▓╤Е╨╛╨┤ `HorizonQA`, `/tp` ╨▓ ╨╗╨╡╤Б (-16.5,66,7.5) (op ╨┤╨╛╨▒╨░╨▓╨╗╨╡╨╜ ╨▓
  `.local/vanilla-26.3-qa/ops.json`), `screen playing`; ╤Б╨╜╨╕╨╝╨╛╨║
  `.local/qa-26.3-regression2.png` тАФ ╨┤╤Г╨▒╤Л, ╨▒╨╡╤А╤С╨╖╤Л, ╤В╤А╨░╨▓╨░, HUD, ╤А╤Г╨║╨░, ╨║╨░╨║
  `client26.png`. ╨Я╨╕╨╜/prepare 26.3 ╨╜╨╡ ╤В╤А╨╛╨╜╤Г╤В╤Л; ╤Б╨╡╤А╨▓╨╡╤А ╨╕ ╨║╨╗╨╕╨╡╨╜╤В ╨╖╨░╨║╤А╤Л╤В╤Л ╨┐╨╛
  PID, ╤З╤Г╨╢╨╕╨╡ java/╨║╨╗╨╕╨╡╨╜╤В╤Л ╨╜╨╡ ╤В╤А╨╛╨│╨░╨╗.
- ╨б╨▒╨╛╤А╨║╨░ ╤З╨╕╤Б╤В╨╛╨│╨╛ ╨┤╨╡╤А╨╡╨▓╨░ ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣: `cargo build -p horizon-client -j 1`
  (`RUST_MIN_STACK=67108864`, `CARGO_INCREMENTAL=0`) тАФ 3╨╝34╤Б, ╨╛╤В╨╗╨░╨┤╨╛╤З╨╜╤Л╨╡
  ╨╗╨╛╨│╨╕ `SCAN`/`COLLIDE` ╨╕╨╖ `motion.rs`/`block_collision_scan.rs` ╨╛╤В╨║╨░╤В╨░╨╜╤Л
  ╨┐╨╡╤А╨╡╨┤ ╤Б╨▒╨╛╤А╨║╨╛╨╣.
- ╨в╨╡╤Б╤В╤Л ╨┐╨╛╤Б╨╗╨╡ ╤Б╨╗╨╕╤П╨╜╨╕╨╣ ╨╕ ╨┐╤А╨░╨▓╨║╨╕: `cargo check -p horizon-client --lib` тАФ ok
  (2╨╝06╤Б, ╤Б╨╛ `RUST_MIN_STACK`); `cargo test -p horizon-core --lib
  --test-threads=1` тАФ 164 passed, 4 ignored; `cargo test -p horizon-protocol
  --lib` тАФ 496 passed, 1 ignored; `python -m unittest
  tests.test_gen_1211_tables` тАФ 18/18.
- `python tools/pr_ready.py --quick --base master`: scope 3 ╤Д╨░╨╣╨╗╨░ (+158/тИТ7),
  Cargo.lock ╨╜╨╡ ╨╝╨╡╨╜╤П╨╗╤Б╤П; rustfmt/clippy/╤В╨╡╤Б╤В╤Л ╨║╤А╨╡╨╣╤В╨╛╨▓ тАФ ┬л╨╜╨╡╤В Rust-╨┐╤А╨░╨▓╨╛╨║┬╗;
  label `skip-release`. ╨Ъ╤А╨░╤Б╨╜╤Л╨╡, ╨╜╨╛ ╨╜╨╡ ╨╜╨░╤И╨╕: **public tree** (╨▓ git ╨╗╨╡╨╢╨░╤В
  `packaging/android/.../*.java` тАФ ╤Б╨║╤А╨╕╨┐╤В ╨╖╨░╨┐╤А╨╡╤Й╨░╨╡╤В Java ╨▓ ╨┤╨╡╤А╨╡╨▓╨╡; ╤В╨░╨║ ╨╜╨░
  ╨▒╨░╨╖╨╡) ╨╕ **layers** (╤Г `horizon-android`/`horizon-mod-sdk`/
  `horizon-native-abi` ╨╜╨╡╤В ╨╖╨░╨┐╨╕╤Б╨╕ ╨▓ `tools/layers.json`; ╤В╨░╨║ ╨╜╨░ ╨▒╨░╨╖╨╡);
  **Python tests** 980 run, 6 failures + 6 errors тАФ ╨╜╨░ ╤Н╤В╨╛╨╣ ╨╝╨░╤И╨╕╨╜╨╡ ╨╜╨╡╤В
  MSVC `link.exe` (launcher fixture), ╨░ ╤З╨░╤Б╤В╤М ╤Б╨║╤А╨╕╨┐╤В╨╛╨▓ ╨╢╨┤╤С╤В `/bin/bash`
  (╨┐╨╛╨┤ Windows ╨┐╤Г╤В╤М ╨┐╤А╨╡╨▓╤А╨░╤Й╨░╨╡╤В╤Б╤П ╨▓ `C:Users...`). ╨Э╨░╤И ╤В╨╡╤Б╤В ╨│╨╡╨╜╨╡╤А╨░╤В╨╛╤А╨░ ╨▓
  ╤Н╤В╨╛╨╝ ╨┐╤А╨╛╨│╨╛╨╜╨╡ ╨╖╨╡╨╗╤С╨╜╤Л╨╣.
- ╨Ш╤В╨╛╨│ ╨┐╤А╨╛╨│╨╛╨╜╨░ 11: ╨┐╤Г╨╜╨║╤В 8 ╨╖╨░╨║╤А╤Л╤В ╨▓ ╨╛╨║╨╜╨╡ тАФ ╨┐╨╗╨╕╤В╨░ (╨┐╨░╨┤╨╡╨╜╨╕╨╡/╨┐╤А╨╛╤Е╨╛╨┤, ╤Д╨░╨║╤В╤Л
  ╨┐╨╡╤А-╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡) ╨╕ ╨╖╨░╨▒╨╛╤А/╤Б╤В╨╡╨╜╨░/╨║╨░╨╗╨╕╤В╨║╨░ (1.5, ╨╜╨╡ ╨╖╨░╨╗╨╡╨╖╤В╤М), ╨┐╨░╨╜╨╡╨╗╤М ╨║╨░╨║ ╨▓
  ╨▓╨░╨╜╨╕╨╗╨╡ (1.0). ╨н╤В╨░╨┐ 6 (26.3) ╨╖╨╡╨╗╤С╨╜╤Л╨╣ ╨▓ ╨╛╨║╨╜╨╡. `╨Т╨б╨Б ╨У╨Ю╨в╨Ю╨Т╨Ю` ╨╜╨╡ ╤Б╤В╨░╨▓╨╕╤В╤М:
  ╨┐╤Г╨╜╨║╤В╤Л 1тАУ7 ╨╕ 9 ╤Н╤В╨░╨┐╨░ 7 тАФ ╨╖╨░ main/net (╤Г main ╨╜╨╡╨╖╨░╨║╨╛╨╝╨╝╨╕╤З╨╡╨╜╨╜╤Л╨╣ ╤А╨╡╨╜╨┤╨╡╤А
  ╨║╤А╨╛╨▓╨░╤В╨╡╨╣, ╤Г net тАФ creative/native), ╤Б╨║╤А╨╕╨╜╤И╨╛╤В╤Л ╤Н╤В╨╕╤Е ╨┐╤Г╨╜╨║╤В╨╛╨▓ ╨┤╨╡╨╗╨░╨╡╤В qa
  ╨┐╨╛╤Б╨╗╨╡ ╨╕╤Е ╨║╨╛╨╝╨╝╨╕╤В╨╛╨▓.
- ╨Ч╨░╨╝╨╡╤В╨║╨░ main: `tools/gen_1211_tables.py` ╨┐╤А╨░╨▓╨╕╨╗╨╕ ╨╕ main (offset/plant), ╨╕
  qa (`state_geometry`/`state_is_full`, `collision_cells` +
  `fence_collision`/`wall_collision`/`gate_collision`, ╨╛╨▒╨╛╨▒╤Й╤С╨╜╨╜╤Л╨╡
  `_fill_cells`/`_change_planes`/`compressed_grid` ╨┤╨╛ ╤Б╨╡╤В╨║╨╕ 16x24x16).
  ╨Я╤А╨╕ ╤Б╨╗╨╕╤П╨╜╨╕╨╕ ╤Б╨╛╤Е╤А╨░╨╜╨╕╤В╤М ╨╛╨▒╨╡ ╤З╨░╤Б╤В╨╕ ╨╕ **╨┐╨╡╤А╨╡╨│╨╡╨╜╨╡╤А╨╕╤А╨╛╨▓╨░╤В╤М**
  `.local/horizon-client/1.21.11` (`gen_1211_tables.py --reports тАж --root
  тАж`): ╨▒╨╡╨╖ ╤Н╤В╨╛╨│╨╛ ╨▓ ╨┐╤А╨╛╨│╨╛╨╜╨╡ ╨╛╤Б╤В╨░╨╜╤Г╤В╤Б╤П ╤Б╤В╨░╤А╤Л╨╡ 1.0-╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╕ ╨╖╨░╨▒╨╛╤А╨░/╤Б╤В╨╡╨╜╤Л/
  ╨║╨░╨╗╨╕╤В╨║╨╕. ╨в╨╡╨╝ ╨╢╨╡ ╤Б╨║╤А╨╕╨┐╤В╨╛╨╝ ╨╖╨░╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П ╨╕ ╨║╨╛╨╜╤В╤Г╤А/╨╛╨║╨║╨╗╤О╨╖╨╕╤П ╨┐╨╗╨╕╤В.
- ╨Ю╤Б╤В╨░╨╗╨╛╤Б╤М ╤Г qa: ╨╛╨║╨╜╨╛-╤Б╨╜╨╕╨╝╨║╨╕ ╨┐╤Г╨╜╨║╤В╨╛╨▓ 1тАУ7 ╨╕ 9 (╨┐╨╛╤Б╨╗╨╡ ╨║╨╛╨╝╨╝╨╕╤В╨╛╨▓ main/net),
  ╤Д╨╕╨╜╨░╨╗╤М╨╜╨░╤П ╤Б╤В╤А╨╛╨║╨░ ┬л╨Т╨б╨Б ╨У╨Ю╨в╨Ю╨Т╨Ю┬╗ тАФ ╤В╨╛╨╗╤М╨║╨╛ ╨║╨╛╨│╨┤╨░ ╨▓╤Б╨╡ ╨┐╤Г╨╜╨║╤В╤Л ╤Н╤В╨░╨┐╨░ 7
  ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜╤Л ╨▓ ╨╛╨║╨╜╨╡; ╨┐╤А╨╕ ╤Б╨▓╨╡╨┤╨╡╨╜╨╕╨╕ тАФ ╨┐╨╛╤Б╨╗╨╡╨┤╨╜╨╕╨╣ `cargo fmt` (╤Б╤В╨░╤А╤Л╨╡ ╤Д╨░╨╣╨╗╤Л
  1.21.11 ╨▓ `horizon-protocol` ╨┐╨╛-╨┐╤А╨╡╨╢╨╜╨╡╨╝╤Г ╨╜╨╡ ╨╛╤В╤Д╨╛╤А╨╝╨░╤В╨╕╤А╨╛╨▓╨░╨╜╤Л, ╤Н╤В╨╛ ╨▒╤Л╨╗╨╛ ╨┤╨╛
  qa; ╨╝╨░╤Б╤Б╨╛╨▓╤Л╨╣ fmt ╨┤╨░╤Б╤В ╨║╨╛╨╜╤Д╨╗╨╕╨║╤В╤Л ╤Б ╤З╤Г╨╢╨╕╨╝╨╕ ╨▓╨╡╤В╨║╨░╨╝╨╕).


## ╨н╤В╨░╨┐ 7 тАФ ╨╕╨│╤А╨░╨▒╨╡╨╗╤М╨╜╨╛╤Б╤В╤М (╤А╤Г╤З╨╜╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╨┐╨╛╨╗╤М╨╖╨╛╨▓╨░╤В╨╡╨╗╤П 16.11.2026, ╨Э╨Х ╨У╨Ю╨в╨Ю╨Т╨Ю)

╨Я╨╛╨╗╤М╨╖╨╛╨▓╨░╤В╨╡╨╗╤М ╨╖╨░╤И╤С╨╗ ╨╛╨║╨╜╨╛╨╝ (Horizon-1.21.11.bat: ╤Б╨╡╤А╨▓╨╡╤А 25566, HORIZON_GAME_VERSION=1.21.11) ╨╕ ╨╜╨░╤И╤С╨╗:

1. ╨Э╨╡╤В ╨╛╨║╤А╨░╤Б╨║╨╕ ╨▒╨╕╨╛╨╝╨╛╨▓: ╤В╤А╨░╨▓╨░/╨╗╨╕╤Б╤В╨▓╨░ ╤З╨░╤Б╤В╨╕╤З╨╜╨╛ ╤Б╨╡╤А╤Л╨╡ ╨╕╨╗╨╕ ╨╢╤С╨╗╤В╨╛-╨╛╨╗╨╕╨▓╨║╨╛╨▓╤Л╨╡ (grass/foliage colormap 1.21.11 ╨╜╨╡ ╨┐╤А╨╕╨╝╨╡╨╜╤П╨╡╤В╤Б╤П).
2. ╨Ф╤Л╤А╤Л ╨▓ ╤А╨╡╨╗╤М╨╡╤Д╨╡: ╤З╨░╤Б╤В╤М ╨│╤А╨░╨╜╨╡╨╣/╨▒╨╗╨╛╨║╨╛╨▓ ╨╜╨╡ ╤А╨╕╤Б╤Г╨╡╤В╤Б╤П, ╤Б╨║╨▓╨╛╨╖╤М ╨╝╨╕╤А ╨▓╨╕╨┤╨╜╨╛ ╨╜╨╡╨▒╨╛.
3. ╨з╨░╤Б╤В╤М ╨▒╨╗╨╛╨║╨╛╨▓ ╨▒╨╡╨╖ ╤В╨╡╨║╤Б╤В╤Г╤А (missing).
4. ╨Ь╨╡╨╜╤О ╨┐╨░╤Г╨╖╤Л: ╨┐╤Г╤Б╤В╤Л╨╡ ╨╕╨║╨╛╨╜╨║╨╕-╨║╨╜╨╛╨┐╨║╨╕, ╨▓╨╝╨╡╤Б╤В╨╛ ╤В╨╡╨║╤Б╤В╨░ ╨║╨╗╤О╤З menu.worldOptions.buttonтАж тАФ ╨╜╨╡╤В ╨┐╨╡╤А╨╡╨▓╨╛╨┤╨╛╨▓ 1.21.11.
5. ╨Ш╨╜╨▓╨╡╨╜╤В╨░╤А╤М (E) ╨╜╨╡ ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П.
6. ╨з╨░╤В (T, /) ╨╜╨╡ ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П.
7. ╨б╨┐╨╕╤Б╨╛╨║ ╨╕╨│╤А╨╛╨║╨╛╨▓ (Tab) ╨╜╨╡ ╤А╨░╨▒╨╛╤В╨░╨╡╤В.
8. ╨д╨╕╨╖╨╕╨║╨░/╨┤╨▓╨╕╨╢╨╡╨╜╨╕╨╡ ╨╕╨│╤А╨╛╨║╨░ ╨║╤А╨╕╨▓╤Л╨╡ (╨║╨╛╨╗╨╗╨╕╨╖╨╕╨╕, ╨│╤А╨░╨▓╨╕╤В╨░╤Ж╨╕╤П, ╨┐╤А╤Л╨╢╨╛╨║, ╤Б╨║╨╛╤А╨╛╤Б╤В╤М тАФ ╤Б╨▓╨╡╤А╨╕╤В╤М ╤Б ╨▓╨░╨╜╨╕╨╗╨╛╨╣ 1.21.11).
   ╨Ю╨▒╤П╨╖╨░╤В╨╡╨╗╤М╨╜╨░╤П ╨┐╤А╨╛╨▓╨╡╤А╨║╨░ ╨▓ ╨╛╨║╨╜╨╡: ╨┐╤А╤Л╨╢╨║╨╛╨╝ ╤Б ╨╖╨╡╨╝╨╗╨╕ ╨Э╨Х╨Ы╨м╨Ч╨п ╨╖╨░╨╗╨╡╨╖╤В╤М ╨╜╨░ ╨╖╨░╨▒╨╛╤А/╤Б╤В╨╡╨╜╤Г (╨║╨╛╨╗╨╗╨╕╨╖╨╕╤П 1.5 ╨▒╨╗╨╛╨║╨░), ╨╕╨│╤А╨╛╨║ ╨╜╨╡ ╨┤╨╛╨╗╨╢╨╡╨╜ ╨▓╤Б╤В╨░╨▓╨░╤В╤М ╨╜╨░ ╨▓╨╡╤А╤Е ╨╖╨░╨▒╨╛╤А╨░; ╤В╨░╨║╨╢╨╡ ╤Б╤В╨╡╨╜╨░, ╨║╨░╨╗╨╕╤В╨║╨░, ╨┐╨░╨╜╨╡╨╗╤М, ╤Б╤В╤Г╨┐╨╡╨╜╤М╨║╨░/╨┐╨╗╨╕╤В╨░ (╨╜╨░ ╨╜╨╕╤Е ╨╖╨░╨╗╨╡╨╖╨░╤В╤М ╨╝╨╛╨╢╨╜╨╛).

9. ╨Я╤А╨╛╨╕╨╖╨▓╨╛╨┤╨╕╤В╨╡╨╗╤М╨╜╨╛╤Б╤В╤М: ╨╝╨░╤Б╤Б╨╛╨▓╤Л╨╡ ╨▓╨╖╤А╤Л╨▓╤Л TNT ╨┤╨░╤О╤В ~1 FPS (debug-╤Б╨▒╨╛╤А╨║╨░). ╨Я╤А╨╛╨▓╨╡╤А╨╕╤В╤М ╨╕ ╨╛╨┐╤В╨╕╨╝╨╕╨╖╨╕╤А╨╛╨▓╨░╤В╤М ╨╜╨░ release (cargo build --release): ╨┐╤А╨░╨╣╨╝╨╕╨╜╨│/╤Д╨╕╨╖╨╕╨║╨░ TNT, ╤З╨░╤Б╤В╨╕╤Ж╤Л ╨▓╨╖╤А╤Л╨▓╨╛╨▓, ╨┐╨╡╤А╨╡╤Б╨▒╨╛╤А╨║╨░ ╤З╨░╨╜╨║╨╛╨▓ тАФ ╤Ж╨╡╨╗╤М ╨║╨░╨║ ╨▓ 26.3, ╨▒╨╡╨╖ ╨┐╤А╨╛╤Б╨░╨┤╨╛╨║. (╨▓╨╡╤В╨║╨░ main)
╨Я╤А╨░╨▓╨╕╨╗╨╛: ╤Д╨╕╨╜╨░╨╗╤М╨╜╤Г╤О ╨╛╤В╨╝╨╡╤В╨║╤Г ╨╖╨░╨▓╨╡╤А╤И╨╡╨╜╨╕╤П (╤Б╤В╨╛╨┐-╤Д╤А╨░╨╖╤Г ╤Ж╨╕╨║╨╗╨░) ╨┐╨╕╤Б╨░╤В╤М ╨╛╤В╨┤╨╡╨╗╤М╨╜╨╛╨╣ ╤Б╤В╤А╨╛╨║╨╛╨╣ ╨в╨Ю╨Ы╨м╨Ъ╨Ю ╨║╨╛╨│╨┤╨░ ╨║╨░╨╢╨┤╤Л╨╣ ╨┐╤Г╨╜╨║╤В ╨▓╤Л╤И╨╡ ╨┐╤А╨╛╨▓╨╡╤А╨╡╨╜ ╨▓ ╨Ю╨Ъ╨Э╨Х (╨╜╨╡ --offscreen) ╤Б╨╛ ╤Б╨║╤А╨╕╨╜╤И╨╛╤В╨╛╨╝ ╤З╨╡╤А╨╡╨╖ horizon-ctl, ╨╕ ╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П 26.3 ╨╖╨╡╨╗╤С╨╜╨░╤П. ╨а╨░╨╖╨┤╨╡╨╗╨╡╨╜╨╕╨╡: main тАФ 1тАУ4 (╤А╨╡╨╜╨┤╨╡╤А/╤А╨╡╤Б╤Г╤А╤Б╤Л/UI), net тАФ 5тАУ7 (╤Н╨║╤А╨░╨╜╤Л, ╨┐╨░╨║╨╡╤В╤Л ╤З╨░╤В╨░/╨╕╨╜╨▓╨╡╨╜╤В╨░╤А╤П/╤В╨░╨▒╨░), qa тАФ 8 + ╨┐╤А╨╛╨▓╨╡╤А╨║╨╕ ╤Б╨║╤А╨╕╨╜╤И╨╛╤В╨░╨╝╨╕ ╨▓╤Б╨╡╤Е ╨┐╤Г╨╜╨║╤В╨╛╨▓.


## ╨н╤В╨░╨┐ 8 тАФ ╨╛╨┤╨╕╨╜╨╛╤З╨╜╨░╤П ╨╕╨│╤А╨░ ╨╕ LAN ╨╜╨░ 1.21.11 (╨╜╨░╨╣╨┤╨╡╨╜╨╛ ╨┐╨╛╨╗╤М╨╖╨╛╨▓╨░╤В╨╡╨╗╨╡╨╝ 16.11.2026, ╨Э╨Х ╨У╨Ю╨в╨Ю╨Т╨Ю)

╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨┐╨╛╨╗╤М╨╖╨╛╨▓╨░╤В╨╡╨╗╤П: ╨╗╨╛╨║╨░╨╗╤М╨╜╤Л╨╣ ╨╝╨╕╤А, ╤Б╨╛╨╖╨┤╨░╨╜╨╜╤Л╨╣ ╨▓ Horizon ╤Б HORIZON_GAME_VERSION=1.21.11 ╨╕ ╨╛╤В╨║╤А╤Л╤В╤Л╨╣ ╨┤╨╗╤П LAN, ╨▓╨░╨╜╨╕╨╗╤М╨╜╤Л╨╣ ╨║╨╗╨╕╨╡╨╜╤В 1.21.11 ╨╜╨╡ ╨┐╤Г╤Б╨║╨░╨╡╤В: ┬л╨Ъ╨╗╨╕╨╡╨╜╤В ╨╜╨╡╤Б╨╛╨▓╨╝╨╡╤Б╤В╨╕╨╝! ╨Ш╤Б╨┐╨╛╨╗╤М╨╖╤Г╨╣╤В╨╡ 26.3┬╗. ╨Я╤А╨╕╤З╨╕╨╜╨░ ╨▓ ╨║╨╛╨┤╨╡: ╨▓╤Б╤В╤А╨╛╨╡╨╜╨╜╤Л╨╣ ╤Б╨╡╤А╨▓╨╡╤А ╨╕ LAN-╤Е╨╛╤Б╤В ╨▒╨╡╤А╤Г╤В PROTOCOL_VERSION/GAME_VERSION ╨╕╨╖ ╨┐╨╕╨╜╨░ 26.3 (horizon-core/src/version.rs VANILLA_VERSION="26.3", horizon-protocol lib.rs), lan/conn.rs ╨╛╤В╨║╨░╨╖╤Л╨▓╨░╨╡╤В ╨▓╤Б╨╡╨╝, ╨║╤А╨╛╨╝╨╡ 777; world_session.rs ╨┐╨╕╤И╨╡╤В ┬лStarting integrated minecraft server version 26.3┬╗. ╨в╨╛ ╨╡╤Б╤В╤М ╨▓ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 ╨╜╨░╤В╨╕╨▓╨╡╨╜ ╤В╨╛╨╗╤М╨║╨╛ ╨║╨╗╨╕╨╡╨╜╤В ╨║ ╨▓╨╜╨╡╤И╨╜╨╡╨╝╤Г ╤Б╨╡╤А╨▓╨╡╤А╤Г, ╨░ ╨╛╨┤╨╕╨╜╨╛╤З╨╜╤Л╨╣ ╨╝╨╕╤А ╨▓╤Б╤С ╨╡╤Й╤С ╨┤╨▓╨╕╨╢╨╛╨║ 26.3.

╨Ч╨░╨┤╨░╤З╨╕:
1. ╨Т╤Б╤В╤А╨╛╨╡╨╜╨╜╤Л╨╣ ╤Б╨╡╤А╨▓╨╡╤А ╨╕ LAN ╨▓ ╨┐╤А╨╛╤Д╨╕╨╗╨╡ 1.21.11 ╨│╨╛╨▓╨╛╤А╤П╤В ╨┐╤А╨╛╤В╨╛╨║╨╛╨╗╨╛╨╝ 774, ╨▓╨╡╤А╤Б╨╕╤П ┬л1.21.11┬╗ ╨▓ ╤Б╤В╨░╤В╤Г╤Б╨╡/╨╗╨╛╨│╨░╤Е/level.dat (DataVersion 4671), ╤А╨╡╨│╨╕╤Б╤В╤А╤Л ╨╕ ╨┤╨░╨╜╨╜╤Л╨╡ 1.21.11.
2. ╨У╨╡╨╜╨╡╤А╨░╤Ж╨╕╤П ╨╝╨╕╤А╨░ 1.21.11 (╨╜╨╡ 26.3), ╤Д╨╛╤А╨╝╨░╤В ╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╨╕╤П 1.21.11; ╨╝╨╕╤А, ╤Б╨╛╨╖╨┤╨░╨╜╨╜╤Л╨╣ ╨▓ Horizon 1.21.11, ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В╤Б╤П ╨▓╨░╨╜╨╕╨╗╤М╨╜╤Л╨╝ 1.21.11 ╨╕ ╨╜╨░╨╛╨▒╨╛╤А╨╛╤В.
3. ╨Я╤А╨╛╨▓╨╡╤А╨║╨░ ╨▓ ╨Ю╨Ъ╨Э╨Х: Horizon 1.21.11 ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В ╨╝╨╕╤А ╨┤╨╗╤П LAN, ╨▓╨░╨╜╨╕╨╗╤М╨╜╤Л╨╣ ╨║╨╗╨╕╨╡╨╜╤В 1.21.11 ╨╖╨░╤Е╨╛╨┤╨╕╤В ╨╕ ╨╕╨│╤А╨░╨╡╤В; ╤Б╨║╤А╨╕╨╜╤И╨╛╤В╤Л ╨╛╨▒╨╛╨╕╤Е ╨╛╨║╨╛╨╜. 26.3 ╨╛╨┤╨╕╨╜╨╛╤З╨╜╨░╤П ╨╕╨│╤А╨░ ╨╜╨╡ ╨╗╨╛╨╝╨░╨╡╤В╤Б╤П (╤А╨╡╨│╤А╨╡╤Б╤Б╨╕╤П).
╨а╨░╨╖╨┤╨╡╨╗╨╡╨╜╨╕╨╡: net тАФ ╨┐╤Г╨╜╨║╤В 1 (LAN/╨┐╤А╨╛╤В╨╛╨║╨╛╨╗), main тАФ ╨┐╤Г╨╜╨║╤В 2 (╨╝╨╕╤А/╤Б╨╛╤Е╤А╨░╨╜╨╡╨╜╨╕╤П), qa тАФ ╨┐╤Г╨╜╨║╤В 3.
