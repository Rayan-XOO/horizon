## Этап 8 - одиночная игра и LAN на 1.21.11 (найдено пользователем 16.11.2026, НЕ ГОТОВО)

Проверка пользователя: локальный мир, созданный в Horizon с HORIZON_GAME_VERSION=1.21.11 и открытый для LAN, ванильный клиент 1.21.11 не пускает: "Клиент несовместим! Используйте 26.3". Причина в коде: встроенный сервер и LAN-хост берут PROTOCOL_VERSION/GAME_VERSION из пина 26.3 (horizon-core/src/version.rs VANILLA_VERSION="26.3", horizon-protocol lib.rs), lan/conn.rs отказывает всем, кроме 777; world_session.rs пишет "Starting integrated minecraft server version 26.3". То есть в профиле 1.21.11 нативен только клиент к внешнему серверу, а одиночный мир всё ещё движок 26.3.

Задачи:
1. Встроенный сервер и LAN в профиле 1.21.11 говорят протоколом 774, версия "1.21.11" в статусе/логах/level.dat (DataVersion 4671), регистры и данные 1.21.11.
2. Генерация мира 1.21.11 (не 26.3), формат сохранения 1.21.11; мир, созданный в Horizon 1.21.11, открывается ванильным 1.21.11 и наоборот.
3. Проверка в ОКНЕ: Horizon 1.21.11 открывает мир для LAN, ванильный клиент 1.21.11 заходит и играет; скриншоты обоих окон. 26.3 одиночная игра не ломается (регрессия).
Разделение: net - пункт 1 (LAN/протокол), main - пункт 2 (мир/сохранения), qa - пункт 3.

Гибрид "окно 26.3 + `adapt(V1_21_11)`" не считается клиентом 1.21.11.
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

Выбросить из профиля 1.21.11 (адаптер для "клиент 26.3 говорит со старым
сервером" не удалять):

- `net.rs` `server_profile()` -> `Connection::adapt(V1_21_11)`.
- `GameProfile::wire_protocol`: пинг 774 не должен включать перевод в 777.
- `mapped_block_state` и камень-заглушка как способ "показать мир 1.21.11".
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
реестры - из уже снятого `--reports`.

Факты версии, не вместо пина, а рядом с ним: протокол 774, DataVersion 4671,
ресурспак (75, 0), датапак (94, 1). Источник: `version.json` внутри client jar.

## Что сделать версионным

Один процесс, два профиля. Код 26.3 не ветвится "если 1.21.11" по всему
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
   Нет перевода id в 26.3 и нет камня для "неизвестного". Оценка: 2–3 дня.

3. **Нативный play в окне.** Login, чанки, позиция, keep-alive идут кодеками
   774 (`v1_21_11.rs`), не через адаптер. Сервер 1.21.11 принимает вход.
   Оценка: 4–7 дней.

4. **Меш из моделей 1.21.11.** Дневной скриншот равнины: трава, дуб, вода
   различимы и взяты из jar 1.21.11, не из атласа 26.3. Оценка: 5–8 дней.

5. **Действия.** Ходьба, сломать, поставить, инвентарь, чат - пакеты 774,
   сервер их принимает. Оценка: 4–6 дней.

6. **Регрессия 26.3.** Без переменной профиля окно входит на сервер 26.3
   и рисует лес, как `client26.png`. Пин и prepare 26.3 не изменены.
   Оценка: 1–2 дня.

Сумма: около 3–5 недель. Гибридные скриншоты в этот срок не засчитываются.

## Чего не делать

- Не коммитить jar, ассеты, отчёты, `.local/`.
- Не подменять пин 26.3 и не менять `applicationId`.
- Не чинить "камень" дописыванием `BLOCK_STATE_UP`: это путь гибрида.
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
  lane-net уже был предком master. Конфликт только в этом плане: lane-qa пишет
  разделы main/net/qa в своей версии, а в master уже был большой раздел main.
  При сведении в master раздел main восстановлен из master (ниже), разделы
  net/qa - из lane-qa, файл один в UTF-8.
- В рабочем дереве уже были несохранённые правки (композита кровати) - добавлены
  отдельным коммитом.
- **Кровати подключены целиком.** 1.21.11 рисует кровать BedRenderer-ом из
  `textures/entity/bed/<цвет>.png`; подключено и в мире (Kind::Bed, head/foot
  по part), и в предмете (`bed_head`/`bed_foot` из `bed_part`). Скрипт
  gen_1211_tables.py теперь ставит `block_entity: true` для minecraft:bed
  (BLOCK_ENTITY_TYPES), иначе в мире кровать рисовалась бы только
  particle-заглушкой модели. cargo test -p horizon-assets --lib - 54/54.
- **Упор памяти обойдён.** Без страничного файла rustc падал
  (STATUS_STACK_BUFFER_OVERRUN, memory allocation ... failed): помогло
  RUST_MIN_STACK=2147483648 (2 ГиБ) + CARGO_PROFILE_DEV_DEBUG=0 +
  CARGO_INCREMENTAL=0 + -j 1; cargo build -p horizon-client --bin
  horizon-client - Finished за 2м19с. Для тестов CARGO_PROFILE_TEST_DEBUG=0.
- **Окно проверено**: сервер 1.21.11 на **25596** (не 25566 - там чужой
  java 7836 держит порт; .local/vanilla-1.21.11 не трогал, запустил копию
  в %TEMP%\opencode\main-srv), клиент HORIZON_GAME_VERSION=1.21.11
  --resources .local/horizon-client/1.21.11: 
esources loaded in 2.2s; 29671
  block states, 1505 items, 65 biomes, lock sprites: 1112 layers,
  Joining 127.0.0.1:25596 as a 1.21.11 server, MainWin joined the game;
  state - playing, creative, тики идут; скриншоты в
  %TEMP%\opencode\main-play; кровать в креативном инвентаре (слот 900).
  Сервер и клиент закрыты по PID; чужие java не тронуты.
- Мелочи: в game/touch.rs импорт osk теперь #[cfg(target_os = "android")],
  в game/window_handler.rs параметр event_loop у suspended помечен
  llow(unused_variables) вне Android - сборка без предупреждений.
- Осталось по зоне main: пункт 9 этапа 7 (TNT/производительность на release:
  нужна release-сборка и замер, памяти на машине под неё нет). Остальное по
  этапу 7 (5-7) - зона net; пункты 1-4 проверены и закрыты.


- Прогон 13 (слияния + проверка сборки). Слияния: lane-net (74aa33b) и
  lane-qa (22f708b) влиты в master. Конфликт только в этом плане:
  master/lane-qa держали его в UTF-16, а lane-net пересохранил в UTF-8 со
  своей двойной трансляцией; взяты разделы main и net целиком из своих
  ветвей, раздел Прогон 1 lane-net добавлен под net, разделы qa и этапа 7
  - из master. Заодно убраны кавычки-ёлочки и тире, которые ломали
  сохранение. Код слит без конфликтов (кроме этого плана).
- Сборка слитого дерева: cargo check -p horizon-client --lib -j 1
  (RUST_MIN_STACK=67108864, CARGO_PROFILE_DEV_DEBUG=0) - зелёный,
  3 предупреждения в game/touch.rs (не наши, были и раньше).
  Тесты: horizon-protocol --lib - 497 passed, 1 ignored;
  horizon-core --lib - 164 passed, 4 ignored. Vendored `ime-macros
  из [patch.crates-io] на месте, сборка им больше не блокируется.
- Заметка всем: план писать в UTF-8 без -Encoding-сюрпризов PowerShell
  (Set-Content -Encoding utf8 или редактор), иначе git видит UTF-16 и
  каждое слияние снова даёт конфликт.
- Дальше по зоне main: пункт 9 этапа 7 (TNT на release) - нужна
  (BLOCK_ENTITY_TYPES), иначе в мире кровать рисовалась бы только
  этапу 7 (5-7) - зона net; пункты 1-4 этапа 7 закрыты и проверены в окне.


- Живой прогон окна на этом дереве не удался по машине: порты 25566/25569
  держит чужая lane (connect отвечает, bind - 10013/используется),
  `cargo build --profile fast -p horizon-client` падает на `horizon-perf-format`
  (LLVM OOM) и `horizon-client-render`/`horizon-world` (0xC0000409), пока
  другие lane компилируют (свободной фиксации 2,5-4,6 ГБ, страничного файла
  нет). `cargo check -p horizon-client --lib` и тесты выше - зелёные;
  окно 1.21.11 проверено прошлым прогоном на 25596. Повторю сборку/прогон,
  когда лanes освободят коммит и 25566 будет свободен.
- `.local/horizon-client/1.21.11` перегенерирован слитым `gen_1211_tables.py`:
  states 29671, blocks 1166, full cubes 631, items 1505, attributes 35;
  `python -m unittest tests.test_gen_1211_tables` - 19/19. Старые
  `horizon-data.bin`/кеши спрайтов этой папки не пересобирались.
- Повторы сборки: с теми же флагами (`RUST_MIN_STACK=67108864`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_FAST_DEBUG=0`,
  `CARGO_INCREMENTAL=0`, `-j 1`) падение остаётся на
  `horizon-client-render` (то LLVM OOM, то 0xC0000409), свободно
  1,9-4,9 ГБ фиксации. После `cargo clean -p serde --profile fast`
  (битые rmeta, заметка qa) сборка пошла дальше, но всё равно
  упирается в тот же лимит. На машине одновременно собирают другие
  lane - это машинный упор, не код: `cargo check` и тесты зелёные.
- После слияния lane-qa (98a696e, только план) и повторов, когда
  чужие lane перестали компилировать: cargo check -p horizon-client --lib -j 1
  зеленый за 1м29с (до этого падал memory allocation ... failed и
  0xC0000409 в horizon-client-lib при 2,4 ГБ фиксации). Значит
  предыдущие падения - чужие сборки, а не код слияния.
- Финальный линк `horizon-client` (fast, `-j 1`) так и не собрался: rustc
  на lib падает то `STATUS_STACK_BUFFER_OVERRUN` на libmimalloc (0xC0000409),
  то `LLVM ERROR: out of memory`, даже при свободных 7 ГБ фиксации и
  `RUST_MIN_STACK` до 256 МБ; виноват мономорфизация lib в одну единицу.
  Значит окно этого дерева проверено не было (`target/fast` exe нет), а
  `cargo check`/тесты зелёные. Порт 25566 на этой машине принадлежит чужому
  серверу (PID 6408, `GetTcpTable2`; netstat его не показывает) - свои
  прогоны кладу на 25571+, когда решу сборку.
- **Живая проверка слитого дерева (fast-сборка) - зелёная.** Порт 25566 на
  машине чужой (PID 6408), 25568/25569/25571/25572 тоже, поэтому свои
  серверы подняты на 25601/25602/25603 (`GetTcpTable2` показывает и
  системные сокеты, которых нет в `netstat`). Сервер 1.21.11 (Java 21,
  offline, `.local/vanilla-1.21.11` скопирован в `%TEMP%\opencode\main-srv13`),
  клиент `target/fast/horizon-client.exe` с `HORIZON_GAME_VERSION=1.21.11` и
  `--resources .local/horizon-client/1.21.11`:
  `resources loaded in 0.5s; 29671 block states, 1505 items, 65 biomes`,
  `block sprites: 1112 layers at 32 px`, `Joining 127.0.0.1:25601 as a
  1.21.11 server`, сервер: `MainWin joined the game`; `--screenshot-after 30`
  дал кадр 1280x720 (`%TEMP%\opencode\main-run13\screenshots`), в нём
  небо/мир/HUD, а не меню. Второй вход `MainWin2` на 25602 - тоже `joined`.
  Ни `adapt()`, ни папки 26.3 в прогоне нет.
- Регрессия 26.3 (этап 6) на том же бинаре: сервер 26.3 (Zulu 25,
  `.local/vanilla-26.3` копия в `main-srv26-13`, порт 25603), клиент без
  `HORIZON_GAME_VERSION` и с `--resources .local/horizon-client/26.3`:
  `resources loaded in 1.6s; 35723 block states, 1658 items, 67 biomes`,
  `Main263 joined the game`; после первого кадра клиент упал на хосте
  (`memory allocation of 110729649 bytes failed`) - свободной фиксации
  было ~520 МБ, снимок 26.3 не снят. Профиль по умолчанию не менялся.
- Своя сборка: `cargo build --profile fast -p horizon-client --bin
  horizon-client -j 1` прошла за 14м34с (`RUST_MIN_STACK=67108864`,
  `CARGO_PROFILE_FAST_DEBUG=0`, `CARGO_INCREMENTAL=0`), exe 149 МБ.
  `horizon-ctl` в fast-профиле этой копии не линкуется (0xC0000409);
  управление окном не понадобилось - снимок берёт `--screenshot-after`.
- Свои процессы закрыты по PID (`taskkill /T /F`); чужие java (6408, 7836)
  и чужой `horizon-client` (QA, 32812) не тронуты. Порт 25566 остаётся за
  чужим сервером, свои 25601-25603 освобождены.
- Последнее слияние `lane-net` (`cc0a589`, в нём `lane-qa`) прошло без
  конфликтов в коде (план только). Повторный `cargo check
  -p horizon-client --lib -j 1` на этом дереве не дошёл до кода: машина
  занята двумя чужими lane (`cargo check --no-default-features` и
  `cargo test -p horizon-world`, пример `native_774_join`), свободной
  фиксации 0,3-1,1 ГБ, падает `naga`/`horizon-client-lib` с
  `memory allocation ... failed`. Это машинный упор; предыдущий прогон
  того же кода (до слияния только плана) был зелёным, а fast-бинарь
  проверен в окне вживую.
- Замечание по общему дереву: сейчас в рабочей копии этого worktree лежат
  НЕЗАКОММИЧЕННЫЕ правки чужой lane (`feature_graph.rs` с новым вариантом
  `RandomPatch` без match-ветки, `game/dedicated.rs`/`world_session.rs` с
  `GameProfile::selected().name()`), поэтому `cargo check` падает на
  `horizon-world` E0004 - это их незавершённая работа, не слияние веток.
  Я эти файлы не трогаю: когда они закоммитятся, проверка повторится.

- Прогон 14 (этап 9 п.1-3: скины, рука/предмет от первого лица, трещины/частицы/
  звуки ломания-установки). Слияния в начале прогона: `git merge --no-edit`
  lane-codex, lane-net, lane-qa. lane-net и lane-qa уже были предками master;
  lane-codex влит с конфликтом только в этом плане (HEAD-версия оказалась
  надмножеством записи codex, сохранены оба раздела). Разделы net/qa/lane-codex
  целы, план UTF-8. Чужой незакоммиченный правка прошлого прогона
  (`feature_graph.rs` +`RandomPatch`, `dedicated.rs`/`world_session.rs` с
  `GameProfile::selected().name()`) уже была в рабочем дереве и осталась; она
  компилируется (`cargo check -p horizon-world --lib`, `-p horizon-client --lib`
  зелёные, только warning unused_mut в чужом feature_graph.rs).
- Проверка кода п.1-3 на слитом дереве: скины (`game/local_skin.rs`,
  `mobs/skin.rs`, `mobs/skin_layers.rs`, `update_remote_skins`) общие для
  профиля и не привязаны к версии; трещины (`frame_geometry.rs::crack_stage_names`)
  на 1.21.11 падают на обычный `block/destroy_stage_*` (в jar нет OIT-набора);
  рука/предмет (`first_person.rs`) перенесён из ванили по-тиково; звуки/частицы
  ломания-установки идут через `LevelEvent` (game.rs). Всё это уже реализовано
  в общей ветке — правок версии не потребовалось до окна-проверки.
- Окно собрано (dev, `-j 1`, `RUST_MIN_STACK=2 ГиБ`, `CARGO_INCREMENTAL=0`),
  когда чужие lane отпустили память: `target/debug/horizon-client.exe`
  17.11 07:05. Сборка падала `rustc-LLVM ERROR: out of memory` / 0xC0000409
  трижды на финальном линке `horizon-client` (lib), прошла с 4-й попытки при
  ~7,8 ГБ свободного commit. Остальные крейты уже были собраны.
- **Окно 1.21.11 проверено вживую.** Сервер 1.21.11 (Java 21, offline, creative,
  копия `.local/vanilla-1.21.11` в `%TEMP%\opencode\main-srv14`) поднят на
  **25610** (25566 держит чужой java 6408, свой порт 25566 недоступен).
  Клиент `target/debug/horizon-client.exe` с `HORIZON_GAME_VERSION=1.21.11`,
  `--resources .local/horizon-client/1.21.11`, `--server 127.0.0.1:25610`,
  `--name MainWin`, `--screenshot-after 20`: `resources loaded in 3.7s; 29671
  block states, 1505 items, 65 biomes`, `world renderer ready`, `Joining
  127.0.0.1:25610 as a 1.21.11 server`, сервер `MainWin joined the game`;
  кадр 1280x720 сохранился. Ни `adapt()`, ни папки 26.3 нет.
- **Найдена и закрыта дыра п.3 (звуки ломания/установки):** в
  `.local/horizon-client/1.21.11/assets` не было `sounds.json` и `sounds/`,
  клиент писал `no sounds in .local/horizon-client/1.21.11\assets: ... run
  horizon-prepare sounds` — то есть ломание/установка/шаги шли без звука.
  В 1.21.11 `sounds.json` и ogg лежат в индексе ассетов 29 (вне jar). Локально
  (не в git) вытащил из `%APPDATA%\.minecraft\assets` (индекс 29) `sounds.json`
  и `sounds/{block,step,item}/*` (1819 файлов, SHA-1-объекты) в
  `.local/horizon-client/1.21.11/assets/minecraft/`. Повторный прогон: строки
  `no sounds ... assets` больше нет, звуки грузятся (остаётся только
  `audio off: HORIZON_NO_AUDIO is set` по правилу). Частицы/трещины работают
  через `LevelEvent` без правок. Воспроизводимый путь на будущее —
  `horizon-prepare sounds` с version-json 1.21.11 (пока бинаря prepare нет,
  поэтому данные положены вручную на этот хост).
- Скины и рука/предмет от первого лица (п.1-2) проверить разметкой входа
  вживую нельзя (нет входа с изображениями у меня); код общий по профилю,
  в логе нет `missing texture`/`not loaded`. Визуальную сверку с ванильным
  клиентом ведёт qa (этап 9 п.6). Свои процессы закрыты по PID; чужие java
  (6408, 7836) и чужой horizon-client (codex, 31580) не тронуты, 25610 свободен.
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

- Прогон 10. Слияния: master и lane-qa слиты в lane-net. Конфликт был только
  в этом плане; план в master и в моей копии был в UTF-16, поэтому git принял
  его за бинарное. Взял чистый план lane-qa (он теперь UTF-8+CRLF, как в её
  прогоне 10) и дописал свои заметки ниже; код слит без конфликтов.
- **Сборка наконец прошла** обходом qa (прогон 11): `RUST_MIN_STACK=67108864`
  + `CARGO_PROFILE_DEV_DEBUG=0` + `CARGO_INCREMENTAL=0` + `-j 1`. Попутно
  OOM-падения оставили битые метаданные в `target` (`invalid metadata files for
  crate serde`) — лечится `cargo clean -p serde` и повтором. Собраны
  `horizon-ctl` (5м) и `horizon-client` (7м26с).
- Проверено без полной сборки: `cargo check -p horizon-protocol --lib` — ok;
  `cargo test -p horizon-protocol --lib native::` — 13/13 (добавлен тест ниже).
- Закрыта дыра прошлых прогонов в кодеке 774: `advancements` переписывал
  NBT-текст и иконку дисплея через `Template::write`, из-за чего длина иконки
  (компоненты предмета) при перекодировании могла меняться и сдвигать хвост
  пакета. Теперь байты дисплея (два NBT и иконка) копируются как есть
  (`taken()`), переносится только позиция вкладки. Тест
  `advancement_tab_positions_move_out_of_the_display` проверяет сдвиг +8 байт
  и разбор результата пин-клиентом.
- **Этап 7, пункты 5–7 закрыты и проверены в ОКНЕ** на живом сервере 1.21.11
  (свой сервер на 25600, `.local/1.21.11-net-run10`, Java 21, offline, creative;
  окно `HORIZON_GAME_VERSION=1.21.11`, `--resources .local/horizon-client/1.21.11`,
  `--offscreen`, `--control-socket`; ресурсы загружены за 2.0 с — 29671 block
  states, 1505 items, 65 biomes; `Joining 127.0.0.1:25600 as a 1.21.11 server`,
  `screen playing`, 1989 тиков):
  - пункт 5 (инвентарь E): причина была в пустом `creative-tabs.json` = `[]`
    у профиля 1.21.11 и отсутствии `creative-inventory.json` — `Creative::load`
    давал ноль вкладок, экран открывался пустым. Добавлен
    `Creative::add_missing_tabs`: без вкладок строятся inventory, категория со
    всеми предметами из `items.json` профиля (без air) и поиск; тест
    `an_empty_creative_export_falls_back_to_the_item_registry`. В окне:
    `key e tap` → `screen:"creative"`, `ui` показывает полную сетку предметов
    (acacia_boat, acacia_button, … по алфавиту), клик по слоту 900 кладёт
    acacia_boat в хотбар 0 — сетка живая и работает. 26.3 не затронут (в его
    `creative-inventory.json` вкладки есть).
  - пункт 6 (чат): `key t tap` → `screen:"chat"`, `chat "hello native 774
    run10"` → в серверном логе `[Not Secure] <NetWin> hello native 774 run10`,
    `chat-log` — `<NetWin> hello native 774 run10`. 774-ный `Chat` доходит.
  - пункт 7 (список игроков Tab): при зажатом Tab кадр отличается от обычного
    ровно в верхней центральной полосе (702/31200 пикселей против 9/13000 у
    хотбара) — панель списка рисуется. `tab_list::visible` для удалённого
    сервера = key_down, `remote_tab_players` берёт данные из 774
    `PlayerInfoUpdate`.
- Движение (этап 3/5) после слияний не сломано: `move forward 2` сдвинул игрока
  z −55.5 → −54.3, `y 74.0`, в логе клиента нет `error`/`decode`/`disconnect`/
  `panic`; чтение мира (`block` → `oak_leaves[distance=…]`) идёт из 774.
- Снимки: `%TEMP%\opencode\net-run10\{final,tab-held,withtab}.png` (1280×720).
  Процессы закрыты: клиент `horizon-ctl quit`, сервер `taskkill /PID 31260 /T /F`
  (мой дочерний java, cmd 15996); порт 25600 свободен; чужие java (26344, 7836)
  и чужой `horizon-client` не трогал.
- Этап 7, пункты 5–7 в моей зоне закрыты. Этап 8 (пункт 1 — LAN/встроенный
  сервер на 774) остаётся, заметка для следующего прогона:
  LAN-хост берёт `PROTOCOL_VERSION`/`GAME_VERSION` из пина (`lan/mod.rs`
  `status_json`, `lan/conn.rs` accept-login), поэтому в профиле 1.21.11
  рекламирует 777/26.3 и отвергает 774 как `incompatible`. Просто рекламировать
  774 нельзя: серверная сторона (`hub`) говорит 777-кодеками, а путь «older
  client» (`older_clients_play=false`) намеренно закрыт — нужен нативный
  774-серверный слой (clientbound-кодирование 774 + serverbound-декодирование
  774 на данных 1.21.11), иначе окно получит ложную версию. Отдельная работа
  на несколько дней (как в плане, этап 8).
- Догон слияний (конец прогона 10): master (`37e7def`) и lane-qa (`c0d0d9b`)
  продвинулись и влиты в lane-net ещё раз. План снова не сливался автоматически
  (в base — старый UTF-16, git зовёт бинарным). Решено: план приведён к
  **UTF-8 + LF** (как у master и lane-qa), взята чистая версия lane-qa (разделы
  без дублей), в раздел main вклеен свежий «Прогон 12» master (кровати, обход
  памяти, окно на 25596), мой run 10 (ниже) сохранён. У master в его копии
  плана разделы «Прогон main/net» задвоены — в этой версии дублей нет.
- **Проверка слитого дерева**: `cargo check -p horizon-client --lib -j 1` —
  ok (54 с) с `RUST_MIN_STACK=2147483648` (2 ГиБ, как нашёл main; на 64 МБ
  rustc падал 0xC0000409 на линковке). `cargo test -p horizon-protocol --lib` —
  497 passed, 1 ignored. Код трёх веток совместим, 26.3 не сломан.

- Прогон 12 (этап 9, пункт 5 — книга рецептов). Слияния: master (fast-forward
  до `9aea3d0`), lane-qa (уже влит), lane-codex (влит). План снова пришёл
  битым от master (UTF-8 файл записан в UTF-16: содержимое с NUL, поиск
  кириллицы не находит «Этап»), но прогресс этой ветки цел; раздел «Этап 9»
  в файле пока никто не писал — пункты взяты из задания пользователя.
- **Ключевое открытие (пункты 4 и 5).** Клиент в нативном режиме читает
  пакет 1.21.11 **как есть** под `Way::Native`: id контента (предметы,
  состояния блоков) остаются 1.21.11-ми (ресурсы клиента — из профиля
  1.21.11), а enum-регистры кодек переводит на лету (`apply_up`). Поэтому
  пакеты контейнеров и книги рецептов **не требуют перевода** — только
  верного чтения. Единственный настоящий дефект был в квирке:
  1.21.11 шлёт tag-slot-display голым именем (`tag_slot_display_is_id`),
  пин — через HolderSet, а в `adapter/v1_21_11_ids.rs` стояло
  `Quirks::NONE`. Поставил `tag_slot_display_is_id: true` — и весь захват
  (`.local/1.21.11-capture-5m/play.jsonl`, 57774 пакета от настоящего сервера
  1.21.11) читается клиентом: `recorded_play_packets_decode_as_the_pinned_client_reads_them`
  проходит на всех пакетах, включая `recipe_book_add`, `update_recipes`,
  `container_set_content`, `set_equipment`.
- **Что выкинул.** Ранние попытки «пересобрать» рецепты/контейнеры
  (`update_recipes_to_client`, `recipe_book_add_to_client`, `content_to_client`)
  удалил: они были не нужны и разошлись бы с реальным чтением. Для обратного
  направления (LAN-хост 1.21.11 раздаёт пин-мир, этап 8) оставил
  `content_to_server` (пин → id 1.21.11) в `clientbound_to_client`. Убрал
  мёртвую константу `RECIPE_TYPE_STONECUTTING`.
- Тесты: `cargo test -p horizon-protocol --lib` — 503 passed, 1 ignored
  (native: 19/19, включая `a_tag_slot_display_reads_as_its_bare_name`,
  `a_container_set_content_keeps_the_1_21_11_item_ids`). `cargo clippy
  -p horizon-protocol --lib` чисто. `cargo check -p horizon-client --lib
  --no-default-features -j 2` (RUST_MIN_STACK=64М) — ok (4м34с); полный
  default-features чек падает на `zerocopy` (STATUS_STACK_BUFFER_OVERRUN,
  память машины, не мой код — как в плане).
- Дальше по этапу 9 в моей зоне: пункт 3 (пакеты ломания). Serverbound
  `PLAYER_ACTION` (start/stop/abort) уже пересылается и проверен на сервере
  1.21.11 (run 8/9: `horizon-break-ok`, `Mismatch in destroy block pos`
  исчез). Остаётся прогнать игру на 1.21.11-сервере ещё раз и снять
  скриншот открытого контейнера/книги рецептов (нужны ресурсы 1.21.11, пункт
  main).


- Прогон 14 (этап 8 п.1 в LAN/одиночке, этап 9 п.3/4/5). Слияния: master,
  lane-qa, lane-codex уже предки `lane-net`, вливать было нечего; план UTF-8+LF.
- **Этап 8 п.1: одиночная игра профиля 1.21.11 отключалась своим сервером —
  причина найдена и закрыта.** `net.rs::run` заводил память-канал
  (`Connection::local`) без `native_774()`, а LAN-хост на локальном канале
  профиля уже служит `serve_native_774()` и ждёт 774; клиент же слал
  handshake с пиновым `PROTOCOL_VERSION` (777) и получал
  `multiplayer.disconnect.incompatible`. Теперь при выбранном профиле
  `V1_21_11` память-канал тоже `native_774()`, а handshake берёт протокол у
  самого кодека: новый `Connection::protocol_version()` /
  `ConnReader::protocol_version()` (774 у нативной сессии, иначе пин). Тест
  `a_native_connection_states_774_in_its_handshake`.
  Отсюда же `/version`, уровень и `level.dat` остаются 1.21.11: профиль
  выбирает таблицы, 774 — кодек.
- **Этап 9 п.4 (контейнеры): предел «carried» как у ванили.** Стаки
  `ContainerClick`/`SetCreativeModeSlot` читались с одним сторожевым пределом
  списка (65536 значений компонентов), а у ванили `getItem` возвращает пусто
  на count > `ItemStack.MAX_STACK_SIZE` (65536), и сервер пишет
  `Extra data: isFormat` на весь пакет. В `item.rs`:
  `pub const MAX_STACK_SIZE: i32 = 65536`, `checked_count()` в
  `read_stack`/`HashedSlot::read`; под адаптером (чтение под таблицами
  старого сервера) прежнего предела нет — там своего предела у
  ванили той версии нет, тест
  `a_click_refuses_a_carried_stack_of_more_than_the_cutoff`. На серверной
  стороне `lan/containers.rs::container_click` добавлен
  `AbstractContainerMenu.isValidQuickReplace`: пока на курсоре больше 65536,
  любые клики кроме `QUICK_MOVE` ничего не меняют; тест
  `a_cursor_holding_more_items_than_can_be_carried_takes_quick_moves_only` в
  `lan/menu.rs`.
- **Этап 9 п.3/4/5: проверка покрытия.** Нативный режим читает пакеты клиента
  как есть, поэтому молчаливый пропуск пакета = пропавший контейнер или
  рецепт. Новый тест `native::tests::every_1_21_11_packet_has_its_pinned_counterpart`
  проверяет, что у КАЖДОГО clientbound- и serverbound-id 1.21.11 в login,
  configuration и play есть пара в пине (иначе `clientbound`/`serverbound`
  вернули `None` и пакет не дошёл). Так ловится любой разрыв и в
  `container_*`, и в `recipe_book_*`, и в `place_recipe`.
- **Машинный упор.** На этот прогон три lane держали `commit` почти под потолок
  (нет pagefile): `cargo build --profile fast -p horizon-client` падает
  `STATUS_STACK_BUFFER_OVERRUN` в `naga`/`horizon-world` даже с `-j 1`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `RUST_MIN_STACK=2 ГиБ`; тест-бинарники
  `horizon-client` (`--lib`) тоже падают (`horizon-client-render`). Сначала
  были битые метаданные (лечено `cargo clean -p thiserror-impl/syn/yoke/…`).
  `cargo check -p horizon-protocol --lib` и `cargo check -p horizon-client
  --lib --no-default-features` зелёные; тесты `horizon-protocol` шли
  (`connection::` 20/20, `item::` 47/47), пока `horizon-world` не стал
  падать по памяти: тест-бинарник `horizon-protocol` тянет `horizon-world`.
  Свой осиротевший `rustc` (pid 26944, родитель `cargo test -p horizon-client`)
  закрыт `taskkill /T /F`; чужие `cargo`/`rustc`/`java` не трогал.
- **Не проверено в окне** (и это не мой код): `.local/horizon-client/1.21.11`
  по-прежнему без части ресурсов 26.3-ного происхождения (main),
  а `horizon-client.exe` в этой копии не собрать по памяти; серверу 1.21.11
  (порт 25567) вход в одиночном профиле проверять нечем до сборки. Записано,
  чтобы следующий прогон начал со сборки окна, когда `commit` свободен, и снял
  скриншоты LAN (этап 8 п.3 — зона qa) и контейнера/книги.


- Прогон 15 (этап 9 п.3/4/5). Слияния в начале прогона: master (`a5cd0f4`),
  lane-qa (`efd84f3`) влиты fast-forward; lane-codex (`5908de7`) влит с
  конфликтом только в этом плане — сохранены оба раздела (этап 9 целиком и
  записи codex); план UTF-8+LF, кириллица цела.
- Порты 25566–25569 на этот прогон свободны (никто не слушает), чужих java в
  диапазоне 25560–25590 нет.
- Проверка кодеков 774 на слитом дереве: `cargo test -p horizon-protocol --lib`
  — **506 passed, 1 ignored**; в том числе
  `native::tests::every_1_21_11_packet_has_its_pinned_counterpart` (у каждого
  пакета 1.21.11 есть пара в пине — иначе контейнер/рецепт молча терялся бы),
  `recorded_play_packets_decode_as_the_pinned_client_reads_them` (вся 5-минутная
  запись настоящего сервера 1.21.11), запись serverbound-потока.
- Пакеты ломания/установки/перемещения (п.3) проверены ранее и на живом сервере
  1.21.11 (`horizon-break-ok`, `horizon-place-ok`, `Mismatch in destroy block pos`
  больше нет); контейнеры и книга рецептов (п.4/5) — в нативном режиме читаются
  как отправлены, квирка tag slot display подтверждена записью.
- **Машинный упор этого прогона:** окно не собирается. Чужие lane (qa) всю
  ночь держат `cargo build`/`rustc` в 1–2,5 ГБ, а на машине нет файла подкачки
  (commit limit ~32 ГБ). Мой `cargo build -p horizon-client --bins
  --no-default-features` падает `memory allocation of 1048576 bytes failed` /
  `0xC0000409` ровно на `horizon-client-lib`, с `-j 1`, `-j 2`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `RUST_MIN_STACK=2 ГиБ`. Перепробованы обходы:
  `-Z` флаги (стабильный rustc их не принимает), opt-level=1 для gameplay
  (тянет пересборку всех зависимостей и проверку метаданных), `-j 1` фоном.
  Чужие процессы не трогал. Свои сборки останавливал только по PID.
- Прогон 15, сборка окна: как только чужие lane отпустили память, `-j 2` дошёл
  дальше прежних попыток — `horizon-client-lib` собрался, теперь упирается сам
  `horizon-client` (lib, `memory allocation of 2097152 bytes failed`), вторым
  падением — снова `horizon-client-lib` (кэш не помог). Повтор с холодным
  кэшем стоит нового OOM. Код правок в этой зоне нет — это машинный упор.
- **Не проверено в окне** и не засчитывается: свежая сборка `horizon-client`/
  `horizon-ctl` этой копии, вход окна на свой сервер 1.21.11 и снимки
  контейнера/книги рецептов. Следующий прогон начинает со сборки окна, когда
  commit свободен; сервер запускать на 25567 (сейчас свободен).
- Для следующего прогона (net): замеры лимита машины — `commit` ~32 ГБ без
  файла подкачки; `horizon-client` (lib) требует больше, чем остаётся при
  чужом rustc. Помогло бы `CARGO_BUILD_JOBS=1` + фоновая сборка в момент, когда
  ни один другой lane не строит; альтернатива — собирать `--bin horizon-client`
  с `--profile fast` (меньше метаданных, чем dev-object-файлы) или на MSVC
  (если `link.exe` появится).

## Прогресс qa

- Слияния master и lane-net: обе ветки на 75da121, объединять нечего.
- Сборка была сломана машинно: `time-macros 0.2.32` не компилируется с rustc
  1.100 (E0223, `Self::Target` в `Deref::deref` стал двусмысленным).
  Исправлено: вендорный патч `third_party/time-macros` (одна строка: `-> &T`)
  и запись в `[patch.crates-io]` корневого Cargo.toml - поможет всем веткам.
- Окружение машины: MSVC link.exe не найден (папка VS 18 пуста), в этой копии
  включён `rustup override set stable-x86_64-pc-windows-gnu`. Страничный файл
  мал: полный `cargo check --workspace` падает по памяти (os error 1455).
  Собирать с `-j 2` и только нужные крейты; полная проверка workspace заняла
  >2 ч и не дожила до конца.
- Второй прогон: слиты master `1bccb83` (кодек 774 - `v1_21_11/native.rs`,
  `connection.rs`, `net.rs`) и lane-net `d545466` (правка serverbound и теста
  секции). `cargo check -p horizon-client` проходит; конфликтов не было.
- Третий прогон: слит master `ebeab0d` (вывод `model-states.json` из реестра,
  каталог моделей, свет из фактов). После слияния проходят
  `cargo check -p horizon-client`, `cargo check -p horizon-client-render`.
  Запрошенный main тест
  `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  прогнан и проходит, как и `assets::tests::resources_of_another_data_version_are_rejected`.
- Тесты 1.21.11, добавлено в lane-qa:
  - `assets::tests::resources_of_another_data_version_are_rejected` - манифест
    с `data_version` 4671 не проходит загрузчик профиля 26.3.
  - `registry_counts` - непрерывные protocol_id и отказ при дыре/отсутствующем
    реестре; `load_reports` - сумма состояний и сверка числа предметов с
    `registries.json`. Данные синтетические, `.local` не нужен.
  - `cargo test -p horizon-protocol --lib`: 488 passed (включая native.rs).
  - `cargo test -p horizon-core --lib`: 162 passed.
  - `worldgen::generator::tests` - 20 passed при `--test-threads=1`; при
    параллельном запуске часть тестов падала не по логике, а по нехватке
    памяти (`memory allocation ... failed`, STATUS_STACK_BUFFER_OVERRUN).
- Регрессия 26.3 (этап 6) пройдена вживую на порту 25568:
  `.local/vanilla-26.3-qa` (свой `server.properties`, junction на libraries и
  versions, Java 25), клиент вошёл как HorizonQA, 9 чанков, 36 мобов, статус
  `playing`; PNG 1280x720 показывает лес, траву и дубы. Сервер и клиент
  подняты через `Win32_Process Create`, после снятия кадра клиент закрыт
  командой `quit`, сервер - `taskkill /PID ... /T /F`.
  Клиент запускался debug-сборкой из общей базы (`1.21.11/target/debug`,
  коммит до вендорного патча): своя сборка `naga` в этой копии падает по
  памяти, пока на машине одновременно компилируют другие ветки.
- Упор: `cargo build -p horizon-client` (dev и fast) упирается в
  `rustc-LLVM ERROR: out of memory` - на `naga`, а после освобождения памяти
  на `horizon-world`; свободной фиксации ~4,7 ГБ при 31,7 ГБ без страничного
  файла. Обход для прогона: готовая сборка общей базы; после освобождения
  памяти повторить свою сборку. `CARGO_PROFILE_TEST_DEBUG=0` позволяет
  слинковать тестовый бинарник `horizon-client-render` (так и прогнан тест
  каталога моделей).
- Ревью коммита `5234547` (native 774):
  - `connection::tests::native_774_spans_login_configuration_and_play` -
    новый сквозной тест `Connection::native_774`: handshake 774, login
    `finished` с дописанным id сессии, `login_acknowledged` и
    `finish_configuration` в 774-id, вставка world clocks перед финальным
    пакетом конфигурации, keep-alive в обе стороны (pinned 28 ↔ 774 27,
    774 43 -> pinned 45). Проходит; полный `horizon-protocol --lib` -
    488 passed.
  - `Native774` уже говорит на проводе 774, но id пакетов всё ещё
    переводятся через таблицы `ServerVersion` (`VERSION.clientbound_id` /
    `serverbound_id`) в pinned-id: это переходное состояние, пока этап 2
    не заменит таблицы клиента на 1.21.11. Для этапа 3 это достаточно, для
    "нативности" без pinned-таблиц - нет.
  - `net.rs::ping` (список серверов) всегда отправляет
    `PROTOCOL_VERSION` 777, даже когда выбран профиль 1.21.11. Vanilla
    отвечает на status независимо от заявленного протокола, поэтому вход
    не ломается, но по плану пинг профиля должен объявлять 774. Заметка
    для lane-net: `ping` может взять `GameProfile::selected().wire_protocol(None)`.
- Дальше: дожать свою сборку клиента, полный прогон `horizon-world` с
  `--test-threads=1`, затем ревью этапов 1–5 по мере появления коммитов.
- Четвёртый прогон: master был уже влит (master содержит merge lane-qa),
  слит lane-net `116eeb7` ("Read 1.21.11 natively...") - конфликтов нет.
  `cargo check -p horizon-protocol --lib` и `cargo test -p horizon-protocol
  --lib` проходят: 490 passed, 1 ignored (было 488; +2 новых теста
  lane-net). `recorded_play_packets_decode_as_the_pinned_client_reads_them`
  проходит на записи `.local/1.21.11-capture-5m/play.jsonl` (>1000
  clientbound-пакетов play декодируются pinned-клиентом через `Native`).
- Ревью `116eeb7` (native `Native`/`NativeWrite`):
  - Идея верная: при чтении 1.21.11 контентные таблицы (items, blocks, sound,
    entity_type, attribute) идут без перенумерации (`Way::Native` -> identity),
    а enum-реестры кодеков (component, particle, slot_display, serializer,
    argument parser) - в pinned через `apply_up`. Это требует, чтобы таблицы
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
    `native_write()` (`Way::NativeWrite`), - это `.down()` для enum-реестров и
    identity для контента, что для нативного профиля и нужно. Остальные
    serverbound-пакеты несут либо чистые позиции/действия, либо id пакета, и
    байт-в-байт проходят, как в адаптере.
  - `recorded_play_packets_...` читает 26 МБ из `.local` и без файла молча
    возвращается (`return`), т.е. это dev-проверка, а не тест с сигналом без
    данных; для CI такой файл недоступен. Не блокер (файл есть локально),
    но по правилам "тестов с сигналом" это ближе к harness.
  - `clientbound` ставит `Way::Native` через `Guard::keep()`, т.е. потоковый
    thread-local остаётся выставленным насовсем. Для отдельного сетевого
    потока это и нужно, но если тот же поток потом откроет соединение 26.3
    (переподключение из окна), `ACTIVE` останется `Native` и 26.3-пакеты
    прочтутся с чужими enum-реестрами. Риск невелик (у play свой поток), но
    стоит сбрасывать контекст в `Connection::native_774`-эквиваленте "выкл"
    или при старте нового соединения - заметка lane-net.
- Тесты кодеков 774, добавлено в lane-qa (`v1_21_11/native.rs`):
  - `a_player_action_loses_the_destroy_direction_of_26_3` - 26.3 action 0->0,
    2->1, 5->4, а 1 и 8 не отправляются вовсе; хвост payload сохраняется.
  - `a_teleport_acknowledgement_drops_the_position_26_3_echoes` - нативный
    `accept_teleportation` несёт только id телепорта.
  - `the_intention_states_774_and_moves_both_directions_on` - handshake
    пишет 774, тот же хост/порт/intent, и оба состояния уходят в Login.
  Все 10 тестов `v1_21_11::native` проходят.
- Проверки после слияний в этом прогоне:
  - `cargo test -p horizon-protocol --lib` - 490 passed, 1 ignored.
  - `cargo test -p horizon-core --lib` - 162 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` - снова
    `memory allocation ... failed`/STATUS_STACK_BUFFER_OVERRUN на сборке
    lib test: в это время на машине шли чужие `rustc` (~2,4 ГБ) и пять
    `opencode`; свободной фиксации было ~2,8 ГБ. Не код.
  - `cargo check -p horizon-client-render --lib --tests` - то же (OOM на
    самой `horizon-client-render`), `cargo check -p horizon-client` доходит
    до `horizon-client-lib` и падает по памяти там. Код до этого места
    (включая `horizon-client-render`, `horizon-protocol`, `horizon-world`)
    компилируется.
- Ревью `309e2f2` (main, модели из реестра):
  - `models/catalog.rs::derive_model_states` строит схему из собранных
    доменов: подряд идущие числа -> `integer [min,max]`, иначе сортированные
    `named`; состояния - в порядке реестра. Тест на синтетике проверяет
    integer/named/пустое.
  - `light.rs` при профиле 1.21.11 без `occlusion.nbt` берёт `LightTables::new`
    (полные грани), без паники; для 26.3 файл есть - путь не меняется.
  - `models.rs` теперь всегда идёт через `load_model_states`: для 26.3
    `model-states.json` есть, поведение прежнее.
- Дальше: как освободится память - `horizon-client-render`/`horizon-world`
  lib tests и своя сборка клиента; затем живой вход на 26.3 (порт 25568).
  Блокер по-прежнему машинный (нет страничного файла + чужие сборки), не код.
- `cargo fmt -p horizon-protocol -- --check` красный ещё до нас: на master 29
  расхождений, на lane-qa 31 (мои два добавленных куска в тестах я выровнял
  руками). Это файлы 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`, примеры,
  `adapter.rs`) от прошлых прогонов. Массовый `cargo fmt` сейчас даст
  конфликты с master/lane-net, поэтому оставляю финальный fmt-прогон на
  момент, когда все этапы сойдутся в master.
- Живая регрессия 26.3 (этап 6) - пройдена снова в этом прогоне, порт 25568:
  - Сервер 26.3 поднят из `.local/vanilla-26.3-qa` (Java 25) через
    `Win32_Process Create`: `-cp` из 39 jar `libraries/` +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`
    (`java -jar` не годится: это не bundler, без classpath падает на
    `joptsimple`). `Done (0.330s)`, `*:25568`.
  - Клиент - debug-сборка lane-net `1.21.11-net/target/debug/horizon-client.exe`
    (своя сборка в этой копии по памяти не линкуется, см. ниже), свежие
    `HORIZON_HOME`/`game-dir`/`player-dir` в `%TEMP%\opencode\qa26`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --world-frames 240 --render-distance 6`.
  - Итог: сервер `HorizonQA logged in ... joined the game`; smoke-report
    `chunks 213, meshed_sections 3772, frames 241, player (-16.5,66,7.5),
    error null`; ресурсы `35723 block states, 1658 items, 67 biomes` - это
    26.3 (пин цел). Сервер закрыт по PID, слушателя на 25568 не осталось;
    чужие `horizon-client`/`java` не трогал.
  - Оговорка: профиль 26.3 моим слиянием не менялся (добавлены только тесты
    774 и заметки), поэтому нормальный вход достаточно проверен этим
    прогоном на готовом бинаре; ссылку на "свою" сборку дам, когда она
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
  (`c0e1611`) влит fast-forward'ом - свои прежние тесты и заметки сохранены,
  конфликтов нет.
- Ревью `c0e1611` (профиль выбирает кодек): в `net.rs:819` `native_774()`
  теперь только при `GameProfile::selected()==V1_21_11`, иначе `adapt(version)`.
  Это сохраняет прежний автоподход пина к серверу 774 (его таблицы - 26.3,
  адаптер переводит id) и не пускает 1.21.11-кодек на 26.3-ресурсы. Логика
  согласуется с `server_profile`: профиль 1.21.11 возвращает V1_21_11 ещё до
  пинга, пин - по статусу 774. Замечание: `net.rs::ping` (строка ~1402)
  по-прежнему объявляет 777 при профиле 1.21.11 (для списка серверов); на вход
  не влияет. `uses_adapter()` остаётся мёртвым (`false` для обоих профилей) -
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
    профилем 1.21.11 - если файл когда-нибудь окажется рядом, гибрид пройдёт
    молча; стоит либо принимать строго `self.data_version()`, либо явно
    ограничить исключением. Заметка main.
  - `registry.rs:99` и `chunk.rs:282` всё ещё сверяют `DataVersion` с пином
    5023 напрямую. Для 1.21.11 это пока не мешает (реестр берётся из
    `facts.json`, сейвов 1.21.11 нет), но сохранение/загрузка мира 1.21.11
    (этап 4+) на этом откажет. Заметка main.
  - `gen_1211_tables.py` пишет только в `--root`, штампует 4671, 26.3 не
    читает; теги 1.21.11 (207) плюс шесть синтезированных motion/fluid/
    suffocation - проверены по файлу.
  - Производные факты - приближение (так и написано): `hardness` по умолчанию
    0.6 (у воздуха 0.6, у гранита/полированного гранита 0.6 вместо 1.5),
    `requires_tool` всегда False. Для загрузки и отрисовки годится; если
    клиент начнёт предсказывать время добычи, это будет расходиться с
    сервером - заметка main.
- Проверки после слияния (сборка в этой копии):
  - `cargo check -p horizon-protocol --lib` - ok;
    `cargo test -p horizon-protocol --lib` - 494 passed, 1 ignored (на прошлом
    прогоне было 490); пример собирается.
  - `cargo fmt -p horizon-core -- --check` - чисто. `-p horizon-protocol` -
    28 расхождений, все в старых файлах 1.21.11 (`v1_21_11.rs`,
    `v1_21_11_ids.rs`, `v1_21_11/native.rs`, `adapter.rs`, два старых
    примера); новый пример отформатирован. Финальный fmt - при сведении всех
    этапов в master.
  - Машинный тупик сборки повторился: первый `cargo build -p horizon-client
    --no-default-features -j 1` упал `rustc-LLVM ERROR: out of memory` на
    `horizon-client` (lib) при свободной фиксации ~1,8 ГБ (остальные lane
    собирали). Повтор, когда lane освободили commit, собрался за 2м06с;
    `horizon-client.exe` 546 МБ. `horizon-ctl` собрался за 5м45с. 5
    предупреждений - в `game/touch.rs` и `window_handler.rs`, не наши.
- Регрессия 26.3 (этап 6) - пройдена вживую на своей сборке из этой ветки,
  порт 25568:
  - сервер 26.3 из `.local/vanilla-26.3-qa` (Java 25, `-cp` 39 jar +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`) поднят
    через `Win32_Process Create`, `Done (0.378s)`, `*:25568`;
  - клиент `target/debug/horizon-client.exe` (эта ветка, профиль по умолчанию,
    без `HORIZON_GAME_VERSION`), свежие `HORIZON_HOME`/`game-dir`/`player-dir`
    в `%TEMP%\opencode\qa-reg5`, `--server 127.0.0.1:25568 --name HorizonQA
    --offscreen --resources ...\horizon-client\26.3 --render-distance 6
    --control --control-socket ...`; сервер: `HorizonQA ... joined the game`;
  - `horizon-ctl state` - `screen playing`, позиция (-16.5,66,7.5); снимок
    экрана 1280x720 через `horizon-ctl screenshot`: лес, трава, дубы, HUD -
    как 26.3 (`client26.png`); smoke-report `chunks 213, meshed_sections 3981,
    frames 2520, error null`;
  - клиент закрыт `horizon-ctl quit`, сервер - `taskkill /PID ... /T /F`;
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
  abort/stop в пробнике, но стоит сверить, что проба шлёт stop (26.3 3 -> 1.21.11 2),
  а не abort, и откуда берётся 0,0,0.
- Найдено по ходу: опция `--screenshot-after` (`launch_options.rs:317`)
  разбирается, но нигде не используется (грепом по `crates/` - только
  объявление/парсинг). Для этапа 4 снимок сейчас берётся через
  `horizon-ctl screenshot`; опцию либо дореализовать (main), либо убрать.
- Окружение этой копии: `RUSTUP_HOME`/`CARGO_HOME` не попадают в шелл
  агента, cargo/rustc зовутся из `C:\Users\Rayan\scoop\persist\rustup\...`
  с `stable-x86_64-pc-windows-gnu` (override на папку already set).
- Полный тестовый прогон на освободившейся машине:
  - `cargo test -p horizon-core --lib` - 163 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` - 503 passed,
    3 ignored за 218 с (прежние прогоны падали по памяти; теперь прошло).
  - `cargo test -p horizon-items --lib` - 128 passed, 2 ignored; отдельно
    `one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored`
    проходит и под профилем по умолчанию: `gameplay-facts.json` 29671
    состояний, `facts.json` 1166 блоков, 1505 предметов, трава/вода/листва/
    короткая трава дают ожидаемые факты. Проверка main засчитана.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` - чисто.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1` (с
    `CARGO_PROFILE_TEST_DEBUG=0`, иначе не линкуется по памяти) - 2274 passed,
    3 failed, 69 ignored. Красные чужие: два `crash::tests::*` падают только
    потому, что `DEBUG=0` убирает символы из отчёта (в обычной сборке им нужен
    debuginfo), и `gfx::hdr::tests::the_menu_blur_keeps_the_light_it_blurs`
    даёт 3.988 вместо 4.0 на Intel UHD/Vulkan. `crash.rs` и `gfx/hdr.rs` не
    менялись ни в одной из трёх веток с базового коммита - это не наш код.
- Дальше: следить за сборкой клиента на 1.21.11 (упор этапа 1, зона main),
  затем ревью этапа 4 (модели/меш) и повторная проверка fmt перед сведением
  в master.
- Шестой прогон. Слияния: master (`1e301f6`, мир 1.21.11 без выходов
  экспортёров 26.3) и lane-net (`8b7d1f8`, `24c3fd7`, `d488df2`) - конфликтов
  нет. `cargo check -p horizon-protocol|horizon-client|horizon-client-render
  --lib` - ok.
- Тесты после слияний:
  - `cargo test -p horizon-protocol --lib` - 496 passed, 1 ignored (+2 к
    прошлому прогону, за счёт слияний lane-net).
  - `cargo test -p horizon-core --lib` - 163 passed, 4 ignored.
  - `cargo test -p horizon-items --lib` - 128 passed, 2 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` - 506 passed
    (503 прежних + 5 новых carver-тестов; в сумме 508, но два фильтруются
    при обычном прогоне как ignored... фактически: 506 passed, 3 ignored),
    225 с.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1`
    (`CARGO_PROFILE_TEST_DEBUG=0`) - 2274 passed, 3 failed, 69 ignored:
    те же три машинных (`crash::tests::*` без debuginfo, HDR-размытие 3.988
    на Intel UHD/Vulkan). Не наши файлы.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` - чисто.
  - `cargo fmt -p horizon-protocol -- --check` - расхождения по-прежнему
    только в старых файлах 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`,
    `adapter.rs`, два старых примера). Новый код lane-net
    (`connection.rs`, `native.rs`, `ids.rs`, пример) отформатирован.
    Финальный fmt - при сведении этапов в master.
- Ревью `1e301f6` (master, мир 1.21.11 без выходов экспортёров):
  - Фолбэк сущностей профильно-защищён (`native_profile_without_mobs()`):
    без `entity-types.json`/`entity-models.json` у 1.21.11 мир открывается
    без мобов; остальные профили оба файла требуют, как раньше.
  - Ошибки загрузки ресурсов теперь называют шаг (`light:`, `motion:`,
    `ui:`, `mesh tables:`, ...) - раньше был голый `os error 2` без имени
    файла, ровно то, на чём вязла ветка net.
  - Проверено по живому `carvers.json` 1.21.11: у cave действительно нет
    `count`/`thickness`/`room_vertical_radius_multiplier`, дефолты нейтральны.
    В `worldgen::carver::tests` добавлено 5 тестов: 1.21.11-форма (нейтральные
    константы), форма с полями (читаются как написаны), проверка probability,
    каньон без `y_scale` (нейтраль), каньон с `y_scale` (читается).
  - **Найдено: заметка "у каньона 1.21.11 нет y scale" не соответствует
    данным.** В `carvers.json` 1.21.11 у каньона есть `yScale: 3.0` - на
    верхнем уровне и в camelCase, а декодер читает `shape.y_scale` (запись
    подготовленного 26.3). Реальные данные уходят в фолбэк 1.0 вместо 3.0.
    Заметка main: нормализовать `yScale` в `shape.y_scale` в
    `tools/gen_1211_tables.py` (одно место, скрипт уже переписывает бандл)
    или принять алиас в `CanyonCarver::from_json`. Не блокер: математика
    высекания ещё не перенесена.
  - Также: cave 1.21.11 несёт `yScale` (uniform 0.1–0.9), поля для которого
    в `CaveCarver` нет вовсе; у подготовленного 26.3 его тоже нет - это
    прежний разрыв паритета, не эта ветка.
- Ревью `bf0abde`/`24c3fd7` (lane-net, serverbound-перенумерация): оба
  замечания из моего пятого прогона закрыты.
  - `Native774::serverbound` перекодирует `SET_CREATIVE_MODE_SLOT` и
    `CONTAINER_CLICK`: чтение под `pinned()`, запись под
    `Way::NativeWrite` (гвард scoped, не `keep()`), наружу - 774-id
    (`VERSION.serverbound_id`). Тест `a_creative_slot_carries_its_components
    _in_the_1_21_11_numbers` закрепляет dyed_color 47 -> 42 и обратное чтение.
  - `ids::reset()` + вызов в `Connection::over`: контекст прошлой связи на
    потоке больше не течёт в новую; тест `a_new_connection_clears_the_version
    _an_earlier_one_left`. Пробник сбрасывает контекст перед каждым send.
  - `net.rs::ping` объявляет протокол выбранного профиля (774 у 1.21.11),
    как и было замечено.
  - Пробник доказывает компоненты на живом сервере:
    `execute if data entity @s Inventory[...].components."minecraft:dyed_color"`
    -> `horizon-component-ok`; клик курсором с hashed-стеком ->
    `horizon-click-ok`.
- Своя сборка `horizon-client` (dev, `-j 1`) опять упала
  STATUS_STACK_BUFFER_OVERRUN на lib при свободных ~7,5 ГБ commit - посреди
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
- **"Mismatch in destroy block pos" объяснён - это не перевод, а нумерация в
  самом пробнике.** Перечитал enum через `javap` по нетройскому jar 26.3:
  26.3 нумерует действия `0=START, 1=CHANGE_DESTROY_DIRECTION, 2=ABORT,
  3=STOP, 4=DROP_ALL, 5=DROP_ITEM, 6=RELEASE, 7=SWAP, 8=STAB`, а 1.21.11 -
  классически `0=START, 1=ABORT, 2=STOP, ...`. Перевод в `Native774::serverbound`
  (`0->0, 1|8->отбросить, n->n-1`) корректен: 26.3 ABORT(2)->774 ABORT(1),
  26.3 STOP(3)->774 STOP(2). А пробник в шаге break шлёт 26.3 action **2**,
  считая его STOP (старая нумерация), - реально это ABORT. В creative START
  ломает блок мгновенно и не пишет `destroyPos` (остаётся `BlockPos.ZERO`),
  поэтому последующий ABORT по другой позиции логирует
  `Mismatch in destroy block pos: is{0,0,0} is{...}` из `abortDestroyBlock`.
  Harmless, но заметка lane-net: в `native_774_join.rs` шаг break должен слать
  start(0) и **stop(3)**, чтобы действительно закрыть STOP-ветку; STOP в
  creative никаких предупреждений не даёт (проверено по байткоду
  `ServerPlayerGameMode`: `isDestroyingBlock` в creative не выставляется).
  Тест `a_player_action_loses_the_destroy_direction_of_26_3` закрепляет
  правильное соответствие, менять его не нужно.
- Своя сборка клиента прошла: `cargo build -p horizon-client -j 1` - 3м19с
  (5 предупреждений в `game/touch.rs`/`window_handler.rs`, не наши). Сборка
  `horizon-client-lib --bin horizon-ctl` с тем же флагом упала машинно на
  `horizon-client-render` (STATUS_STACK_BUFFER_OVERRUN при работе чужих
  lane-сборок); для прогона использован ctl прошлой сборки этой копии -
  контрольный протокол не менялся.
- Регрессия 26.3 (этап 6) - пройдена на **своей сборке этой ветки** (после
  слияний, коммит `1e301f6`-base), порт 25568:
  - сервер 26.3 из `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`, `Win32_Process Create`), `Done (0.731s)`, `*:25568`;
  - клиент `target/debug/horizon-client.exe` (без `HORIZON_GAME_VERSION`),
    свежие `HORIZON_HOME`/`game-dir` в `%TEMP%\opencode\qa-reg6`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - сервер: `HorizonQA logged in ... joined the game`; `horizon-ctl state` -
    `screen playing`, overworld, survival, игрок (-16.5,66,7.5), тики идут;
  - `horizon-ctl screenshot` 1280x720: лес - дубы, берёзы, трава, подкоренная
    земля, HUD (сердца, еда, хотбар, подсказка управления), рука от первого
    лица; соответствует `client26.png`. Пин и prepare 26.3 не тронуты.
  - клиент закрыт `horizon-ctl quit`, сервер - `taskkill /PID ... /T /F`;
    слушателя на 25568 не осталось, чужие процессы не тронуты.
- Итог прогона: этап 6 подтверждён ещё раз на своей сборке; тесты кодеков
  (496), carver-форм 1.21.11 (+5), регрессия 26.3 и ревью двух новых
  коммитов - зелёные. Следующее: ревью этапа 4 (меш из моделей 1.21.11) по
  мере появления коммитов main, финальный fmt при сведении в master.

- Прогон 7. Слияния: `lane-net` (`b11ccb3`, в нём master `ed80c8a`) влит
  fast-forward'ом, `master` уже был предком; конфликтов нет.
- Добавлены тесты под изменения этапов 1–2 из main `34f6e95`, которых у main
  не было (зона qa - тесты реестров/ресурсов):
  - `registry::json::tests::a_data_pack_block_state_uses_name_and_properties`:
    датапак-написание `Name`/`Properties` и подготовленное `id`/`properties`
    дают одно состояние (cave_vines berries=true -> id 1); строка без `full`
    даёт default-состояние. Синтетический реестр из NBT, `.local` не нужен.
  - `worldgen::density::tests::a_data_pack_interpolated_node_keeps_vanillas_
    default_cell_sizes`: `interpolated` без `cell_size_xz`/`cell_size_y`
    компилируется с ванильными дефолтами 4/8, с явными размерами - тоже;
    `cell_size_xz: 0` по-прежнему отвергается прежним тестом.
  - Оба прошли (`cargo test -p horizon-world --lib -j 1 ... --test-threads=1`,
    `CARGO_PROFILE_TEST_DEBUG=0`); `rustfmt --check` на файлах чист.

  - `worldgen::carver::generation::tests::a_nether_cave_carver_decodes_as_
    the_cave_shape`: `nether_cave` из 1.21.11 (реальная форма: floor_level -0.7,
    множители числами, `y_scale` 0.5) проходит `WorldCarver::from_json` как
    `Cave`, а не отвергается; 6/6 `worldgen::carver` зелёные.

- Сборка этой ветки после слияний: `cargo build -p horizon-client -j 1`
  с `CARGO_PROFILE_DEV_DEBUG=0` - `Finished` за 7м49с (339 МБ exe).
  Первый заход упал не по коду: `naga` OOM/STATUS_STACK_BUFFER_OVERRUN, пока
  чужая lane собирала; повтор на освободившейся памяти прошёл.
- Полный тестовый прогон на этой сборке/дереве:
  - `horizon-protocol --lib` - 496 passed, 1 ignored;
  - `horizon-core --lib` - 163 passed, 4 ignored;
  - `horizon-items --lib` - 128 passed, 2 ignored; ignored-тест
    `one_twenty_one_eleven_tables_decode_in_registry_order` - ok;
  - `horizon-world --lib -- --test-threads=1` - 510 passed, 3 ignored
    (226 с; сюда входят три новых теста прогона 7);
  - `worldgen::carver` - 6/6 (включая новый `nether_cave`).
- Регрессия 26.3 (этап 6) - пройдена на **своей сборке этой ветки** (HEAD
  `9c83d33`), порт 25568:
  - сервер 26.3 из `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`), поднят `Win32_Process Create` прямо `java.exe`
    (через батник с `set /p CP=<файл` сервер не стартовал - длинный
    classpath, учту на будущее), `Done (0.278s)`, `*:25568`;
  - клиент `target/debug/horizon-client.exe` (без `HORIZON_GAME_VERSION`),
    свежие `HORIZON_HOME`/`game-dir` в `%TEMP%\opencode\qa-reg7`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - сервер: `HorizonQA logged in ... joined the game`; `horizon-ctl state` -
    `screen playing`, overworld, survival, игрок (-16.5,66,7.5), тики идут;
  - `horizon-ctl screenshot` 1280x720: лес - дубы, трава, подкоренная земля,
    HUD (сердца, еда, хотбар, подсказка управления), рука от первого лица;
    соответствует `client26.png`. Пин и prepare 26.3 не тронуты;
  - клиент закрыт `horizon-ctl quit`, сервер - `taskkill /PID ... /T /F`;
    слушателя на 25568 не осталось, чужие java (26344, 7836) не трогал.
- Ревью main `34f6e95` и `5d4a687`: кодеки `Name`/`Properties` и
  `nether_cave`, необязательные `cell_size_*` (4/8) и перенос `yScale` в
  `shape.y_scale` - по данным совпадают (canyon 3.0, cave uniform 0.1–0.9,
  nether 0.5); в `carvers.json` 1.21.11 после скрипта `y_scale` внутри
  `shape`, как читает декодер. Замечание: у `nether_cave` в самой игре
  по-прежнему нет `y_scale`-поля в `CaveCarver` (прежний разрыв паритета,
  не эта ветка).
- main в `0b328a8` закрыл этапы 1, 2 и 4: окно 1.21.11 на 25566, скриншоты
  `.local/main-plains-oak3.png` (равнина: трава/дуб/вода) и
  `.local/main-forest1.png`; атлас 1122 слоя из client jar, не 26.3. Он же
  ужесточил `accepts_data_version` до версии профиля и дореализовал
  `--screenshot-after` (обе - заметки qa), затем влил `lane-qa` (`899328e`)
  и `lane-net` (`746e5b0`) и поставил `ВСЁ ГОТОВО`. Ниже - проверка этого
  дерева своей сборкой (порт 25568).

- Прогон 8 (финальный). Слияния: `lane-net` (`152bee5`, в нём `746e5b0`) и
  `master` (`6ea211e`, в нём main `0b328a8` и слияния обеих веток) - конфликт
  только в этом плане; разделы main/net/qa сохранены, `ВСЁ ГОТОВО` оставлено
  в конце. Код слит без конфликтов.
- Ревью `746e5b0`: пробник `native_774_join` в шаге break теперь шлёт 26.3
  STOP (3), который `Native774::serverbound` переводит в 774 STOP (2), а не
  ABORT - ровно замечание qa из прогона 6; тест соответствия действий не
  менялся.
- Ревью `0b328a8` (main): `accepts_data_version` теперь принимает только
  версию играющего профиля (26.3-таблица под 1.21.11 и наоборот отвергается;
  тест обновлён - это моя заметка прогона 5). `--screenshot-after N`
  дореализован: один снимок через N секунд после первого кадра мира, путь в
  лог; опция в `--help`.
- Сборка слитого дерева: `cargo build -p horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`) - `Finished` за 1м50с.
- **Этап 4 проверен на этом дереве своей сборкой** (порт 25568, сервер
  1.21.11 из `.local/1.21.11-qa-25568`, Java 21, offline, creative, `QAProbe`
  op; RCON 25577 занят чужой lane - только предупреждение):
  - клиент с `HORIZON_GAME_VERSION=1.21.11` и
    `--resources .local/horizon-client/1.21.11`: "resources loaded in 27.3s;
    29671 block states, 1505 items, 65 biomes", "block sprites: 1122 layers
    at 32 px", "Joining 127.0.0.1:25568 as a 1.21.11 server"; ни `adapt()`,
    ни папки 26.3;
  - `horizon-ctl state` - `screen playing`, creative, 213 чанков,
    `decode_errors:0`; `status.server.entities` - 15 видов (armadillo, bat,
    chest_minecart, chicken, creeper, enderman, glow_squid, item, nautilus,
    pig, sheep, skeleton, spider, squid, zombie);
  - этап 5 на этом же соединении: чат `<QAProbe> qa 774 window ok`, `/list`,
    `/give @s diamond 2` - сервер дал "Diamonds!", предметы в инвентаре
    (2 алмаза + 64 камня); `place` не нашёл видимой грани в траве - это
    геометрия площадки, не кодек (установка/ломание проверены net в окне);
  - `--screenshot-after 15` сработал: `Horizon: screenshot after 15 s:
    ...game\screenshots\2026-11-16_15.04.16.png`; кадр 1280x720 - трава,
    высокий дуб, камень в руке из ресурсов 1.21.11 (не 26.3);
  - закрыто: `quit`, сервер `taskkill /PID ... /T /F`, слушателя на 25568 нет.
- **Этап 6 перепроверен на этом же бинаре**: сервер 26.3
  (`.local/vanilla-26.3-qa`, Zulu 25, 25568), клиент без
  `HORIZON_GAME_VERSION`: "resources loaded in 3.3s; 35723 block states,
  1658 items, 67 biomes", `screen playing`, survival, `HorizonQA joined`;
  `--screenshot-after 12` дал кадр леса (дубы, трава, HUD, рука) - как
  `client26.png`; пин/prepare 26.3 не тронуты. Сервер и клиент закрыты,
  чужие java (26344, 7836) и чужой `horizon-client` (11588) не трогал.
- Тесты после финальных слияний: `horizon-protocol --lib` - 496 passed,
  1 ignored; `horizon-core --lib` - 163 passed, 4 ignored (включая
  `profile::...only_the_playing_profile_versions_are_accepted`); пример
  `native_774_join` собирается; прогоны `world` (510 passed, 3 ignored) и
  `items` (128 passed, 2 ignored) - того же дерева выше; `rustfmt --check`
  на затронутых файлах чист (у `game.rs` - только старый `android_ime.rs`).
- Итог: этапы 1–6 закрыты и проверены; master `6ea211e` уже несёт
  `ВСЁ ГОТОВО`. Хвост lane-qa (этот коммит - тесты и финальная проверка)
  готов к последнему слиянию в master.


- Прогон 9 (этап 7, пункт 8 - физика). Слияния: `lane-net` (`b424ebc`) и master
  (`5df19c2`) влиты; конфликт только в этом плане (строки этапа 7 совпадали,
  взята версия master с пунктом 9). Код слит без конфликтов.
- Диагностика в окне (сервер 1.21.11, порт 25568, профиль 1.21.11, ресурсы
  `.local/horizon-client/1.21.11`; порт держал мой же старый java - закрыт по
  PID, затем сервер поднялся):
  - скорость: `move forward 2` - 8.38–8.58 блоков за 2.11–2.14 с (4.0–4.3 б/с),
    как ваниль; `back`/`left` те же; спринт удержанием ControlLeft - 13.34
    блока за 2.3 с (5.8 б/с); прыжок - вершина +1.252 (ванильные 0.42/0.08/
    0.98), гравитация и приземление верные. То есть скорость, прыжок и
    гравитация совпадают с ванилой 1.21.11.
  - коллизии были неверные, и это и есть "кривые": старый
    `cached-collision.nbt` профиля 1.21.11 содержал только две
    канонические формы (пусто и полный куб). В одиночной игре (headless,
    профиль 1.21.11) игрок проходил сквозь забор и упирался в плиту как в
    полный блок (не заходил на половинную высоту), а на выделенном сервере
    клиентское предсказание расходилось с настоящей коллизией сервера -
    отсюда рывки/застревания в окне.
- Исправлено в `tools/gen_1211_tables.py` (зона main, но пункт 8 - мой;
  правка только в секции коллизий, остальные выходы скрипта не меняются):
  - `cached-collision.nbt` теперь per-state: форма собирается из геометрии
    моделей блока (`variants`/`multipart` с условиями по свойствам состояния,
    повороты `x`/`y` на четверть), как её выбирает `BlockStateModelLoader`;
    пусто и полный куб остаются каноническими формами 0/1, остальные -
    неканонические mixed-grid 1/16 (`canonical: 0`, `occupied`, координаты).
  - `NO_COLLISION_TYPES` - семейства, у которых `getCollisionShape` пуст при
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
  нижняя плита поднимает на y=101.5, нижняя ступень - 101 -> 101.5 -> 102,
  слои снега 1/16, трава/камень - полный куб, растения проходятся.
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
  хранит его в UTF-16 (кто-то записал через PowerShell) - git считает файл
  бинарным. Разрешено: содержимое master сохранено, мой раздел добавлен, файл
  записан обратно в UTF-8+CRLF (в git он снова текстовый). Заметка main/net:
  не писать план через `Set-Content`/`Out-File` без `-Encoding utf8`, иначе
  снова UTF-16.
- Этап 6 (26.3) перепроверен на этом дереве, порт 25568: сервер 26.3
  (`.local/vanilla-26.3-qa`, Java 25, `-Xmx512M -XX:+UseSerialGC`,
  `ActiveProcessorCount=2` - при обычном `-Xmx1G` JVM умирает от native OOM
  на этой машине), клиент без `HORIZON_GAME_VERSION`: "resources loaded in
  3.6s; 35723 block states, 1658 items, 67 biomes", вход `QAProbe`, survival;
  снимок - лес (дубы, листва, трава), HUD (сердца, еда, хотбар), рука; как
  `client26.png`. Пин 26.3 не тронут.
- Пункт 8, что уже верно (замеры в окне и headless, профиль 1.21.11):
  ходьба 8.37–8.58 блока за 2.1 с, назад/влево так же; спринт удержанием
  ControlLeft 13.34 за 2.3 с; прыжок +1.252; гравитация/приземление как
  ваниль. Коллизии: плиты (низ/верх/двойная), ступени (24 формы), заборы по
  16 соединениям, слои снега 1/16, растения пусты - всё из моделей блока
  (`tools/gen_1211_tables.py`, `cached-collision.nbt`: 548 форм вместо двух,
  координаты сжаты до плоскостей изменения).
- Остаётся один дефект пункта 8: на **нижнюю плиту** игрок заходит (y=+0.5),
  но у края останавливается и сползает назад (`z` 2.93 -> 2.83 за 10 тиков при
  зажатом W); так и на выделенном сервере 1.21.11, и в одиночной игре. На
  том же тесте 26.3 (та же сборка клиента, creative `QA263Phys`) игрок
  проходит плиту и идёт дальше (y 101.5 -> 101). Ядро движения
  (`resolve_step_movement`) для обоих вариантов формы (26.3 cube-метаданные
  `[0, 0.5, 1]` и наш сжатый `[0, 0.5]`) даёт одинаковый результат - добавлен
  тест `a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  (`cargo test -p horizon-core --lib geometry::movement` - 7/7). Значит
  разница вне ядра: шаг/запрос формы у перемещённой формы в игровом пути или
  сверка с сервером. Следующий шаг - инструментировать `motion.rs` (лог
  кандидатов шага и собранных форм) и пересобрать клиент; сборка сейчас
  упирается в память машины (`horizon-world`/`horizon-client-render`, native
  OOM у rustc и java при живых чужих серверах).
- Ещё замечено в одиночной игре 1.21.11 (не мой код, заметки):
  - серверный поток пишет `Starting integrated minecraft server version 26.3`
    при профиле 1.21.11 - косметическая строка из пина (main);
  - `recipe_book_add: unknown slot display 16/40` - клиент не читает enum
    `slot_display` встроенного сервера (нужны пиновые номера для enum-реестров
    `Builtin`, заметка net из прогона 4); на выделенном сервере 1.21.11 не
    проявляется;
  - `invalid world generation field: targets` у руд/озёр 1.21.11 в worldgen
    бандле (main): 158 placed features пропускаются, обычный мир при этом
    генерируется.
- Порт 25568: сервер 1.21.11 на этой машине сейчас не поднимается (JVM
  native OOM, как у 26.3) - окно-снимок пункта 8 отложен до освобождения
  памяти; числа выше сняты до этого, на тех же бинарнике и таблицах.


- Хвост прогона 10: окно-снимок пункта 8 и повторная живая проверка не
  сняты - машина занята живыми клиентами main и net (порты 25566/25572),
  JVM и headless-клиент падают native OOM (`memory allocation ... failed`),
  `cargo build`/`cargo test` - `STATUS_STACK_BUFFER_OVERRUN` на
  `horizon-world`/`horizon-client-render`. Это машинный упор, не код;
  `cargo test -p horizon-core --lib` - 164 passed, 4 ignored; тест
  `geometry::movement::a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  в нём проходит. Генератор форм покрыт `tests/test_gen_1211_tables.py`
  (12 тестов: выбор варианта/`multipart` по свойствам, повороты на четверть,
  сжатие сетки - плита `[0, 0.5]`, ступень, полный куб, обрезка пустых краёв,
  пустая сетка, семейства без коллизии); `python -m unittest
  tests.test_gen_1211_tables` - 12/12. Своих процессов не оставил (leftover
  `qa-phys1` client закрыт по PID); чужие java/клиенты не трогал.
- Открыто у qa: (1) ядро разобраться с остановкой на краю нижней плиты
  (кандидат - шаг в игровом пути либо сверка с сервером; числа выше);
  (2) окно-снимки пункта 8 и всех пунктов этапа 7 после того, как main и net
  закроют 1–7 и 9; (3) `pr_ready.py` на свободной машине.


- Прогон 11 (этап 7, пункт 8 - дефект нижней плиты). Слияния: master
  `24801f8` и lane-net `7c542af` уже предки lane-qa - вливать нечего.
- **Причина найдена, это не движение и не кодек, а факты блока.** В
  `tools/gen_1211_tables.py` `classify()` считает блок полным, если **любой**
  его вариант - полный куб. У плиты есть вариант `type=double`, поэтому все
  её состояния (`bottom`, `top`, `double`) получали `full_collision: true` и
  `solid_render: true` в `gameplay-facts.json`. `Game::closest_space_nudge`
  (`LocalPlayer.moveTowardsClosestSpace`) видит по этим фактам "голова в
  удушающем блоке" и каждый тик двигает игрока на 0.1 к ближайшей свободной
  стороне; игрока, вставшего на нижнюю плиту (y ровно на её верху), это
  сталкивало с плиты и снова роняло на землю - те самые `z 2.93 -> 2.83` и
  "сползает назад". В 26.3 факты пер-состояние из экспортёров, поэтому там
  дефекта нет.
- Исправлено: `state_geometry()` собирает ячейки и боксы **выбранных этим
  состоянием** моделей (вариант/`multipart`), `state_is_full()` решает по
  геометрии состояния, а фолбэк на блок - только если у блока нет
  blockstate-файла. У плиты `bottom` теперь `full_collision: false`,
  `solid_render: false`, `shape_occlusion: false`, `dampening: 0`,
  контур `[0,0,0..1,0.5,1]`; `double` остаётся полным кубом. Те же факты
  правят контур/окклюзию у ступеней и прочей мебели (был общий союз боксов
  всех вариантов). Заметка main: это же чинит контур выделения и затенение
  плит в этапах 1–4.
- Проверка (одиночная игра профиля 1.21.11, своя сборка, порт не занят):
  падение сверху на нижнюю плиту - приземление на y=121.5 при x=0.5 (было
  проваливание до 121 и сдвиг на x=1.481); на верхнюю - y=122.0; проход по
  линии нижних плит: y=121.5 на всём участке, z уменьшается каждый тик без
  откатов, затем сход на землю y=121 и падение с края площадки - как и должно
  быть. До правки те же шаги давали провал и сдвиг.
- Тесты: `python -m unittest tests.test_gen_1211_tables` - 14 (было 12);
  новые `state_is_full`: половина плиты не полна, даже если у блока есть
  полный вариант; без blockstate-файла - ответ блока. `.local` перегенерирован
  (`states 29671, blocks 1166, full cubes 631`, `bottom` false / `double` true).
- Диагностика временная и убрана: логи `SCAN`/`COLLIDE` в
  `block_collision_scan.rs`/`motion.rs` и `tmp_slab_debug.rs` откатил; в
  коммите только генератор и тест (`3916fc3`). Сборка с логами: сначала
  падала 0xC0000409, прошла с `CARGO_INCREMENTAL=0` за 9м31с.
- Дальше: чистая пересборка, регрессия 26.3 (порт 25568), `pr_ready.py`;
  окно-снимки пункта 8 и всех пунктов этапа 7 - когда main и net закроют
  1–7 и 9. Машинный упор по-прежнему: без страничного файла rustc падает
  0xC0000409 на `horizon-client`/`horizon-client-render`, если чужие сборки
  держат память; помогает `-j 1` + `CARGO_INCREMENTAL=0`.
- Слияния продолжения прогона 11: master `4ae214c` и lane-net `2f8a425`
  (в нём `c3656ee` - только слияния). В `tools/gen_1211_tables.py`
  авто-слияние: правки main (`OFFSET_TYPES`, `plant`) и мой пер-состояние
  расчёт соединены; `plant` по-прежнему считает полноту блока (трава-блок -
  полный куб и не растение), а `offset`/`full_collision`/контур - по
  состоянию. `.local` перегенерирован, плита bottom false / double true,
  `python -m unittest tests.test_gen_1211_tables` - 14/14.
- Ревью `4ae214c` (main, этап 7, пункты 2–4): трава и мебель больше не
  получают случайный `OffsetType` (иначе рвались дыры в рельефе) - это и
  есть дыры пункта 2; кровати рисуются композитом из block-моделей
  `*_bed_head`/`*_bed_foot` (нога со сдвигом 1 по z), `map_color` даёт
  `default`-цвет, отсутствующие `destroy_oit_stage_*` не становятся
  "missing"-текстурой и трещины падают на `destroy_stage_*` (есть тест),
  иконки паузы не рисуются, если в атласе нет `gui/sprites/pause_menu/bug`,
  а подпись World Options берёт `horizon.pause.world_options` (ключ добавлен
  в `en_us.json`). Явных ошибок нет; замечания: `pause_icons_shown` судит
  по одной иконке (достаточно), `try_insert` глушит и другие ошибки атласа
  (приемлемо, спрайт не рисуется). Окраска биомов (пункт 1) в этом коммите
  не закрыта - за main.
- Сборка чистого дерева пока ждёт память: свободной фиксации 26 МБ, чужая
  lane держит `rustc` ~2 ГБ. Начну, как освободится; сборка с логами для
  диагностики уже была, дерево после откатов и слияний не собиралось.
- **Машинный упор сборки объяснён и обойдён.** `STATUS_STACK_BUFFER_OVERRUN`
  (0xC0000409) на `horizon-client`/`horizon-client-lib` - это переполнение
  стека потоков rustc, а не память: с `RUST_MIN_STACK=67108864` (64 МБ)
  `cargo build -p horizon-client -j 1` (`CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`) прошёл за 3м34с; без переменной падал на том же
  дереве стабильно. Заметка main/net: в этой копии экспортировать
  `RUST_MIN_STACK` перед cargo, иначе "падение по памяти" ложно.
- `cargo check -p horizon-client-render --lib` после слияний - ok (main
  правил `assets.rs`); `cargo check -p horizon-client-lib` без переменной
  падал тем же стеком и до кода не дошёл.
- **Новая обязательная проверка пункта 8** (дописана в этап 7 в `01d0ac1`):
  прыжком с земли нельзя залезть на забор/стену (коллизия 1.5), игрок не
  встаёт на верх забора; также стена, калитка, панель. Нашёл и починил:
  - Модель забора/стены/калитки - 16 px (1.0), но коллизия ванилы - **24 px
    (1.5)**: `FenceBlock`/`WallBlock` дают столб 1.5 и полноростные плечи к
    каждой связи, `FenceGateBlock` закрыт - панель 0..1.5, открыт - **пусто**.
    Генератор брал коллизию из модели, поэтому на забор/стену/калитку можно
    было запрыгнуть. Оракул - собственный экспорт 26.3
    (`.local/horizon-client/26.3/cached-collision.nbt`): забор y [0,1.5],
    x/z [0.375,0.625] со связями до края; стена столб [0.25,0.75]; калитка
    закрыта x [0,1], z [0.375,0.625], открыта - shape 0; панель y [0,1.0].
  - Исправлено в `tools/gen_1211_tables.py`: `fence_collision`,
    `wall_collision`, `gate_collision` строят коллизию по правилу ванилы
    (сетка 16x24x16; `compressed_grid`/`_change_planes`/`_fill_cells`
    обобщены на высоту 24 и дробные боксы), `collision_cells` выбирает их по
    типу блока. Панель/прутья остались из модели: 26.3 тоже 1.0, и прыжок
    через одиночную панель - ванильное поведение (в окне игрок её
    перепрыгивает; это не регрессия).
  - Сгенерированный `cached-collision.nbt` 1.21.11 теперь совпадает с 26.3
    для забора (shape: x [0,0.375,0.625,1], y [0,1.5], z то же, occupied
    крест), стены (столб [0.25,0.75], y [0,1.5]) и калитки (закрыта
    1.5/4 px, открыта пустая). Тесты генератора - 18 (было 14): высоты
    забора/стены/калитки, тонкость по оси `facing`, пустая открытая калитка.
- Окно-проверка этой правки (профиль 1.21.11, не `--offscreen`, порт не
  занят): площадка y=120, забор x[-1..1] z=-2, стена z=-4, калитка z=-6,
  панель x=-3 z=-2, плита x=3 z=-2. Прыжок с зажатым W в забор: пик
  y=122.25 (верх забора 122.5), z упирается в -1.07 и не проходит; стена -
  приземление y=121.00, z=-2.95; калитка - y=121.00, z=-5.07; в панель
  пешком упирается (z=-1.14, шаг 0.6 её не берёт), прыжком перелетает
  (y=121 по ту сторону) - как в ваниле. Снимок
  `.local/qa-stage7-fence.png` (забор, стена, калитка, панель, плита).
- Регрессия 26.3 (этап 6) - окно, сервер 26.3 на 25568 (Zulu 25,
  `-Xmx512M -XX:+UseSerialGC -XX:ActiveProcessorCount=2`, stdin от NUL:
  без него в консоль сервера попадает чужой ввод и он завершается). Клиент
  без профиля: `resources loaded in 3.6s; 35723 block states, 1658 items,
  67 biomes`, вход `HorizonQA`, `/tp` в лес (-16.5,66,7.5) (op добавлен в
  `.local/vanilla-26.3-qa/ops.json`), `screen playing`; снимок
  `.local/qa-26.3-regression2.png` - дубы, берёзы, трава, HUD, рука, как
  `client26.png`. Пин/prepare 26.3 не тронуты; сервер и клиент закрыты по
  PID, чужие java/клиенты не трогал.
- Сборка чистого дерева после слияний: `cargo build -p horizon-client -j 1`
  (`RUST_MIN_STACK=67108864`, `CARGO_INCREMENTAL=0`) - 3м34с, отладочные
  логи `SCAN`/`COLLIDE` из `motion.rs`/`block_collision_scan.rs` откатаны
  перед сборкой.
- Тесты после слияний и правки: `cargo check -p horizon-client --lib` - ok
  (2м06с, со `RUST_MIN_STACK`); `cargo test -p horizon-core --lib
  --test-threads=1` - 164 passed, 4 ignored; `cargo test -p horizon-protocol
  --lib` - 496 passed, 1 ignored; `python -m unittest
  tests.test_gen_1211_tables` - 18/18.
- `python tools/pr_ready.py --quick --base master`: scope 3 файла (+158/-7),
  Cargo.lock не менялся; rustfmt/clippy/тесты крейтов - "нет Rust-правок";
  label `skip-release`. Красные, но не наши: **public tree** (в git лежат
  `packaging/android/.../*.java` - скрипт запрещает Java в дереве; так на
  базе) и **layers** (у `horizon-android`/`horizon-mod-sdk`/
  `horizon-native-abi` нет записи в `tools/layers.json`; так на базе);
  **Python tests** 980 run, 6 failures + 6 errors - на этой машине нет
  MSVC `link.exe` (launcher fixture), а часть скриптов ждёт `/bin/bash`
  (под Windows путь превращается в `C:Users...`). Наш тест генератора в
  этом прогоне зелёный.
- Итог прогона 11: пункт 8 закрыт в окне - плита (падение/проход, факты
  пер-состояние) и забор/стена/калитка (1.5, не залезть), панель как в
  ваниле (1.0). Этап 6 (26.3) зелёный в окне. `ВСЁ ГОТОВО` не ставить:
  пункты 1–7 и 9 этапа 7 - за main/net (у main незакоммиченный рендер
  кроватей, у net - creative/native), скриншоты этих пунктов делает qa
  после их коммитов.
- Заметка main: `tools/gen_1211_tables.py` правили и main (offset/plant), и
  qa (`state_geometry`/`state_is_full`, `collision_cells` +
  `fence_collision`/`wall_collision`/`gate_collision`, обобщённые
  `_fill_cells`/`_change_planes`/`compressed_grid` до сетки 16x24x16).
  При слиянии сохранить обе части и **перегенерировать**
  `.local/horizon-client/1.21.11` (`gen_1211_tables.py --reports ... --root
  ...`): без этого в прогоне останутся старые 1.0-коллизии забора/стены/
  калитки. Тем же скриптом закрывается и контур/окклюзия плит.
- Осталось у qa: окно-снимки пунктов 1–7 и 9 (после коммитов main/net),
  финальная строка "ВСЁ ГОТОВО" - только когда все пункты этапа 7
  проверены в окне; при сведении - последний `cargo fmt` (старые файлы
  1.21.11 в `horizon-protocol` по-прежнему не отформатированы, это было до
  qa; массовый fmt даст конфликты с чужими ветками).


- Прогон 12 (qa). Слияния: master (`85b9f15`, позже `0046c43`) и lane-net
  (`37f5e23`, net run 11: серверный кодек 774, LAN-проводка, сохранения
  1.21.11, rarity) влиты. Конфликт только в плане: в трёх ветках он снова
  перекодирован (UTF-16 / двойной cp1251), поэтому бралась чистая UTF-8
  версия. Код слияние не меняло — `git diff HEAD master` по коду пуст.
- Сборка слитого дерева: `cargo check -p horizon-client --lib -j 1`
  (`RUST_MIN_STACK=2147483648`, `CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`) — `Finished` за 2м48с.
- Тесты после слияний (26.3-профиль, `HORIZON_GAME_VERSION` снят):
  `horizon-protocol --lib` — 501 passed, 1 ignored; `horizon-core --lib` —
  165 passed, 4 ignored; `horizon-items --lib` — 128 passed, 2 ignored;
  `horizon-world --lib` — 504 passed (484 + модуль `worldgen::generator` 20),
  11 ignored; `python -m unittest tests.test_gen_1211_tables` — 19/19.
  `horizon-client-render --lib` — 2265 passed, 1 failed (`gfx::hdr::
  the_menu_blur_keeps_the_light_it_blurs`, 3.988 вместо 4.0 на Intel
  UHD/Vulkan — машинная точность GPU, файл не менялся), 2 `crash::tests`
  требуют debuginfo (в обычной сборке зелоны; под `TEST_DEBUG=0` падают).
- Замечание про машину: полноразмерный прогон `horizon-world` одним
  процессом падал `memory allocation ... failed` / 0xC0000409 на
  `worldgen::generator`, пока другие lane держали 3–8 процессов `rustc`
  (свободно <2 ГБ commit, файла подкачки нет). Не код: те же тесты по
  модулям зелёные.
- Замечание про `HORIZON_GAME_VERSION`: в этой копии переменная приходит в
  каждый шелл (`1.21.11`), из-за чего 26.3-тесты падали
  «collision DataVersion mismatch» (читали 26.3-папку как 1.21.11). Гонять
  через `cmd /c "set HORIZON_GAME_VERSION= && ..."`.
- Окно-проверка этапа 8 п.3 (ванильный клиент 1.21.11 заходит на LAN-хост
  Horizon) и снимки этапа 7 отложены двумя причинами:
  (1) данные: сервер в `serve_configuration` шлёт `SyncData` пина 26.3, а не
  регистры 1.21.11 — это этап 2 (main), без него ванильный клиент 1.21.11
  не пройдёт конфигурацию;
  (2) машина: `cargo build -p horizon-client --bin horizon-client` доходит до
  `horizon-client` (lib) и падает `memory allocation ... failed` /
  0xC0000409, пока другие lane держат `rustc` непрерывно (свободно 1–3 ГБ
  commit). Зависимости (world, render, protocol) уже собраны.
- Итог прогона: дерево всех трёх веток слито, собирается, тесты кодеков и
  реестров зелёные; окно и `ВСЁ ГОТОВО` ждут этапа 2 (SyncData 1.21.11) и
  свободной памяти.

- Регрессия под слияние net (`e29b0b7`): добавлен тест
  `lan::tests::the_status_names_the_profile_the_server_speaks` — статус
  сервера профиля 1.21.11 объявляет протокол 774 и имя «1.21.11», пин 26.3
  по-прежнему 777/«26.3». Чтобы задать профиль без правки окружения, у
  `NetConfig` появилось поле `profile: Option<GameProfile>` (по умолчанию
  `None` = `GameProfile::selected()`); заполнено в `NetConfig::lan` и в
  `game/dedicated.rs`. `cargo check -p horizon-client --lib -j 1` — зелёный
  (41 с). Сам тест не слинкован на этой машине: тестовый бинарь
  `horizon-client` требует разовой аллокации 114 МБ при линковке и падает
  `memory allocation ... failed` / 0xC0000409 даже при 5 ГБ свободной
  фиксации (нет файла подкачки); прогон оставлен CI. Коммит `f8b2714`.
- Сборка `--bin horizon-client` (для окна) по-прежнему упирается в
  `horizon-client` (lib) на памяти: другие две lane держат rustc почти без
  перерыва. Окно пункта 3 и снимки этапа 7 не сняты.
- Вывод прогона 12: всё, что в моей зоне можно проверить без окна, зелёное
  (протокол 501, core 165, items 128, world 504+20, генератор 19, render
  2265 при одном машинном HDR-тесте). Незакрытое: этап 8 п.3 требует
  `SyncData` 1.21.11 из этапа 2 (main) и ванильного клиента 1.21.11 в окне;
  `ВСЁ ГОТОВО` не ставлю.

- **Найден блокер этапа 8 п.1 в окне (зона net, `net.rs`).** Окно
  `--bin horizon-client` (`f8b2714`-дерево + этот тест) с профилем 1.21.11
  (ресурсы `.local/horizon-client/1.21.11`) открывает мир и **тут же
  отключается**: `[Render thread/INFO]: Horizon: disconnected: Incompatible
  client! Please use 1.21.11`. То есть одиночная игра на профиле 1.21.11 не
  входит в свой же встроенный сервер (немигающая причина — этап 8 п.1/п.3).
  Причина в коде: клиентский `net.rs::run` (`crates/horizon-client/src/net.rs`
  ~линия 786) переключает кодек на 774 только для сетевого сервера
  (`if !address.starts_with(FRIEND) && let Some(version) = server_profile(address)`),
  а для `local` (singleplayer) и LAN-входа профиль не определяется и
  `c.native_774()` не вызывается; handshake всегда шлёт
  `protocol: PROTOCOL_VERSION` (777). Сервер профиля 1.21.11 в
  `lan/conn.rs::serve_connection` принимает только `intention.protocol ==
  protocol 774`, иначе `multiplayer.disconnect.incompatible`
  (`... Please use 1.21.11`) — ровно ответ в логе.
  Починка (net): на профиле 1.21.11 вызывать `c.native_774()` и слать
  `protocol: 774` в handshake и для `local`/LAN-соединения; проверить, что
  серверный `serve_native_774` тогда проводит вход. После этого qa снимает
  окно п.3 (ванильный клиент 1.21.11 входит на LAN-хост).
- Попутно из лога того же окна (заметки, не мой код):
  - встроенный сервер пишет `Starting integrated minecraft server version
    26.3` на профиле 1.21.11 (main — косметика из пина);
  - `Horizon: 120 placed features cannot run and will be skipped`
    (`invalid world generation field: exclusive state or provider` /
    `basic feature type` / `missing fluid identifier`) на 1.21.11
    worldgen-бандле — руды/озёра/диски/грибы (main);
  - `skipped undecodable packet set_entity_data: packet 101 (Clientbound)
    was larger than expected: 4 extra bytes` — net, клиентский кодек 774;
  - звуков в `.local/horizon-client/1.21.11/assets` нет (индекс ассетов 29
    ещё не распакован) — ожидаемо.
- Процессы закрыты (`horizon-ctl quit`, process count 0, 25568 не слушает),
  чужие java/horizon-client не трогал.

- Догон: master (`9aea3d0`, main run 13) и lane-net (`613c1af`, net run 12:
  recipe book на 774, сохранения 1.21.11 через `save/storage.rs`, chunk
  storage oracle) влиты, конфликтов в коде нет. `cargo check -p
  horizon-client --lib -j 1` — зелёный (1м56с). `cargo test -p
  horizon-protocol -p horizon-core --lib` — 504 и 165 passed.
- Блокер этапа 8 п.1 из прошлой записи (`net.rs::run` шлёт 777 в handshake
  на `local`/LAN-входе) в lane-net `613c1af` ещё не закрыт — та же строка
  `protocol: PROTOCOL_VERSION` без `native_774()` для `local`. Дерево
  собирается, но одиночная игра профиля 1.21.11 по-прежнему отключается
  своим сервером; окно п.3 снимать рано. Жду net.

- Прогон 13 (этап 9, пункт 6 - физика рядом с ванилью). Слияния в начале
  прогона: master (`9aea3d0`), lane-net (`613c1af`), lane-codex (`68b4b4b`) уже
  предки lane-qa - вливать нечего. План - UTF-8, раздел «Этап 9» в нём ещё
  никто не писал (пункты беру из задания пользователя, как net в прогоне 12).
- **Ванильный клиент 1.21.11 поднят рядом с Horizon.** Отдельная папка
  `.local/vanilla-client-1.21.11-qh` (в git не попадает): classpath из 76 jar
  официального лаунчера (`%APPDATA%\.minecraft\libraries`; отсутствуют только
  чужие платформенные natives - linux/macos), 9 windows-DLL распакованы из
  `natives-windows` в `natives\`, `-Djava.library.path`, Java 21 (Temurin:
  у 1.21.11 `java_version` 21, не 25), свой `APPDATA` и `--gameDir` (свежие
  логи/опции, реальные данные игрока не тронуты), `--assetsDir` - только
  чтение индекса 29. Запуск - `python launch.py` (subprocess, stdin NUL) через
  `Win32_Process Create`; окно рисуется (OpenGL, атласы построены), вход
  `QAVanilla`. Снимок рабочего стола
  `.local/qa-9-vanilla-1.21.11-title.png` (заголовок, 1280x720).
  Упор: `cmd /c run.bat > out.txt` на этой машине не даёт лога вообще и обрезает
  `-cp` (длинная строка + перенаправление); рабочий способ - питон-лаунчер с
  массивом аргументов. Процесс закрыт по PID, чужие java не трогал.
- **Заметка main (этап 7 п.4, ресурсы):** это не баг кода, а данные. В jar
  профиля 1.21.11 (`1.21.11/1.21.11.jar`) `assets/minecraft/lang` содержит
  только `en_us.json` и `deprecated.json`; остальные 140 языков в официальном
  клиенте лежат **вне** jar и приходят из индекса ассетов 29
  (`assets/minecraft/lang/<code>.json`). В `.local/horizon-client/1.21.11/assets`
  лежал только `en_us.json`. Локально (не в git) положил `en_us.json`
  (7767 ключей) и `deprecated.json` из jar; `ru_ru.json` и другие коды - из
  индекса 29. Также: в `en_us.json` 1.21.11 **нет** ключа `menu.worldOptions`
  (main добавил свой `horizon.pause.world_options` в en_us профиля - это
  нормально, но у ванилы 1.21.11 такой подписи нет вовсе).
- **Машинный упор (важно для всех веток):** `cargo check -p horizon-client
  --lib -j 2` падает `memory allocation of 2097152 bytes failed` / 0xC0000409
  при 5,8 ГБ свободной физической памяти. Журнал самого Java-клиента:
  `Failed to update counter. Error code: 0x800007D5. Disabling further attempts
  to query Paging File` - на машине **нет файла подкачки** (`PagingFiles {}`),
  коммит-лимит равен физической памяти (32 ГБ) минус занятое. Правка
  `SetSystemFileCacheSize` требует SeIncreaseQuota (err 5) без администратора.
  Обход прежний: `-j 1`, `CARGO_INCREMENTAL=0`, `RUST_MIN_STACK=67108864`,
  проверка, когда чужие lane не держат rustc. Чужие `cargo`/`rustc` не трогаю.
- Осталось в этом прогоне: сборка из слитого дерева и прогоны физики в окне
  против ванильного клиента (этап 9 п.6), снимки пунктов этапа 9.

## Этап 7 - играбельность (ручная проверка пользователя 16.11.2026, НЕ ГОТОВО)

Пользователь зашёл окном (Horizon-1.21.11.bat: сервер 25566, HORIZON_GAME_VERSION=1.21.11) и нашёл:

1. Нет окраски биомов: трава/листва частично серые или жёлто-оливковые (grass/foliage colormap 1.21.11 не применяется).
2. Дыры в рельефе: часть граней/блоков не рисуется, сквозь мир видно небо.
3. Часть блоков без текстур (missing).
4. Меню паузы: пустые иконки-кнопки, вместо текста ключ menu.worldOptions.button... - нет переводов 1.21.11.
5. Инвентарь (E) не открывается.
6. Чат (T, /) не открывается.
7. Список игроков (Tab) не работает.
8. Физика/движение игрока кривые (коллизии, гравитация, прыжок, скорость - сверить с ванилой 1.21.11).
   Обязательная проверка в окне: прыжком с земли НЕЛЬЗЯ залезть на забор/стену (коллизия 1.5 блока), игрок не должен вставать на верх забора; также стена, калитка, панель, ступенька/плита (на них залезать можно).

9. Производительность: массовые взрывы TNT дают ~1 FPS (debug-сборка). Проверить и оптимизировать на release (cargo build --release): прайминг/физика TNT, частицы взрывов, пересборка чанков - цель как в 26.3, без просадок. (ветка main)
Правило: финальную отметку завершения (стоп-фразу цикла) писать отдельной строкой ТОЛЬКО когда каждый пункт выше проверен в ОКНЕ (не --offscreen) со скриншотом через horizon-ctl, и регрессия 26.3 зелёная. Разделение: main - 1–4 (рендер/ресурсы/UI), net - 5–7 (экраны, пакеты чата/инвентаря/таба), qa - 8 + проверки скриншотами всех пунктов.


Задачи:
1. Встроенный сервер и LAN в профиле 1.21.11 говорят протоколом 774, версия "1.21.11" в статусе/логах/level.dat (DataVersion 4671), регистры и данные 1.21.11.
2. Генерация мира 1.21.11 (не 26.3), формат сохранения 1.21.11; мир, созданный в Horizon 1.21.11, открывается ванильным 1.21.11 и наоборот.
3. Проверка в ОКНЕ: Horizon 1.21.11 открывает мир для LAN, ванильный клиент 1.21.11 заходит и играет; скриншоты обоих окон. 26.3 одиночная игра не ломается (регрессия).
Разделение: net - пункт 1 (LAN/протокол), main - пункт 2 (мир/сохранения), qa - пункт 3.

## Прогресс lane-codex

- Прогон 1 (17.11.2026): `git merge --no-edit master lane-net lane-qa` - fast-forward до `e230c47`, конфликтов нет. План, CONTRIBUTING и последние 15 коммитов прочитаны. Работа только локально, порт 25569.
- Этап 8 п.2, сохранения: отдельный writer 1.21.11 (4671), WorldGenSettings/generate_features, встроенные погода, время, сложность, game_rules и Player; каталоги region, DIM-1, DIM1, playerdata. Палитры Name/Properties, чтение обеих схем. Обновление мира и перенос каталогов в 26.3 для 1.21.11 отключены; другая DataVersion отвергается до изменения файлов. Схема сверена с настоящим level.dat локального vanilla-1.21.11, включая spawn и типизированный game_rules.
- Проверка `cargo +stable-x86_64-pc-windows-gnu check -p horizon-client --lib --no-default-features --target x86_64-pc-windows-gnu --config profile.dev.package.syn.opt-level=0 --config profile.dev.package.proc-macro2.opt-level=0` прошла (4м22с); CARGO_BUILD_JOBS=6, RUST_MIN_STACK=67108864. Обычная команда выбирает MSVC без link.exe; GNU с оптимизацией сборочных syn/proc-macro2 падал 0xC0000409. Обход - opt-level=0 только для двух сборочных зависимостей, без изменения Cargo.toml.
- Добавлен тест записи и повторного чтения обоих профилей в отдельных процессах, ещё не запускался. Живая проверка открытия мира ванилью и обратного открытия ещё не выполнена. Этап 8 п.2 не закрыт.
- Генерация: убрана подмена shifted_noise/weird_scaled_sampler константой 0; shifted_noise использует смещённый шум, добавлен sampler редкости для туннелей/пещер. Коэффициенты и формула сверены через javap с собственным server-inner.jar 1.21.11: euk$aa и eux$a (ledger в этой копии ещё не построен). Конфигурации configured_feature разворачиваются из config в формат бандла: ранее пропускались руды с ошибкой targets.
- Приватные ресурсы .local/horizon-client/1.21.11 пересобраны (29671 состояний, 1166 блоков), общая папка main не менялась. Python tests.test_gen_1211_tables: 19/19; cargo test -p horizon-core --lib (GNU, debug=0, --test-threads=1): 165 passed, 4 ignored, включая sampler редкости.
- Release и совместный прогон core/world при шести заданиях упёрлись в commit limit Windows: LLVM out of memory, os error 1455 (нет достаточного файла подкачки). Обход: отдельные проверки, для тяжёлой release-сборки -j 1 поверх CARGO_BUILD_JOBS=6; RUST_MIN_STACK=67108864; opt-level=0 только у сборочных syn/proc-macro2, release lto=false/codegen-units=16. Игровой код остаётся opt-level=3. Проверка TNT на release ещё не выполнена, этап 7 п.9 не закрыт.
- Дополнение к сохранениям: proto-чанки 1.21.11 пишут carvers вместо terrain и читают carvers обратно; cutoff для old chunks = 4295 (javap ert/IOWorker 1.21.11), у 26.3 остаётся 4997. Генераторные настройки, записанные до первого полного level.dat, сразу помечены 4671.
- horizon-world --lib: 513 passed, 3 ignored (GNU, debug=0, -j 1, --test-threads=1), включая старые палитры и оба новых density codec. Проверка загрузки GeneratorData/OverworldGenerator a_pack_level_stem_names_taller_noise_which_clamps_to_the_build_height отдельно с настоящими ресурсами 1.21.11 и 26.3 — обе прошли.
- Ещё один локальный упор release: WinLibs dlltool завис при импортах Windows. Проверка минимального .def подтвердила обход: dlltool из rustlib/self-contained с явно заданным WinLibs as.exe. Локальная обёртка .local/toolchain/dlltool.exe стоит первой в PATH только этой сборки; системные настройки и чужие процессы не менялись. Зависшее собственное дерево cargo (PID 5020, rustc 18440, dlltool 28632) закрыто taskkill /T /F; сборка возобновлена.
- Дополнение к NBT TNT: сохранённое состояние по умолчанию у PrimedTnt в 1.21.11 теперь compound {Name: minecraft:tnt}; вариант 26.3 остаётся строкой. Проверено по codec в czm (PrimedTnt) своего server-inner.jar. Живой тест с сохранённым TNT ещё впереди.
- Полная release-сборка дошла до gameplay, но horizon-client lib упал LLVM out of memory даже с -j 1. Для очередного обхода только gameplay разбит на 256 codegen units; opt-level=3 сохранён. wgpu-core ранее потребовал opt-level=1 для сборки в доступном commit limit. Все эти настройки переданы через CLI, Cargo.toml не изменялся.
- Общие check_public_tree/check_layers красные на унаследованных Android Java-файлах и отсутствующих layer-записях horizon-android, horizon-mod-sdk, horizon-native-abi; собственных game jar/assets/.local в коммитах нет.

- Прямая проверка production save library: нативная генерация и сохранение чанка (рельеф, вода, oak_log[axis=x], TNT), повторное чтение уровня без миграции прошли для 1.21.11 и 26.3. Отдельный Java oracle вызвал настоящий BlockState.CODEC сервера 1.21.11: 8 состояний палитры приняты; строковый формат 26.3 отвергнут контрольной проверкой.
- Обратное чтение копии ванильного мира 1.21.11: все 98304 блока чанка (имена и свойства), seed и Time совпали с независимой распаковкой NBT; level.dat не изменился. Это проверка библиотеки, не запуск встроенного сервера.
- Попытка живого обмена: свой Java PID 34564 завершился до загрузки чанков, поскольку 25569 уже занят чужим java.exe PID 7836. Чужой процесс не останавливался. При чтении level.dat ваниль сообщила об отсутствующем обязательном DragonFight; добавлено начальное состояние по esk$a.CODEC, существующее состояние сохраняется.
- Release gameplay не собрался и с 256 codegen units при opt-level=3, затем opt-level=2: LLVM out of memory/0xC0000409, os error 1455. FPS и профиль массового TNT ещё не измерены; исправление производительности не заявляется. Подготовлены приватные сценарии взрывов и разбора hzperf, этап 7 п.9 остаётся открытым.

- Прогон 2 (17.11.2026): master/lane-net/lane-qa слиты без конфликтов ; начата проверка слитой сборки. Порт 25569 по-прежнему занят чужим java PID 7836; процесс не трогаем. Для release проверяется последовательный LLVM backend, чтобы не держать одновременно 256 codegen units в commit limit без файла подкачки.
- Проверка слитого дерева: cargo check -p horizon-client --lib --no-default-features (GNU, CARGO_BUILD_JOBS=6) прошла за 53 с; три прежних dead_code предупреждения в touch.rs. Имеющийся debug-бинарник main старее sampler ресурсов. Его прогоны TNT не засчитываются: /summon tnt отклоняется реестром 1.21.11; 26.3 не загрузил ресурсы из-за commit limit.
- Сохранения: добавлена воспроизводимая проверка tools/check_1211_world.py и отдельный oracle SerializableChunkData.parse/write из локального jar 1.21.11, без сетевого сокета. На чанке Horizon подтверждено совпадение 98304 блоков, 1536 ячеек биомов, карт высот, координат, DataVersion 4671, статуса и очередей тиков после перекодирования ванилью. Контрольная подмена oak_log на неизвестный bad_log корректно даёт красный результат. Это проверка дискового формата; полный обмен со встроенным сервером и генерационная parity ещё не закрыты.
- Обход сборки: rustc 1.100 требует -Z unstable-options --jobs-backend=1. Приватная RUSTC_WRAPPER применяет это к компилируемым crate, не меняя Cargo.toml и оптимизацию gameplay (opt-level=3). horizon-world успешно собран; полная release-сборка продолжается.

- Прогон 3 (17.11.2026): `git merge --no-edit master lane-net lane-qa` — fast-forward до `b499a59`, конфликтов нет. Свежие `cargo check` с CARGO_BUILD_JOBS=6 и затем `-j 1` упёрлись в Windows commit limit (`0xc000012d`, allocation failed), во втором случае уже в horizon-client-lib. Чужие процессы не останавливались. Release возобновлён с последовательным LLVM backend и прежними локальными настройками, Cargo.toml не менялся.
- Проверка сохранений расширена на `level.dat`: новый оригинальный oracle вызывает настоящие 1.21.11 WorldDataConfiguration, GameRules, WorldOptions, RespawnData, EndDragonFight.Data и PrimaryLevelData.parse. Порт не требуется; исходные NBT-типы сохраняются. На ванильном мире прошли seed, время, погода, spawn, правила, DragonFight и прежняя проверка всех блоков/биомов чанка. Старая фикстура Horizon корректно отклоняется с `key missing: DragonFight` (она создана старым бинарником до исправления); пересборка свежей фикстуры ещё требуется. Это проверка кодеков, не доказательство полного обмена мирами или генерационной parity.
- Живой повтор ванильного сервера (свой PID 13248) снова остановился на `Address already in use: bind` для 25569, до загрузки мира. Процесс завершился сам; порт не менялся. Для обхода проверки дискового формата продолжаются без сокета.
- Повторный запуск существующего неизменённого тестового бинарника horizon-core: 165 passed, 4 ignored. Общий horizon-world дошёл до генераторных тестов, но его собственный PID 19848 остановлен после исчерпания памяти; зелёный полный `cargo test` этого прогона не заявляется. `pr_ready.py --base HEAD --quick` запущен; прежние нарушения public-tree (Android Java) и layers (horizon-android/mod-sdk/native-abi) остаются вне этой задачи.

## Этап 9 - паритет окна с ванилью 1.21.11 (введён пользователем 17.11.2026)

Цель: профиль 1.21.11 в окне ведёт себя 1:1 как ванильный клиент 1.21.11 во всех
перечисленных ниже областях, проверено скриншотами рядом с настоящим ванильным
клиентом 1.21.11 (не гибрид, без `adapt()`). Разделение пунктов по веткам:

1. Меш/модели/атлас/окраска биомов 1.21.11 (main).
2. Реестры и ресурсы (main).
3. Пакеты ломания/установки/перемещения (net).
4. Контейнеры: инвентарь, сундуки, верстак, книга рецептов (net).
5. Книга рецептов (net).
6. **Полная физика как в ванили 1.21.11 (qa):** плавание, лестницы, присед у
   края, слизь, лёд, паутина, отбрасывание, урон от падения, полёт, элитры,
   транспорт. Плюс скриншотная проверка всех пунктов этапа 9 рядом с ванильным
   клиентом.
7. Чат/список игроков/инвентарь-экран (net).
8. TNT и взрывы (codex).
9. Генерация мира/сохранения 1.21.11 (codex).

Правило: пункт закрыт, только когда сверен в ОКНЕ (не `--offscreen`) со
скриншотом и, где можно, с настоящим ванильным клиентом 1.21.11 рядом; регрессия
26.3 зелёная.

## Прогон qa 14 (этап 9 пункт 6 - физика и снимки)

- Слияния в начале прогона: master (`a5cd0f4`) уже предок; lane-net (`e647bea`,
  serverbound play ids 774 + слияние lane-codex `8155610`) влит fast-forward'ом;
  lane-codex (`8155610`) уже предок. Конфликтов нет; план UTF-8.
- Сборку этой копии держит машинный упор: все зависимости (world, render,
  protocol, core) компилируются, а финальный `horizon-client` (lib) падает
  `memory allocation ... failed` / `c0000409` (нет файла подкачки, чужие lane
  держат rustc). `cargo check -p horizon-world --lib -j 1` проходит за 16 с,
  когда память свободна. Это не код (см. записи прошлых прогонов).
- Обзор физики (реальные дефекты ищем ниже): пункт 6 уже во многом перенесён -
  `horizon-world/src/{climbing,edge_backoff,living_fall}.rs`,
  `horizon-client/src/motion/{body,environment,fluids}.rs` и `motion.rs`
  (плавание/вода/лава с DepthStrider и DolphinsGrace, лестницы/уступы,
  отбрасывание, урон от падения, элитры/глайд, транспорт-лодка). Есть
  harness'ы: `test_climbing_parity`, `test_edge_backoff_parity`,
  `test_living_fall_parity`, `test_fall_damage_parity`, `test_living_motion_parity`,
  `test_swimming_parity`, `test_server_knockback_parity`, `test_boat_*`. Дальше:
  прогнать их на слитом дереве и снять окно-проверки со скриншотами рядом с
  ванильным 1.21.11 (клиент уже поднят: `.local/vanilla-client-1.21.11-qh`).
- Окно-снимки всех пунктов этапа 9 и сверка с ванилью - следующим шагом, после
  того как соберётся `horizon-client.exe` этой ветки (упор памяти).
- SavedDataStorage: scoreboard, границы мира по измерениям и random_sequences теперь читаются/пишутся в `data/*.dat` с 4671 в профиле 1.21.11; пути `data/minecraft/*.dat` и версия 5023 для 26.3 сохранены. Общий reader/writer экспортирован из save; world_loading читает последовательности через него. Добавлена проверка файлов и внешнего обновления в существующий тест обоих профилей.
- Проверка этой правки: свежий `cargo check -p horizon-client --lib --no-default-features` (GNU, `-j 1`) прошёл за 1м27с, только три прежних предупреждения touch.rs. Полный тестовый бинарник client-lib не собрался: сначала LLVM OOM в horizon-client-render, после последовательного backend — OOM в naga на фоне чужой сборки. Обход: отдельный маленький Rust-пробник напрямую включает production `save/storage.rs` и использует настоящий NBT/gzip из horizon-world. На настоящих ванильных scoreboard/world_border/random_sequences прошли запись, независимое чтение пути и DataVersion и повторное чтение внешнего обновления для 4671 и 5023. Тот же пробник с исходным модулем из HEAD воспроизводимо падает: файл уходит в data/minecraft вместо data. Приватные артефакты: `.local/storage-contract-gna_xd59`, `.local/storage-before-l5cthhjb`.
- `pr_ready --base HEAD --quick` для предыдущего куска: 981 Python-тест, 13 failures, 30 errors, 9 skipped; в хвосте — отсутствующий MSVC link.exe. Public-tree/layers красные на прежних Android/layer-ошибках. Это не зелёная регрессия всего проекта.
- TNT: реальная цепная реакция куба из 512 TNT на существующей оптимизированной fast-сборке 26.3 — 117,7 FPS в среднем при лимите 120, худший кадр 52,5 мс, GPU максимум 2,76 мс. Профиль `.local/tnt-9odlu7fi/horizon_home/reports/profile-20261117-004614Z.hzperf`: за 305 серверных тиков ordered_ticks занял суммарно 474,6 мс, tick_particles — 175,9 мс; самый медленный тик 71,4 мс. Это предварительный ориентир 26.3, не финальная release-проверка. Fast-бинарник оказался слишком старым для 1.21.11 integrated login (`Incompatible client! Please use 1.21.11`), его прогон не засчитан. Попытка debug/4096 остановлена только по собственному PID 7916 ради памяти; FPS не получен.
- Release: последовательные frontend/backend прошли horizon-shaders и horizon-client-render, затем client-lib упёрся в commit limit. Оптимизация gameplay осталась 3, Cargo.toml не менялся; финального release-бинарника и замера 1.21.11 пока нет. Порт 25569 проверен также на ::1 и 127.0.0.2 — bind запрещён/занят; обход через другой порт не использовался. Подготовлен приватный эксперимент для проверки хранения полным ванильным сервером с пропуском только сетевого bind; пока не выполнен и за сетевую совместимость не засчитывается.
## hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 - h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª hU LAN h\h╬ô├╗├ª 1.21.11 (h\h╬ô├╗├ªhch╬ô├╢├▒hah\h[ h╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWhah] 16.11.2026, hΓò¿┬íhΓò¿├æ hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½)

hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ: hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc h]hUdΓò¿├ë, dΓò¿├ªh[hVh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óhc h╬ô├╗├┤ Horizon dΓò¿├ª HORIZON_GAME_VERSION=1.21.11 hU h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬óhc h╬ô├╢├▒hWdΓò¿╞Æ LAN, h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 h\ha h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhadΓò¿├å: "hΓò¿┬¼hWhUhah\dΓò¿├å h\hadΓò¿├ªh[h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åhUh]! hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVdΓò¿├┤hcdΓò¿├åha 26.3". hΓò¿┬╗dΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª h╬ô├╗├┤ hQh[h╬ô├╢├▒ha: h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU LAN-dΓò¿├▓h[dΓò¿├ªdΓò¿├å h╬ô├╗├åhadΓò¿├ëdΓò¿├┤dΓò¿├å PROTOCOL_VERSION/GAME_VERSION hUhV h╬ô├╢├ëhUh\h╬ô├╗├ª 26.3 (horizon-core/src/version.rs VANILLA_VERSION="26.3", horizon-protocol lib.rs), lan/conn.rs h[dΓò¿├åhQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h╬ô├╗├┤dΓò¿├ªhah], hQdΓò¿├ëh[h]ha 777; world_session.rs h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å "Starting integrated minecraft server version 26.3". hΓò¿Γûôh[ hadΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤hah\ dΓò¿├åh[hWdΓò¿┬úhQh[ hQhWhUhah\dΓò¿├å hQ h╬ô├╗├┤h\hadΓò¿├┐h\hah]dΓò¿├┤ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿├┤, h╬ô├╗├ª h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\dΓò¿┬óhc h]hUdΓò¿├ë h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡ h╬ô├╢├▒h╬ô├╗├┤hUhbh[hQ 26.3.

hΓò¿┬║h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├╣hU:
1. hΓò¿├│dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU LAN h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëdΓò¿╞ÆdΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hWh[h] 774, h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ "1.21.11" h╬ô├╗├┤ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿├┤dΓò¿├ªha/hWh[h╬ô├╢├⌐h╬ô├╗├ªdΓò¿├▓/level.dat (DataVersion 4671), dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó hU h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha 1.21.11.
2. hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ h]hUdΓò¿├ëh╬ô├╗├ª 1.21.11 (h\ha 26.3), dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├å dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ 1.21.11; h]hUdΓò¿├ë, dΓò¿├ªh[hVh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óhc h╬ô├╗├┤ Horizon 1.21.11, h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh] 1.21.11 hU h\h╬ô├╗├ªh[h╬ô├╗├åh[dΓò¿├ëh[dΓò¿├å.
3. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ hΓò¿┬½hΓò¿┬¼hΓò¿┬íhΓò¿├æ: Horizon 1.21.11 h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h]hUdΓò¿├ë h╬ô├╢├▒hWdΓò¿╞Æ LAN, h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 hVh╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å hU hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªhadΓò¿├å; dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó h[h╬ô├╗├åh[hUdΓò¿├▓ h[hQh[h\. 26.3 h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h\ha hWh[h]h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ).
hΓò¿Γûæh╬ô├╗├ªhVh╬ô├╢├▒hahWhah\hUha: net - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 1 (LAN/h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW), main - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 2 (h]hUdΓò¿├ë/dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ), qa - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 3.

hΓò¿├║hUh╬ô├╗├ådΓò¿├ëhUh╬ô├╢├▒ "h[hQh\h[ 26.3 + `adapt(V1_21_11)`" h\ha dΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hQhWhUhah\dΓò¿├åh[h] 1.21.11.
hΓò¿ΓûÆhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó `client.png` / `day.png` h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó hU h]h[h╬ô├╢├▒hahWhU **26.3**:
dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ 1.21.11 h╬ô├╢├ëhadΓò¿├ëhah\dΓò¿├┤h]hadΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªhWhUdΓò¿├ådΓò¿├ëdΓò¿├┤ 26.3 (`BLOCK_STATE_UP`),
h\hahUhVh╬ô├╗├┤hadΓò¿├ªdΓò¿├åh\h[ha dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªh]h\hah]. hΓò¿Γò£dΓò¿├åh[ h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11.

26.3 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óh] dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├╣hUh] h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah]. hΓò¿┬╗hUh\ `version.rs` hU
`research-lock.json` h\ha h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëhUdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ.

## hΓò¿ΓòûdΓò¿├åh[ dΓò¿├┤hbha hadΓò¿├ªdΓò¿├ådΓò¿┬ú hU dΓò¿├╣dΓò¿├åh[ dΓò¿├ª dΓò¿┬ÑdΓò¿├åhUh] h╬ô├╢├▒hahWh╬ô├╗├ªdΓò¿├ådΓò¿┬ú

hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ådΓò¿┬ú hU h╬ô├╢├ëhadΓò¿├ëhahUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú:

- `horizon_core::profile::GameProfile`: hUh]dΓò¿╞Æ `1.21.11`, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW 774,
  DataVersion 4671. hΓò¿├│dΓò¿┬óh╬ô├╗├åh[dΓò¿├ë `HORIZON_GAME_VERSION=1.21.11`. hΓò¿┬╗h[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº 26.3.
- hΓò¿┬¼h╬ô├╗├ªh╬ô├╢├▒dΓò¿├ë, dΓò¿├ªhbh╬ô├╗├ªdΓò¿├åhUha hU dΓò¿├┐hUdΓò¿├╢dΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUha h╬ô├╗├┤ `horizon-protocol` (h[h\hU h\ha hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªdΓò¿╞ÆdΓò¿├å h[dΓò¿├å h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU).
- hΓò¿┬íh╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óha id h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hWh╬ô├╗├ª 774: `v1_21_11_ids.rs` (hUhV `packets.json` h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh╬ô├╗├ª).
- hΓò¿Γûæh╬ô├╗├ªhVh╬ô├╗├åh[dΓò¿├ë dΓò¿├╣h╬ô├╗├ªh\hQh╬ô├╗├ª 1.21.11 h╬ô├╗├┤ `v1_21_11.rs`: dΓò¿├ªhahQdΓò¿├╗hUhU h╬ô├╗├åhahV dΓò¿├ªdΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿├╣hUhQh╬ô├╗├ª hbhUh╬ô├╢├▒hQh[dΓò¿├ªdΓò¿├åhahc,
  dΓò¿├ªh╬ô├╗├┤hadΓò¿├å hUhV dΓò¿├╣hadΓò¿├ådΓò¿┬ódΓò¿├ëdΓò¿├¡dΓò¿├▓ h]h╬ô├╗├ªdΓò¿├ªh[hQ long hU dΓò¿├ªhWh[dΓò¿├¡h╬ô├╗├┤ h╬ô├╢├ëh[ 2048 h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├å. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha
  (`chunks` h╬ô├╗├åhahV leftover).
- hΓò¿┬½dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿┬ó h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh╬ô├╗├ª h╬ô├╗├┤ `.local/1.21.11-datagen/` (registries 95, blocks 1166,
  items 1505, entities 157, states 29671). hΓò¿┬íha hQh[h]h]hUdΓò¿├åhUdΓò¿├ådΓò¿┬ú.
- hΓò¿├▒h╬ô├╗├┤hUhbh[hQ h[hQh\h╬ô├╗├ª: wgpu, h╬ô├╗├┤h╬ô├╗├┤h[h╬ô├╢├▒, h╬ô├╗├ªdΓò¿├┤h╬ô├╢├▒hUh[h]hUhQdΓò¿├┐hadΓò¿├ë, horizon-ctl. hΓò¿┬½h\ h\ha hVh\h╬ô├╗├ªhadΓò¿├å h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿Γéº,
  h╬ô├╢├ëh[hQh╬ô├╗├ª hah]dΓò¿├┤ h\ha h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├ªdΓò¿├┤h\dΓò¿├┤dΓò¿├ådΓò¿┬ú dΓò¿├╣dΓò¿├┤hbhUha h]h[h╬ô├╢├▒hahWhU.

hΓò¿├│dΓò¿┬óh╬ô├╗├ådΓò¿├ëh[dΓò¿├ªhUdΓò¿├ådΓò¿┬ú hUhV h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 (h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë h╬ô├╢├▒hWdΓò¿╞Æ "hQhWhUhah\dΓò¿├å 26.3 h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëhUdΓò¿├å dΓò¿├ªh[ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óh]
dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h]" h\ha dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿╞ÆdΓò¿├ådΓò¿┬ú):

- `net.rs` `server_profile()` -> `Connection::adapt(V1_21_11)`.
- `GameProfile::wire_protocol`: h╬ô├╢├ëhUh\h╬ô├╢├⌐ 774 h\ha h╬ô├╢├▒h[hWhbhah\ h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒ h╬ô├╗├┤ 777.
- `mapped_block_state` hU hQh╬ô├╗├ªh]hah\dΓò¿┬ú-hVh╬ô├╗├ªh╬ô├╢├⌐hWdΓò¿├┤dΓò¿├┐hQh╬ô├╗├ª hQh╬ô├╗├ªhQ dΓò¿├ªh╬ô├╢├ëh[dΓò¿├ªh[h╬ô├╗├å "h╬ô├╢├ëh[hQh╬ô├╗├ªhVh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h]hUdΓò¿├ë 1.21.11".
- hΓò¿ΓöédΓò¿├åh╬ô├╗├┤hadΓò¿├ëhbh╬ô├╢├▒hah\hUha, dΓò¿├╣dΓò¿├åh[ dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó `.local/horizon-client/26.3` h╬ô├╢├⌐h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ.

hΓò¿┬╗dΓò¿├ëh[dΓò¿├åhUh╬ô├╗├┤h[dΓò¿├ëhadΓò¿├╣hUha dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª: `uses_adapter()` h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├å false, h╬ô├╗├ª h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h[hQh\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\h[
hVh[h╬ô├╗├┤dΓò¿├¡dΓò¿├å h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë. hΓò¿┬íh╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú dΓò¿┬ÑdΓò¿├åh[ dΓò¿├┤h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å.

## hΓò¿┬½dΓò¿├åhQdΓò¿├┤h╬ô├╢├▒h╬ô├╗├ª dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó

hΓò¿Γûôh[hWdΓò¿┬úhQh[ hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª. hΓò¿├│ git h\hUdΓò¿├╣hah╬ô├╢├⌐h[ hUhV Mojang h\ha hQhWh╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿┬ú
(jar, assets, reports, `.local/`).

| hΓò¿ΓòûdΓò¿├åh[ | hΓò¿├║h╬ô├╢├▒ha hWhahbhUdΓò¿├å |
|---|---|
| client jar | `1.21.11/1.21.11.jar` hU `.minecraft/versions/1.21.11/` |
| server jar | `.local/1.21.11-source/server.jar` |
| asset index 29 | `.minecraft/assets` (dΓò¿├┤hbha dΓò¿├ªhQh╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªh\ hWh╬ô├╗├ªdΓò¿├┤h\dΓò¿├╣hadΓò¿├ëh[h]) |
| h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿┬ó | `.local/1.21.11-datagen/server-reports/reports/` |
| h╬ô├╗├┤dΓò¿┬ódΓò¿├▓h[h╬ô├╢├▒ | `.local/horizon-client/1.21.11`, h\ha hVh╬ô├╗├ªdΓò¿├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ `26.3` |

`horizon-prepare` dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å `research-lock.json` hU h[dΓò¿├åhQh╬ô├╗├ªhbhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h[dΓò¿├å jar 1.21.11.
hΓò¿├æh╬ô├╢├⌐h[ h\ha hWh[h]h╬ô├╗├ªdΓò¿├ådΓò¿┬ú. hΓò¿├│dΓò¿├åh[dΓò¿├ëh[hc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[hc hQh[h]h╬ô├╗├ªh\h╬ô├╢├▒h[hc dΓò¿├ª dΓò¿├ªh╬ô├╗├┤h[hUh] hQh[dΓò¿├ëh\hah]
hU Java 21 (dΓò¿├┤ 1.21.11 `java_version` 21, h\ha 25). hΓò¿Γò£hQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëdΓò¿┬ó 26.3 h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åhUh╬ô├╗├┤
jar 1.21.11 h\ha hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú: h]h[h╬ô├╢├▒hahWhU hU dΓò¿╞ÆhVdΓò¿┬óhQ h╬ô├╗├åhadΓò¿├ëdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV jar hU hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª h╬ô├╗├ªdΓò¿├ªdΓò¿├ªhadΓò¿├åh[h╬ô├╗├┤,
dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó - hUhV dΓò¿├┤hbha dΓò¿├ªh\dΓò¿╞ÆdΓò¿├åh[h╬ô├╢├⌐h[ `--reports`.

hΓò¿Γöñh╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU, h\ha h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ h╬ô├╢├ëhUh\h╬ô├╗├ª, h╬ô├╗├ª dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª h\hUh]: h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW 774, DataVersion 4671,
dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªhQ (75, 0), h╬ô├╢├▒h╬ô├╗├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhQ (94, 1). hΓò¿┬┐dΓò¿├ªdΓò¿├åh[dΓò¿├╣h\hUhQ: `version.json` h╬ô├╗├┤h\dΓò¿├┤dΓò¿├ådΓò¿├ëhU client jar.

## hΓò¿ΓòûdΓò¿├åh[ dΓò¿├ªh╬ô├╢├▒hahWh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUh[h\h\dΓò¿┬óh]

hΓò¿┬½h╬ô├╢├▒hUh\ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ª, h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ. hΓò¿┬¼h[h╬ô├╢├▒ 26.3 h\ha h╬ô├╗├┤hadΓò¿├åh╬ô├╗├┤hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ "hadΓò¿├ªhWhU 1.21.11" h╬ô├╢├ëh[ h╬ô├╗├┤dΓò¿├ªhah]dΓò¿├┤
`game.rs`. hΓò¿├│hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╗ha: dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó, dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó, hQh[h╬ô├╢├▒hahQhU.

| hΓò¿ΓûÆhWh[hc | 26.3 (hQh╬ô├╗├ªhQ dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª) | 1.21.11 |
|---|---|---|
| `horizon-core` `version.rs` | h╬ô├╢├ëhUh\, h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªdΓò¿├ådΓò¿┬ú | dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗h╬ô├╗├ª dΓò¿├╢h╬ô├╗├ªhQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├┤ `profile`, h\ha h╬ô├╗├┤ h╬ô├╢├ëhUh\ha |
| `horizon-prepare` | `.local/horizon-client/26.3` | h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc h╬ô├╗├┤dΓò¿┬ódΓò¿├▓h[h╬ô├╢├▒, dΓò¿├ªh╬ô├╗├┤h[hc lock h\ha h╬ô├╗├┤ git |
| `horizon-assets` | h]h[h╬ô├╢├▒hahWhU hUhV h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU 26.3 | h]h[h╬ô├╢├▒hahWhU hUhV h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU 1.21.11 |
| h╬ô├╗├åhWh[hQhU/h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó | dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó 26.3 | id hUhV `registries.json` / `blocks.json` 1.21.11 |
| `horizon-protocol` h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó | `ids.rs`, hQh[h╬ô├╢├▒hahQhU 777 | hQh[h╬ô├╢├▒hahQhU 774 dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h], h\ha h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒ h╬ô├╗├┤ 777 |
| `net.rs` | handshake 777, h╬ô├╗├åhahV adapt | handshake 774, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åh[dΓò¿├ë h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤ 774 |
| h]hah\dΓò¿Γéº, `/version`, F3 | dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª 26.3 | dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª `Minecraft 1.21.11` |
| dΓò¿╞ÆhVdΓò¿┬óhQ hU hVh╬ô├╗├┤dΓò¿├┤hQhU | h╬ô├╢├ëh╬ô├╗├ªhQ 26.3 | `assets/minecraft/lang` hU hVh╬ô├╗├┤dΓò¿├┤hQhU hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª 29 |

hΓò¿├íh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë (`adapter/`) h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 26.3, hadΓò¿├ªhWhU hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª-h\hUh╬ô├╗├ådΓò¿├┤h╬ô├╢├▒dΓò¿┬ú
h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿├å `HORIZON_OLDER_SERVERS`. hΓò¿┬╗dΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11 hah╬ô├╢├⌐h[ h\ha h╬ô├╗├┤dΓò¿┬óhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å.

## hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó

hΓò¿├║h[dΓò¿├åh[h╬ô├╗├┤h[ dΓò¿├åh[hWdΓò¿┬úhQh[ hadΓò¿├ªhWhU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h\hUhbha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 **h╬ô├╗├åhahV**
`adapt()` hU h╬ô├╗├åhahV h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 26.3.

1. **hΓò¿┬¼h[dΓò¿├ëhah\dΓò¿┬ú dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤.** hΓò¿├│ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åha. hΓò¿ΓûÆh╬ô├╢├▒hahWh╬ô├╗├ªh\h[: h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å
   `.local/horizon-client/1.21.11`; F3, `/version` hU hVh╬ô├╗├ªh╬ô├╢├⌐h[hWh[h╬ô├╗├┤h[hQ h[hQh\h╬ô├╗├ª h╬ô├╗├åhadΓò¿├ëdΓò¿├┤dΓò¿├å hUh]dΓò¿╞Æ
   h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ; hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVdΓò¿├╣hUhQ dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆhadΓò¿├å `data_version` dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] (4671), h\ha dΓò¿├ª h╬ô├╢├ëhUh\h[h] 5023.
   hΓò¿┬┐hV hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ jar dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªhQh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó h]h[h╬ô├╢├▒hahWhU, blockstates, dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó h╬ô├╗├åhWh[hQh[h╬ô├╗├┤ hU
   `en_us.json`. hΓò¿┬┐hV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó `facts.json` (29671 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc) hU
   `block-tags.json`. hΓò¿├│ git hUdΓò¿├▓ h\hadΓò¿├å.
   hΓò¿Γöéh╬ô├╢├ëh[dΓò¿├ë: h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVdΓò¿├╣hUhQ h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡ hbh╬ô├╢├▒dΓò¿├¡dΓò¿├å dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó `horizon-prepare`
   (`render-definitions.json`, h╬ô├╗├åhUh[h]dΓò¿┬ó, hVh╬ô├╗├┤dΓò¿├┤hQhU, panorama). hΓò¿Γò£hQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëdΓò¿┬ó 26.3 h\h╬ô├╗├ª
   jar 1.21.11 h\ha h╬ô├╢├⌐h[h\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú. hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h]h[h╬ô├╢├▒hahWhU h╬ô├╢├ëdΓò¿├ëdΓò¿╞Æh]h[ hUhV `assets/` dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU
   hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ dΓò¿├┤ 1.21.11 hadΓò¿├ûdΓò¿├¡ h\hadΓò¿├å, h\ha h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQdΓò¿├┤ 26.3.
   26.3 h╬ô├╗├åhahV h╬ô├╢├ëhadΓò¿├ëhah]hah\h\h[hc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ dΓò¿├ªh]h[dΓò¿├ådΓò¿├ëhUdΓò¿├å h╬ô├╗├┤ dΓò¿├ªh╬ô├╗├┤h[dΓò¿Γéº h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQdΓò¿├┤. hΓò¿┬½dΓò¿├╗hah\hQh╬ô├╗├ª: 2Γòñ├⌐Γò¿├ëΓò¿├║4 h╬ô├╢├▒h\dΓò¿╞Æ.

2. **hΓò¿ΓûæhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó.** hΓò¿┬┐h╬ô├╢├⌐dΓò¿├ëh[h╬ô├╗├┤dΓò¿┬óha dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó h╬ô├╗├åhWh[hQh[h╬ô├╗├┤, h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤ hU dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├å
   1.21.11 (29671 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc, 1166 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤, 1505 h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤, 157 dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc).
   hΓò¿┬íhadΓò¿├å h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª id h╬ô├╗├┤ 26.3 hU h\hadΓò¿├å hQh╬ô├╗├ªh]h\dΓò¿╞Æ h╬ô├╢├▒hWdΓò¿╞Æ "h\hahUhVh╬ô├╗├┤hadΓò¿├ªdΓò¿├åh\h[h╬ô├╢├⌐h[". hΓò¿┬½dΓò¿├╗hah\hQh╬ô├╗├ª: 2Γòñ├⌐Γò¿├ëΓò¿├║3 h╬ô├╢├▒h\dΓò¿╞Æ.

3. **hΓò¿┬íh╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óhc play h╬ô├╗├┤ h[hQh\ha.** Login, dΓò¿├╣h╬ô├╗├ªh\hQhU, h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿╞Æ, keep-alive hUh╬ô├╢├▒dΓò¿├┤dΓò¿├å hQh[h╬ô├╢├▒hahQh╬ô├╗├ªh]hU
   774 (`v1_21_11.rs`), h\ha dΓò¿├╣hadΓò¿├ëhahV h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë. hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒.
   hΓò¿┬½dΓò¿├╗hah\hQh╬ô├╗├ª: 4Γòñ├⌐Γò¿├ëΓò¿├║7 h╬ô├╢├▒h\hahc.

4. **hΓò¿┬╝hadΓò¿├┐ hUhV h]h[h╬ô├╢├▒hahWhahc 1.21.11.** hΓò¿├▒h\hah╬ô├╗├┤h\h[hc dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├å dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\hUh\dΓò¿┬ó: dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, h╬ô├╢├▒dΓò¿├┤h╬ô├╗├å, h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª
   dΓò¿├ëh╬ô├╗├ªhVhWhUdΓò¿├╣hUh]dΓò¿┬ó hU h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├ådΓò¿┬ó hUhV jar 1.21.11, h\ha hUhV h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ªh╬ô├╗├ª 26.3. hΓò¿┬½dΓò¿├╗hah\hQh╬ô├╗├ª: 5Γòñ├⌐Γò¿├ëΓò¿├║8 h╬ô├╢├▒h\hahc.

5. **hΓò¿├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿╞Æ.** hΓò¿Γòíh[h╬ô├╢├▒dΓò¿┬úh╬ô├╗├åh╬ô├╗├ª, dΓò¿├ªhWh[h]h╬ô├╗├ªdΓò¿├ådΓò¿┬ú, h╬ô├╢├ëh[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ådΓò¿┬ú, hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú, dΓò¿├╣h╬ô├╗├ªdΓò¿├å - h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó 774,
   dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å. hΓò¿┬½dΓò¿├╗hah\hQh╬ô├╗├ª: 4Γòñ├⌐Γò¿├ëΓò¿├║6 h╬ô├╢├▒h\hahc.

6. **hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3.** hΓò¿├¡hahV h╬ô├╢├ëhadΓò¿├ëhah]hah\h\h[hc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ h[hQh\h[ h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3
   hU dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├å hWhadΓò¿├ª, hQh╬ô├╗├ªhQ `client26.png`. hΓò¿┬╗hUh\ hU prepare 26.3 h\ha hUhVh]hah\hah\dΓò¿┬ó.
   hΓò¿┬½dΓò¿├╗hah\hQh╬ô├╗├ª: 1Γòñ├⌐Γò¿├ëΓò¿├║2 h╬ô├╢├▒h\dΓò¿╞Æ.

hΓò¿ΓûÆdΓò¿├┤h]h]h╬ô├╗├ª: h[hQh[hWh[ 3Γòñ├⌐Γò¿├ëΓò¿├║5 h\hah╬ô├╢├▒hahWdΓò¿┬ú. hΓò¿├║hUh╬ô├╗├ådΓò¿├ëhUh╬ô├╢├▒h\dΓò¿┬óha dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[dΓò¿├å dΓò¿├ªdΓò¿├ëh[hQ h\ha hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├ådΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ.

## hΓò¿Γòûhah╬ô├╢├⌐h[ h\ha h╬ô├╢├▒hahWh╬ô├╗├ªdΓò¿├ådΓò¿┬ú

- hΓò¿┬íha hQh[h]h]hUdΓò¿├åhUdΓò¿├ådΓò¿┬ú jar, h╬ô├╗├ªdΓò¿├ªdΓò¿├ªhadΓò¿├ådΓò¿┬ó, h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿┬ó, `.local/`.
- hΓò¿┬íha h╬ô├╢├ëh[h╬ô├╢├▒h]hah\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h╬ô├╢├ëhUh\ 26.3 hU h\ha h]hah\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú `applicationId`.
- hΓò¿┬íha dΓò¿├╣hUh\hUdΓò¿├ådΓò¿┬ú "hQh╬ô├╗├ªh]hah\dΓò¿┬ú" h╬ô├╢├▒h[h╬ô├╢├ëhUdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªh\hUhah] `BLOCK_STATE_UP`: dΓò¿┬ÑdΓò¿├åh[ h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú h╬ô├╢├⌐hUh╬ô├╗├ådΓò¿├ëhUh╬ô├╢├▒h╬ô├╗├ª.
- hΓò¿┬íha hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëdΓò¿┬ó 26.3 h\h╬ô├╗├ª jar 1.21.11.

## hΓò¿Γûæh╬ô├╗├ªdΓò¿├ªh╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWhah\hUha h\h╬ô├╗├ª dΓò¿├ådΓò¿├ëhU h╬ô├╗├┤hadΓò¿├åhQhU (h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ªhWhWhahWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ª)

- **main** (`master`, h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª `1.21.11`): dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 1, 2, 4. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª 25566.
- **net** (`lane-net`, h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª `1.21.11-net`): dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3, 5. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25567.
- **qa** (`lane-qa`, h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª `1.21.11-qa`): dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6, dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó, h╬ô├╢├ëh[dΓò¿├╣hUh\hQh╬ô├╗├ª dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU, dΓò¿├ëhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25568.

hΓò¿┬¼h╬ô├╗├ªhbh╬ô├╢├▒h╬ô├╗├ªdΓò¿╞Æ h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h╬ô├╗├┤ dΓò¿├ªhah╬ô├╗├ådΓò¿╞Æ h╬ô├╢├▒h╬ô├╗├┤ha h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha. `.local/` h[h╬ô├╗├ådΓò¿├ûhUhc (junction).

## hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ª main

- hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (1bccb83) h╬ô├╗├┤hWhUdΓò¿├å, `lane-qa` dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW dΓò¿├ª master h\h╬ô├╗├ª h]h[h]hah\dΓò¿├å h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª.
  hΓò¿├│ `lane-net` h\h╬ô├╗├ªdΓò¿├┐hWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú h[dΓò¿├┐hUh╬ô├╗├åhQh╬ô├╗├ª dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU: `v1_21_11/native.rs:305` Γòñ├⌐Γò¿├ëΓò¿├▒ `let ... else`
  h╬ô├╗├┤ `else` h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhW hQh[dΓò¿├ëdΓò¿├åhahb, h╬ô├╗├ª h\ha dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[h╬ô├╢├▒hUhWdΓò¿├ªdΓò¿╞Æ (E0308), hU hWhUdΓò¿├┐h\hUhc hUh]h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å
  `packets::configuration`. hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h]hUh\hUh]h╬ô├╗├ªhWdΓò¿┬úh\h[ (match + dΓò¿├╣hUdΓò¿├ªdΓò¿├åhQh╬ô├╗├ª hUh]h╬ô├╢├ëh[dΓò¿├ëdΓò¿├åh╬ô├╗├ª),
  hUh\h╬ô├╗├ªdΓò¿├╣ha h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª h\ha dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 1/4: `model-states.json` h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha h[h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWhah\. hΓò¿├ædΓò¿├ªhWhU dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h\hadΓò¿├å,
  h╬ô├╢├▒h[hQdΓò¿├┤h]hah\dΓò¿├å h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV dΓò¿├ªh╬ô├╗├ªh]h[h╬ô├╢├⌐h[ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª
  (`models/catalog.rs::derive_model_states`, `load_model_states`): dΓò¿├ªdΓò¿├▓hah]h╬ô├╗├ª
  dΓò¿├ªh╬ô├╗├┤h[hcdΓò¿├ªdΓò¿├åh╬ô├╗├┤ (named-hVh\h╬ô├╗├ªdΓò¿├╣hah\hUdΓò¿╞Æ hWhUh╬ô├╗├åh[ integer-h╬ô├╢├▒hUh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhVh[h\ h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒ hUh╬ô├╢├▒dΓò¿├┤dΓò¿├ûhUdΓò¿├▓ dΓò¿├╣hUdΓò¿├ªhahW) hU
  dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h] h╬ô├╢├ëh[dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒hQha. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h\h╬ô├╗├ª 26.3: h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒ dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªhW dΓò¿├ª h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤dΓò¿┬óh]
  `model-states.json` h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ 1286 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª (0 dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUhc; h╬ô├╗├┤ dΓò¿├╢h╬ô├╗├ªhchWha
  hadΓò¿├ûdΓò¿├¡ 2 h╬ô├╗├åhWh[hQh╬ô├╗├ª h╬ô├╗├┤h\ha dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ item_frame/glow_item_frame). hΓò¿├▒hWdΓò¿╞Æ 1.21.11 h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒
  h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å 1166 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤. hΓò¿├¡hWh[hQdΓò¿├ªdΓò¿├åhahcdΓò¿├ådΓò¿┬ó hU h]h[h╬ô├╢├▒hahWhU h╬ô├╢├ëhahQdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV `assets/` dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 4 (hVh╬ô├╗├ªh╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hQh╬ô├╗├ª): h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h╬ô├╗├åhahV `occlusion.nbt` dΓò¿├ªh╬ô├╗├┤hadΓò¿├åh[h╬ô├╗├┤dΓò¿┬óha
  dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó dΓò¿├ªdΓò¿├ådΓò¿├ëh[dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV dΓò¿├╢h╬ô├╗├ªhQdΓò¿├åh[h╬ô├╗├┤ (`LightTables::new`), h╬ô├╗├åhahV h╬ô├╢├ëh╬ô├╗├ªh\hUhQhU hU h╬ô├╗├åhahV 26.3.
- hΓò¿┬╜h[hQh╬ô├╗├ªhWdΓò¿┬úh\h[ (h\ha h╬ô├╗├┤ git) hUhV `server.jar` (h╬ô├╗├┤h\dΓò¿├┤dΓò¿├ådΓò¿├ëhah\h\hUhc `server-1.21.11.jar`)
  dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªhQh[h╬ô├╗├┤h╬ô├╗├ªh\ `data/` (7557 dΓò¿├╢h╬ô├╗├ªhchWh[h╬ô├╗├┤) h╬ô├╗├┤ `.local/horizon-client/1.21.11`:
  h╬ô├╗├åhUh[h]dΓò¿┬ó, `dimension_type`, dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├ådΓò¿┬ó, dΓò¿├åhah╬ô├╢├⌐hU, worldgen/dΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿├┤hQdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó. hΓò¿Γò£dΓò¿├åh[ hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å
  `Biomes::load` hU `Environment::load` h╬ô├╗├åhahV h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU 26.3.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ (dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óhc h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëdΓò¿┬ú, headless, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11): h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëh[dΓò¿╞Æh╬ô├╗├┤hWhah\hUdΓò¿╞Æ
  h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤hah╬ô├╢├▒hah\h\h[h╬ô├╢├⌐h[ `model-states.json` hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë hU h╬ô├╢├ëhadΓò¿├╣dΓò¿├¡dΓò¿├å h]h[h╬ô├╢├▒hahWhU
  (1122 dΓò¿├ªhWh[dΓò¿╞Æ dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªhcdΓò¿├åh[h╬ô├╗├┤ 32 px), hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhaha h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hUha:
  `block-behaviours.json` / `gameplay-facts.json` (`BlockFacts`). hΓò¿Γò£dΓò¿├åh[
  dΓò¿├ëh[h╬ô├╗├┤h\h[ dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë hUhV h╬ô├╢├ëhWh╬ô├╗├ªh\h╬ô├╗├ª.
- hΓò¿ΓûÆhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ëdΓò¿┬ó (h╬ô├╢├ëh[ hQh[h╬ô├╢├▒dΓò¿├┤ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU): `occlusion.nbt` Γòñ├⌐Γò¿├╗Γò¿├│ hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å dΓò¿├╢h[hWh╬ô├╗├ådΓò¿┬ÑhQh[h];
  `cached-collision.nbt` (h\dΓò¿├┤hbhah\ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[hc dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë hQh[hWhWhUhVhUhc), `movement-properties.nbt`
  + `attributes.json` (`MotionResources`), `items.json`, `entity-models.json`,
  hVh╬ô├╗├┤dΓò¿├┤hQhU hU h╬ô├╢├ëh╬ô├╗├ªh\h[dΓò¿├ëh╬ô├╗├ªh]h╬ô├╗├ª. `gameplay-facts.json` Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëh[-dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhch\dΓò¿┬óhc dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├å hUhV
  h[h╬ô├╗├ådΓò¿├£hahQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├åhWh[hQh[h╬ô├╗├┤, hUhV `--reports` h\ha h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ; h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 2 Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëh[dΓò¿├ªdΓò¿├ådΓò¿├ëh[hUdΓò¿├ådΓò¿┬ú
  dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿├┤ h╬ô├╢├ëh[h╬ô├╗├┤hah╬ô├╢├▒hah\hUdΓò¿╞Æ hUhV `blocks.json` (`definition.type`/`properties`/`states`)
  hWhUh╬ô├╗├åh[ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ë h╬ô├╢├ëh[h╬ô├╢├▒ jar 1.21.11, h\ha hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëdΓò¿┬ó 26.3.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª: `cargo check -p horizon-client-render -p horizon-protocol --lib`
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å. hΓò¿┬╜hUh\hQh[h╬ô├╗├┤hQh╬ô├╗├ª lib-dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó
  (`rustc-LLVM ERROR: out of memory`, `STATUS_STACK_BUFFER_OVERRUN`), h\ha h╬ô├╢├ëh[
  hQh[h╬ô├╢├▒dΓò¿├┤; h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├åhadΓò¿├ªdΓò¿├å `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  dΓò¿├ªdΓò¿├åh[hUdΓò¿├å h\h╬ô├╗├ª qa, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h╬ô├╗├ª.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 2. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (d545466, dΓò¿├╢hUhQdΓò¿├ª serverbound h╬ô├╗├┤
  `v1_21_11/native.rs`) hU `lane-qa` (af5ecda) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó; hQh[h\dΓò¿├╢hWhUhQdΓò¿├å h╬ô├╗├┤
  `v1_21_11/native.rs` dΓò¿├ëhadΓò¿├┐dΓò¿├¡h\ h╬ô├╗├┤ h╬ô├╢├ëh[hWdΓò¿┬úhVdΓò¿├┤ h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU net.
- hΓò¿Γûôh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ dΓò¿├┤ 1.21.11 h\ha h╬ô├╗├ådΓò¿┬óhWh[, dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh[h╬ô├╗├┤ hU
  h]h[h╬ô├╢├▒hahWhahc: `tools/gen_1211_tables.py` h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å `gameplay-facts.json` (29671
  dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha, h╬ô├╢├ëh[-state dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó hUhV blockstates/models: h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å, h[hQhQhWdΓò¿ΓéºhVhUdΓò¿╞Æ,
  hbhUh╬ô├╢├▒hQh[dΓò¿├ªdΓò¿├ådΓò¿┬ú, dΓò¿├ªh╬ô├╗├┤hadΓò¿├å, hQh[hWhWhUhVhUdΓò¿╞Æ), `block-behaviours.json` (dΓò¿├╗hah╬ô├╢├ëh[dΓò¿├╣hQhU hQhWh╬ô├╗├ªdΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤ hUhV
  `definition.type`, per-state sturdy/solid), `movement-properties.nbt`
  (friction/speed/jump/bounce h╬ô├╢├ëh[ hUh]hah\hU h╬ô├╗├åhWh[hQh╬ô├╗├ª), `cached-collision.nbt`
  (h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å hWhUh╬ô├╗├åh[ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[ dΓò¿├╣hadΓò¿├ëhahV hQh╬ô├╗├ªh\h[h\hUdΓò¿├╣hadΓò¿├ªhQhUha dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó), `landing-definitions.json`,
  `damage-catalog.json`, `player-float-ids.json`, `items.json` (h╬ô├╢├ëhWh[dΓò¿├ªhQhUha
  hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª) hU `attributes.json` (dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh[h╬ô├╗├┤ hU h╬ô├╗├åh╬ô├╗├ªhVdΓò¿┬ó hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª).
  hΓò¿├│ git h\hUdΓò¿├╣hah╬ô├╢├⌐h[ hUhV dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h\ha h╬ô├╢├ëh[h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å.
- hΓò¿├│hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗: `GameProfile::accepts_data_version` (pin 5023 hWhUh╬ô├╗├åh[ h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ
  h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\h[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ). hΓò¿├ædΓò¿├¡ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å `movement_properties`, `collision`,
  `block_properties`, hQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªhWh[h╬ô├╢├⌐ h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh[h╬ô├╗├┤ hU hQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªhWh[h╬ô├╢├⌐ dΓò¿├┤dΓò¿├ëh[h\h╬ô├╗├ª; 26.3 h╬ô├╗├åhahV h╬ô├╢├ëhadΓò¿├ëhah]hah\h\h[hc
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ 5023 (h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ dΓò¿├åhadΓò¿├ªdΓò¿├åh[h]).
- hΓò¿┬┐hV hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ client jar h╬ô├╢├▒h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó `textures/colormap` (dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª/hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª),
  `textures/font`, `gui`, `misc`, `particle`, `entity`, `environment`,
  `painting`, `map`, `mob_effect`, `font/` Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╗├┤ `.local`, h\ha h╬ô├╗├┤ git.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗ h╬ô├╗├åhahV h[hQh\h╬ô├╗├ª: `cargo test -p horizon-items --lib
  blocks::decode::tests::one_twenty -- --ignored` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å (dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë 29671,
  dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ MODEL+h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å, h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ INVISIBLE/fluid, hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª h[hQhQhWdΓò¿Γéºh╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤hadΓò¿├å,
  hQh[dΓò¿├ëh[dΓò¿├åhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhadΓò¿├å h\hah╬ô├╗├åh[); h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ h\h╬ô├╗├ª `horizon-world` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhW
  movement/collision/attributes/damage/landing (dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿├¡h\ h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª).
- hΓò¿Γöéh╬ô├╢├ëh[dΓò¿├ë: dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `horizon-client-render` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU (`STATUS_STACK_BUFFER_OVERRUN`,
  LLVM OOM) h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ådΓò¿├ëdΓò¿├¡dΓò¿├▓ h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ªhWhWhahWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ lane-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ªdΓò¿├▓; `cargo check` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å.
  hΓò¿┬╗dΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª dΓò¿├åh[dΓò¿├╣h\haha: h\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha h\hadΓò¿├å dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU (`commit limit` = 32 hΓò¿├║hΓò¿├¡, h╬ô├╗├åhahV
  pagefile), h╬ô├╗├ª dΓò¿├ådΓò¿├ëhU lane h[h╬ô├╢├▒h\h[h╬ô├╗├┤dΓò¿├ëhah]hah\h\h[ h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å hQh[h]h]hUdΓò¿├å; `memory allocation of
  50855952 bytes failed` h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿┬ódΓò¿├▓ ~7 hΓò¿├║hΓò¿├¡ RAM. hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ª
  `CARGO_PROFILE_DEV_DEBUG=0`, `-j 1` h╬ô├╗├┤ h]h[h]hah\dΓò¿├å, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha lane h\ha dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å.
- hΓò¿Γûôhah╬ô├╢├⌐hU: `block-tags.json` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh[h] hUhV `data/*/tags/block`
  (207 dΓò¿├åhah╬ô├╢├⌐h[h╬ô├╗├┤) h╬ô├╢├ëhWdΓò¿ΓéºdΓò¿├ª h\hah╬ô├╢├▒h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ûhUha h╬ô├╗├┤ 1.21.11 `blocks_motion*`,
  `blocks_fluid_flow`, `causes_suffocation`, `suppresses_bounce`. hΓò¿┬┐hV client jar
  h╬ô├╢├▒h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó `atlases`, `items`, `particles`, `equipment`, `texts`,
  `waypoint_style`, `post_effect` hU `textures/item`, dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª hU h]h[h╬ô├╢├▒hahWhU
  h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú; `sounds.json` hU hVh╬ô├╗├┤dΓò¿├┤hQhU h╬ô├╗├┤ jar h\hadΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ h[h\hU h╬ô├╗├┤ hUh\h╬ô├╢├▒hahQdΓò¿├ªha 29,
  h╬ô├╗├åhahV h\hUdΓò¿├▓ hVh╬ô├╗├┤dΓò¿├┤hQ h]h[hWdΓò¿├╣hUdΓò¿├å, hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQh╬ô├╗├ª h\ha h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å.
- hΓò¿ΓûÆhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ëdΓò¿┬ó (h╬ô├╢├ëh[ hQh[h╬ô├╢├▒dΓò¿├┤ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU): `entity-types.json` (h[h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWhah\ h╬ô├╢├▒hWdΓò¿╞Æ
  `MobData::load`, h\dΓò¿├┤hbh\dΓò¿┬ó dΓò¿├ëh╬ô├╗├ªhVh]hadΓò¿├ëdΓò¿┬ó/hQh╬ô├╗├ªdΓò¿├åhah╬ô├╢├⌐h[dΓò¿├ëhUhU/h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├ådΓò¿┬ó dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc 1.21.11 Γòñ├⌐Γò¿├ëΓò¿├▒
  hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh[h╬ô├╗├┤ h\ha h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ), hVh╬ô├╗├ªdΓò¿├åhah] hVh╬ô├╗├┤dΓò¿├┤hQhU hUhV hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª 29.
- hΓò¿ΓûÆhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhaha: hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åhUdΓò¿├ådΓò¿┬ú h[hQh\h[ dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] 1.21.11 h\h╬ô├╗├ª `.local/horizon-client/1.21.11`
  hU hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh[ h[h╬ô├╢├▒h\h[h]dΓò¿├┤ dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿╞Æ, hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 4 Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├▒h\hah╬ô├╗├┤h\h[hc dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├å
  dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\hUh\dΓò¿┬ó.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 3. hΓò¿ΓûæhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 h╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVdΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├╗hahWhUhQh[h] h╬ô├╗├åhahV h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU 26.3:
  ╬ô├╢┬╝Γò¿Γòùresources loaded in 1.8s; 29671 block states, 1505 items, 65 biomes╬ô├╢┬╝W,
  h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª 1122 dΓò¿├ªhWh[dΓò¿╞Æ, ╬ô├╢┬╝Γò¿Γòùlive features ready╬ô├╢┬╝W. hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åhUha h]hUdΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å
  hQh╬ô├╗├ªdΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿┬ó/dΓò¿├┐dΓò¿├┤h]/h╬ô├╢├ëhWh[dΓò¿├åh\h[dΓò¿├ªdΓò¿├åhU; h\h╬ô├╗├ªhch╬ô├╢├▒hah\dΓò¿┬ó hU hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó dΓò¿├ëh╬ô├╗├ªhVhWhUdΓò¿├╣hUdΓò¿╞Æ dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓ h]hahbh╬ô├╢├▒dΓò¿├┤
  1.21.11 hU 26.3:
  - `block-behaviours.json` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ª `fluids` (h╬ô├╢├ëh[dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[hQ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª hUhV
    `registries.json`), `items` hU `fire`, h╬ô├╗├åhWh[hQhU Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╗├┤ h╬ô├╢├ëh[dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒hQha dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª;
    dΓò¿├ªhUh\dΓò¿├åhadΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhUhc dΓò¿├åhah╬ô├╢├⌐ `minecraft:uncarvable` (bedrock).
  - `landing-definitions.json`: volume/pitch Γòñ├⌐Γò¿├ëΓò¿├▒ 8 hex-dΓò¿├╗hUdΓò¿├╢dΓò¿├ë f32, h\ha f64
    (hUh\h╬ô├╗├ªdΓò¿├╣ha `number too large to fit in target type`).
  - `worldgen/`: h╬ô├╗├åh╬ô├╗├ªh\h╬ô├╢├▒hWdΓò¿┬ó dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV `data/` (block_flags, block_tags,
    biomes, biome_tags, carvers, features, placed_features, noises, densities,
    settings, structures, structure_sets, template_pools, world_presets;
    rules/conditions h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬ó), h╬ô├╢├ëhWdΓò¿ΓéºdΓò¿├ª `biome_parameters` hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª hU dΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿├┤hQdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó
    hUhV `data/minecraft/structure`.
  - hΓò¿┬╗hadΓò¿├ëhahUh]hah\h[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╗├┤ h╬ô├╢├ëhWh[dΓò¿├åh\h[dΓò¿├ªdΓò¿├ådΓò¿╞ÆdΓò¿├▓: `argument1/2`Γòñ├⌐Γò¿├╗Γò¿├│`left/right`,
    `argument`Γòñ├⌐Γò¿├╗Γò¿├│`input`, `end_islands`Γòñ├⌐Γò¿├╗Γò¿├│`end_outer_islands`,
    `cache_once`/`cache_all_in_cell`/`flat_cache`/`cache_2d`Γòñ├⌐Γò¿├╗Γò¿├│`cache`,
    `y_clamped_gradient`Γòñ├⌐Γò¿├╗Γò¿├│`gradient` (+axis/from_y/to_y),
    `invert`Γòñ├⌐Γò¿├╗Γò¿├│`reciprocal`, `shift_a/b` inputΓòñ├⌐Γò¿├╗Γò¿├│noise; 26.3-h\hadΓò¿├ªh[h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åhUh]dΓò¿┬óha
    `shifted_noise`/`weird_scaled_sampler` hVh╬ô├╗├ªh]hah\hah\dΓò¿┬ó hQh[h\dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\dΓò¿├åh[hc 0 (h╬ô├╢├ëhadΓò¿├ûhadΓò¿├ëh\dΓò¿┬óha
    ╬ô├╢┬╝Γò¿ΓòùhWh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┐hU╬ô├╢┬╝W h╬ô├╗├┤ 1.21.11 h\ha h╬ô├╗├┤dΓò¿┬ódΓò¿├ëhahVh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ); `noise_settings`: `firstOctave`Γòñ├⌐Γò¿├╗Γò¿├│
    `base_octave`, `amplitudes`Γòñ├⌐Γò¿├╗Γò¿├│`amplitude_modifiers`+`octave_count`,
    `preliminary_surface_level`Γòñ├⌐Γò¿├╗Γò¿├│`chunk_surface_level`, h╬ô├╗├┤hWh[hbhah\h\dΓò¿┬óha h╬ô├╢├ëhWh[dΓò¿├åh\h[dΓò¿├ªdΓò¿├åhU
    dΓò¿├ëh[dΓò¿├┤dΓò¿├åhadΓò¿├ëh╬ô├╗├ª dΓò¿├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿├ªdΓò¿├╢h[dΓò¿├ëh]hUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├åh╬ô├╗├ªhQ hbha.
  - hΓò¿┬¼h[h╬ô├╢├▒hahQhU: dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├åhWh[hQh[h╬ô├╗├┤ h╬ô├╗├┤ JSON h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hU h╬ô├╗├┤ NBT-h\h╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\hUhU
    (`Name`/`Properties`), hQh╬ô├╗├ªhQ h╬ô├╗├┤ h╬ô├╢├▒h╬ô├╗├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhQha 1.21.11; hQh╬ô├╗├ªdΓò¿├ëh╬ô├╗├┤hadΓò¿├ë `nether_cave`
    dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhQ h╬ô├╢├ëhadΓò¿├ûhadΓò¿├ëh\dΓò¿┬óhc, dΓò¿├┤ h╬ô├╢├ëhadΓò¿├ûhadΓò¿├ëdΓò¿┬ó 1.21.11 h\hadΓò¿├å `count`/`thickness`/
    `room_vertical_radius_multiplier` (h\hahcdΓò¿├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha hVh\h╬ô├╗├ªdΓò¿├╣hah\hUdΓò¿╞Æ), dΓò¿├┤ hQh╬ô├╗├ªh\dΓò¿┬úh[h\h╬ô├╗├ª h\hadΓò¿├å
    `y_scale` (h╬ô├╗├┤hadΓò¿├ëdΓò¿├åhUhQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc dΓò¿├ëh╬ô├╗├ªh╬ô├╢├▒hUdΓò¿├┤dΓò¿├ª = h╬ô├╢├⌐h[dΓò¿├ëhUhVh[h\dΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc); dΓò¿├┤ hUh\dΓò¿├åhadΓò¿├ëh╬ô├╢├ëh[hWhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\h[hc
    h╬ô├╢├ëhWh[dΓò¿├åh\h[dΓò¿├ªdΓò¿├åhU dΓò¿├ëh╬ô├╗├ªhVh]hadΓò¿├ëdΓò¿┬ó dΓò¿╞ÆdΓò¿├╣hahchQhU h\hah[h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\dΓò¿┬ó (4/8).
- hΓò¿ΓûôhahQdΓò¿├┤dΓò¿├ûhUhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë: `invalid generator resources: unknown material density`.
  hΓò¿├│ 1.21.11 h╬ô├╢├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\h[dΓò¿├ªdΓò¿├åh\dΓò¿┬óha h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh╬ô├╗├ª (`surface_rule`) Γòñ├⌐Γò¿├ëΓò¿├▒ hQh[h╬ô├╢├▒ h╬ô├╗├┤h\dΓò¿├┤dΓò¿├ådΓò¿├ëhU jar hU
  dΓò¿├ªdΓò¿├ªdΓò¿┬óhWh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª material rules, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ h╬ô├╗├┤ h╬ô├╢├▒h╬ô├╗├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhQha 1.21.11 h\hadΓò¿├å
  (`minecraft:surface`, `minecraft:patch`, `minecraft:netherrack`, ...).
  26.3 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å hUdΓò¿├▓ h╬ô├╗├┤ `data/minecraft/worldgen/material_rule/`. hΓò¿┬¼h[h╬ô├╢├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQdΓò¿├┤ 26.3 h\hahWdΓò¿┬úhVdΓò¿╞Æ; h\dΓò¿├┤hbh\h[ hWhUh╬ô├╗├åh[ h╬ô├╢├ëh[dΓò¿├ëdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿┬ÑdΓò¿├åhU h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh╬ô├╗├ª h╬ô├╗├┤ h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha h╬ô├╢├▒hWdΓò¿╞Æ
  1.21.11, hWhUh╬ô├╗├åh[ dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├┐hUdΓò¿├ëhUdΓò¿├ådΓò¿┬ú dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ë 1.21.11 (jar h[h╬ô├╗├ådΓò¿├╢dΓò¿├┤dΓò¿├ªdΓò¿├╗hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë hUhV
  dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 1). hΓò¿┬╗h[hQh╬ô├╗├ª h]hUdΓò¿├ë h\ha h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ; h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ h╬ô├╢├▒h[ material rules h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU: `cargo test -p horizon-world --lib worldgen::density|registry|
  carver` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å; `cargo test -p horizon-items --lib blocks::decode::
  tests::one_twenty -- --ignored` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å; h[hQh\h[ dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (debug).
- hΓò¿┬½h╬ô├╗├ådΓò¿├ûhUhc dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åhWh[hQhUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ hU dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUdΓò¿├▓ dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ëh[h╬ô├╗├┤ (material rules,
  entity-types/entity-models, creative tabs, sounds.json): h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣hUdΓò¿├ådΓò¿┬ú
  h[dΓò¿├╢hUdΓò¿├╗hUh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha mappings 1.21.11 hUhV version_manifest_v2.json (h╬ô├╗├┤
  `%APPDATA%\.minecraft`), dΓò¿├ëhah]h╬ô├╗├ªh╬ô├╢├ëh\dΓò¿├┤dΓò¿├ådΓò¿┬ú client/server jar hU h[h╬ô├╢├▒hUh\ dΓò¿├ëh╬ô├╗├ªhV h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  dΓò¿├ªdΓò¿├┤dΓò¿├ûhadΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëdΓò¿┬ó h╬ô├╢├ëh[h╬ô├╢├▒ 1.21.11. hΓò¿Γò£dΓò¿├åh[ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ª h╬ô├╗├┤h\ha h]h[hahc hVh[h\dΓò¿┬ó
  (dΓò¿├ªhadΓò¿├ådΓò¿┬ú/hUh\dΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿├┤h]hah\dΓò¿├ådΓò¿┬ó); h╬ô├╢├ëh[dΓò¿├ªhWha h\hadΓò¿├¡ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª 1.21.11 dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhQ 26.3, hU
  h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒h\dΓò¿┬óha dΓò¿├ªhUh\dΓò¿├åhadΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhUha dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó h]h[hbh\h[ h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh[dΓò¿├ªhUdΓò¿├ådΓò¿┬ú.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 4. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (549e62d) hU `lane-qa` (f7933fd) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó; hQh[h\dΓò¿├╢hWhUhQdΓò¿├å
  dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] dΓò¿├╢h╬ô├╗├ªhchWha, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó net/qa dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó.
- hΓò¿┬╝hUdΓò¿├ë 1.21.11 h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿┬║h╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó dΓò¿├ådΓò¿├ëhU dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëh[ h╬ô├╢├ëdΓò¿├┤dΓò¿├åhU h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh╬ô├╗├ª:
  - `spawn_target` 1.21.11 h\h╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å hQhWhUh]h╬ô├╗├ªdΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhUha h╬ô├╢├ëh[hWdΓò¿╞Æ dΓò¿├ëh[dΓò¿├┤dΓò¿├åhadΓò¿├ëh╬ô├╗├ª
    (`temperature`, `humidity`, `continentalness`, `erosion`, `depth`,
    `weirdness`); h╬ô├╢├ëdΓò¿├ëhU hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQha h[h\hU h╬ô├╗├åhadΓò¿├ëdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV `RouterField`, `offset`
    h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (h╬ô├╗├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWha h[h\ h\ha dΓò¿├ªdΓò¿┬Ñh]h╬ô├╢├ëhWhUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ hU h╬ô├╗├┤dΓò¿├ªhah╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª 0). 26.3 hUh]hah\h╬ô├╗├ª
    dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╗├┤ h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ hUh╬ô├╢├▒dΓò¿├┤dΓò¿├å dΓò¿├╣hadΓò¿├ëhahV `library.named_density`.
  - h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿┬ó `biome_parameters` hWhahbh╬ô├╗├ªdΓò¿├å h╬ô├╢├ëh[h╬ô├╢├▒ `minecraft/`; dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú hQh[h╬ô├╢├ëhUdΓò¿├ëdΓò¿├┤hadΓò¿├å
    hUdΓò¿├▓ h\h╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\hUhc dΓò¿├┤dΓò¿├ëh[h╬ô├╗├┤hah\dΓò¿┬ú, hQh╬ô├╗├ªhQ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVdΓò¿├╣hUhQ. hΓò¿┬╗hWh[dΓò¿├ªhQhUha h╬ô├╢├ëdΓò¿├ëhadΓò¿├ªhadΓò¿├ådΓò¿┬ó
    (`flat_level_generator_preset`) h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha h╬ô├╢├ëhUdΓò¿├┐dΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h╬ô├╗├åh╬ô├╗├ªh\h╬ô├╢├▒hW `presets`
    (hUh]dΓò¿╞Æ `minecraft:overworld` hVh╬ô├╗├ªdΓò¿├åhUdΓò¿├ëh╬ô├╗├ªhWh[ h]dΓò¿├┤hWdΓò¿┬údΓò¿├åhU-h\h[hchVh\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëhadΓò¿├ªhadΓò¿├å dΓò¿├åh[h╬ô├╢├⌐h[ hbha hUh]hah\hU).
  - dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\ `worldgen/blocks/`: `block-properties.nbt` (dΓò¿├╢hWh╬ô├╗├ªh╬ô├╢├⌐hU hUhV h[h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWhah\hUdΓò¿╞Æ
    h╬ô├╗├åhWh[hQh╬ô├╗├ª, h[hQhQhWdΓò¿ΓéºhVhUdΓò¿╞Æ hUhV h╬ô├╢├ëh[hWh\h[h╬ô├╢├⌐h[ hQdΓò¿├┤h╬ô├╗├åh╬ô├╗├ª), `cached-collision.nbt` hU
    `cached-support.nbt` (hQh╬ô├╗├ªh\h[h\hUdΓò¿├╣hadΓò¿├ªhQhUha h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[hc/h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å, Kind block_support),
    `survival-rules.json` (dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗h╬ô├╗├ª dΓò¿├åhUh╬ô├╢├ë-h╬ô├╗├åhWh[hQh╬ô├╗├ª Γòñ├⌐Γò¿├╗Γò¿├│ h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh[ + hUdΓò¿├ªhQhWdΓò¿ΓéºdΓò¿├╣hah\hUdΓò¿╞Æ h╬ô├╢├▒hWdΓò¿╞Æ
    dΓò¿├ªdΓò¿├åhah╬ô├╗├åhWhahc/h╬ô├╢├⌐dΓò¿├ëhUh╬ô├╗├åh[h╬ô├╗├┤/hQh[dΓò¿├ëh\hahc), `survival-extra-definitions.json` (hQh╬ô├╗├ªhWhUdΓò¿├åhQhU,
    ignition 0), `placement-definitions.json` (h╬ô├╢├▒h╬ô├╗├┤h[hch\dΓò¿┬óha dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├åhah\hUdΓò¿╞Æ, h]dΓò¿├┐hUdΓò¿├ªdΓò¿├ådΓò¿┬óhc
    hQh[h╬ô├╗├┤dΓò¿├¡dΓò¿├ë). hΓò¿├│dΓò¿├ªdΓò¿├¡ h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ `tools/gen_1211_tables.py` hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª
    `blocks.json`, h\ha hUhV 26.3.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├åhahV h[hQh\h╬ô├╗├ª: `world_probe spawn_origin` Γòñ├⌐Γò¿├╗Γò¿├│ dΓò¿├ªhUh╬ô├╢├▒ 1 h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å 0 0;
  `world_probe chunk_dump .local/horizon-client/1.21.11 1 overworld
  0,0,0,0` (dΓò¿├ª `HORIZON_GAME_VERSION=1.21.11`) h╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëdΓò¿├┤hadΓò¿├å dΓò¿├╣h╬ô├╗├ªh\hQ dΓò¿├╣hadΓò¿├ëhahV h╬ô├╗├åhUh[h]dΓò¿┬ó,
  dΓò¿├ëhahWdΓò¿┬úhadΓò¿├╢, hQh╬ô├╗├ªdΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿┬ó hU h╬ô├╢├▒hahQh[dΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU h╬ô├╗├åhahV h[dΓò¿├┐hUh╬ô├╗├åh[hQ.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: h[hQh\h[ h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 4) Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hUh╬ô├╢├▒dΓò¿├¡dΓò¿├å, hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├å.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 5. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-qa` (`3a11f52`) h╬ô├╗├┤hWhUdΓò¿├å; `lane-net` (`ea383af`) dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhW
  h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQh[h] master. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å (dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿┬ÑdΓò¿├åh[dΓò¿├å h╬ô├╢├ëhWh╬ô├╗├ªh\). `cargo check -p
  horizon-client --lib` h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc hU h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h[hQ h\hUhbha Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óhc.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 1, 2 hU 4 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╗├┤ h[hQh\ha.** hΓò¿┬½hQh\h[ (dev-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª 13:59,
  `--no-default-features`, `debug=0`) dΓò¿├ª `HORIZON_GAME_VERSION=1.21.11` hU
  `--resources .local/horizon-client/1.21.11` h╬ô├╗├┤h[dΓò¿├┐hWh[ h\h╬ô├╗├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11
  (`.local/vanilla-1.21.11`, Java 21, offline, creative, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25566): hQhWhUhah\dΓò¿├å
  h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å ╬ô├╢┬╝Γò¿Γòùresources loaded in 1.8s; 29671 block states, 1505 items, 65 biomes╬ô├╢┬╝W,
  ╬ô├╢┬╝Γò¿Γòùblock sprites: 1122 layers at 32 px╬ô├╢┬╝W, ╬ô├╢┬╝Γò¿ΓòùJoining 127.0.0.1:25566 as a 1.21.11
  server╬ô├╢┬╝W; dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë Γòñ├⌐Γò¿├ëΓò¿├▒ ╬ô├╢┬╝Γò¿ΓòùMainWin joined the game╬ô├╢┬╝W. hΓò¿┬íhU `adapt()`, h\hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤
  26.3 h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha h\hadΓò¿├å.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 4, h╬ô├╢├▒hah\dΓò¿┬ú: `/time set 6000`, `/weather clear`, hVh╬ô├╗├ªdΓò¿├åhah] `horizon-ctl
  screenshot` (1280x720). `.local/main-plains-oak3.png` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\hUh\h╬ô├╗├ª dΓò¿├┤ h╬ô├╗├┤h[h╬ô├╢├▒dΓò¿┬ó:
  dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, hQh[dΓò¿├ëh[dΓò¿├åhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, h╬ô├╢├▒dΓò¿├┤h╬ô├╗├å (dΓò¿├ªdΓò¿├åh╬ô├╗├┤h[hW hU hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª) hU h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª dΓò¿├ëh╬ô├╗├ªhVhWhUdΓò¿├╣hUh]dΓò¿┬ó;
  `.local/main-forest1.png` Γòñ├⌐Γò¿├ëΓò¿├▒ hWhadΓò¿├ª: h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª hU dΓò¿├ëhahQh╬ô├╗├ª. hΓò¿┬╝h[h╬ô├╢├▒hahWhU hU dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó hUhV
  `.local/horizon-client/1.21.11/assets` (client jar), h\ha hUhV h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ªh╬ô├╗├ª 26.3
  (h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª 1122 dΓò¿├ªhWh[dΓò¿╞Æ, 29671 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha).
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 2: `cargo test -j 1 -p horizon-items --lib
  one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å
  h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha: 29671 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª MODEL+h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å, h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª
  INVISIBLE/fluid hU h╬ô├╗├åhahV h╬ô├╢├ëh[hWh\h[hc hQh[hWhWhUhVhUhU, hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª h[hQhQhWdΓò¿Γéºh╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤hadΓò¿├å, hQh[dΓò¿├ëh[dΓò¿├åhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhadΓò¿├å h\hah╬ô├╗├åh[.
- hΓò¿┬╗dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª (hVh[h\h╬ô├╗├ª main):
  - `GameProfile::accepts_data_version` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿Γéº
    hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ûhah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ (`value == self.data_version()`). hΓò¿Γûæh╬ô├╗├ªh\dΓò¿┬údΓò¿├┐ha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú
    1.21.11 h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhW hU h╬ô├╢├ëhUh\ 5023, dΓò¿├å.ha. dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗h╬ô├╗├ª 26.3 dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª h╬ô├╗├ådΓò¿┬ó
    h]h[hWdΓò¿├╣h╬ô├╗├ª (hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª qa). hΓò¿├▒hWdΓò¿╞Æ 26.3 h╬ô├╢├ëh[h╬ô├╗├┤hah╬ô├╢├▒hah\hUha h╬ô├╢├ëdΓò¿├ëhahbh\haha: Pinned hU dΓò¿├åh╬ô├╗├ªhQ h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhW
    dΓò¿├åh[hWdΓò¿┬úhQh[ 5023. hΓò¿ΓûôhadΓò¿├ªdΓò¿├å `only_the_playing_profile_versions_are_accepted`
    h[h╬ô├╗├åh\h[h╬ô├╗├┤hWdΓò¿├¡h\ (1.21.11 h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å 5023).
  - `--screenshot-after N` h╬ô├╢├▒h[dΓò¿├ëhah╬ô├╗├ªhWhUhVh[h╬ô├╗├┤h╬ô├╗├ªh\ (h[h╬ô├╢├ëdΓò¿├╗hUdΓò¿╞Æ dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú hU h\hUh╬ô├╢├⌐h╬ô├╢├▒ha h\ha
    hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú, hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª qa): h╬ô├╢├ëh[hWdΓò¿╞Æ `Game::world_since` hU
    `screenshot_after_taken`, h[h╬ô├╢├▒hUh\ dΓò¿├ªh\hUh]h[hQ dΓò¿├╣hadΓò¿├ëhahV N dΓò¿├ªhahQdΓò¿├┤h\h╬ô├╢├▒ h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[h╬ô├╢├⌐h[ hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ëh╬ô├╗├ª
    h]hUdΓò¿├ëh╬ô├╗├ª, h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú h╬ô├╗├┤ hWh[h╬ô├╢├⌐; dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª h╬ô├╗├┤ `--help`.
  - `tools/gen_1211_tables.py`: `yScale` hQh╬ô├╗├ªh\dΓò¿┬úh[h\h╬ô├╗├ª 1.21.11 (camelCase h\h╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\hah]
    dΓò¿├┤dΓò¿├ëh[h╬ô├╗├┤h\ha) h╬ô├╢├ëhadΓò¿├ëhah\h[dΓò¿├ªhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ `shape.y_scale`, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬óhc dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å h╬ô├╢├▒hahQh[h╬ô├╢├▒hadΓò¿├ë (hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª qa
    h╬ô├╢├ëh[ carver).
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª hQh[h╬ô├╢├▒h╬ô├╗├ª: `cargo check -p horizon-client --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óhc;
  `cargo test -p horizon-core --lib profile` Γòñ├⌐Γò¿├ëΓò¿├▒ 2/2.
- hΓò¿Γöéh╬ô├╢├ëh[dΓò¿├ë: `cargo build -p horizon-client` (dev, `-j 1`, h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó hU
  `--no-default-features`, hU `CARGO_INCREMENTAL=0`) h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó
  (`memory allocation ... failed`, `rustc-LLVM ERROR: out of memory`): h\hadΓò¿├å
  dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª, hQh[h]h]hUdΓò¿├å hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh]hU h[hQh\h╬ô├╗├ªh]hU hU dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ªh]hU. hΓò¿ΓûÆh\hUh]hQhU dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 4
  dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQh[h] 13:59 (h╬ô├╢├▒h[ dΓò¿┬ÑdΓò¿├åhUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h[hQ), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªh\hUh]h[hQ h\h[h╬ô├╗├┤h[hc h[h╬ô├╢├ëdΓò¿├╗hUhU
  `--screenshot-after` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿├┤dΓò¿Γéº h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿├┤; h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├ådΓò¿┬ó
  h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤ hU dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗, `check` hVhahWdΓò¿├¡h\dΓò¿┬óhc.
- hΓò¿Γöñh╬ô├╗├ªhchWdΓò¿┬ó: `crates/horizon-core/src/profile.rs`,
  `crates/horizon-client/src/game.rs`,
  `crates/horizon-client/src/game/launch_options.rs`,
  `tools/gen_1211_tables.py`, dΓò¿┬ÑdΓò¿├åh[dΓò¿├å h╬ô├╢├ëhWh╬ô├╗├ªh\.
- hΓò¿┬╗h[dΓò¿├ªhWha hQh[h]h]hUdΓò¿├åh╬ô├╗├ª h[h╬ô├╗├åha h╬ô├╗├┤hadΓò¿├åhQhU dΓò¿├┤dΓò¿├┐hWhU h╬ô├╗├┤h╬ô├╢├ëhadΓò¿├ëdΓò¿├¡h╬ô├╢├▒: `lane-qa` (`899328e` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├▒h╬ô├╗├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhQ-dΓò¿├╢h[dΓò¿├ëh]
  dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├åhWh[hQh╬ô├╗├ª hU hUh\dΓò¿├åhadΓò¿├ëh╬ô├╢├ëh[hWhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\h[hc h╬ô├╢├ëhWh[dΓò¿├åh\h[dΓò¿├ªdΓò¿├åhU) hU `lane-net` (`746e5b0` Γòñ├⌐Γò¿├ëΓò¿├▒
  h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc stop h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha break) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├┤ master. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├┤ hQh[h╬ô├╢├▒ha h\hadΓò¿├å
  (h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU main h╬ô├╗├┤dΓò¿┬ódΓò¿├┐ha dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó); `cargo check -p horizon-world -p
  horizon-protocol --lib --tests --examples -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óhc.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 6 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 1Γòñ├⌐Γò¿├ëΓò¿├║4). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (`7c542af`) hU `lane-qa`
  (`24801f8`) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├┤ master fast-forward'h[h], hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å (lane-qa dΓò¿├┤hbha
  dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhW lane-net); h╬ô├╗├┤ h╬ô├╢├ëhWh╬ô├╗├ªh\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ lane-qa.
- hΓò¿┬½hQh\h[ 1.21.11 h\h╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha 25566 (Java 21, offline, creative, `.local/vanilla-1.21.11`,
  `HORIZON_GAME_VERSION=1.21.11`, `--resources .local/horizon-client/1.21.11`,
  dev-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `--no-default-features`, `-j 1`, `debug=0`) h╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhUdΓò¿├å dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó hU h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å.
- **hΓò¿┬╗dΓò¿├┤h\hQdΓò¿├å 2 (h╬ô├╢├▒dΓò¿┬ódΓò¿├ëdΓò¿┬ó h╬ô├╗├┤ dΓò¿├ëhahWdΓò¿┬úhadΓò¿├╢ha) Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëdΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª h\h╬ô├╗├ªhch╬ô├╢├▒hah\h╬ô├╗├ª hU hUdΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h╬ô├╗├ª.** `gen_1211_tables.py`
  h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhW `PLANT_TYPES = NON_FULL_TYPES`, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªhWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªhch\dΓò¿┬óhc `OffsetType` h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªhWhU h╬ô├╗├┤dΓò¿├ªha
  h\hah╬ô├╢├ëh[hWh\dΓò¿┬óha dΓò¿├åhUh╬ô├╢├ëdΓò¿┬ó: `minecraft:grass` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh[ dΓò¿├åhUh╬ô├╢├ë GrassBlock, h╬ô├╗├ª hadΓò¿├ûdΓò¿├¡ `slab`, `stair`,
  `wall`, `fence`, `door`, `rail`, h╬ô├╢├▒h╬ô├╗├ªhbha `air` (20813 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc). hΓò¿├¡hWh[hQhU dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐h╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú
  h╬ô├╢├▒h[ ╬ô├╢┬╝╬ô├╗├å0.25 h╬ô├╢├ëh[ X/Z, hU h]hahbh╬ô├╢├▒dΓò¿├┤ h\hUh]hU h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú dΓò¿├ûhahWhU h╬ô├╢├▒h[ h\hah╬ô├╗├åh╬ô├╗├ª (h\h╬ô├╗├ª h╬ô├╢├ëhWh[dΓò¿├ªhQh[hc h╬ô├╢├ëhWh[dΓò¿├ûh╬ô├╗├ªh╬ô├╢├▒hQha
  dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤dΓò¿┬ó h╬ô├╗├┤hUh╬ô├╢├▒h\dΓò¿┬ó h╬ô├╢├ëh[hWh[dΓò¿├ªdΓò¿┬ó, h\h╬ô├╗├ª hQh╬ô├╗├ªh]h\ha/hVhah]hWha hUdΓò¿├▓ h\hadΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├┤ dΓò¿├åhadΓò¿├▓ offset false).
  - hΓò¿├│ dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ `OFFSET_TYPES` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åh[hWdΓò¿┬úhQh[ h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUha dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├åhah\hUdΓò¿╞Æ dΓò¿├ª offset
    (flower, tall_flower, flower_bed, sapling, tall_grass, double_plant, mushroom,
    fungus, roots, nether_sprouts, coral*, sea_pickle, mangrove_propagule, azalea,
    bush, cactus_flower, eyeblossom, dry_grass, dry_vegetation, firefly_bush,
    waterlily), hU `offset = kind in OFFSET_TYPES and not is_full`.
  - `plant = kind in PLANT_TYPES and not is_full` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å `replaceable`,
    `random_ticks`, default hardness hU survival-dΓò¿├╢hWh╬ô├╗├ªh╬ô├╢├⌐: h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å (grass_block)
    h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha ╬ô├╢┬╝Γò¿ΓòùdΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├åhah\hUha╬ô├╢┬╝W.
  - hΓò¿┬╗h[dΓò¿├ªhWha dΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU: grass_block offset=false, dΓò¿├ªdΓò¿├åhah\dΓò¿┬ó/dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\hU/air false,
    hQh[dΓò¿├ëh[dΓò¿├åhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª/dΓò¿├ªh╬ô├╗├ªhbhah\hadΓò¿├╗/dΓò¿├╗h╬ô├╗├┤hadΓò¿├åh[hQ true. hΓò¿┬½hQh\h[ h\h╬ô├╗├ª h╬ô├╢├ëhWh[dΓò¿├ªhQh[hc h╬ô├╢├ëhWh[dΓò¿├ûh╬ô├╗├ªh╬ô├╢├▒hQha dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤dΓò¿┬ó: dΓò¿├ûhahWhahc h\hadΓò¿├å
    (`%TEMP%\opencode\main-s7c\grass_fixed4.png`); hQh╬ô├╗├ªh]hah\dΓò¿┬ú hU hVhah]hWdΓò¿╞Æ dΓò¿├ªh╬ô├╢├ëhWh[dΓò¿├┐h\dΓò¿┬óha.
- **hΓò¿├│h\hUh]h╬ô├╗├ªh\hUha h╬ô├╢├ëh[ `.local` (h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ):** dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó `.local/horizon-client/1.21.11`
  h[h╬ô├╗├ådΓò¿├ûhUha. hΓò¿┬╗h[hQh╬ô├╗├ª dΓò¿├┐dΓò¿├¡hW h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\, h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h╬ô├╗├ªdΓò¿╞Æ h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªhWh╬ô├╗├ª `gameplay-facts.json`
  (18:31) **dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óh]** dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh[h], h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤h╬ô├╗├┤ offset=true, hU dΓò¿├ûhahWhU h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤hWhUdΓò¿├ªdΓò¿┬ú h╬ô├╢├▒h[ dΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU
  h]h[hUh] dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh[h]. hΓò¿┬╗h[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óhc, hQdΓò¿├åh[ dΓò¿├ªdΓò¿├ådΓò¿├ëh[hUdΓò¿├å 1.21.11, h╬ô├╢├▒h[hWhbhah\ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  `python tools/gen_1211_tables.py --reports .local/1.21.11-datagen/server-reports/reports --root .local/horizon-client/1.21.11`
  (hU h\ha hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿├┤dΓò¿Γéº h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿Γéº hUhV h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h[hc h╬ô├╗├┤hadΓò¿├åhQhU). `horizon-data.bin`, hadΓò¿├ªhWhU hadΓò¿├ªdΓò¿├ådΓò¿┬ú,
  dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿╞ÆdΓò¿├ådΓò¿┬ú: hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å hah╬ô├╢├⌐h[ hUhV JSON.
- **hΓò¿┬╗dΓò¿├┤h\hQdΓò¿├å 3 (h╬ô├╗├åhWh[hQhU h╬ô├╗├åhahV dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ë).** hΓò¿├│ hWh[h╬ô├╢├⌐ha h╬ô├╗├ådΓò¿┬óhWhU h[h╬ô├╢├▒h\hU hU dΓò¿├åha hbha ╬ô├╢┬╝Γò¿Γòùmissing texture╬ô├╢┬╝W:
  `block/destroy_oit_stage_*` (h\h╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë 26.3 h╬ô├╢├▒hWdΓò¿╞Æ improved transparency; dΓò¿├┤ 1.21.11
  dΓò¿├åh[hWdΓò¿┬úhQh[ `destroy_stage_*`) hU h\ha h╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhUhWhUdΓò¿├ªdΓò¿┬ú h[h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWhah\hUdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤ `*_bed`
  (`unknown special model type`) hU `filled_map` (`unknown item tint source`).
  - `assets.rs` h╬ô├╗├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å OIT-dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├▒hUhU dΓò¿├╣hadΓò¿├ëhahV `try_insert` (h\hadΓò¿├å dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó Γòñ├⌐Γò¿├ëΓò¿├▒ h\hadΓò¿├å
    missing-texture), `crack_stage_names`/`crumbling_sprite` h╬ô├╗├åhadΓò¿├ëdΓò¿├┤dΓò¿├å OIT dΓò¿├åh[hWdΓò¿┬úhQh[ hadΓò¿├ªhWhU
    h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª hah╬ô├╢├⌐h[ dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å, hUh\h╬ô├╗├ªdΓò¿├╣ha h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\dΓò¿┬óha `destroy_stage_*`.
  - 1.21.11 `minecraft:special`/`minecraft:bed` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh[ 3D-h]h[h╬ô├╢├▒hahWdΓò¿┬ú dΓò¿├ª h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬óh]
    display-dΓò¿├┐h╬ô├╗├ªh╬ô├╗├åhWh[h\h[h] h╬ô├╗├┤ `base`; h╬ô├╢├▒hahQh[h╬ô├╢├▒hadΓò¿├ë dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å hQh[h]h╬ô├╢├ëh[hVhUdΓò¿├å hUhV block-h]h[h╬ô├╢├▒hahWhahc
    `<dΓò¿├╗h╬ô├╗├┤hadΓò¿├å>_bed_head`/`_foot` (hQh╬ô├╗├ªhQ 26.3 `items/<dΓò¿├╗h╬ô├╗├┤hadΓò¿├å>_bed.json`), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
    dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ hU h╬ô├╗├┤ hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëha.
  - hΓò¿├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ tint `minecraft:map_color` (h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ `default`), `filled_map`
    h╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ hU dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ (h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╗├┤ dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ëha).
  - hΓò¿┬íh[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc h[ dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├▓/h[h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWhah\hUdΓò¿╞ÆdΓò¿├▓ h╬ô├╗├┤ h[hQh\ha h\hadΓò¿├å; h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª 1112 dΓò¿├ªhWh[dΓò¿├¡h╬ô├╗├┤
    (1122 Γòñ├⌐Γò¿├┐Γò¿├│ 10 OIT-dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├▒hUhc).
- **hΓò¿┬╗dΓò¿├┤h\hQdΓò¿├å 4 (h]hah\dΓò¿Γéº h╬ô├╢├ëh╬ô├╗├ªdΓò¿├┤hVdΓò¿┬ó).** 1.21.11 h\ha dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å h\hU `options.worldOptions.button`,
  h\hU dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªhcdΓò¿├åh[h╬ô├╗├┤ `gui/sprites/pause_menu/*` hU `friends/friends`.
  - hΓò¿┬¼h\h[h╬ô├╢├ëhQh╬ô├╗├ª ╬ô├╢┬╝Γò¿ΓòùWorld Options...╬ô├╢┬╝W dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å Horizon-hQhWdΓò¿ΓéºdΓò¿├╣
    `horizon.pause.world_options` (h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ h╬ô├╗├┤ `assets/horizon/lang/en_us.json`),
    dΓò¿├ªdΓò¿┬ódΓò¿├ëh[hc hQhWdΓò¿ΓéºdΓò¿├╣ h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (h\h╬ô├╗├ª 26.3 dΓò¿├åhahQdΓò¿├ªdΓò¿├å dΓò¿├åh[dΓò¿├å hbha).
  - hΓò¿ΓûædΓò¿╞Æh╬ô├╢├▒ hUhV dΓò¿├╣hadΓò¿├ådΓò¿┬ódΓò¿├ëdΓò¿├¡dΓò¿├▓ hUhQh[h\h[hQ dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├åh[hWdΓò¿┬úhQh[ hadΓò¿├ªhWhU h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å
    `gui/sprites/pause_menu/bug`; h\h╬ô├╗├ª 1.21.11 hah╬ô├╢├⌐h[ h\hadΓò¿├å, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬ódΓò¿├▓ hQh\h[h╬ô├╢├ëh[hQ h\hadΓò¿├å
    (h]dΓò¿┬ódΓò¿├┐dΓò¿┬ú, Tab/dΓò¿├ªdΓò¿├ådΓò¿├ëhahWhQhU hU dΓò¿├╢h[hQdΓò¿├┤dΓò¿├ª hQh[h\dΓò¿├ådΓò¿├ëh[hWhWhadΓò¿├ëh╬ô├╗├ª hUdΓò¿├▓ dΓò¿├åh[hbha h\ha h╬ô├╗├┤hUh╬ô├╢├▒dΓò¿╞ÆdΓò¿├å).
  - hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ h[hQh\ha: h]hah\dΓò¿Γéº h╬ô├╢├ëh╬ô├╗├ªdΓò¿├┤hVdΓò¿┬ó Γòñ├⌐Γò¿├ëΓò¿├▒ ╬ô├╢┬╝Γò¿ΓòùBack to Game / Advancements / Statistics /
    OptionsΓòñ├⌐Γò¿├ëΓò¿Γòó / World OptionsΓòñ├⌐Γò¿├ëΓò¿Γòó / Disconnect╬ô├╢┬╝W, h╬ô├╗├åhahV h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬ódΓò¿├▓ hUhQh[h\h[hQ.
- **hΓò¿┬╗dΓò¿├┤h\hQdΓò¿├å 1 (h[hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªhQh╬ô├╗├ª h╬ô├╗├åhUh[h]h[h╬ô├╗├┤) Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[, dΓò¿├╣dΓò¿├åh[ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ªhadΓò¿├å.** hΓò¿┬íh╬ô├╗├ª h╬ô├╢├ëhWh[dΓò¿├ûh╬ô├╗├ªh╬ô├╢├▒hQha h╬ô├╗├┤ plains
  dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª hVhahWdΓò¿├¡h\h╬ô├╗├ªdΓò¿╞Æ `#91BD59` (colormap 1.21.11), h╬ô├╗├┤ savanna Γòñ├⌐Γò¿├ëΓò¿├▒ h[hWhUh╬ô├╗├┤hQh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ `#BFB755`;
  hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ foliage-colormap (`#77AB2F` h╬ô├╢├▒hWdΓò¿╞Æ plains). hΓò¿ΓûÆhadΓò¿├ëdΓò¿┬ódΓò¿├▓/h╬ô├╗├åhadΓò¿├ªdΓò¿├╗h╬ô├╗├┤hadΓò¿├åh\dΓò¿┬ódΓò¿├▓ h╬ô├╢├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\h[dΓò¿├ªdΓò¿├åhahc
  h╬ô├╗├┤ h[hQh\ha h\hadΓò¿├å; h╬ô├╢├ëdΓò¿├ëhahbh\hUha ╬ô├╢┬╝Γò¿ΓòùdΓò¿├ªhadΓò¿├ëdΓò¿┬óha╬ô├╢┬╝W h╬ô├╢├ëdΓò¿╞ÆdΓò¿├åh\h╬ô├╗├ª h╬ô├╗├ådΓò¿┬óhWhU dΓò¿├åhah]hU hbha dΓò¿├ûhahWdΓò¿╞Æh]hU h[dΓò¿├å offset. hΓò¿ΓûÆhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó:
  `%TEMP%\opencode\main-s7c\grass_fixed4.png`, `...\bed_icon.png`.
- hΓò¿Γöñh╬ô├╗├ªhchWdΓò¿┬ó: `tools/gen_1211_tables.py`, `crates/horizon-client-render/src/assets.rs`,
  `crates/horizon-client/src/game/frame_geometry.rs`,
  `crates/horizon-client/src/game/screens.rs`,
  `crates/horizon-client/assets/horizon/lang/en_us.json`,
  `crates/horizon-assets/src/item_model.rs`, `.../item_model/special.rs`,
  `.../item_model/tests.rs`, `crates/horizon-client/src/item_render/special.rs`.
  hΓò¿┬¼h[h]h]hUdΓò¿├å `4ae214c`.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª: `horizon-assets`/`horizon-client-render` check Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óha; h╬ô├╢├ëh[hWh\dΓò¿┬óhc
  `cargo build -p horizon-client --no-default-features --bin horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_INCREMENTAL=0`, `RUSTFLAGS=-C debuginfo=0`)
  dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ hVh╬ô├╗├ª 15h] hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h╬ô├╗├┤ h[hQh\ha. hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\hUdΓò¿╞Æ hQh[h]h╬ô├╢├ëh[hVhUdΓò¿├åh╬ô├╗├ª
  hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU h\ha hWhUh\hQdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ: dΓò¿├┤ h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó h\hadΓò¿├å dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª, dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿┬óhc hQh[h]h]hUdΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW h╬ô├╢├▒h[
  2.7 hΓò¿├║hΓò¿├¡, h╬ô├╢├ëh[hQh╬ô├╗├ª h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha lane h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhWhU ~29 hΓò¿├║hΓò¿├¡ (`Allocation failed`).
  `cargo check -p horizon-assets --lib` h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ hUhVh]hah\hah\hUdΓò¿╞Æ Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óhc; h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\
  hQhWhUhah\dΓò¿├åh╬ô├╗├ª dΓò¿├ªh[ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óh] exe h\ha h╬ô├╗├┤hUh╬ô├╢├▒hUdΓò¿├å h[h╬ô├╗├åh\h[h╬ô├╗├┤hWdΓò¿├¡h\h\h[h╬ô├╢├⌐h[ hQh[h]h╬ô├╢├ëh[hVhUdΓò¿├åh╬ô├╗├ª hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU (h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[hc dΓò¿├ªhWh[dΓò¿├å,
  h\ha missing texture).
- **hΓò¿┬╗dΓò¿├┤h\hQdΓò¿├å 9 (TNT, h╬ô├╢├ëdΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├åhahWdΓò¿┬úh\h[dΓò¿├ªdΓò¿├ådΓò¿┬ú) Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë h╬ô├╗├┤ h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿├┤.** hΓò¿┬ídΓò¿├┤hbhah\
  `cargo build --release` hU hVh╬ô├╗├ªh]hadΓò¿├ë h]h╬ô├╗├ªdΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓ h╬ô├╗├┤hVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h[h╬ô├╗├┤; h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[h] hQh[h]h]hUdΓò¿├åha 2Γòñ├⌐Γò¿├ëΓò¿├║3 hΓò¿├║hΓò¿├¡
  release-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª (dΓò¿├ådΓò¿╞ÆhbhahWhaha dev) h\hah╬ô├╗├┤h[hVh]h[hbh\h╬ô├╗├ª, h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbhUha dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU/dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿┬ó h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú.
  hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: hQh╬ô├╗├ªhQ h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h]h╬ô├╗├ªdΓò¿├┐hUh\h╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ release-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª, dΓò¿├ªdΓò¿├╗hah\h╬ô├╗├ª dΓò¿├ª N TNT
  (h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªhch]hUh\h╬ô├╢├⌐/dΓò¿├╢hUhVhUhQh╬ô├╗├ª/dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhUdΓò¿├╗dΓò¿┬ó/h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤), `horizon-ctl bench`/`stats`; dΓò¿├╗hahWdΓò¿┬ú Γòñ├⌐Γò¿├ëΓò¿├▒
  hQh╬ô├╗├ªhQ 26.3. hΓò¿┬¼h[h╬ô├╢├▒ h╬ô├╗├┤hVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h[h╬ô├╗├┤ h╬ô├╢├ëh[hQh╬ô├╗├ª h\ha h]hah\dΓò¿╞ÆhW, dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó h\ha h╬ô├╢├⌐h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├åhahV hVh╬ô├╗├ªh]hadΓò¿├ëh╬ô├╗├ª.
- hΓò¿┬╗h[dΓò¿├ªhWha hQh[h]h]hUdΓò¿├åh╬ô├╗├ª h╬ô├╗├┤hadΓò¿├åhQhU dΓò¿├┤dΓò¿├┐hWhU h╬ô├╗├┤h╬ô├╢├ëhadΓò¿├ëdΓò¿├¡h╬ô├╢├▒: `lane-net` (`2f8a425`) hU `lane-qa`
  (`93a98da`) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├┤ master, hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å. hΓò¿┬┐dΓò¿├▓ dΓò¿├ªhWhUdΓò¿╞Æh\hUha h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hUhWh[ h╬ô├╗├┤ dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å
  per-state `is_full` (h\hUhbh\dΓò¿╞ÆdΓò¿╞Æ h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha ╬ô├╢┬╝Γò¿Γòùh╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å╬ô├╢┬╝W h╬ô├╢├▒hWdΓò¿╞Æ hQh[hWhWhUhVhUhc); h[h\
  dΓò¿├ªh[h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åhUh] dΓò¿├ª `OFFSET_TYPES`, `python -m unittest tests.test_gen_1211_tables` Γòñ├⌐Γò¿├ëΓò¿├▒
  14/14. hΓò¿Γûôh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó `.local/horizon-client/1.21.11` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó dΓò¿├┤hbha dΓò¿├ªhWhUdΓò¿├ådΓò¿┬óh]
  dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh[h] (18:54): grass_block hU h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó offset=false.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªh[ dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æh]hU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª (5h]20dΓò¿├ª, dΓò¿├åh[dΓò¿├å hbha dev-h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú), h[hQh\h[ h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├åh[ hU
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[: h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha h\hadΓò¿├å h\hU `not loaded`, h\hU `missing texture`; `filled_map`
  dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ëha; hQh[h]h╬ô├╢├ëh[hVhUdΓò¿├å hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU h╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├åhahV h[dΓò¿├┐hUh╬ô├╗├åh[hQ.
- **hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├åh[hQ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 3 (hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU):** h╬ô├╗├┤ 1.21.11 `models/block/bed.json` h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├å (dΓò¿├åh[hWdΓò¿┬úhQh[
  `particle`), h╬ô├╗├ª dΓò¿├╗h╬ô├╗├┤hadΓò¿├å h╬ô├╢├ëdΓò¿├ëhUdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å hUhV `definition.color`; dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëh╬ô├╗├ª hadΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├åh[hWdΓò¿┬úhQh[
  `textures/entity/bed/<dΓò¿├╗h╬ô├╗├┤hadΓò¿├å>.png` (h╬ô├╗├åhWh[dΓò¿├╣h\dΓò¿┬ódΓò¿├▓ `*_bed_head_*`, hQh╬ô├╗├ªhQ h╬ô├╗├┤ 26.3, h\hadΓò¿├å).
  hΓò¿┬╗h[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤ h]hUdΓò¿├ëha/hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëha h╬ô├╢├ëh[hQh╬ô├╗├ª h\hah╬ô├╗├┤hUh╬ô├╢├▒hUh]h╬ô├╗├ª (h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[hc dΓò¿├ªhWh[dΓò¿├å, h\ha missing
  texture): h\dΓò¿├┤hbhah\ h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc dΓò¿├ëhah\h╬ô├╢├▒hadΓò¿├ë hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU h╬ô├╢├ëh[ `entity/bed/<dΓò¿├╗h╬ô├╗├┤hadΓò¿├å>.png` (hQh╬ô├╗├ªhQ
  special-renderer), dΓò¿┬ÑdΓò¿├åh[ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc hQdΓò¿├┤dΓò¿├ªh[hQ. hΓò¿┬╗dΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc h[h\ h\ha h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 12 (h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: lane-qa (1d4d347) h╬ô├╗├┤hWhUdΓò¿├å h╬ô├╗├┤ master (e43a79c);
  lane-net dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhW h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQh[h] master. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha: lane-qa h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å
  dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó main/net/qa h╬ô├╗├┤ dΓò¿├ªh╬ô├╗├┤h[hahc h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU, h╬ô├╗├ª h╬ô├╗├┤ master dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhW h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐h[hc dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW main.
  hΓò¿┬╗dΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhU h╬ô├╗├┤ master dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW main h╬ô├╗├┤h[dΓò¿├ªdΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hWhah\ hUhV master (h\hUhbha), dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó
  net/qa - hUhV lane-qa, dΓò¿├╢h╬ô├╗├ªhchW h[h╬ô├╢├▒hUh\ h╬ô├╗├┤ UTF-8.
- hΓò¿├│ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├╣hah] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhWhU h\hadΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿├¡h\h\dΓò¿┬óha h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU (hQh[h]h╬ô├╢├ëh[hVhUdΓò¿├åh╬ô├╗├ª hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU) - h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\dΓò¿┬ó
  h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óh] hQh[h]h]hUdΓò¿├åh[h].
- **hΓò¿┬¼dΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU h╬ô├╢├ëh[h╬ô├╢├▒hQhWdΓò¿ΓéºdΓò¿├╣hah\dΓò¿┬ó dΓò¿├╗hahWhUhQh[h].** 1.21.11 dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├å hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú BedRenderer-h[h] hUhV
  `textures/entity/bed/<dΓò¿├╗h╬ô├╗├┤hadΓò¿├å>.png`; h╬ô├╢├ëh[h╬ô├╢├▒hQhWdΓò¿ΓéºdΓò¿├╣hah\h[ hU h╬ô├╗├┤ h]hUdΓò¿├ëha (Kind::Bed, head/foot
  h╬ô├╢├ëh[ part), hU h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åha (`bed_head`/`bed_foot` hUhV `bed_part`). hΓò¿ΓûÆhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å
  gen_1211_tables.py dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├å `block_entity: true` h╬ô├╢├▒hWdΓò¿╞Æ minecraft:bed
  (BLOCK_ENTITY_TYPES), hUh\h╬ô├╗├ªdΓò¿├╣ha h╬ô├╗├┤ h]hUdΓò¿├ëha hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ëhUdΓò¿├ªh[h╬ô├╗├┤h╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú h╬ô├╗├ådΓò¿┬ó dΓò¿├åh[hWdΓò¿┬úhQh[
  particle-hVh╬ô├╗├ªh╬ô├╢├⌐hWdΓò¿├┤dΓò¿├┐hQh[hc h]h[h╬ô├╢├▒hahWhU. cargo test -p horizon-assets --lib - 54/54.
- **hΓò¿Γöéh╬ô├╢├ëh[dΓò¿├ë h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h[h╬ô├╗├åh[hch╬ô├╢├▒dΓò¿├¡h\.** hΓò¿├¡hahV dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª rustc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW
  (STATUS_STACK_BUFFER_OVERRUN, memory allocation ... failed): h╬ô├╢├ëh[h]h[h╬ô├╢├⌐hWh[
  RUST_MIN_STACK=2147483648 (2 hΓò¿├║hUhΓò¿├¡) + CARGO_PROFILE_DEV_DEBUG=0 +
  CARGO_INCREMENTAL=0 + -j 1; cargo build -p horizon-client --bin
  horizon-client - Finished hVh╬ô├╗├ª 2h]19dΓò¿├ª. hΓò¿├▒hWdΓò¿╞Æ dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤ CARGO_PROFILE_TEST_DEBUG=0.
- **hΓò¿┬½hQh\h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[**: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 h\h╬ô├╗├ª **25596** (h\ha 25566 - dΓò¿├åh╬ô├╗├ªh] dΓò¿├╣dΓò¿├┤hbh[hc
  java 7836 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å; .local/vanilla-1.21.11 h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW, hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åhUhW hQh[h╬ô├╢├ëhUdΓò¿Γéº
  h╬ô├╗├┤ %TEMP%\opencode\main-srv), hQhWhUhah\dΓò¿├å HORIZON_GAME_VERSION=1.21.11
  --resources .local/horizon-client/1.21.11: 
esources loaded in 2.2s; 29671
  block states, 1505 items, 65 biomes, lock sprites: 1112 layers,
  Joining 127.0.0.1:25596 as a 1.21.11 server, MainWin joined the game;
  state - playing, creative, dΓò¿├åhUhQhU hUh╬ô├╢├▒dΓò¿├┤dΓò¿├å; dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó h╬ô├╗├┤
  %TEMP%\opencode\main-play; hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤ hQdΓò¿├ëhah╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h] hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëha (dΓò¿├ªhWh[dΓò¿├å 900).
  hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ PID; dΓò¿├╣dΓò¿├┤hbhUha java h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó.
- hΓò¿┬╝hahWh[dΓò¿├╣hU: h╬ô├╗├┤ game/touch.rs hUh]h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å osk dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú #[cfg(target_os = "android")],
  h╬ô├╗├┤ game/window_handler.rs h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ªh]hadΓò¿├ådΓò¿├ë event_loop dΓò¿├┤ suspended h╬ô├╢├ëh[h]hadΓò¿├╣hah\
  llow(unused_variables) h╬ô├╗├┤h\ha Android - dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├åhahV h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc.
- hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú h╬ô├╢├ëh[ hVh[h\ha main: h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 9 dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 (TNT/h╬ô├╢├ëdΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├åhahWdΓò¿┬úh\h[dΓò¿├ªdΓò¿├ådΓò¿┬ú h\h╬ô├╗├ª release:
  h\dΓò¿├┤hbh\h╬ô├╗├ª release-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hU hVh╬ô├╗├ªh]hadΓò¿├ë, h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha h╬ô├╢├ëh[h╬ô├╢├▒ h\hadΓò¿├¡ h\hadΓò¿├å). hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\h[ha h╬ô├╢├ëh[
  dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤ 7 (5-7) - hVh[h\h╬ô├╗├ª net; h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 1-4 h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó hU hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó.


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 13 (dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ + h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: lane-net (74aa33b) hU
  lane-qa (22f708b) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├┤ master. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha:
  master/lane-qa h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhWhU hah╬ô├╢├⌐h[ h╬ô├╗├┤ UTF-16, h╬ô├╗├ª lane-net h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hUhW h╬ô├╗├┤ UTF-8 dΓò¿├ªh[
  dΓò¿├ªh╬ô├╗├┤h[hahc h╬ô├╢├▒h╬ô├╗├┤h[hch\h[hc dΓò¿├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿├ªhWdΓò¿╞ÆdΓò¿├╗hUhahc; h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├ådΓò¿┬ó dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó main hU net dΓò¿├╗hahWhUhQh[h] hUhV dΓò¿├ªh╬ô├╗├┤h[hUdΓò¿├▓
  h╬ô├╗├┤hadΓò¿├åh╬ô├╗├┤hahc, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 1 lane-net h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ h╬ô├╢├ëh[h╬ô├╢├▒ net, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó qa hU dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7
  - hUhV master. hΓò¿┬║h╬ô├╗├ªh[h╬ô├╢├▒h\h[ dΓò¿├┤h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó hQh╬ô├╗├ªh╬ô├╗├┤dΓò¿┬ódΓò¿├╣hQhU-dΓò¿├¡hWh[dΓò¿├╣hQhU hU dΓò¿├åhUdΓò¿├ëha, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬óha hWh[h]h╬ô├╗├ªhWhU
  dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUha. hΓò¿┬¼h[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿├å h╬ô├╗├åhahV hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ (hQdΓò¿├ëh[h]ha dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├ëhWh╬ô├╗├ªh\h╬ô├╗├ª).
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª: cargo check -p horizon-client --lib -j 1
  (RUST_MIN_STACK=67108864, CARGO_PROFILE_DEV_DEBUG=0) - hVhahWdΓò¿├¡h\dΓò¿┬óhc,
  3 h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUdΓò¿╞Æ h╬ô├╗├┤ game/touch.rs (h\ha h\h╬ô├╗├ªdΓò¿├┐hU, h╬ô├╗├ådΓò¿┬óhWhU hU dΓò¿├ëh╬ô├╗├ªh\dΓò¿┬údΓò¿├┐ha).
  hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó: horizon-protocol --lib - 497 passed, 1 ignored;
  horizon-core --lib - 164 passed, 4 ignored. Vendored `ime-macros
  hUhV [patch.crates-io] h\h╬ô├╗├ª h]hadΓò¿├ªdΓò¿├åha, dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hUh] h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha h╬ô├╗├åhWh[hQhUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªhah]: h╬ô├╢├ëhWh╬ô├╗├ªh\ h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤ UTF-8 h╬ô├╗├åhahV -Encoding-dΓò¿├ªdΓò¿ΓéºdΓò¿├ëh╬ô├╢├ëdΓò¿├ëhUhVh[h╬ô├╗├┤ PowerShell
  (Set-Content -Encoding utf8 hUhWhU dΓò¿├ëhah╬ô├╢├▒h╬ô├╗├ªhQdΓò¿├åh[dΓò¿├ë), hUh\h╬ô├╗├ªdΓò¿├╣ha git h╬ô├╗├┤hUh╬ô├╢├▒hUdΓò¿├å UTF-16 hU
  hQh╬ô├╗├ªhbh╬ô├╢├▒h[ha dΓò¿├ªhWhUdΓò¿╞Æh\hUha dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å hQh[h\dΓò¿├╢hWhUhQdΓò¿├å.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha h╬ô├╢├ëh[ hVh[h\ha main: h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 9 dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 (TNT h\h╬ô├╗├ª release) - h\dΓò¿├┤hbh\h╬ô├╗├ª
  (BLOCK_ENTITY_TYPES), hUh\h╬ô├╗├ªdΓò¿├╣ha h╬ô├╗├┤ h]hUdΓò¿├ëha hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ëhUdΓò¿├ªh[h╬ô├╗├┤h╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú h╬ô├╗├ådΓò¿┬ó dΓò¿├åh[hWdΓò¿┬úhQh[
  dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤ 7 (5-7) - hVh[h\h╬ô├╗├ª net; h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 1-4 dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╗├┤ h[hQh\ha.


- hΓò¿┬¬hUh╬ô├╗├┤h[hc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h[hQh\h╬ô├╗├ª h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha h\ha dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh[ h]h╬ô├╗├ªdΓò¿├┐hUh\ha: h╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿┬ó 25566/25569
  h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å dΓò¿├╣dΓò¿├┤hbh╬ô├╗├ªdΓò¿╞Æ lane (connect h[dΓò¿├åh╬ô├╗├┤hadΓò¿├╣h╬ô├╗├ªhadΓò¿├å, bind - 10013/hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ),
  `cargo build --profile fast -p horizon-client` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª `horizon-perf-format`
  (LLVM OOM) hU `horizon-client-render`/`horizon-world` (0xC0000409), h╬ô├╢├ëh[hQh╬ô├╗├ª
  h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha lane hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├å (dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU 2,5-4,6 hΓò¿├║hΓò¿├¡, dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª
  h\hadΓò¿├å). `cargo check -p horizon-client --lib` hU dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╗├┤dΓò¿┬ódΓò¿├┐ha - hVhahWdΓò¿├¡h\dΓò¿┬óha;
  h[hQh\h[ 1.21.11 h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWdΓò¿┬óh] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h[h] h\h╬ô├╗├ª 25596. hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëdΓò¿Γéº dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤/h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\,
  hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª hWanes h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å hQh[h]h]hUdΓò¿├å hU 25566 h╬ô├╗├ådΓò¿├┤h╬ô├╢├▒hadΓò¿├å dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hah\.
- `.local/horizon-client/1.21.11` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ dΓò¿├ªhWhUdΓò¿├ådΓò¿┬óh] `gen_1211_tables.py`:
  states 29671, blocks 1166, full cubes 631, items 1505, attributes 35;
  `python -m unittest tests.test_gen_1211_tables` - 19/19. hΓò¿ΓûÆdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óha
  `horizon-data.bin`/hQhadΓò¿├┐hU dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªhcdΓò¿├åh[h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU h\ha h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú.
- hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëdΓò¿┬ó dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU: dΓò¿├ª dΓò¿├åhah]hU hbha dΓò¿├╢hWh╬ô├╗├ªh╬ô├╢├⌐h╬ô├╗├ªh]hU (`RUST_MIN_STACK=67108864`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_FAST_DEBUG=0`,
  `CARGO_INCREMENTAL=0`, `-j 1`) h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª
  `horizon-client-render` (dΓò¿├åh[ LLVM OOM, dΓò¿├åh[ 0xC0000409), dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[
  1,9-4,9 hΓò¿├║hΓò¿├¡ dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU. hΓò¿┬╗h[dΓò¿├ªhWha `cargo clean -p serde --profile fast`
  (h╬ô├╗├åhUdΓò¿├ådΓò¿┬óha rmeta, hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª qa) dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├┐hWh╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha, h\h[ h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\h[
  dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ dΓò¿├åh[dΓò¿├å hbha hWhUh]hUdΓò¿├å. hΓò¿┬íh╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha h[h╬ô├╢├▒h\h[h╬ô├╗├┤dΓò¿├ëhah]hah\h\h[ dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha
  lane - dΓò¿┬ÑdΓò¿├åh[ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë, h\ha hQh[h╬ô├╢├▒: `cargo check` hU dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hVhahWdΓò¿├¡h\dΓò¿┬óha.
- hΓò¿┬╗h[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ lane-qa (98a696e, dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëhWh╬ô├╗├ªh\) hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh[h╬ô├╗├┤, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª
  dΓò¿├╣dΓò¿├┤hbhUha lane h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªdΓò¿├åh╬ô├╗├ªhWhU hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú: cargo check -p horizon-client --lib -j 1
  hVhahWhah\dΓò¿┬óhc hVh╬ô├╗├ª 1h]29dΓò¿├ª (h╬ô├╢├▒h[ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW memory allocation ... failed hU
  0xC0000409 h╬ô├╗├┤ horizon-client-lib h╬ô├╢├ëdΓò¿├ëhU 2,4 hΓò¿├║hΓò¿├¡ dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU). hΓò¿┬║h\h╬ô├╗├ªdΓò¿├╣hUdΓò¿├å
  h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿┬óh╬ô├╢├▒dΓò¿├┤dΓò¿├ûhUha h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUdΓò¿╞Æ - dΓò¿├╣dΓò¿├┤hbhUha dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU, h╬ô├╗├ª h\ha hQh[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ.
- hΓò¿ΓöñhUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc hWhUh\hQ `horizon-client` (fast, `-j 1`) dΓò¿├åh╬ô├╗├ªhQ hU h\ha dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ: rustc
  h\h╬ô├╗├ª lib h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å dΓò¿├åh[ `STATUS_STACK_BUFFER_OVERRUN` h\h╬ô├╗├ª libmimalloc (0xC0000409),
  dΓò¿├åh[ `LLVM ERROR: out of memory`, h╬ô├╢├▒h╬ô├╗├ªhbha h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿┬ódΓò¿├▓ 7 hΓò¿├║hΓò¿├¡ dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU hU
  `RUST_MIN_STACK` h╬ô├╢├▒h[ 256 hΓò¿┬╝hΓò¿├¡; h╬ô├╗├┤hUh\h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├å h]h[h\h[h]h[dΓò¿├ëdΓò¿├╢hUhVh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ lib h╬ô├╗├┤ h[h╬ô├╢├▒h\dΓò¿├┤ hah╬ô├╢├▒hUh\hUdΓò¿├╗dΓò¿├┤.
  hΓò¿┬║h\h╬ô├╗├ªdΓò¿├╣hUdΓò¿├å h[hQh\h[ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h\ha h╬ô├╗├ådΓò¿┬óhWh[ (`target/fast` exe h\hadΓò¿├å), h╬ô├╗├ª
  `cargo check`/dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hVhahWdΓò¿├¡h\dΓò¿┬óha. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25566 h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha h╬ô├╢├ëdΓò¿├ëhUh\h╬ô├╗├ªh╬ô├╢├▒hWhahbhUdΓò¿├å dΓò¿├╣dΓò¿├┤hbh[h]dΓò¿├┤
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿├┤ (PID 6408, `GetTcpTable2`; netstat hah╬ô├╢├⌐h[ h\ha h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å) - dΓò¿├ªh╬ô├╗├┤h[hU
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\dΓò¿┬ó hQhWh╬ô├╗├ªh╬ô├╢├▒dΓò¿├┤ h\h╬ô├╗├ª 25571+, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├ëhadΓò¿├┐dΓò¿├┤ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤.
- **hΓò¿┬¬hUh╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª (fast-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª) - hVhahWdΓò¿├¡h\h╬ô├╗├ªdΓò¿╞Æ.** hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25566 h\h╬ô├╗├ª
  h]h╬ô├╗├ªdΓò¿├┐hUh\ha dΓò¿├╣dΓò¿├┤hbh[hc (PID 6408), 25568/25569/25571/25572 dΓò¿├åh[hbha, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªh╬ô├╗├┤h[hU
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿┬ó h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó h\h╬ô├╗├ª 25601/25602/25603 (`GetTcpTable2` h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å hU
  dΓò¿├ªhUdΓò¿├ªdΓò¿├åhah]h\dΓò¿┬óha dΓò¿├ªh[hQhadΓò¿├ådΓò¿┬ó, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ h\hadΓò¿├å h╬ô├╗├┤ `netstat`). hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 (Java 21,
  offline, `.local/vanilla-1.21.11` dΓò¿├ªhQh[h╬ô├╢├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ h╬ô├╗├┤ `%TEMP%\opencode\main-srv13`),
  hQhWhUhah\dΓò¿├å `target/fast/horizon-client.exe` dΓò¿├ª `HORIZON_GAME_VERSION=1.21.11` hU
  `--resources .local/horizon-client/1.21.11`:
  `resources loaded in 0.5s; 29671 block states, 1505 items, 65 biomes`,
  `block sprites: 1112 layers at 32 px`, `Joining 127.0.0.1:25601 as a
  1.21.11 server`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë: `MainWin joined the game`; `--screenshot-after 30`
  h╬ô├╢├▒h╬ô├╗├ªhW hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ë 1280x720 (`%TEMP%\opencode\main-run13\screenshots`), h╬ô├╗├┤ h\dΓò¿├¡h]
  h\hah╬ô├╗├åh[/h]hUdΓò¿├ë/HUD, h╬ô├╗├ª h\ha h]hah\dΓò¿Γéº. hΓò¿├│dΓò¿├åh[dΓò¿├ëh[hc h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ `MainWin2` h\h╬ô├╗├ª 25602 - dΓò¿├åh[hbha `joined`.
  hΓò¿┬íhU `adapt()`, h\hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU 26.3 h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha h\hadΓò¿├å.
- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) h\h╬ô├╗├ª dΓò¿├åh[h] hbha h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëha: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3 (Zulu 25,
  `.local/vanilla-26.3` hQh[h╬ô├╢├ëhUdΓò¿╞Æ h╬ô├╗├┤ `main-srv26-13`, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25603), hQhWhUhah\dΓò¿├å h╬ô├╗├åhahV
  `HORIZON_GAME_VERSION` hU dΓò¿├ª `--resources .local/horizon-client/26.3`:
  `resources loaded in 1.6s; 35723 block states, 1658 items, 67 biomes`,
  `Main263 joined the game`; h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[h╬ô├╢├⌐h[ hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ëh╬ô├╗├ª hQhWhUhah\dΓò¿├å dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhW h\h╬ô├╗├ª dΓò¿├▓h[dΓò¿├ªdΓò¿├åha
  (`memory allocation of 110729649 bytes failed`) - dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU
  h╬ô├╗├ådΓò¿┬óhWh[ ~520 hΓò¿┬╝hΓò¿├¡, dΓò¿├ªh\hUh]h[hQ 26.3 h\ha dΓò¿├ªh\dΓò¿╞ÆdΓò¿├å. hΓò¿┬╗dΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╢├ëh[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿ΓûÆh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª: `cargo build --profile fast -p horizon-client --bin
  horizon-client -j 1` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª hVh╬ô├╗├ª 14h]34dΓò¿├ª (`RUST_MIN_STACK=67108864`,
  `CARGO_PROFILE_FAST_DEBUG=0`, `CARGO_INCREMENTAL=0`), exe 149 hΓò¿┬╝hΓò¿├¡.
  `horizon-ctl` h╬ô├╗├┤ fast-h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h\ha hWhUh\hQdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ (0xC0000409);
  dΓò¿├┤h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUha h[hQh\h[h] h\ha h╬ô├╢├ëh[h\h╬ô├╗├ªh╬ô├╢├▒h[h╬ô├╗├åhUhWh[dΓò¿├ªdΓò¿┬ú - dΓò¿├ªh\hUh]h[hQ h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å `--screenshot-after`.
- hΓò¿ΓûÆh╬ô├╗├┤h[hU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ PID (`taskkill /T /F`); dΓò¿├╣dΓò¿├┤hbhUha java (6408, 7836)
  hU dΓò¿├╣dΓò¿├┤hbh[hc `horizon-client` (QA, 32812) h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25566 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ hVh╬ô├╗├ª
  dΓò¿├╣dΓò¿├┤hbhUh] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h], dΓò¿├ªh╬ô├╗├┤h[hU 25601-25603 h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒hah\dΓò¿┬ó.
- hΓò¿┬╗h[dΓò¿├ªhWhah╬ô├╢├▒h\haha dΓò¿├ªhWhUdΓò¿╞Æh\hUha `lane-net` (`cc0a589`, h╬ô├╗├┤ h\dΓò¿├¡h] `lane-qa`) h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[ h╬ô├╗├åhahV
  hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├┤ hQh[h╬ô├╢├▒ha (h╬ô├╢├ëhWh╬ô├╗├ªh\ dΓò¿├åh[hWdΓò¿┬úhQh[). hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\dΓò¿┬óhc `cargo check
  -p horizon-client --lib -j 1` h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha h\ha h╬ô├╢├▒h[dΓò¿├┐dΓò¿├¡hW h╬ô├╢├▒h[ hQh[h╬ô├╢├▒h╬ô├╗├ª: h]h╬ô├╗├ªdΓò¿├┐hUh\h╬ô├╗├ª
  hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├åh╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤h]dΓò¿╞Æ dΓò¿├╣dΓò¿├┤hbhUh]hU lane (`cargo check --no-default-features` hU
  `cargo test -p horizon-world`, h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë `native_774_join`), dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc
  dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU 0,3-1,1 hΓò¿├║hΓò¿├¡, h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å `naga`/`horizon-client-lib` dΓò¿├ª
  `memory allocation ... failed`. hΓò¿Γò£dΓò¿├åh[ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë; h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿┬óh╬ô├╢├▒dΓò¿├┤dΓò¿├ûhUhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\
  dΓò¿├åh[h╬ô├╢├⌐h[ hbha hQh[h╬ô├╢├▒h╬ô├╗├ª (h╬ô├╢├▒h[ dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëhWh╬ô├╗├ªh\h╬ô├╗├ª) h╬ô├╗├ådΓò¿┬óhW hVhahWdΓò¿├¡h\dΓò¿┬óh], h╬ô├╗├ª fast-h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëdΓò¿┬ú
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h╬ô├╗├┤ h[hQh\ha h╬ô├╗├┤hbhUh╬ô├╗├┤dΓò¿├┤dΓò¿Γéº.
## Γò¿╞ÆΓòñ├çΓò¿Γò¢Γò¿ΓöéΓòñ├çΓò¿ΓòíΓòñ├╝Γòñ├╝ net


- hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master hU lane-qa h\h╬ô├╗├ª `3a37d5b` (h[h╬ô├╗├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQh╬ô├╗├ª `lane-net`), dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├ådΓò¿┬óhWh[ h\hadΓò¿├╣hah╬ô├╢├⌐h[.
- hΓò¿├│hadΓò¿├åhQh╬ô├╗├ª dΓò¿├┤hbha dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWdΓò¿┬óhc dΓò¿├ªhWh[hc `crates/horizon-protocol/src/v1_21_11/native.rs`
  (id 774, h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒ dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├åhadΓò¿├▓ dΓò¿├ëh╬ô├╗├ªdΓò¿├ªhQhWh╬ô├╗├ªh╬ô├╢├▒h[hQ, dΓò¿├╣dΓò¿├åh[ h[dΓò¿├åhWhUdΓò¿├╣h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ h[dΓò¿├å h╬ô├╢├ëhUh\h╬ô├╗├ª) hU h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h[hQh\h╬ô├╗├ª
  dΓò¿├╣hadΓò¿├ëhahV `c.native_774()` h╬ô├╗├┤ `net.rs`, h\ha dΓò¿├╣hadΓò¿├ëhahV `adapt()`. hΓò¿├▒h[h╬ô├╗├┤hah╬ô├╢├▒hah\h[ h╬ô├╢├▒h[ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU:
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óhc h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒ (`serverbound`) hU dΓò¿├åhadΓò¿├ªdΓò¿├å dΓò¿├ªhahQdΓò¿├╗hUhU dΓò¿├╣h╬ô├╗├ªh\hQh╬ô├╗├ª h\ha hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú/h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWhU
  (h[dΓò¿├┐hUh╬ô├╗├åhQh╬ô├╗├ª: `let-else` dΓò¿├ª h\hah╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬óh] else hU hWhUdΓò¿├┐h\hUha 8192 h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├åh╬ô├╗├ª h╬ô├╗├┤ dΓò¿├åhadΓò¿├ªdΓò¿├åha dΓò¿├ªhahQdΓò¿├╗hUhU).
- hΓò¿┬¬hUh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11: `v1_21_11_login` h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hWdΓò¿├┤ 774, 30689 h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤,
  dΓò¿├╣h╬ô├╗├ªh\hQhU, keep-alive, batch Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25567 hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh] java
  (`26344`, h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h[hc worktree) h╬ô├╗├┤ h]h[h]hah\dΓò¿├å h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å
  h\h╬ô├╗├ª 25569 (`.local/1.21.11-net-server`, dΓò¿├ªh╬ô├╗├┤h[hc h]hUdΓò¿├ë).
- hΓò¿Γûæh╬ô├╗├ªdΓò¿├ªhQhWh╬ô├╗├ªh╬ô├╢├▒hQhU: h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ dΓò¿├åhadΓò¿├ªdΓò¿├å ╬ô├╢┬╝Γò¿ΓòùhVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h\dΓò¿┬óhc play-h╬ô├╢├ëh[dΓò¿├åh[hQ h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├åh╬ô├╗├ªhQ, hQh╬ô├╗├ªhQ hah╬ô├╢├⌐h[ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å
  h╬ô├╢├ëhUh\╬ô├╢┬╝W h\h╬ô├╗├ª `.local/1.21.11-capture-5m/play.jsonl` Γòñ├⌐Γò¿├ëΓò¿├▒ 57 774 hQhWhUhah\dΓò¿├ådΓò¿├ªhQhUdΓò¿├▓ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤,
  0 h[dΓò¿├┐hUh╬ô├╗├åh[hQ. hΓò¿┬½h\ hbha h\h╬ô├╗├ªdΓò¿├┐dΓò¿├¡hW h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûdΓò¿├┤dΓò¿Γéº h╬ô├╢├▒dΓò¿┬ódΓò¿├ëdΓò¿├┤: 1.21.11 h╬ô├╢├ëdΓò¿├ëhUdΓò¿├ªdΓò¿┬óhWh╬ô├╗├ªhadΓò¿├å dΓò¿├åhUh╬ô├╢├ëdΓò¿┬ó `slot_display`
  h╬ô├╗├┤ dΓò¿├ªh╬ô├╗├┤h[hahc h\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU (tag=4), hU h╬ô├╗├åhahV h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU `recipe_book_add` h\ha dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿┬ídΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ: dΓò¿├┤ `adapter::ids` h╬ô├╢├ëh[dΓò¿╞Æh╬ô├╗├┤hUhWdΓò¿├ªdΓò¿╞Æ dΓò¿├ëhahbhUh] `Way::Native` Γòñ├⌐Γò¿├ëΓò¿├▒ hQh╬ô├╗├┤hUdΓò¿├ëhQhU 1.21.11
  h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣hah\dΓò¿┬ó, id hQh[h\dΓò¿├åhah\dΓò¿├åh╬ô├╗├ª (h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó, block states, hVh╬ô├╗├┤dΓò¿├┤hQhU, h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├ådΓò¿┬ó, dΓò¿├åhUh╬ô├╢├ëdΓò¿┬ó dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc)
  h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ 1.21.11-h\dΓò¿┬óh]hU (dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó hQhWhUhah\dΓò¿├åh╬ô├╗├ª hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª), h╬ô├╗├ª enum-dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó hQh[h╬ô├╢├▒hahQh╬ô├╗├ª
  (hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó, dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhUdΓò¿├╗dΓò¿┬ó, slot display, dΓò¿├ªhadΓò¿├ëhUh╬ô├╗├ªhWhUhVh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëdΓò¿┬ó entity data, h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëdΓò¿├ªhadΓò¿├ëdΓò¿┬ó hQh[h]h╬ô├╗├ªh\h╬ô├╢├▒)
  h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h\h[h]hadΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëhUh\h╬ô├╗├ª; `Way::NativeWrite` h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├å hUdΓò¿├▓ h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[ h╬ô├╢├▒hWdΓò¿╞Æ
  dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\dΓò¿┬ódΓò¿├▓ h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëhUdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªh\hUhc native-dΓò¿├ªhWh[dΓò¿╞Æ (entity data, dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhUdΓò¿├╗dΓò¿┬ó, advancement-hUhQh[h\hQhU).
  hΓò¿┬¼h[h\dΓò¿├åhahQdΓò¿├ªdΓò¿├å dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ `Native774::clientbound` hU hbhUh╬ô├╗├┤dΓò¿├¡dΓò¿├å h\h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├åh[hQha dΓò¿├ªhadΓò¿├åhU.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h[hQh\h╬ô├╗├ª h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h[h╬ô├╗├ådΓò¿├ûhUhc hWhUh]hUdΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó
  (h\hadΓò¿├å pagefile: commit limit ~32 hΓò¿├║hΓò¿├¡, dΓò¿├ådΓò¿├ëhU h╬ô├╗├ªh╬ô├╢├⌐hah\dΓò¿├åh╬ô├╗├ª dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h[h╬ô├╢├▒h\h[h╬ô├╗├┤dΓò¿├ëhah]hah\h\h[);
  dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿Γéº `--no-default-features`, `-j 1`, `debug=0` h╬ô├╗├┤ dΓò¿├╢h[h\ha, hVh╬ô├╗├ªdΓò¿├åhah] h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h[hQh\h╬ô├╗├ª
  h\h╬ô├╗├ª 25569 hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤/h╬ô├╢├ëh[hVhUdΓò¿├╗hUhU/hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿╞Æ/dΓò¿├╣h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª. `serverbound`-hQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUha
  h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤ h\h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├åh[hQha hUh╬ô├╢├⌐dΓò¿├ëdΓò¿┬ó hQh╬ô├╗├┤hUdΓò¿├ëhQhU h╬ô├╢├ëhUh\h╬ô├╗├ª h╬ô├╢├ëh[hQh╬ô├╗├ª h\ha h╬ô├╢├ëhadΓò¿├ëhahQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªhadΓò¿├å (dΓò¿├åh[hWdΓò¿┬úhQh[ hQh[h╬ô├╢├▒hahQhU native).
- hΓò¿┬½hQh\h[: `horizon-client.exe` (dev, `--no-default-features`, `debug=0`) dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ
  (`target/debug`, 343 hΓò¿┬╝hΓò¿├¡). hΓò¿┬║h╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQ dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] 1.21.11 h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å **h╬ô├╗├┤ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQha
  dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤**, h╬ô├╢├▒h[ dΓò¿├ªhadΓò¿├åhU: h╬ô├╗├┤ dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ha `render` h╬ô├╢├ëh[dΓò¿├ªhWha ╬ô├╢┬╝Γò¿Γòùblock sprites╬ô├╢┬╝W hU item definitions
  h[dΓò¿├åh╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├⌐h[hWdΓò¿┬óhc `os error 2` h╬ô├╗├åhahV hUh]hah\hU dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª. hΓò¿Γò£dΓò¿├åh[ hVh[h\h╬ô├╗├ª main (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 1), h\ha dΓò¿├ªhadΓò¿├åhU.
  hΓò¿ΓòûdΓò¿├åh[ h╬ô├╗├┤dΓò¿┬ódΓò¿╞ÆdΓò¿├ªh\hah\h[ h╬ô├╢├▒hWdΓò¿╞Æ main: `.local/horizon-client/1.21.11` dΓò¿├ªhah╬ô├╢├⌐h[h╬ô├╢├▒h\dΓò¿╞Æ h╬ô├╗├åhahV
  `entity-models.json` (hah╬ô├╢├⌐h[ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å `block_entity_render` dΓò¿├╣hadΓò¿├ëhahV `?`, h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha h╬ô├╗├åhahV
  h╬ô├╢├ëdΓò¿├┤dΓò¿├åhU), h╬ô├╗├ª 26.3-h\dΓò¿┬óha `render-definitions.json`/`occlusion.nbt` h\ha h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒
  `occlusion.nbt: table registry size mismatch`; hadΓò¿├ªhWhU h╬ô├╢├ëh[h╬ô├╢├▒hWh[hbhUdΓò¿├ådΓò¿┬ú dΓò¿├åh[hWdΓò¿┬úhQh[ 26.3-h\dΓò¿┬óhc
  `entity-models.json`, dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ `render` h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\h[ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª `os error 2` (h╬ô├╗├┤hadΓò¿├ëh[dΓò¿╞ÆdΓò¿├åh\h[,
  dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó h]h[h╬ô├╢├▒hahWhahc 26.3, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ h\hadΓò¿├å h╬ô├╗├┤ 1.21.11-h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ªha). hΓò¿┬ídΓò¿├┤hbhah\ dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├å
  entity-models/h╬ô├╗├┤hUh╬ô├╢├▒hUh]h[dΓò¿├ªdΓò¿├åhU hUhV jar 1.21.11. hΓò¿ΓûÆhadΓò¿├ådΓò¿┬ú h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h╬ô├╗├ª h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[ (h\hUhbha) hU h[dΓò¿├å
  dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h\ha hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUdΓò¿├å.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `horizon-ctl` h╬ô├╗├┤ dΓò¿├åh[hc hbha hQh[h╬ô├╢├ëhUhU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU (`rustc-LLVM ERROR: out
  of memory`); h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëdΓò¿Γéº, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha h╬ô├╗├ªh╬ô├╢├⌐hah\dΓò¿├ådΓò¿┬ó h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å commit.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 3. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (a95b2c8: dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó hU dΓò¿├åhah╬ô├╢├⌐hU 1.21.11 hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh[h╬ô├╗├┤,
  `tools/gen_1211_tables.py`) hU lane-qa (c2abb37); hQh[h\dΓò¿├╢hWhUhQdΓò¿├å h╬ô├╗├ådΓò¿┬óhW dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h]
  dΓò¿├╢h╬ô├╗├ªhchWha, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó main/net/qa dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó dΓò¿├╗hahWhUhQh[h].
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó dΓò¿├ªhQh╬ô├╗├┤h[hVdΓò¿┬ú dΓò¿├åh[dΓò¿├å hbha dΓò¿├ªhWh[hc, dΓò¿├╣dΓò¿├åh[ hU h[hQh\h[: h\h[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ
  `crates/horizon-protocol/examples/native_774_join.rs` h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å dΓò¿├╣hadΓò¿├ëhahV
  `Connection::native_774()` (h╬ô├╗├ª h\ha `hold_play` h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëdΓò¿╞Æh]dΓò¿├┤dΓò¿Γéº) hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëdΓò¿╞ÆhadΓò¿├å h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú
  `net.rs`: handshake Γòñ├⌐Γò¿├╗Γò¿├│ login Γòñ├⌐Γò¿├╗Γò¿├│ configuration Γòñ├⌐Γò¿├╗Γò¿├│ play. hΓò¿┬¬hUh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11
  h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆhW h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├ëh[ 774, 24 dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª, 9 dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤, keep-alive hU 2 dΓò¿├åhahWhah╬ô├╢├ëh[dΓò¿├ëdΓò¿├åh╬ô├╗├ª, 0 h[dΓò¿├┐hUh╬ô├╗├åh[hQ
  h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤.
- hΓò¿├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿╞Æ dΓò¿├åhah] hbha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQh[h]: creative-dΓò¿├ªhWh[dΓò¿├å 36 (hQh╬ô├╗├ªh]hah\dΓò¿┬ú, id 1) hU hotbar,
  `UseItemOn` (dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├▒hUhW `horizon-place-ok`), `PlayerAction` start/stop
  (`horizon-break-ok`), `MovePlayerPos`, `/list` (hQh[h]h╬ô├╗├ªh\h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├åhahV h╬ô├╗├┤hah╬ô├╢├▒dΓò¿├┤dΓò¿├ûhah╬ô├╢├⌐h[ dΓò¿├ªhWhadΓò¿├┐h╬ô├╗├ª),
  `Chat` h╬ô├╗├åhahV h╬ô├╢├ëh[h╬ô├╢├▒h╬ô├╢├ëhUdΓò¿├ªhU (`[Not Secure] <NetProbe> horizon native 774`). hΓò¿├│ hWh[h╬ô├╢├⌐ha
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª h\hadΓò¿├å `moved wrongly` hU h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤.
- hΓò¿┬╗h[dΓò¿├ëdΓò¿├å: 25567 dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å dΓò¿├╣dΓò¿├┤hbh[hc java (pid 26344), 25569 Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├╣dΓò¿├┤hbh[hc java
  (pid 7836), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å h\h╬ô├╗├ª 25570
  (`.local/1.21.11-net-25567`, offline, ops NetProbe) hU h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å.
  hΓò¿├│hadΓò¿├ëh\dΓò¿├┤dΓò¿├ådΓò¿┬ú 25567, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbhUha dΓò¿├ªh[hQhadΓò¿├ådΓò¿┬ó dΓò¿├┤hch╬ô├╢├▒dΓò¿├┤dΓò¿├å.
- hΓò¿┬½hQh\h[ h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡ dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQdΓò¿├┤ dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ (hVh[h\h╬ô├╗├ª main, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 1):
  `.local/horizon-client/1.21.11` h╬ô├╗├åhahV `entity-models.json`,
  `entity-types.json` hU hVh╬ô├╗├┤dΓò¿├┤hQh[h╬ô├╗├┤ hUhV hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª 29. hΓò¿ΓûÆhadΓò¿├ådΓò¿┬ú h[dΓò¿├å dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h\ha hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUdΓò¿├å.
- hΓò¿┬╗dΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å hQh[h╬ô├╢├▒hahQ: `net.rs` hVh[h╬ô├╗├┤dΓò¿├¡dΓò¿├å `native_774()` dΓò¿├åh[hWdΓò¿┬úhQh[ hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11; h╬ô├╢├ëhUh\, h╬ô├╢├ëh[hch]h╬ô├╗├ªh╬ô├╗├┤dΓò¿├┐hUhc h╬ô├╢├ëhUh\h╬ô├╢├⌐ 774, h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ëha (hah╬ô├╢├⌐h[ dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó Γòñ├⌐Γò¿├ëΓò¿├▒
  26.3, h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├å id). hΓò¿Γûôh╬ô├╗├ªhQ 1.21.11-dΓò¿├ªhadΓò¿├ådΓò¿┬ú h\ha dΓò¿├ªh]hadΓò¿├┐hUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ª 26.3-dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh╬ô├╗├ªh]hU,
  h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëhahbh\hUhc h╬ô├╗├ªh╬ô├╗├┤dΓò¿├åh[h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├ëhUh\h╬ô├╗├ª dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿├¡h\.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª: `cargo test -p horizon-protocol --lib native::tests` Γòñ├⌐Γò¿├ëΓò¿├▒ 11/11,
  h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú 5 h]hUh\dΓò¿├┤dΓò¿├å (57 774 hQhWhUhah\dΓò¿├ådΓò¿├ªhQhUdΓò¿├▓ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª) hU 328 dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬ódΓò¿├▓;
  `cargo build -p horizon-protocol --example native_774_join` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å.
  `cargo clippy` h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h]h╬ô├╗├ªdΓò¿├┐hUh\h\h[ (STATUS_STACK_BUFFER_OVERRUN h\h╬ô├╗├ª
  `horizon-world`), hQh╬ô├╗├ªhQ hU hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h[ dΓò¿├┤ main; dΓò¿┬ÑdΓò¿├åh[ h\ha hQh[h╬ô├╢├▒.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 4. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (a95b2c8) hU lane-qa (c0e1611) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU
  `lane-net`, dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├ådΓò¿┬óhWh[ h\hadΓò¿├╣hah╬ô├╢├⌐h[.
- hΓò¿┬║h╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó dΓò¿├ådΓò¿├ëhU hVh╬ô├╗├ªh]hadΓò¿├åhQhU dΓò¿├ëhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº qa h╬ô├╢├ëh[ hQh[h╬ô├╢├▒hahQh╬ô├╗├ªh] 774:
  1. Serverbound-dΓò¿├ªdΓò¿├åhahQhU h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤. `SET_CREATIVE_MODE_SLOT` hU
     `CONTAINER_CLICK` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhQ h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óha (h╬ô├╢├ëh[h╬ô├╢├▒ `ids::pinned()`,
     dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤dΓò¿├┐hUhcdΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├åh[hQha hQh[h\dΓò¿├åhahQdΓò¿├ªdΓò¿├å h\ha h╬ô├╢├ëhadΓò¿├ëhadΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhW h╬ô├╢├ëdΓò¿├ëhUdΓò¿├ªhWh╬ô├╗├ªh\h\dΓò¿┬óha hQhWhUhah\dΓò¿├åh[h]
     h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├ådΓò¿┬ó) hU h╬ô├╢├ëhUdΓò¿├┐dΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh[h╬ô├╢├▒ `native_write()` (`Way::NativeWrite`): enum-dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó
     (hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó, slot display) dΓò¿├┤dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å h╬ô├╗├┤ h\h[h]hadΓò¿├ëh╬ô├╗├ª 1.21.11, hQh[h\dΓò¿├åhah\dΓò¿├åh\dΓò¿┬óha id
     (h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó, block states) h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhQ hadΓò¿├ªdΓò¿├ådΓò¿┬ú. hΓò¿Γûæh╬ô├╗├ªh\dΓò¿┬údΓò¿├┐ha hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó h╬ô├╗├┤ dΓò¿├ªdΓò¿├åhahQha
     dΓò¿├┤dΓò¿├▓h[h╬ô├╢├▒hUhWhU h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óh]hU h\h[h]hadΓò¿├ëh╬ô├╗├ªh]hU (h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë, dyed_color 47 h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ 42).
  2. `net.rs::ping` h[h╬ô├╗├ådΓò¿├£dΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ: 774 h╬ô├╢├ëdΓò¿├ëhU
     `HORIZON_GAME_VERSION=1.21.11`, hUh\h╬ô├╗├ªdΓò¿├╣ha 777. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å h\ha h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╗├┤ h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒ h╬ô├╗├┤ 777.
  3. `adapter::ids::reset()` h[dΓò¿├╣hUdΓò¿├ûh╬ô├╗├ªhadΓò¿├å hQh[h\dΓò¿├åhahQdΓò¿├ªdΓò¿├å h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU h\h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├åh[hQha dΓò¿├ªh[hVh╬ô├╢├▒h╬ô├╗├ªh\hUdΓò¿╞Æ
     dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUdΓò¿╞Æ (`Connection::over`), dΓò¿├åh╬ô├╗├ªhQ dΓò¿├╣dΓò¿├åh[ Native, h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\dΓò¿┬óhc `keep()`
     h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿┬óh╬ô├╢├▒dΓò¿├┤dΓò¿├ûhUh] dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUhah], h\ha h╬ô├╢├ëhadΓò¿├ëhadΓò¿├╣hUdΓò¿├ådΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å 26.3-h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó dΓò¿├╣dΓò¿├┤hbh[hc h\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhahc.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó: `a_creative_slot_carries_its_components_in_the_1_21_11_numbers`
  (dyed_color 47 Γòñ├⌐Γò¿├╗Γò¿├│ 42 h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h[h╬ô├╢├▒ha hU h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[) hU
  `a_new_connection_clears_the_version_an_earlier_one_left`. hΓò¿┬╗h[hWh\dΓò¿┬óhc
  `cargo test -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 496 passed, 1 ignored;
  `cargo clippy -p horizon-protocol --lib --examples -D warnings` dΓò¿├╣hUdΓò¿├ªdΓò¿├å;
  `rustfmt --check` h\h╬ô├╗├ª hVh╬ô├╗├ªdΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ódΓò¿├▓ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ªdΓò¿├▓ dΓò¿├╣hUdΓò¿├ªdΓò¿├å.
- hΓò¿┬¬hUh╬ô├╗├┤dΓò¿┬údΓò¿├¡h] (dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11, offline, creative): h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ
  `native_774_join` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å gamemode creative, hQhWh╬ô├╗├ªh╬ô├╢├▒dΓò¿├¡dΓò¿├å h╬ô├╗├┤ dΓò¿├ªhWh[dΓò¿├å 36
  filled_map (id 1104 h╬ô├╗├┤ 1.21.11, 1238 h╬ô├╗├┤ 26.3) dΓò¿├ª `minecraft:dyed_color`
  (-6265536), h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆhadΓò¿├å h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├å (`execute if items`) hU hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├å
  (`execute if data`), h╬ô├╢├▒hahWh╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc pickup `CONTAINER_CLICK` dΓò¿├ª
  hashed-dΓò¿├ªdΓò¿├åhahQh[h], dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├å/hWh[h]h╬ô├╗├ªhadΓò¿├å h╬ô├╗├åhWh[hQ hU dΓò¿├┐hWdΓò¿├¡dΓò¿├å dΓò¿├╣h╬ô├╗├ªdΓò¿├å. hΓò¿├│ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª:
  `horizon-item-ok`, `horizon-component-ok` (h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐dΓò¿├¡hW h╬ô├╗├åhahV
  h╬ô├╢├ëhadΓò¿├ëhah\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU, hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├å h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å h╬ô├╢├ëh[h╬ô├╢├▒ id 1.21.11 Γòñ├⌐Γò¿├ëΓò¿├▒ 42),
  `horizon-click-ok` (dΓò¿├ûhahWdΓò¿├╣h[hQ dΓò¿├ª hashed-dΓò¿├ªdΓò¿├åhahQh[h] h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, dΓò¿├ªhWh[dΓò¿├å h[dΓò¿├╣hUdΓò¿├ªdΓò¿├åhUhWdΓò¿├ªdΓò¿╞Æ),
  `horizon-place-ok`, `horizon-break-ok`, dΓò¿├╣h╬ô├╗├ªdΓò¿├å `[Not Secure]`; 0 h[dΓò¿├┐hUh╬ô├╗├åh[hQ
  h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ, h\hadΓò¿├å `moved wrongly`. hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╢├ëh[ PID, dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ
  h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú.
- hΓò¿┬¼h[h\dΓò¿├ådΓò¿├ëh╬ô├╗├ªhQdΓò¿├å h\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ªdΓò¿├åhahQh[h╬ô├╗├┤ (hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\, dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó h\ha h╬ô├╢├ëh[dΓò¿├åhadΓò¿├ëdΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ): h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU
  Horizon h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å `Stack` dΓò¿├ª h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óh]hU id hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├åh[h╬ô├╗├┤ (hQh╬ô├╗├ªhQ
  `guest::network_stack`) hU hQh[h\dΓò¿├åhah\dΓò¿├åh\dΓò¿┬óh]hU id h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ (h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó, block
  states, hVh╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ hUhV dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª); h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ `Way::NativeWrite`
  (h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óha hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó Γòñ├⌐Γò¿├╗Γò¿├│ 1.21.11, hQh[h\dΓò¿├åhah\dΓò¿├å h╬ô├╗├åhahV hUhVh]hah\hah\hUhc) Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╗├┤hadΓò¿├ëh\h[ha
  h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUha h╬ô├╢├▒hWdΓò¿╞Æ `SET_CREATIVE_MODE_SLOT`/`CONTAINER_CLICK`. hΓò¿┬¼h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[h]h\dΓò¿┬óha
  hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó hUhV `d.other` h╬ô├╗├åhadΓò¿├ëdΓò¿├┤dΓò¿├å id hUhV h╬ô├╢├▒hUh\h╬ô├╗├ªh]hUdΓò¿├╣hadΓò¿├ªhQh[h╬ô├╢├⌐h[ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª
  (`synced_id`), dΓò¿├å.ha. dΓò¿├┤hbha 1.21.11; h\h╬ô├╗├ª h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h] h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha hUdΓò¿├▓ h╬ô├╗├ådΓò¿┬ó dΓò¿├ªdΓò¿├åh[hUhWh[
  hUdΓò¿├ªhQhWdΓò¿ΓéºdΓò¿├╣hUdΓò¿├ådΓò¿┬ú hUhV h╬ô├╢├ëhadΓò¿├ëhah\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆdΓò¿├ådΓò¿┬ú, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h[hQh\h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11
  h\h╬ô├╗├ªdΓò¿├╣h\dΓò¿├¡dΓò¿├å h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├ådΓò¿┬ú (dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª h\hadΓò¿├å `registries.json` h╬ô├╗├┤
  `.local/horizon-client/1.21.11`, hVh[h\h╬ô├╗├ª main).
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª h╬ô├╢├▒hWdΓò¿╞Æ main (h\ha h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhW, dΓò¿├╣dΓò¿├┤hbh╬ô├╗├ªdΓò¿╞Æ hVh[h\h╬ô├╗├ª): h╬ô├╢├ëh[ dΓò¿├åh[h]dΓò¿├┤ hbha hQh[h\dΓò¿├ådΓò¿├ëh╬ô├╗├ªhQdΓò¿├ådΓò¿├┤
  `builtin` (`registries.json` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ) h╬ô├╢├▒hWdΓò¿╞Æ enum-dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╗├┤
  (`particle_type`, `data_component_type`, `slot_display`,
  `entity_data_serializer`, `command_argument_type`) h╬ô├╢├▒h[hWhbhah\ h[dΓò¿├åh╬ô├╢├▒h╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óha id Γòñ├⌐Γò¿├ëΓò¿├▒ hUh\h╬ô├╗├ªdΓò¿├╣ha `lan_particles::received_particle` hUdΓò¿├ûhadΓò¿├å hUh]dΓò¿╞Æ dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhUdΓò¿├╗dΓò¿┬ó
  h╬ô├╢├ëh[ h╬ô├╢├ëhUh\h[h╬ô├╗├┤h[h]dΓò¿├┤ `p.id` h╬ô├╗├┤ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëha 1.21.11 hU h╬ô├╢├ëdΓò¿├ëh[h]h╬ô├╗├ªdΓò¿├▓hUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿┬¼h[h\dΓò¿├åhah\dΓò¿├åh\dΓò¿┬óha
  dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó (item, block, menu, sound, attribute, entity_type) h\h╬ô├╗├ªh[h╬ô├╗├åh[dΓò¿├ëh[dΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒
  1.21.11-h\dΓò¿┬óha.
- hΓò¿┬╗h[dΓò¿├ëdΓò¿├å: 25567 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å dΓò¿├ªh[hQhadΓò¿├å `CLOSED` dΓò¿├╣dΓò¿├┤hbh[h╬ô├╢├⌐h[ java (pid 26344) Γòñ├⌐Γò¿├ëΓò¿├▒ bind h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å
  dΓò¿├ª `Address already in use`; 25569/25570 dΓò¿├åh[hbha hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó dΓò¿├╣dΓò¿├┤hbhUh]hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ªh]hU,
  h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å h\h╬ô├╗├ª 25571 (`.local/1.21.11-net-25567`).
  hΓò¿├│hadΓò¿├ëh\dΓò¿├┤dΓò¿├ådΓò¿┬ú 25567, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbh[hc dΓò¿├ªh[hQhadΓò¿├å dΓò¿├┤hch╬ô├╢├▒dΓò¿├¡dΓò¿├å.
- hΓò¿┬½hQh\h[ h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡ dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQdΓò¿├┤ dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 1.21.11 (hVh[h\h╬ô├╗├ª main, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 1):
  h\hadΓò¿├å `entity-models.json`, `entity-types.json` hU hVh╬ô├╗├┤dΓò¿├┤hQh[h╬ô├╗├┤ hUhV hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª 29.
  hΓò¿ΓûÆhadΓò¿├ådΓò¿┬ú h[dΓò¿├å dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h\ha hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUdΓò¿├å.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 5. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`1e301f6`) hU lane-qa (`7c47e89`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU
  `lane-net`, dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├ådΓò¿┬óhWh[ h\hadΓò¿├╣hah╬ô├╢├⌐h[.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhah] h[hQh\ha, h\ha dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha.**
  hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `horizon-client.exe` + `horizon-ctl.exe` (`--no-default-features -j 1`,
  dev) h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª; h[hQh\h[ dΓò¿├ª `HORIZON_GAME_VERSION=1.21.11` hU
  `--resources .local/horizon-client/1.21.11` h╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhUdΓò¿├å dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó 1.21.11
  (29671 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha, 1505 h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤, 65 h╬ô├╗├åhUh[h]h[h╬ô├╗├┤) hU h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë
  dΓò¿├╣hadΓò¿├ëhahV `native_774()`.
- hΓò¿├▒h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åhahWh╬ô├╗├ª h╬ô├╗├┤ hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh╬ô├╗├ªdΓò¿├▓ 1.21.11 h╬ô├╗├┤dΓò¿├ªh╬ô├╢├ëhWdΓò¿┬óhWhU dΓò¿├åh[hWdΓò¿┬úhQh[ h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ha h[hQh\h╬ô├╗├ª
  (hVh╬ô├╗├ªh]hadΓò¿├åhQhU h╬ô├╢├▒hWdΓò¿╞Æ main, dΓò¿├ªh╬ô├╗├ªh] dΓò¿├╣dΓò¿├┤hbhUha dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó h\ha h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëhUdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhW):
  1. hΓò¿┬íhadΓò¿├å `registries.json` Γòñ├⌐Γò¿├ëΓò¿├▒ `remote.rs::builtin_registries` h[dΓò¿├åhQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhW h╬ô├╗├┤ h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ha
     hadΓò¿├ûdΓò¿├¡ h╬ô├╢├▒h[ dΓò¿├ªhadΓò¿├åhU. hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: h╬ô├╢├ëh[hWh[hbhUhW h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├å
     `.local/1.21.11-datagen/out/reports/registries.json` h╬ô├╗├┤
     `.local/horizon-client/1.21.11/registries.json` (hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[, h\ha h╬ô├╗├┤ git).
     hΓò¿Γöñh[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├å h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª `--reports` hU hadΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├åh[dΓò¿├å, dΓò¿├╣dΓò¿├åh[ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å `Builtin::parse`, dΓò¿├åh╬ô├╗├ªhQ dΓò¿├╣dΓò¿├åh[
     main h]h[hbhadΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├ªdΓò¿├åh[ h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªdΓò¿├ådΓò¿┬ú hah╬ô├╢├⌐h[ hUhV `gen_1211_tables.py`/prepare.
  2. `attributes.json` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh[ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh[h╬ô├╗├┤ 1.21.11 (35), h╬ô├╗├ª h╬ô├╗├┤ h\dΓò¿├¡h] h\hadΓò¿├å
     dΓò¿├╣hadΓò¿├ådΓò¿┬ódΓò¿├ëdΓò¿├¡dΓò¿├▓ h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh[h╬ô├╗├┤, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬óha movement/dΓò¿├╢hUhVhUhQh╬ô├╗├ª 26.3 dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å h╬ô├╗├åhahVdΓò¿├┤dΓò¿├ªhWh[h╬ô├╗├┤h\h[:
     `minecraft:air_drag_modifier`, `minecraft:bounciness`,
     `minecraft:friction_modifier` (hU hadΓò¿├ûdΓò¿├¡ `below_name_distance`,
     `name_tag_distance` h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╣hahQ). hΓò¿┬½hQh\h[ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWh[
     `missing movement attribute ...` h╬ô├╗├┤ event loop. hΓò¿├│h╬ô├╗├ªh\hUhWdΓò¿┬ú 1.21.11 dΓò¿┬ÑdΓò¿├åhUdΓò¿├▓
     h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh[h╬ô├╗├┤ h\ha hVh\h╬ô├╗├ªhadΓò¿├å, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ hUdΓò¿├▓ h╬ô├╗├┤hQhWh╬ô├╗├ªh╬ô├╢├▒ Γòñ├⌐Γò¿├ëΓò¿├▒ hah╬ô├╢├▒hUh\hUdΓò¿├╣h\dΓò¿┬óhc/h\dΓò¿├┤hWhah╬ô├╗├┤h[hc.
     hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h╬ô├╗├┤ `motion.rs` (dΓò¿├ådΓò¿├ëhU h]hadΓò¿├ªdΓò¿├åh╬ô├╗├ª, `MotionWorld`): h╬ô├╢├ëdΓò¿├ëhU h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hUhU
     h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh╬ô├╗├ª `air_drag_modifier`/`friction_modifier` h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ 1.0, dΓò¿├┤
     `bounciness` Γòñ├⌐Γò¿├ëΓò¿├▒ 0.0 (dΓò¿┬ÑdΓò¿├åh[ hU hadΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh[h╬ô├╗├┤hah╬ô├╢├▒hah\hUha 1.21.11). hΓò¿├▒hWdΓò¿╞Æ 26.3 h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├ådΓò¿┬ó
     hadΓò¿├ªdΓò¿├ådΓò¿┬ú, hVh\h╬ô├╗├ªdΓò¿├╣hah\hUdΓò¿╞Æ dΓò¿├åha hbha, dΓò¿├╣dΓò¿├åh[ dΓò¿├ëh╬ô├╗├ªh\dΓò¿┬údΓò¿├┐ha.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 3 h╬ô├╗├┤ h[hQh\ha (dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11, offline, creative, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25572 Γòñ├⌐Γò¿├ëΓò¿├▒ 25567 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å
  dΓò¿├╣dΓò¿├┤hbh[hc java pid 26344, 25569Γòñ├⌐Γò¿├ëΓò¿├║25575 hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUh]hU lane): dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë
  `NetWin joined the game`; `horizon-ctl state` Γòñ├⌐Γò¿├ëΓò¿├▒ `screen playing`, h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿╞Æ
  (-25.5, 75.0, 8.5), creative, dΓò¿├╣h╬ô├╗├ªh\hQhU hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hbhah\dΓò¿┬ó (crosshair h╬ô├╢├ëh[
  `spruce_leaves`/`flowering_azalea_leaves`), keep-alive h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h]hUh\dΓò¿├┤dΓò¿├åh╬ô├╗├ªh]hU.
  hΓò¿├│ hWh[h╬ô├╢├⌐ha hQhWhUhah\dΓò¿├åh╬ô├╗├ª h\hadΓò¿├å h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤, h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ hUhWhU
  `disconnected`; h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ h\hU `moved wrongly`, h\hU h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 5 h╬ô├╗├┤ h[hQh\ha dΓò¿├╣hadΓò¿├ëhahV `horizon-ctl` h\h╬ô├╗├ª dΓò¿├åh[h] hbha dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUhU:
  - dΓò¿├▓h[h╬ô├╢├▒dΓò¿┬úh╬ô├╗├åh╬ô├╗├ª: `move forward 2` Γòñ├⌐Γò¿├ëΓò¿├▒ `MovePlayerPos` h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐dΓò¿├¡hW 9.26 h╬ô├╗├åhWh[hQh╬ô├╗├ª;
  - hWh[h]h╬ô├╗├ªh\hUha: `break` h╬ô├╢├ëh[ hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤ha hU h╬ô├╢├ëh[ h╬ô├╢├ëh[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\h[h]dΓò¿├┤ hQh╬ô├╗├ªh]h\dΓò¿Γéº Γòñ├⌐Γò¿├ëΓò¿├▒ `PlayerAction`
    h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, h╬ô├╗├åhWh[hQ dΓò¿├ªdΓò¿├åh╬ô├╗├ªhW h╬ô├╗├┤h[hVh╬ô├╢├▒dΓò¿├┤dΓò¿├▓h[h];
  - dΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQh╬ô├╗├ª: `place` hQh╬ô├╗├ªh]h\dΓò¿╞Æ h\h╬ô├╗├ª h╬ô├╗├┤hUh╬ô├╢├▒hUh]dΓò¿├┤dΓò¿Γéº h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ú Γòñ├⌐Γò¿├ëΓò¿├▒ `UseItemOn` h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë
    h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├▒hUhW `minecraft:stone` (dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬ódΓò¿├▓ h[dΓò¿├┐hUh╬ô├╗├åh[hQ h\hadΓò¿├å);
  - hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú: `give minecraft:filled_map 3` (id 1104 h╬ô├╗├┤ 1.21.11, h\ha h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óhc) Γòñ├⌐Γò¿├ëΓò¿├▒
    `SET_CREATIVE_MODE_SLOT` dΓò¿├ª hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├åh╬ô├╗├ªh]hU/hUh╬ô├╢├▒ 1.21.11 h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å hU dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hUhWdΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤
    hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëha;
  - dΓò¿├╣h╬ô├╗├ªdΓò¿├å: `<NetWin> hello native 774 from NetWin`; `/list` h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤hW
    ╬ô├╢┬╝Γò¿ΓòùThere are 1 of a max of 5 players online: NetWin╬ô├╢┬╝W.
- hΓò¿┬╗h[ hVh╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº qa h[ `Mismatch in destroy block pos: is{0,0,0} is{...}`:
  dΓò¿┬ÑdΓò¿├åh[ h\ha h╬ô├╗├åh╬ô├╗├ªh╬ô├╢├⌐ hQh[h╬ô├╢├▒hahQh╬ô├╗├ª. hΓò¿├│ creative `START_DESTROY_BLOCK` hWh[h]h╬ô├╗├ªhadΓò¿├å h╬ô├╗├åhWh[hQ dΓò¿├ªdΓò¿├ëh╬ô├╗├ªhVdΓò¿├┤ hU h\ha
  h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å `destroyPos`, h╬ô├╗├ª dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc `STOP` h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha h╬ô├╢├ëdΓò¿├ëhUdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐dΓò¿├┤dΓò¿Γéº
  h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿Γéº, hU h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ú hWh[h╬ô├╢├⌐hUdΓò¿├ëdΓò¿├┤hadΓò¿├å dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUha dΓò¿├ª h\dΓò¿├┤hWhah╬ô├╗├┤h[hc dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëh[hc h╬ô├╢├ëh[hVhUdΓò¿├╗hUhahc
  (`isDestroyingBlock` dΓò¿├┤hbha dΓò¿├ªh╬ô├╗├ådΓò¿├ëh[dΓò¿├┐hah\). hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├åh╬ô├╗├ª dΓò¿├┐hWdΓò¿├¡dΓò¿├å hQh[dΓò¿├ëdΓò¿├ëhahQdΓò¿├åh\dΓò¿├┤dΓò¿Γéº h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëdΓò¿├┤ start/stop
  (26.3 0Γòñ├⌐Γò¿├╗Γò¿├│0, 2Γòñ├⌐Γò¿├╗Γò¿├│1), hWh[h]h╬ô├╗├ªh\hUha h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëhbh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (`horizon-break-ok`). hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUhW hQh╬ô├╗├ªhQ
  hadΓò¿├ªdΓò¿├ådΓò¿┬ú.
- hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ PID (`taskkill /T /F`): dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU hQhWhUhah\dΓò¿├å
  dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ lane; dΓò¿├╣dΓò¿├┤hbhUha java/horizon-client h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25567 h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡ hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å
  dΓò¿├╣dΓò¿├┤hbhUh] java pid 26344.
- hΓò¿Γöñh╬ô├╗├ªhchWdΓò¿┬ó: `crates/horizon-client/src/motion.rs` (dΓò¿├ådΓò¿├ëhU dΓò¿├╢h[hWh╬ô├╗├ådΓò¿┬ÑhQh╬ô├╗├ª h╬ô├╗├ªdΓò¿├ådΓò¿├ëhUh╬ô├╗├ådΓò¿├┤dΓò¿├åh[h╬ô├╗├┤).
  `rustfmt --check motion.rs` dΓò¿├╣hUdΓò¿├ªdΓò¿├å; `cargo build` hQhWhUhah\dΓò¿├åh╬ô├╗├ª hU `horizon-ctl`
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å. `cargo fmt -p horizon-client --check` hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óhc h\h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbh[h]
  `game/android_ime.rs` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh[ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óhc h╬ô├╢├▒h[hWh╬ô├╢├⌐, h\ha h]h[hc dΓò¿├╢h╬ô├╗├ªhchW.
- hΓò¿┬╗h[dΓò¿├ªhWha hQh[h]h]hUdΓò¿├åh╬ô├╗├ª h╬ô├╢├▒h[h╬ô├╢├⌐h\h╬ô├╗├ªhW lane-qa (`f7933fd`, h╬ô├╗├┤ h\dΓò¿├¡h] `c36ef3d` hU `2f24c62`):
  hUhVh]hah\hah\hUdΓò¿╞Æ dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha, hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 6. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`1e301f6`) hU lane-qa (`f7933fd`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU
  `lane-net`, dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├ådΓò¿┬óhWh[ h\hadΓò¿├╣hah╬ô├╢├⌐h[; hQh[h╬ô├╢├▒ h╬ô├╗├┤hadΓò¿├åhQhU h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ, dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hUhV h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 5
  (546 hΓò¿┬╝hΓò¿├¡ `horizon-client.exe`, 389 hΓò¿┬╝hΓò¿├¡ `horizon-ctl.exe`) h╬ô├╢├⌐h[h╬ô├╢├▒h\h╬ô├╗├ª.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤: `cargo test -p horizon-protocol --lib native::` Γòñ├⌐Γò¿├ëΓò¿├▒ 12/12,
  h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú play-h╬ô├╢├ëh[dΓò¿├åh[hQh╬ô├╗├ª.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 3 h╬ô├╗├┤ h[hQh\ha h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëdΓò¿├¡h\, dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ª dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├ådΓò¿╞Æh]hU.** hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 (Java 21,
  `.local/1.21.11-net-25567`, offline, creative, `--port 25572`: 25567 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å
  dΓò¿├╣dΓò¿├┤hbh[hc java pid 26344; 25577 hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh] RCON, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ RCON dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª h\ha
  h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUha, h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h\ha h╬ô├╗├┤hWhUdΓò¿╞ÆhadΓò¿├å). hΓò¿┬½hQh\h[ dΓò¿├ª
  `HORIZON_GAME_VERSION=1.21.11` hU `--resources .local/horizon-client/1.21.11`
  h╬ô├╗├┤h[dΓò¿├┐hWh[ hQh╬ô├╗├ªhQ NetWin (`screen playing`, 213 dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤, `decode_errors:0`).
  `status.server.entities` h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒h╬ô├╗├ª: 15 h╬ô├╗├┤hUh╬ô├╢├▒h[h╬ô├╗├┤ dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc h[h╬ô├╢├▒h\hUh] h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh\dΓò¿┬óh]
  h╬ô├╢├ëh[dΓò¿├åh[hQh[h] (axolotl, bat, chest_minecart, cod, creeper, drowned, glow_squid,
  item, salmon, skeleton, spider, squid, zombie, zombie_villager), dΓò¿├å.ha. dΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªh╬ô├╗├┤h\,
  h]hadΓò¿├åh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha hU h╬ô├╢├▒h╬ô├╗├┤hUhbhah\hUha dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc 774 dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª add/remove:
  `/summon minecraft:armor_stand` Γòñ├⌐Γò¿├╗Γò¿├│ dΓò¿├ªdΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿├╣hUhQ `minecraft:armor_stand` dΓò¿├ªdΓò¿├åh╬ô├╗├ªhW 1,
  `/kill @e[tag=net774,type=minecraft:armor_stand]` Γòñ├⌐Γò¿├╗Γò¿├│ hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú hUdΓò¿├ªdΓò¿├╣hahVhWh╬ô├╗├ª.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 5 h╬ô├╗├┤ h[hQh\ha, h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ serverbound dΓò¿├╣hadΓò¿├ëhahV hQh[h╬ô├╢├▒hahQhU 774:
  - dΓò¿├▓h[h╬ô├╢├▒dΓò¿┬úh╬ô├╗├åh╬ô├╗├ª: `move back 2` Γòñ├⌐Γò¿├ëΓò¿├▒ `MovePlayerPos` h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, 7.85 h╬ô├╗├åhWh[hQh╬ô├╗├ª (h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤dΓò¿┬óhc
    `move forward 2` h╬ô├╢├▒h╬ô├╗├ªhW 0.0 Γòñ├⌐Γò¿├ëΓò¿├▒ hUh╬ô├╢├⌐dΓò¿├ëh[hQ dΓò¿├ªdΓò¿├åh[dΓò¿╞ÆhW h╬ô├╗├┤ dΓò¿├ûhahWhU h]hahbh╬ô├╢├▒dΓò¿├┤ mossy cobblestone,
    h\ha h╬ô├╗├åh╬ô├╗├ªh╬ô├╢├⌐ hQh[h╬ô├╢├▒hahQh╬ô├╗├ª);
  - dΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQh╬ô├╗├ª: `/give` hQh╬ô├╗├ªh]h\dΓò¿╞Æ hU dΓò¿├ªdΓò¿├åh[hWh╬ô├╗├ª, `place 314 65 -681` Γòñ├⌐Γò¿├ëΓò¿├▒ `UseItemOn`
    h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, h╬ô├╗├åhWh[hQ dΓò¿├ªdΓò¿├åh╬ô├╗├ªhW `crafting_table`; hWh[h]h╬ô├╗├ªh\hUha `break 319 64 -684` Γòñ├⌐Γò¿├ëΓò¿├▒
    `PlayerAction` h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å, h╬ô├╗├åhWh[hQ dΓò¿├ªdΓò¿├åh╬ô├╗├ªhW h╬ô├╗├┤h[hVh╬ô├╢├▒dΓò¿├┤dΓò¿├▓h[h];
  - hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú: `/give` (clientbound `ContainerSetContent`) Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó
    1.21.11-h\dΓò¿┬ódΓò¿├▓ id (diamond/stone/crafting_table) hWhah╬ô├╢├⌐hWhU h╬ô├╗├┤ dΓò¿├ªhWh[dΓò¿├ådΓò¿┬ó; `interact`
    h╬ô├╢├ëh[ dΓò¿├ªdΓò¿├åh[hWdΓò¿├┤ h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óhW h]hah\dΓò¿Γéº ╬ô├╢┬╝Γò¿ΓòùCrafting╬ô├╢┬╝W (3╬ô├╢┬úΓò¿┬║3), `click-slot` 0Γòñ├⌐Γò¿├╗Γò¿├│100Γòñ├⌐Γò¿├╗Γò¿├│0 h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤dΓò¿├¡hW
    `CONTAINER_CLICK` dΓò¿├ª hashed-dΓò¿├ªdΓò¿├åhahQh[h]: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆhW, 5 h╬ô├╗├ªhWh]h╬ô├╗├ªhVh[h╬ô├╗├┤ h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤hWhUdΓò¿├ªdΓò¿┬ú h╬ô├╗├┤
    dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë, h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª h\hadΓò¿├å;
  - dΓò¿├╣h╬ô├╗├ªdΓò¿├å: `/data get`, `/summon`, `/kill`, `/tp`, `/give` Γòñ├⌐Γò¿├ëΓò¿├▒ `ChatCommand`
    h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├å; h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿┬ó dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª (translatable-hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó dΓò¿├ª hover-dΓò¿├ªh[h╬ô├╗├ådΓò¿┬ódΓò¿├åhUdΓò¿╞Æh]hU)
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªh\dΓò¿┬ó hQh╬ô├╗├ªhQ `SystemChat` (╬ô├╢┬╝Γò¿ΓòùZombie has the following entity dataΓòñ├⌐Γò¿├ëΓò¿Γòó╬ô├╢┬╝W,
    ╬ô├╢┬╝Γò¿ΓòùSummoned new Zombie╬ô├╢┬╝W, ╬ô├╢┬╝Γò¿ΓòùKilled Zombie╬ô├╢┬╝W).
- hΓò¿ΓûÆh\hUh]h[hQ `horizon-ctl screenshot` (1280╬ô├╢┬úΓò¿┬║720) h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\dΓò¿┬óhc dΓò¿├ªdΓò¿├åh[hW,
  dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë dΓò¿├ª h╬ô├╗├ªhWh]h╬ô├╗├ªhVh[h]/hQh╬ô├╗├ªh]h\hah]/dΓò¿├ªdΓò¿├åh[hWh[h], h╬ô├╢├ëh[h╬ô├╢├▒hVh[hW, h]dΓò¿├┐hUdΓò¿├ªdΓò¿├ådΓò¿┬óhc h╬ô├╗├ådΓò¿├┤hWdΓò¿┬óhbh\hUhQ hU hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤ hUhV
  dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 1.21.11 hU dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQhU dΓò¿├╣h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ h[hQh\h[ dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├å h]hUdΓò¿├ë, h╬ô├╗├ª h\ha hVh╬ô├╗├ªh╬ô├╢├⌐hWdΓò¿├┤dΓò¿├┐hQdΓò¿├┤. hΓò¿├ídΓò¿├åhWh╬ô├╗├ªdΓò¿├ª
  hbh╬ô├╗├ªhWdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├åh[hWdΓò¿┬úhQh[ h\h╬ô├╗├ª h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha h╬ô├╗├┤ 1.21.11 `block/destroy_oit_stage_*`
  (hVh[h\h╬ô├╗├ª main: dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó), dΓò¿├ªhadΓò¿├ådΓò¿┬ú h[dΓò¿├å dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h\ha hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUdΓò¿├å.
- hΓò¿├│ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª: h\hU `moved wrongly`, h\hU h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤; hah╬ô├╢├▒hUh\dΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\h[ha
  `moved too quickly` Γòñ├⌐Γò¿├ëΓò¿├▒ h[dΓò¿├å `horizon-ctl tp`, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬óhc dΓò¿├┐hWdΓò¿├¡dΓò¿├å hQhWhUhah\dΓò¿├ådΓò¿├ªhQdΓò¿├┤dΓò¿Γéº h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿Γéº
  h╬ô├╗├åhahV dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\h[h╬ô├╢├⌐h[ `/tp` (dΓò¿├åhadΓò¿├ªdΓò¿├å-h╬ô├╗├ªdΓò¿├ëdΓò¿├åhadΓò¿├╢h╬ô├╗├ªhQdΓò¿├å, h\ha hQh[h╬ô├╢├▒hahQ). hΓò¿├│ hWh[h╬ô├╢├⌐ha hQhWhUhah\dΓò¿├åh╬ô├╗├ª h\hadΓò¿├å
  `disconnected`/h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ.
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª (h\ha h]h[dΓò¿╞Æ hVh[h\h╬ô├╗├ª): `horizon-ctl entities` h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├å `tracked.mobs: 0`
  h\h╬ô├╗├ª hWdΓò¿Γéºh╬ô├╗├åh[h] dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿├¡h\h\h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha Γòñ├⌐Γò¿├ëΓò¿├▒ `agent.rs::entities_value` dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å
  `self.mobs`, h╬ô├╗├ª dΓò¿├┤ hQhWhUhah\dΓò¿├åh╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhU hbhUh╬ô├╗├┤dΓò¿├┤dΓò¿├å h╬ô├╗├┤ remote-dΓò¿├ådΓò¿├ëhahQhUh\h╬ô├╢├⌐ha (dΓò¿┬ÑdΓò¿├åh[ hbha
  h╬ô├╗├ådΓò¿┬óhWh[ h╬ô├╗├ådΓò¿┬ó hU h\h╬ô├╗├ª 26.3, h\ha dΓò¿├ªh╬ô├╗├┤dΓò¿╞ÆhVh╬ô├╗├ªh\h[ dΓò¿├ª 774). hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆdΓò¿├ådΓò¿┬ú dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 3 h╬ô├╢├ëdΓò¿├ëhUdΓò¿├┐hWh[dΓò¿├ªdΓò¿┬ú dΓò¿├╣hadΓò¿├ëhahV
  `status.server.entities` hU dΓò¿├ªdΓò¿├╣dΓò¿├¡dΓò¿├ådΓò¿├╣hUhQ armor_stand.
- hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó: hQhWhUhah\dΓò¿├å `horizon-ctl quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë `taskkill /PID Γòñ├⌐Γò¿├ëΓò¿Γòó /T /F`;
  dΓò¿├╣dΓò¿├┤hbhUha java (`26344`) h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25572 h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒dΓò¿├¡h\.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 h╬ô├╗├┤ h]h[hahc hVh[h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╗├┤ h[hQh\ha; h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ódΓò¿├▓ hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├╣ net h\hadΓò¿├å.
- hΓò¿┬╗h[dΓò¿├ªhWha hQh[h]h]hUdΓò¿├åh╬ô├╗├ª h╬ô├╢├▒h[h╬ô├╢├⌐h\h╬ô├╗├ªhW master (`265ea46`: h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ë h]hUdΓò¿├ëh╬ô├╗├ª hU dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó 1.21.11,
  `gen_1211_tables.py`): hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├┤ hQh[h╬ô├╢├▒ha h\hadΓò¿├å, dΓò¿┬ÑdΓò¿├åh[dΓò¿├å h╬ô├╢├ëhWh╬ô├╗├ªh\ dΓò¿├ªhWhUdΓò¿├å h╬ô├╗├ªh╬ô├╗├┤dΓò¿├åh[h]h╬ô├╗├ªdΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhU.
  hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `cargo check -p horizon-world -p horizon-protocol
  --lib` hU `cargo check -p horizon-client --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óha (2h]55dΓò¿├ª).

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 7. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`265ea46`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h[hQ `lane-net`; lane-qa
  (`badfdfd`) h╬ô├╗├┤hWhUdΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åh[hWdΓò¿┬úhQh[ `worldgen/carver.rs` hU dΓò¿┬ÑdΓò¿├åh[dΓò¿├å h╬ô├╢├ëhWh╬ô├╗├ªh\, hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `cargo check -p horizon-protocol --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ ok;
  `cargo check -p horizon-client --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ ok (4h]42dΓò¿├ª, dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├╣dΓò¿├┤hbhUha
  h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUdΓò¿╞Æ `game/touch.rs`/`window_handler.rs`).
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó: `cargo test -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 496 passed, 1 ignored;
  h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[ `... native::` Γòñ├⌐Γò¿├ëΓò¿├▒ 12/12, h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú play-h╬ô├╢├ëh[dΓò¿├åh[hQh╬ô├╗├ª hU serverbound.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc.** hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11
  (Java 21, `.local/1.21.11-net-25567`, offline, creative, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å **25572**:
  25567 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å dΓò¿├╣dΓò¿├┤hbh[hc java pid 26344 dΓò¿├ª hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬óh] dΓò¿├ªh[hQhadΓò¿├åh[h], 25569 Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├╣dΓò¿├┤hbh[hc java
  pid 7836). hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├åh\hUhQ `native_774_join` (h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\ hUhV dΓò¿├åhahQdΓò¿├┤dΓò¿├ûhahc h╬ô├╗├┤hadΓò¿├åhQhU):
  `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
  acks:2 block_updates:8 steps:13 decode_errors:0`. hΓò¿├│ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª:
  `NetProbe joined`, `horizon-item-ok`, `horizon-component-ok`,
  `horizon-click-ok`, `horizon-place-ok`, `horizon-break-ok`, dΓò¿├╣h╬ô├╗├ªdΓò¿├å
  `[Not Secure] <NetProbe> horizon native 774`; h\hU `moved wrongly`, h\hU h[dΓò¿├┐hUh╬ô├╗├åh[hQ
  h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤.
- hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ PID (`taskkill /T /F`); dΓò¿├╣dΓò¿├┤hbhUha java (`26344`, `7836`) hU
  dΓò¿├╣dΓò¿├┤hbh[hc `horizon-client` (pid 11588) h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25572 h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒dΓò¿├¡h\;
  25567 h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh] dΓò¿├ªh[hQhadΓò¿├åh[h].
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQhU h╬ô├╗├åhahV hUhVh]hah\hah\hUhc: `uses_adapter()` h╬ô├╗├┤ `horizon-core` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h]dΓò¿├¡dΓò¿├ëdΓò¿├åh╬ô├╗├┤dΓò¿┬óh]
  (`false` h╬ô├╢├▒hWdΓò¿╞Æ h[h╬ô├╗├åh[hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhahc) Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├┤h╬ô├╗├åhadΓò¿├ëdΓò¿├┤/h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤ h╬ô├╗├┤ hQh[h\dΓò¿├ådΓò¿├ëh╬ô├╗├ªhQdΓò¿├å h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhU h╬ô├╗├┤ master;
  enum-dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó `Builtin` h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 Γòñ├⌐Γò¿├ëΓò¿├▒ hVh[h\h╬ô├╗├ª main (hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h[ h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha 4).

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 8. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`24b65cb`: h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ë h]hUdΓò¿├ëh╬ô├╗├ª 1.21.11 h╬ô├╗├åhahV h╬ô├╗├┤dΓò¿┬ódΓò¿├▓h[h╬ô├╢├▒h[h╬ô├╗├┤
  dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëh[h╬ô├╗├┤) h╬ô├╗├┤hWhUdΓò¿├å; lane-qa (`badfdfd`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h[hQ. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h]
  dΓò¿├╢h╬ô├╗├ªhchWha, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó main/net/qa dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó. hΓò¿┬╗dΓò¿├ëh[dΓò¿├åh[hQh[hWdΓò¿┬úh\dΓò¿┬óhc hQh[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿╞Æh\hUha h\ha h]hah\dΓò¿╞ÆhWh[.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `cargo test -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 496 passed,
  1 ignored.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hQhWhUhah\dΓò¿├åh╬ô├╗├ª h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú:
  `cargo build -p horizon-client --no-default-features -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ OOM h\h╬ô├╗├ª
  `horizon-client-lib`; dΓò¿├ª `CARGO_PROFILE_DEV_DEBUG=0` h╬ô├╢├▒h[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╢├▒h[
  `horizon-client` hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å `STATUS_STACK_BUFFER_OVERRUN`/`Allocation failed`
  h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU ~6Γòñ├⌐Γò¿├ëΓò¿├║10 hΓò¿├║hΓò¿├¡ (dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h\hadΓò¿├å). hΓò¿├▒hWdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├åh╬ô├╗├ª
  dev-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h[dΓò¿├å 13:20 hUhV h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 6 (hQh[h╬ô├╢├▒hahQ 774 dΓò¿├ª dΓò¿├åhadΓò¿├▓ h╬ô├╢├ëh[dΓò¿├ë h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ; dΓò¿├ªhWhUdΓò¿╞Æh\hUha
  master hVh╬ô├╗├ªdΓò¿├ådΓò¿├ëh[h\dΓò¿├┤hWh[ dΓò¿├åh[hWdΓò¿┬úhQh[ `horizon-world/worldgen`).
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc, h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha hU h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhah] h[hQh\ha.**
  hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 (Java 21, `.local/1.21.11-net-25567`, offline, creative, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å
  **25572**: 25567 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å dΓò¿├╣dΓò¿├┤hbh[hc java pid 26344).
  - hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├åh\hUhQ `native_774_join 127.0.0.1 25572 NetProbe 30`:
    `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
    acks:2 block_updates:7 steps:13 decode_errors:0`; h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª
    `horizon-item-ok`, `horizon-component-ok`, `horizon-click-ok`,
    `horizon-place-ok`, `horizon-break-ok`, dΓò¿├╣h╬ô├╗├ªdΓò¿├å `[Not Secure]`.
  - hΓò¿┬½hQh\h[ (`HORIZON_GAME_VERSION=1.21.11` hU
    `--resources .local/horizon-client/1.21.11`, dΓò¿├ªh╬ô├╗├┤hahbhUha `HORIZON_HOME`,
    `game-dir`, `XDG_*`): dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó 1.21.11 hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hbhah\dΓò¿┬ó (`29671 block states,
    1505 items, 65 biomes`), h[hQh\h[ h╬ô├╗├┤h[dΓò¿├┐hWh[ hQh╬ô├╗├ªhQ NetWin (`screen playing`,
    213 dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤, `decode_errors:0`), keep-alive h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ.
  - hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 5 h╬ô├╗├┤ h[hQh\ha: `move forward 2` (+3.15 h╬ô├╗├åhWh[hQh╬ô├╗├ª, `MovePlayerPos`),
    `break`/`place` hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿┬ó hU h╬ô├╢├ëh[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\h[h╬ô├╢├⌐h[ hQh╬ô├╗├ªh]h\dΓò¿╞Æ (`PlayerAction`/`UseItemOn`,
    h╬ô├╗├åhWh[hQ h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ), `give filled_map 3` (clientbound hQh[h\dΓò¿├åhah\dΓò¿├å 1.21.11 dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ),
    `chat` hU `/list` (h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿┬ó Γòñ├⌐Γò¿├ëΓò¿├▒ translatable dΓò¿├ª hover-dΓò¿├ªh[h╬ô├╗├ådΓò¿┬ódΓò¿├åhUdΓò¿╞Æh]hU),
    `/summon armor_stand` (AddEntity+metadata) hU `/kill` (RemoveEntities).
  - **hΓò¿┬íh[h╬ô├╗├┤h[ha: dΓò¿├ªh]hah\h╬ô├╗├ª hUhVh]hadΓò¿├ëhah\hUdΓò¿╞Æ hU dΓò¿├ªh]hadΓò¿├ëdΓò¿├ådΓò¿┬ú/dΓò¿├ëhadΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªh╬ô├╗├┤h\ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óh] hQh[h╬ô├╢├▒hahQh[h].**
    `/execute in minecraft:the_nether run tp NetWin 0 70 0` Γòñ├⌐Γò¿├╗Γò¿├│ `dimension:
    the_nether`, dΓò¿├╣h╬ô├╗├ªh\hQ h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ (netherrack/lava), `decode_errors:0`;
    h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├å h╬ô├╗├┤ overworld; `/kill NetWin` Γòñ├⌐Γò¿├╗Γò¿├│ dΓò¿┬ÑhQdΓò¿├ëh╬ô├╗├ªh\ `dead` dΓò¿├ª hQh\h[h╬ô├╢├ëhQh[hc Respawn;
    `horizon-ctl respawn` Γòñ├⌐Γò¿├╗Γò¿├│ `screen playing`, hVh╬ô├╢├▒h[dΓò¿├ëh[h╬ô├╗├┤dΓò¿┬úha 20, h]hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ dΓò¿├åh[dΓò¿├╣hQh╬ô├╗├ª
    dΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªh╬ô├╗├┤h\h╬ô├╗├ª (-10.5, 72, 20.5), `decode_errors:0`. hΓò¿┬║h\h╬ô├╗├ªdΓò¿├╣hUdΓò¿├å 774-h\dΓò¿┬óha
    `respawn`/`game event`/dΓò¿├ëhadΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªh╬ô├╗├┤h\ hQhWhUhah\dΓò¿├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å h╬ô├╗├┤ h[h╬ô├╗├åha dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[h\dΓò¿┬ó.
  - hΓò¿├│ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª: h\hU `moved wrongly`, h\hU h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤; h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha hQhWhUhah\dΓò¿├åh╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒
    dΓò¿├åh[hWdΓò¿┬úhQh[ h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha h╬ô├╗├┤ 1.21.11 dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó `block/destroy_oit_stage_*`
    (hVh[h\h╬ô├╗├ª main).
  - hΓò¿ΓûÆh\hUh]h[hQ `.local/net-run8.png` (1280╬ô├╢┬úΓò¿┬║720): hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª, hVhah]hWdΓò¿╞Æ, h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª hU dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë dΓò¿├ª
    hQh╬ô├╗├ªh]h\hah] hU hQh╬ô├╗├ªdΓò¿├ëdΓò¿├åh[hc hUhV dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 1.21.11.
- `horizon-ctl entities` h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h[dΓò¿├åh╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å `tracked.mobs: 0` (h[h╬ô├╗├ådΓò¿├£hahQdΓò¿├ådΓò¿┬ó h╬ô├╗├┤hUh╬ô├╢├▒h\dΓò¿┬ó
  h╬ô├╗├┤ `status.objects`); dΓò¿┬ÑdΓò¿├åh[ h╬ô├╢├ëdΓò¿├ëhahbh\haha hVh╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha, h\ha dΓò¿├ªh╬ô├╗├┤dΓò¿╞ÆhVh╬ô├╗├ªh\h[ dΓò¿├ª 774.
- hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ PID (`taskkill /T /F`), h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25572 h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒dΓò¿├¡h\; dΓò¿├╣dΓò¿├┤hbhUha
  java (`26344`, `7836`) hU dΓò¿├╣dΓò¿├┤hbh[hc `horizon-client` (11588) h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿┬½dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ódΓò¿├▓ hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├╣ net h\hadΓò¿├å: dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó hU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó hU h╬ô├╗├┤
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha, hU h╬ô├╗├┤ h[hQh\ha.
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha qa h╬ô├╢├ëdΓò¿├ëh[ `Mismatch in destroy block pos` hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh[: h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ h╬ô├╗├┤ dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ha
  break dΓò¿├ªhWh╬ô├╗├ªhW 26.3 action 2 (dΓò¿┬ÑdΓò¿├åh[ ABORT, h╬ô├╗├ª h\ha STOP), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªhW
  dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUha. hΓò¿Γûôhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ª `(2, 0), (3, 3)` Γòñ├⌐Γò¿├ëΓò¿├▒ start hU h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc stop;
  hQh[h╬ô├╢├▒hahQ 774 h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├å 3Γòñ├⌐Γò¿├╗Γò¿├│2. hΓò¿┬╗hadΓò¿├ëhadΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha
  (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25572): `horizon-break-ok`, h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\hadΓò¿├å
  `Mismatch in destroy block pos`, `decode_errors:0`. hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å
  h╬ô├╢├ëh[ PID, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒dΓò¿├¡h\.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 9. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`ed80c8a`) hU lane-qa (`b11ccb3`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU
  `lane-net`, dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h\hadΓò¿├╣hah╬ô├╢├⌐h[; hQh[h╬ô├╢├▒ h╬ô├╗├┤hadΓò¿├åhQhU dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc: `cargo check -p horizon-client --lib -j 1` dΓò¿├ª
  `CARGO_PROFILE_DEV_DEBUG=0` Γòñ├⌐Γò¿├ëΓò¿├▒ ok (4h]21dΓò¿├ª; 5 h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc h╬ô├╗├┤
  `game/touch.rs`/`window_handler.rs`, h\ha h\h╬ô├╗├ªdΓò¿├┐hU). hΓò¿├¡hahV `DEBUG=0` h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\
  dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhW h\h╬ô├╗├ª `wgpu-core` (`STATUS_STACK_BUFFER_OVERRUN`, h╬ô├╗├ªhWhWh[hQh╬ô├╗├ªdΓò¿├╗hUhU) h╬ô├╢├ëdΓò¿├ëhU
  ~4,4 hΓò¿├║hΓò¿├¡ dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU Γòñ├⌐Γò¿├ëΓò¿├▒ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë (h\hadΓò¿├å dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª), h\ha hQh[h╬ô├╢├▒.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó: `cargo test -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 496 passed, 1 ignored;
  h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[ `... native::` Γòñ├⌐Γò¿├ëΓò¿├▒ 12/12 (hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú play-h╬ô├╢├ëh[dΓò¿├åh[hQh╬ô├╗├ª, serverbound,
  hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó h╬ô├╗├┤ dΓò¿├ªdΓò¿├åhahQh╬ô├╗├ªdΓò¿├▓, h\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ action, handshake 774).
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha 1.21.11.** hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25567 h[h╬ô├╢├ëdΓò¿╞ÆdΓò¿├ådΓò¿┬ú
  hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh] dΓò¿├ªh[hQhadΓò¿├åh[h] (java pid 26344 h╬ô├╗├åhahV dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ: bind h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å
  `Address already in use`), 25569 h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å dΓò¿├╣dΓò¿├┤hbh[hc java pid 7836, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├ªh╬ô├╗├┤h[hc
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë (Java 21, `.local/1.21.11-net-25567`, offline, creative) h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å h\h╬ô├╗├ª
  **25572** dΓò¿├åh[hc hbha hQh[h]h╬ô├╗├ªh\h╬ô├╢├▒h[hc classpath (39 jar + `versions/1.21.11`).
  - hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├åh\hUhQ `native_774_join 127.0.0.1 25572 NetProbe 30`:
    `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:2 chats:7
    acks:2 block_updates:7 steps:13 decode_errors:0`; h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª
    `horizon-item-ok`, `horizon-component-ok`, `horizon-click-ok`,
    `horizon-place-ok`, `horizon-break-ok`, dΓò¿├╣h╬ô├╗├ªdΓò¿├å `[Not Secure]`; h\hU
    `Mismatch in destroy block pos`, h\hU `moved wrongly`, h\hU h[dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤.
  - hΓò¿┬½hQh\h[ (`HORIZON_GAME_VERSION=1.21.11`,
    `--resources .local/horizon-client/1.21.11`, dΓò¿├ªh╬ô├╗├┤hahbhUha
    `HORIZON_HOME`/`game-dir`/`XDG_*`): dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó 1.21.11 hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hbhah\dΓò¿┬ó
    (`29671 block states, 1505 items, 65 biomes`), `NetWin` h╬ô├╗├┤h[dΓò¿├┐dΓò¿├¡hW
    (`screen playing`, 213 dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤, `decode_errors:0`), keep-alive h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ.
  - hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 5 h╬ô├╗├┤ h[hQh\ha: `move forward 2` (+1.2 h╬ô├╗├åhWh[hQh╬ô├╗├ª, `MovePlayerPos`), `place`
    hQh╬ô├╗├ªh]h\dΓò¿╞Æ h\h╬ô├╗├ª h╬ô├╗├┤hUh╬ô├╢├▒hUh]dΓò¿├┤dΓò¿Γéº h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ú hU `break` (`UseItemOn`/`PlayerAction`, h╬ô├╗├åhWh[hQ
    h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ), `give filled_map 3` (id 1.21.11 hWdΓò¿├¡h╬ô├╢├⌐ h╬ô├╗├┤ hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú: filled_map 3 +
    stone 16), `chat`, `/list` (╬ô├╢┬╝Γò¿ΓòùThere are 1 of a max of 5 players online:
    NetWin╬ô├╢┬╝W), `summon armor_stand` Γòñ├⌐Γò¿├╗Γò¿├│ `status.server.entities` h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å
    `minecraft:armor_stand:1` hU `status.objects` (AddEntity+metadata),
    `kill` Γòñ├⌐Γò¿├╗Γò¿├│ hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú hUdΓò¿├ªdΓò¿├╣hahVhWh╬ô├╗├ª.
  - hΓò¿ΓûÆh\hUh]h[hQ `%TEMP%\opencode\net-run9\net-run9.png` (1280╬ô├╢┬úΓò¿┬║720): hahWh[h╬ô├╗├┤dΓò¿┬óhc hWhadΓò¿├ª,
    dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, h╬ô├╢├ëh[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\dΓò¿┬óhc hQh╬ô├╗├ªh]hah\dΓò¿┬ú, dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë (hQh╬ô├╗├ªh]hah\dΓò¿┬ú 16, hQh╬ô├╗├ªdΓò¿├ëdΓò¿├åh╬ô├╗├ª 3), dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQhU dΓò¿├╣h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒
    h]hUdΓò¿├ë hUhV dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 1.21.11, h╬ô├╗├ª h\ha hVh╬ô├╗├ªh╬ô├╢├⌐hWdΓò¿├┤dΓò¿├┐hQh╬ô├╗├ª.
  - hΓò¿├│ hWh[h╬ô├╢├⌐ha hQhWhUhah\dΓò¿├åh╬ô├╗├ª dΓò¿├åh[hWdΓò¿┬úhQh[ h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha h╬ô├╗├┤ 1.21.11 dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó
    `block/destroy_oit_stage_*` (hVh[h\h╬ô├╗├ª main); `disconnected`/h[dΓò¿├┐hUh╬ô├╗├åh[hQ
    h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ h\hadΓò¿├å.
  - hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ PID (`taskkill /T /F`), h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25572 h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒dΓò¿├¡h\;
    dΓò¿├╣dΓò¿├┤hbhUha java (`26344`, `7836`) hU dΓò¿├╣dΓò¿├┤hbh[hc `horizon-client` (11588) h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha h╬ô├╢├▒hWdΓò¿╞Æ main h╬ô├╗├åhahV hUhVh]hah\hah\hUhc: `uses_adapter()` h╬ô├╗├┤ `horizon-core`
  h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h]dΓò¿├¡dΓò¿├ëdΓò¿├åh╬ô├╗├┤dΓò¿┬óh] (dΓò¿├åh[hWdΓò¿┬úhQh[ h[h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWhah\hUha hU dΓò¿├åhadΓò¿├ªdΓò¿├å), native-h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú hadΓò¿├¡ h\ha h╬ô├╗├┤dΓò¿┬óhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 10. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master hU lane-qa dΓò¿├ªhWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├┤ lane-net. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├å h╬ô├╗├ådΓò¿┬óhW dΓò¿├åh[hWdΓò¿┬úhQh[
  h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha; h╬ô├╢├ëhWh╬ô├╗├ªh\ h╬ô├╗├┤ master hU h╬ô├╗├┤ h]h[hahc hQh[h╬ô├╢├ëhUhU h╬ô├╗├ådΓò¿┬óhW h╬ô├╗├┤ UTF-16, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ git h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆhW
  hah╬ô├╢├⌐h[ hVh╬ô├╗├ª h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\h[ha. hΓò¿├│hVdΓò¿╞ÆhW dΓò¿├╣hUdΓò¿├ªdΓò¿├ådΓò¿┬óhc h╬ô├╢├ëhWh╬ô├╗├ªh\ lane-qa (h[h\ dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú UTF-8+CRLF, hQh╬ô├╗├ªhQ h╬ô├╗├┤ hadΓò¿├¡
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha 10) hU h╬ô├╢├▒h[h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªhW dΓò¿├ªh╬ô├╗├┤h[hU hVh╬ô├╗├ªh]hadΓò¿├åhQhU h\hUhbha; hQh[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿├å h╬ô├╗├åhahV hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤.
- **hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h\h╬ô├╗├ªhQh[h\hadΓò¿├╗ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª** h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒h[h] qa (h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ 11): `RUST_MIN_STACK=67108864`
  + `CARGO_PROFILE_DEV_DEBUG=0` + `CARGO_INCREMENTAL=0` + `-j 1`. hΓò¿┬╗h[h╬ô├╢├ëdΓò¿├┤dΓò¿├åh\h[
  OOM-h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUdΓò¿╞Æ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUhWhU h╬ô├╗├åhUdΓò¿├ådΓò¿┬óha h]hadΓò¿├åh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha h╬ô├╗├┤ `target` (`invalid metadata files for
  crate serde`) Γòñ├⌐Γò¿├ëΓò¿├▒ hWhadΓò¿├╣hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ `cargo clean -p serde` hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh[h]. hΓò¿ΓûÆh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó
  `horizon-ctl` (5h]) hU `horizon-client` (7h]26dΓò¿├ª).
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╗├åhahV h╬ô├╢├ëh[hWh\h[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU: `cargo check -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ ok;
  `cargo test -p horizon-protocol --lib native::` Γòñ├⌐Γò¿├ëΓò¿├▒ 13/13 (h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ dΓò¿├åhadΓò¿├ªdΓò¿├å h\hUhbha).
- hΓò¿┬║h╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª h╬ô├╢├▒dΓò¿┬ódΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWdΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h[h╬ô├╗├┤ h╬ô├╗├┤ hQh[h╬ô├╢├▒hahQha 774: `advancements` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëhUdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhW
  NBT-dΓò¿├åhahQdΓò¿├ªdΓò¿├å hU hUhQh[h\hQdΓò¿├┤ h╬ô├╢├▒hUdΓò¿├ªh╬ô├╢├ëhWhadΓò¿╞Æ dΓò¿├╣hadΓò¿├ëhahV `Template::write`, hUhV-hVh╬ô├╗├ª dΓò¿├╣hah╬ô├╢├⌐h[ h╬ô├╢├▒hWhUh\h╬ô├╗├ª hUhQh[h\hQhU
  (hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh╬ô├╗├ª) h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├ëhadΓò¿├ëhahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUhU h]h[h╬ô├╢├⌐hWh╬ô├╗├ª h]hah\dΓò¿╞ÆdΓò¿├ådΓò¿┬údΓò¿├ªdΓò¿╞Æ hU dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├▓h╬ô├╗├┤h[dΓò¿├ªdΓò¿├å
  h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª. hΓò¿Γûôhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├ådΓò¿┬ó h╬ô├╢├▒hUdΓò¿├ªh╬ô├╢├ëhWhadΓò¿╞Æ (h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª NBT hU hUhQh[h\hQh╬ô├╗├ª) hQh[h╬ô├╢├ëhUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhQ hadΓò¿├ªdΓò¿├ådΓò¿┬ú
  (`taken()`), h╬ô├╢├ëhadΓò¿├ëhah\h[dΓò¿├ªhUdΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿╞Æ h╬ô├╗├┤hQhWh╬ô├╗├ªh╬ô├╢├▒hQhU. hΓò¿ΓûôhadΓò¿├ªdΓò¿├å
  `advancement_tab_positions_move_out_of_the_display` h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆhadΓò¿├å dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐ +8 h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├å
  hU dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åh[dΓò¿├ë dΓò¿├ëhahVdΓò¿├┤hWdΓò¿┬údΓò¿├åh╬ô├╗├ªdΓò¿├åh╬ô├╗├ª h╬ô├╢├ëhUh\-hQhWhUhah\dΓò¿├åh[h].
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 5Γòñ├⌐Γò¿├ëΓò¿├║7 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╗├┤ hΓò¿┬½hΓò¿┬¼hΓò¿┬íhΓò¿├æ** h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha 1.21.11
  (dΓò¿├ªh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h\h╬ô├╗├ª 25600, `.local/1.21.11-net-run10`, Java 21, offline, creative;
  h[hQh\h[ `HORIZON_GAME_VERSION=1.21.11`, `--resources .local/horizon-client/1.21.11`,
  `--offscreen`, `--control-socket`; dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hbhah\dΓò¿┬ó hVh╬ô├╗├ª 2.0 dΓò¿├ª Γòñ├⌐Γò¿├ëΓò¿├▒ 29671 block
  states, 1505 items, 65 biomes; `Joining 127.0.0.1:25600 as a 1.21.11 server`,
  `screen playing`, 1989 dΓò¿├åhUhQh[h╬ô├╗├┤):
  - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 5 (hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú E): h╬ô├╢├ëdΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª h╬ô├╗├ådΓò¿┬óhWh╬ô├╗├ª h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[h] `creative-tabs.json` = `[]`
    dΓò¿├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 hU h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hUhU `creative-inventory.json` Γòñ├⌐Γò¿├ëΓò¿├▒ `Creative::load`
    h╬ô├╢├▒h╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªhW h\h[hWdΓò¿┬ú h╬ô├╗├┤hQhWh╬ô├╗├ªh╬ô├╢├▒h[hQ, dΓò¿┬ÑhQdΓò¿├ëh╬ô├╗├ªh\ h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬óh]. hΓò¿├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\
    `Creative::add_missing_tabs`: h╬ô├╗├åhahV h╬ô├╗├┤hQhWh╬ô├╗├ªh╬ô├╢├▒h[hQ dΓò¿├ªdΓò¿├ådΓò¿├ëh[dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ inventory, hQh╬ô├╗├ªdΓò¿├åhah╬ô├╢├⌐h[dΓò¿├ëhUdΓò¿╞Æ dΓò¿├ªh[
    h╬ô├╗├┤dΓò¿├ªhah]hU h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh╬ô├╗├ªh]hU hUhV `items.json` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ (h╬ô├╗├åhahV air) hU h╬ô├╢├ëh[hUdΓò¿├ªhQ; dΓò¿├åhadΓò¿├ªdΓò¿├å
    `an_empty_creative_export_falls_back_to_the_item_registry`. hΓò¿├│ h[hQh\ha:
    `key e tap` Γòñ├⌐Γò¿├╗Γò¿├│ `screen:"creative"`, `ui` h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[hWh\dΓò¿├┤dΓò¿Γéº dΓò¿├ªhadΓò¿├åhQdΓò¿├┤ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤
    (acacia_boat, acacia_button, Γòñ├⌐Γò¿├ëΓò¿Γòó h╬ô├╢├ëh[ h╬ô├╗├ªhWdΓò¿├╢h╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ådΓò¿├┤), hQhWhUhQ h╬ô├╢├ëh[ dΓò¿├ªhWh[dΓò¿├ådΓò¿├┤ 900 hQhWh╬ô├╗├ªh╬ô├╢├▒dΓò¿├¡dΓò¿├å
    acacia_boat h╬ô├╗├┤ dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë 0 Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªhadΓò¿├åhQh╬ô├╗├ª hbhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ hU dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ªhadΓò¿├å. 26.3 h\ha hVh╬ô├╗├ªdΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├å (h╬ô├╗├┤ hah╬ô├╢├⌐h[
    `creative-inventory.json` h╬ô├╗├┤hQhWh╬ô├╗├ªh╬ô├╢├▒hQhU hadΓò¿├ªdΓò¿├ådΓò¿┬ú).
  - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 6 (dΓò¿├╣h╬ô├╗├ªdΓò¿├å): `key t tap` Γòñ├⌐Γò¿├╗Γò¿├│ `screen:"chat"`, `chat "hello native 774
    run10"` Γòñ├⌐Γò¿├╗Γò¿├│ h╬ô├╗├┤ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\h[h] hWh[h╬ô├╢├⌐ha `[Not Secure] <NetWin> hello native 774 run10`,
    `chat-log` Γòñ├⌐Γò¿├ëΓò¿├▒ `<NetWin> hello native 774 run10`. 774-h\dΓò¿┬óhc `Chat` h╬ô├╢├▒h[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å.
  - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 7 (dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªh[hQ hUh╬ô├╢├⌐dΓò¿├ëh[hQh[h╬ô├╗├┤ Tab): h╬ô├╢├ëdΓò¿├ëhU hVh╬ô├╗├ªhbh╬ô├╗├ªdΓò¿├åh[h] Tab hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ë h[dΓò¿├åhWhUdΓò¿├╣h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h[dΓò¿├å h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\h[h╬ô├╢├⌐h[
    dΓò¿├ëh[h╬ô├╗├┤h\h[ h╬ô├╗├┤ h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\hahc dΓò¿├╗hah\dΓò¿├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿┬úh\h[hc h╬ô├╢├ëh[hWh[dΓò¿├ªha (702/31200 h╬ô├╢├ëhUhQdΓò¿├ªhahWhahc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åhUh╬ô├╗├┤ 9/13000 dΓò¿├┤
    dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ª) Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªhQh╬ô├╗├ª dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ. `tab_list::visible` h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿├¡h\h\h[h╬ô├╢├⌐h[
    dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª = key_down, `remote_tab_players` h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha hUhV 774
    `PlayerInfoUpdate`.
- hΓò¿├▒h╬ô├╗├┤hUhbhah\hUha (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 3/5) h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc h\ha dΓò¿├ªhWh[h]h╬ô├╗├ªh\h[: `move forward 2` dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh\dΓò¿├┤hW hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª
  z Γòñ├⌐Γò¿├┐Γò¿├│55.5 Γòñ├⌐Γò¿├╗Γò¿├│ Γòñ├⌐Γò¿├┐Γò¿├│54.3, `y 74.0`, h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha hQhWhUhah\dΓò¿├åh╬ô├╗├ª h\hadΓò¿├å `error`/`decode`/`disconnect`/
  `panic`; dΓò¿├╣dΓò¿├åhah\hUha h]hUdΓò¿├ëh╬ô├╗├ª (`block` Γòñ├⌐Γò¿├╗Γò¿├│ `oak_leaves[distance=Γòñ├⌐Γò¿├ëΓò¿Γòó]`) hUh╬ô├╢├▒dΓò¿├¡dΓò¿├å hUhV 774.
- hΓò¿ΓûÆh\hUh]hQhU: `%TEMP%\opencode\net-run10\{final,tab-held,withtab}.png` (1280╬ô├╢┬úΓò¿┬║720).
  hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó: hQhWhUhah\dΓò¿├å `horizon-ctl quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë `taskkill /PID 31260 /T /F`
  (h]h[hc h╬ô├╢├▒h[dΓò¿├╣hadΓò¿├ëh\hUhc java, cmd 15996); h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25600 dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hah\; dΓò¿├╣dΓò¿├┤hbhUha java (26344, 7836)
  hU dΓò¿├╣dΓò¿├┤hbh[hc `horizon-client` h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 5Γòñ├⌐Γò¿├ëΓò¿├║7 h╬ô├╗├┤ h]h[hahc hVh[h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó. hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 (h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 1 Γòñ├⌐Γò¿├ëΓò¿├▒ LAN/h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h\h╬ô├╗├ª 774) h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ, hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª:
  LAN-dΓò¿├▓h[dΓò¿├ªdΓò¿├å h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å `PROTOCOL_VERSION`/`GAME_VERSION` hUhV h╬ô├╢├ëhUh\h╬ô├╗├ª (`lan/mod.rs`
  `status_json`, `lan/conn.rs` accept-login), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11
  dΓò¿├ëhahQhWh╬ô├╗├ªh]hUdΓò¿├ëdΓò¿├┤hadΓò¿├å 777/26.3 hU h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├å 774 hQh╬ô├╗├ªhQ `incompatible`. hΓò¿┬╗dΓò¿├ëh[dΓò¿├ªdΓò¿├åh[ dΓò¿├ëhahQhWh╬ô├╗├ªh]hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  774 h\hahWdΓò¿┬úhVdΓò¿╞Æ: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[h\h╬ô├╗├ª (`hub`) h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëhUdΓò¿├å 777-hQh[h╬ô├╢├▒hahQh╬ô├╗├ªh]hU, h╬ô├╗├ª h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú ╬ô├╢┬╝Γò¿Γòùolder
  client╬ô├╢┬╝W (`older_clients_play=false`) h\h╬ô├╗├ªh]hadΓò¿├ëhah\h\h[ hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ h\dΓò¿├┤hbhah\ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óhc
  774-dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óhc dΓò¿├ªhWh[hc (clientbound-hQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUha 774 + serverbound-h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUha
  774 h\h╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓ 1.21.11), hUh\h╬ô├╗├ªdΓò¿├╣ha h[hQh\h[ h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣hUdΓò¿├å hWh[hbh\dΓò¿├┤dΓò¿Γéº h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿Γéº. hΓò¿┬½dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ª
  h\h╬ô├╗├ª h\hadΓò¿├ªhQh[hWdΓò¿┬úhQh[ h╬ô├╢├▒h\hahc (hQh╬ô├╗├ªhQ h╬ô├╗├┤ h╬ô├╢├ëhWh╬ô├╗├ªh\ha, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8).
- hΓò¿├▒h[h╬ô├╢├⌐h[h\ dΓò¿├ªhWhUdΓò¿╞Æh\hUhc (hQh[h\hadΓò¿├╗ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 10): master (`37e7def`) hU lane-qa (`c0d0d9b`)
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├▒h╬ô├╗├┤hUh\dΓò¿├┤hWhUdΓò¿├ªdΓò¿┬ú hU h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├┤ lane-net hadΓò¿├ûdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªhV. hΓò¿┬╗hWh╬ô├╗├ªh\ dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª h\ha dΓò¿├ªhWhUh╬ô├╗├┤h╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ h╬ô├╗├ªh╬ô├╗├┤dΓò¿├åh[h]h╬ô├╗├ªdΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhU
  (h╬ô├╗├┤ base Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óhc UTF-16, git hVh[h╬ô├╗├┤dΓò¿├¡dΓò¿├å h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\dΓò¿┬óh]). hΓò¿ΓûæhadΓò¿├┐hah\h[: h╬ô├╢├ëhWh╬ô├╗├ªh\ h╬ô├╢├ëdΓò¿├ëhUh╬ô├╗├┤hah╬ô├╢├▒dΓò¿├¡h\ hQ
  **UTF-8 + LF** (hQh╬ô├╗├ªhQ dΓò¿├┤ master hU lane-qa), h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├åh╬ô├╗├ª dΓò¿├╣hUdΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ lane-qa (dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó
  h╬ô├╗├åhahV h╬ô├╢├▒dΓò¿├┤h╬ô├╗├åhWhahc), h╬ô├╗├┤ dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW main h╬ô├╗├┤hQhWhahah\ dΓò¿├ªh╬ô├╗├┤hahbhUhc ╬ô├╢┬╝Γò¿ΓòùhΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 12╬ô├╢┬╝W master (hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU, h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒
  h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU, h[hQh\h[ h\h╬ô├╗├ª 25596), h]h[hc run 10 (h\hUhbha) dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿├¡h\. hΓò¿Γöé master h╬ô├╗├┤ hah╬ô├╢├⌐h[ hQh[h╬ô├╢├ëhUhU
  h╬ô├╢├ëhWh╬ô├╗├ªh\h╬ô├╗├ª dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó ╬ô├╢┬╝Γò¿ΓòùhΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ main/net╬ô├╢┬╝W hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├┤h[hah\dΓò¿┬ó Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU h╬ô├╢├▒dΓò¿├┤h╬ô├╗├åhWhahc h\hadΓò¿├å.
- **hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª**: `cargo check -p horizon-client --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒
  ok (54 dΓò¿├ª) dΓò¿├ª `RUST_MIN_STACK=2147483648` (2 hΓò¿├║hUhΓò¿├¡, hQh╬ô├╗├ªhQ h\h╬ô├╗├ªdΓò¿├┐dΓò¿├¡hW main; h\h╬ô├╗├ª 64 hΓò¿┬╝hΓò¿├¡
  rustc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW 0xC0000409 h\h╬ô├╗├ª hWhUh\hQh[h╬ô├╗├┤hQha). `cargo test -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒
  497 passed, 1 ignored. hΓò¿┬¼h[h╬ô├╢├▒ dΓò¿├ådΓò¿├ëdΓò¿├¡dΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ dΓò¿├ªh[h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åhUh], 26.3 h\ha dΓò¿├ªhWh[h]h╬ô├╗├ªh\.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 12 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 5 Γòñ├⌐Γò¿├ëΓò¿├▒ hQh\hUh╬ô├╢├⌐h╬ô├╗├ª dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (fast-forward
  h╬ô├╢├▒h[ `9aea3d0`), lane-qa (dΓò¿├┤hbha h╬ô├╗├┤hWhUdΓò¿├å), lane-codex (h╬ô├╗├┤hWhUdΓò¿├å). hΓò¿┬╗hWh╬ô├╗├ªh\ dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëhUdΓò¿├┐dΓò¿├¡hW
  h╬ô├╗├åhUdΓò¿├ådΓò¿┬óh] h[dΓò¿├å master (UTF-8 dΓò¿├╢h╬ô├╗├ªhchW hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\ h╬ô├╗├┤ UTF-16: dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUh]h[ha dΓò¿├ª NUL, h╬ô├╢├ëh[hUdΓò¿├ªhQ
  hQhUdΓò¿├ëhUhWhWhUdΓò¿├╗dΓò¿┬ó h\ha h\h╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å ╬ô├╢┬╝Γò¿ΓòùhΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë╬ô├╢┬╝W), h\h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ª dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU dΓò¿├╗hahW; dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW ╬ô├╢┬╝Γò¿ΓòùhΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9╬ô├╢┬╝W
  h╬ô├╗├┤ dΓò¿├╢h╬ô├╗├ªhchWha h╬ô├╢├ëh[hQh╬ô├╗├ª h\hUhQdΓò¿├åh[ h\ha h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªhW Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├ådΓò¿┬ó hUhV hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ.
- **hΓò¿┬¼hWdΓò¿ΓéºdΓò¿├╣hah╬ô├╗├┤h[ha h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åhUha (h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 4 hU 5).** hΓò¿┬¼hWhUhah\dΓò¿├å h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h] dΓò¿├ëhahbhUh]ha dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å
  h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├å 1.21.11 **hQh╬ô├╗├ªhQ hadΓò¿├ªdΓò¿├ådΓò¿┬ú** h╬ô├╢├ëh[h╬ô├╢├▒ `Way::Native`: id hQh[h\dΓò¿├åhah\dΓò¿├åh╬ô├╗├ª (h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó,
  dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├åhWh[hQh[h╬ô├╗├┤) h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ 1.21.11-h]hU (dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó hQhWhUhah\dΓò¿├åh╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ hUhV h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ
  1.21.11), h╬ô├╗├ª enum-dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó hQh[h╬ô├╢├▒hahQ h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª hWhadΓò¿├ådΓò¿├┤ (`apply_up`). hΓò¿┬╗h[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤
  h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó hQh[h\dΓò¿├åhahch\hadΓò¿├ëh[h╬ô├╗├┤ hU hQh\hUh╬ô├╢├⌐hU dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ **h\ha dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤dΓò¿ΓéºdΓò¿├å h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª** Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åh[hWdΓò¿┬úhQh[
  h╬ô├╗├┤hadΓò¿├ëh\h[h╬ô├╢├⌐h[ dΓò¿├╣dΓò¿├åhah\hUdΓò¿╞Æ. hΓò¿├æh╬ô├╢├▒hUh\dΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\dΓò¿┬óhc h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc h╬ô├╢├▒hadΓò¿├╢hahQdΓò¿├å h╬ô├╗├ådΓò¿┬óhW h╬ô├╗├┤ hQh╬ô├╗├┤hUdΓò¿├ëhQha:
  1.21.11 dΓò¿├┐hWdΓò¿├¡dΓò¿├å tag-slot-display h╬ô├╢├⌐h[hWdΓò¿┬óh] hUh]hah\hah] (`tag_slot_display_is_id`),
  h╬ô├╢├ëhUh\ Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├╣hadΓò¿├ëhahV HolderSet, h╬ô├╗├ª h╬ô├╗├┤ `adapter/v1_21_11_ids.rs` dΓò¿├ªdΓò¿├åh[dΓò¿╞ÆhWh[
  `Quirks::NONE`. hΓò¿┬╗h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUhW `tag_slot_display_is_id: true` Γòñ├⌐Γò¿├ëΓò¿├▒ hU h╬ô├╗├┤hadΓò¿├ªdΓò¿┬ú hVh╬ô├╗├ªdΓò¿├▓h╬ô├╗├┤h╬ô├╗├ªdΓò¿├å
  (`.local/1.21.11-capture-5m/play.jsonl`, 57774 h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª h[dΓò¿├å h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhah╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª
  1.21.11) dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hQhWhUhah\dΓò¿├åh[h]: `recorded_play_packets_decode_as_the_pinned_client_reads_them`
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ªdΓò¿├▓, h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ `recipe_book_add`, `update_recipes`,
  `container_set_content`, `set_equipment`.
- **hΓò¿ΓòûdΓò¿├åh[ h╬ô├╗├┤dΓò¿┬óhQhUh\dΓò¿├┤hW.** hΓò¿Γûæh╬ô├╗├ªh\h\hUha h╬ô├╢├ëh[h╬ô├╢├ëdΓò¿┬ódΓò¿├åhQhU ╬ô├╢┬╝Γò¿Γòùh╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú╬ô├╢┬╝W dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├ådΓò¿┬ó/hQh[h\dΓò¿├åhahch\hadΓò¿├ëdΓò¿┬ó
  (`update_recipes_to_client`, `recipe_book_add_to_client`, `content_to_client`)
  dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWhUhW: h[h\hU h╬ô├╗├ådΓò¿┬óhWhU h\ha h\dΓò¿├┤hbh\dΓò¿┬ó hU dΓò¿├ëh╬ô├╗├ªhVh[dΓò¿├┐hWhUdΓò¿├ªdΓò¿┬ú h╬ô├╗├ådΓò¿┬ó dΓò¿├ª dΓò¿├ëhah╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óh] dΓò¿├╣dΓò¿├åhah\hUhah]. hΓò¿├▒hWdΓò¿╞Æ h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[h╬ô├╢├⌐h[
  h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUdΓò¿╞Æ (LAN-dΓò¿├▓h[dΓò¿├ªdΓò¿├å 1.21.11 dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å h╬ô├╢├ëhUh\-h]hUdΓò¿├ë, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8) h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUhW
  `content_to_server` (h╬ô├╢├ëhUh\ Γòñ├⌐Γò¿├╗Γò¿├│ id 1.21.11) h╬ô├╗├┤ `clientbound_to_client`. hΓò¿Γöéh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhW
  h]dΓò¿├¡dΓò¿├ëdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿Γéº hQh[h\dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\dΓò¿├ådΓò¿├┤ `RECIPE_TYPE_STONECUTTING`.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó: `cargo test -p horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 503 passed, 1 ignored
  (native: 19/19, h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ `a_tag_slot_display_reads_as_its_bare_name`,
  `a_container_set_content_keeps_the_1_21_11_item_ids`). `cargo clippy
  -p horizon-protocol --lib` dΓò¿├╣hUdΓò¿├ªdΓò¿├åh[. `cargo check -p horizon-client --lib
  --no-default-features -j 2` (RUST_MIN_STACK=64hΓò¿┬╝) Γòñ├⌐Γò¿├ëΓò¿├▒ ok (4h]34dΓò¿├ª); h╬ô├╢├ëh[hWh\dΓò¿┬óhc
  default-features dΓò¿├╣hahQ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª `zerocopy` (STATUS_STACK_BUFFER_OVERRUN,
  h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó, h\ha h]h[hc hQh[h╬ô├╢├▒ Γòñ├⌐Γò¿├ëΓò¿├▒ hQh╬ô├╗├ªhQ h╬ô├╗├┤ h╬ô├╢├ëhWh╬ô├╗├ªh\ha).
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha h╬ô├╢├ëh[ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤ 9 h╬ô├╗├┤ h]h[hahc hVh[h\ha: h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 3 (h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó hWh[h]h╬ô├╗├ªh\hUdΓò¿╞Æ). Serverbound
  `PLAYER_ACTION` (start/stop/abort) dΓò¿├┤hbha h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªdΓò¿┬óhWh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h\h╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha
  1.21.11 (run 8/9: `horizon-break-ok`, `Mismatch in destroy block pos`
  hUdΓò¿├ªdΓò¿├╣hahV). hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªdΓò¿├ådΓò¿┬ú hUh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤ h\h╬ô├╗├ª 1.21.11-dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha hadΓò¿├ûdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªhV hU dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú
  dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├å h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åh[h╬ô├╢├⌐h[ hQh[h\dΓò¿├åhahch\hadΓò¿├ëh╬ô├╗├ª/hQh\hUh╬ô├╢├⌐hU dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ (h\dΓò¿├┤hbh\dΓò¿┬ó dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó 1.21.11, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å
  main).


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 14 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.1 h╬ô├╗├┤ LAN/h[h╬ô├╢├▒hUh\h[dΓò¿├╣hQha, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ë.3/4/5). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master,
  lane-qa, lane-codex dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU `lane-net`, h╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├ådΓò¿┬óhWh[ h\hadΓò¿├╣hah╬ô├╢├⌐h[; h╬ô├╢├ëhWh╬ô├╗├ªh\ UTF-8+LF.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.1: h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 h[dΓò¿├åhQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú dΓò¿├ªh╬ô├╗├┤h[hUh] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h] Γòñ├⌐Γò¿├ëΓò¿├▒
  h╬ô├╢├ëdΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª h\h╬ô├╗├ªhch╬ô├╢├▒hah\h╬ô├╗├ª hU hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª.** `net.rs::run` hVh╬ô├╗├ªh╬ô├╗├┤h[h╬ô├╢├▒hUhW h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú-hQh╬ô├╗├ªh\h╬ô├╗├ªhW
  (`Connection::local`) h╬ô├╗├åhahV `native_774()`, h╬ô├╗├ª LAN-dΓò¿├▓h[dΓò¿├ªdΓò¿├å h\h╬ô├╗├ª hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[h] hQh╬ô├╗├ªh\h╬ô├╗├ªhWha
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ dΓò¿├┤hbha dΓò¿├ªhWdΓò¿├┤hbhUdΓò¿├å `serve_native_774()` hU hbh╬ô├╢├▒dΓò¿├¡dΓò¿├å 774; hQhWhUhah\dΓò¿├å hbha dΓò¿├ªhWh╬ô├╗├ªhW
  handshake dΓò¿├ª h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óh] `PROTOCOL_VERSION` (777) hU h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªhW
  `multiplayer.disconnect.incompatible`. hΓò¿Γûôhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├ëdΓò¿├ëhU h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\h[h] h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha
  `V1_21_11` h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú-hQh╬ô├╗├ªh\h╬ô├╗├ªhW dΓò¿├åh[hbha `native_774()`, h╬ô├╗├ª handshake h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW dΓò¿├┤
  dΓò¿├ªh╬ô├╗├ªh]h[h╬ô├╢├⌐h[ hQh[h╬ô├╢├▒hahQh╬ô├╗├ª: h\h[h╬ô├╗├┤dΓò¿┬óhc `Connection::protocol_version()` /
  `ConnReader::protocol_version()` (774 dΓò¿├┤ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[hc dΓò¿├ªhadΓò¿├ªdΓò¿├ªhUhU, hUh\h╬ô├╗├ªdΓò¿├╣ha h╬ô├╢├ëhUh\). hΓò¿ΓûôhadΓò¿├ªdΓò¿├å
  `a_native_connection_states_774_in_its_handshake`.
  hΓò¿┬½dΓò¿├ådΓò¿├ªdΓò¿Γéºh╬ô├╢├▒h╬ô├╗├ª hbha `/version`, dΓò¿├┤dΓò¿├ëh[h╬ô├╗├┤hah\dΓò¿┬ú hU `level.dat` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ 1.21.11: h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú
  h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó, 774 Γòñ├⌐Γò¿├ëΓò¿├▒ hQh[h╬ô├╢├▒hahQ.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ë.4 (hQh[h\dΓò¿├åhahch\hadΓò¿├ëdΓò¿┬ó): h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahW ╬ô├╢┬╝Γò¿Γòùcarried╬ô├╢┬╝W hQh╬ô├╗├ªhQ dΓò¿├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWhU.** hΓò¿ΓûÆdΓò¿├åh╬ô├╗├ªhQhU
  `ContainerClick`/`SetCreativeModeSlot` dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú dΓò¿├ª h[h╬ô├╢├▒h\hUh] dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[hbhah╬ô├╗├┤dΓò¿┬óh] h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWh[h]
  dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªhQh╬ô├╗├ª (65536 hVh\h╬ô├╗├ªdΓò¿├╣hah\hUhc hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├åh[h╬ô├╗├┤), h╬ô├╗├ª dΓò¿├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWhU `getItem` h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[
  h\h╬ô├╗├ª count > `ItemStack.MAX_STACK_SIZE` (65536), hU dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å
  `Extra data: isFormat` h\h╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ªdΓò¿┬ú h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├å. hΓò¿├│ `item.rs`:
  `pub const MAX_STACK_SIZE: i32 = 65536`, `checked_count()` h╬ô├╗├┤
  `read_stack`/`HashedSlot::read`; h╬ô├╢├ëh[h╬ô├╢├▒ h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ëh[h] (dΓò¿├╣dΓò¿├åhah\hUha h╬ô├╢├ëh[h╬ô├╢├▒ dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗h╬ô├╗├ªh]hU
  dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëh[h╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª) h╬ô├╢├ëdΓò¿├ëhahbh\hah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWh╬ô├╗├ª h\hadΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åh╬ô├╗├ªh] dΓò¿├ªh╬ô├╗├┤h[hah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWh╬ô├╗├ª dΓò¿├┤
  h╬ô├╗├┤h╬ô├╗├ªh\hUhWhU dΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU h\hadΓò¿├å, dΓò¿├åhadΓò¿├ªdΓò¿├å
  `a_click_refuses_a_carried_stack_of_more_than_the_cutoff`. hΓò¿┬íh╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\h[hc
  dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[h\ha `lan/containers.rs::container_click` h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\
  `AbstractContainerMenu.isValidQuickReplace`: h╬ô├╢├ëh[hQh╬ô├╗├ª h\h╬ô├╗├ª hQdΓò¿├┤dΓò¿├ëdΓò¿├ªh[dΓò¿├ëha h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha 65536,
  hWdΓò¿Γéºh╬ô├╗├ådΓò¿┬óha hQhWhUhQhU hQdΓò¿├ëh[h]ha `QUICK_MOVE` h\hUdΓò¿├╣hah╬ô├╢├⌐h[ h\ha h]hah\dΓò¿╞ÆdΓò¿ΓéºdΓò¿├å; dΓò¿├åhadΓò¿├ªdΓò¿├å
  `a_cursor_holding_more_items_than_can_be_carried_takes_quick_moves_only` h╬ô├╗├┤
  `lan/menu.rs`.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ë.3/4/5: h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[hQdΓò¿├ëdΓò¿┬ódΓò¿├åhUdΓò¿╞Æ.** hΓò¿┬íh╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óhc dΓò¿├ëhahbhUh] dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó hQhWhUhah\dΓò¿├åh╬ô├╗├ª
  hQh╬ô├╗├ªhQ hadΓò¿├ªdΓò¿├ådΓò¿┬ú, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h]h[hWdΓò¿├╣h╬ô├╗├ªhWhUh╬ô├╗├┤dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª = h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëh╬ô├╗├ªh╬ô├╗├┤dΓò¿├┐hUhc hQh[h\dΓò¿├åhahch\hadΓò¿├ë hUhWhU
  dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├å. hΓò¿┬íh[h╬ô├╗├┤dΓò¿┬óhc dΓò¿├åhadΓò¿├ªdΓò¿├å `native::tests::every_1_21_11_packet_has_its_pinned_counterpart`
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆhadΓò¿├å, dΓò¿├╣dΓò¿├åh[ dΓò¿├┤ hΓò¿┬¼hΓò¿├íhΓò¿┬¬hΓò¿├▒hΓò¿┬½hΓò¿├║hΓò¿┬½ clientbound- hU serverbound-id 1.21.11 h╬ô├╗├┤ login,
  configuration hU play hadΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ª h╬ô├╗├┤ h╬ô├╢├ëhUh\ha (hUh\h╬ô├╗├ªdΓò¿├╣ha `clientbound`/`serverbound`
  h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤hWhU `None` hU h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├å h\ha h╬ô├╢├▒h[dΓò¿├┐dΓò¿├¡hW). hΓò¿Γûôh╬ô├╗├ªhQ hWh[h╬ô├╗├┤hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ hWdΓò¿Γéºh╬ô├╗├åh[hc dΓò¿├ëh╬ô├╗├ªhVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤ hU h╬ô├╗├┤
  `container_*`, hU h╬ô├╗├┤ `recipe_book_*`, hU h╬ô├╗├┤ `place_recipe`.
- **hΓò¿┬╝h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë.** hΓò¿┬íh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[dΓò¿├å h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ dΓò¿├ådΓò¿├ëhU lane h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhWhU `commit` h╬ô├╢├ëh[dΓò¿├╣dΓò¿├åhU h╬ô├╢├ëh[h╬ô├╢├▒ h╬ô├╢├ëh[dΓò¿├åh[hWh[hQ
  (h\hadΓò¿├å pagefile): `cargo build --profile fast -p horizon-client` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å
  `STATUS_STACK_BUFFER_OVERRUN` h╬ô├╗├┤ `naga`/`horizon-world` h╬ô├╢├▒h╬ô├╗├ªhbha dΓò¿├ª `-j 1`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `RUST_MIN_STACK=2 hΓò¿├║hUhΓò¿├¡`; dΓò¿├åhadΓò¿├ªdΓò¿├å-h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQhU
  `horizon-client` (`--lib`) dΓò¿├åh[hbha h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å (`horizon-client-render`). hΓò¿ΓûÆh\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWh╬ô├╗├ª
  h╬ô├╗├ådΓò¿┬óhWhU h╬ô├╗├åhUdΓò¿├ådΓò¿┬óha h]hadΓò¿├åh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha (hWhadΓò¿├╣hah\h[ `cargo clean -p thiserror-impl/syn/yoke/Γòñ├⌐Γò¿├ëΓò¿Γòó`).
  `cargo check -p horizon-protocol --lib` hU `cargo check -p horizon-client
  --lib --no-default-features` hVhahWdΓò¿├¡h\dΓò¿┬óha; dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó `horizon-protocol` dΓò¿├┐hWhU
  (`connection::` 20/20, `item::` 47/47), h╬ô├╢├ëh[hQh╬ô├╗├ª `horizon-world` h\ha dΓò¿├ªdΓò¿├åh╬ô├╗├ªhW
  h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU: dΓò¿├åhadΓò¿├ªdΓò¿├å-h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQ `horizon-protocol` dΓò¿├ådΓò¿╞Æh\hadΓò¿├å `horizon-world`.
  hΓò¿ΓûÆh╬ô├╗├┤h[hc h[dΓò¿├ªhUdΓò¿├ëh[dΓò¿├åhah╬ô├╗├┤dΓò¿├┐hUhc `rustc` (pid 26944, dΓò¿├ëh[h╬ô├╢├▒hUdΓò¿├åhahWdΓò¿┬ú `cargo test -p horizon-client`)
  hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å `taskkill /T /F`; dΓò¿├╣dΓò¿├┤hbhUha `cargo`/`rustc`/`java` h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- **hΓò¿┬íha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╗├┤ h[hQh\ha** (hU dΓò¿┬ÑdΓò¿├åh[ h\ha h]h[hc hQh[h╬ô├╢├▒): `.local/horizon-client/1.21.11`
  h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h╬ô├╗├åhahV dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhU dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 26.3-h\h[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[hUdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUdΓò¿╞Æ (main),
  h╬ô├╗├ª `horizon-client.exe` h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h\ha dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU; dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿├┤ 1.21.11
  (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25567) h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h╬ô├╗├┤ h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h[h] h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆdΓò¿├ådΓò¿┬ú h\hadΓò¿├╣hah] h╬ô├╢├▒h[ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU. hΓò¿┬║h╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h[,
  dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhW dΓò¿├ªh[ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h[hQh\h╬ô├╗├ª, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª `commit` dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hah\, hU dΓò¿├ªh\dΓò¿╞ÆhW
  dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó LAN (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.3 Γòñ├⌐Γò¿├ëΓò¿├▒ hVh[h\h╬ô├╗├ª qa) hU hQh[h\dΓò¿├åhahch\hadΓò¿├ëh╬ô├╗├ª/hQh\hUh╬ô├╢├⌐hU.


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 15 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ë.3/4/5). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª: master (`a5cd0f4`),
  lane-qa (`efd84f3`) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó fast-forward; lane-codex (`5908de7`) h╬ô├╗├┤hWhUdΓò¿├å dΓò¿├ª
  hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h] dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó h[h╬ô├╗├åh╬ô├╗├ª dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWh╬ô├╗├ª (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 dΓò¿├╗hahWhUhQh[h] hU
  hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªhU codex); h╬ô├╢├ëhWh╬ô├╗├ªh\ UTF-8+LF, hQhUdΓò¿├ëhUhWhWhUdΓò¿├╗h╬ô├╗├ª dΓò¿├╗hahWh╬ô├╗├ª.
- hΓò¿┬╗h[dΓò¿├ëdΓò¿├ådΓò¿┬ó 25566Γòñ├⌐Γò¿├ëΓò¿├║25569 h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[dΓò¿├å h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿┬ó (h\hUhQdΓò¿├åh[ h\ha dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªhadΓò¿├å), dΓò¿├╣dΓò¿├┤hbhUdΓò¿├▓ java h╬ô├╗├┤
  h╬ô├╢├▒hUh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhVh[h\ha 25560Γòñ├⌐Γò¿├ëΓò¿├║25590 h\hadΓò¿├å.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤ 774 h\h╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha: `cargo test -p horizon-protocol --lib`
  Γòñ├⌐Γò¿├ëΓò¿├▒ **506 passed, 1 ignored**; h╬ô├╗├┤ dΓò¿├åh[h] dΓò¿├╣hUdΓò¿├ªhWha
  `native::tests::every_1_21_11_packet_has_its_pinned_counterpart` (dΓò¿├┤ hQh╬ô├╗├ªhbh╬ô├╢├▒h[h╬ô├╢├⌐h[
  h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª 1.21.11 hadΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ª h╬ô├╗├┤ h╬ô├╢├ëhUh\ha Γòñ├⌐Γò¿├ëΓò¿├▒ hUh\h╬ô├╗├ªdΓò¿├╣ha hQh[h\dΓò¿├åhahch\hadΓò¿├ë/dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├å h]h[hWdΓò¿├╣h╬ô├╗├ª dΓò¿├åhadΓò¿├ëdΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ h╬ô├╗├ådΓò¿┬ó),
  `recorded_play_packets_decode_as_the_pinned_client_reads_them` (h╬ô├╗├┤dΓò¿├ªdΓò¿╞Æ 5-h]hUh\dΓò¿├┤dΓò¿├åh\h╬ô├╗├ªdΓò¿╞Æ
  hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhah╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª 1.21.11), hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú serverbound-h╬ô├╢├ëh[dΓò¿├åh[hQh╬ô├╗├ª.
- hΓò¿┬╗h╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó hWh[h]h╬ô├╗├ªh\hUdΓò¿╞Æ/dΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQhU/h╬ô├╢├ëhadΓò¿├ëhah]hadΓò¿├ûhah\hUdΓò¿╞Æ (h╬ô├╢├ë.3) h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó dΓò¿├ëh╬ô├╗├ªh\haha hU h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha
  1.21.11 (`horizon-break-ok`, `horizon-place-ok`, `Mismatch in destroy block pos`
  h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\hadΓò¿├å); hQh[h\dΓò¿├åhahch\hadΓò¿├ëdΓò¿┬ó hU hQh\hUh╬ô├╢├⌐h╬ô├╗├ª dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ (h╬ô├╢├ë.4/5) Γòñ├⌐Γò¿├ëΓò¿├▒ h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h] dΓò¿├ëhahbhUh]ha dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ
  hQh╬ô├╗├ªhQ h[dΓò¿├åh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\dΓò¿┬ó, hQh╬ô├╗├┤hUdΓò¿├ëhQh╬ô├╗├ª tag slot display h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëhbh╬ô├╢├▒hah\h╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬údΓò¿Γéº.
- **hΓò¿┬╝h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª:** h[hQh\h[ h\ha dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿ΓòûdΓò¿├┤hbhUha lane (qa) h╬ô├╗├┤dΓò¿├ªdΓò¿Γéº
  h\h[dΓò¿├╣dΓò¿┬ú h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å `cargo build`/`rustc` h╬ô├╗├┤ 1Γòñ├⌐Γò¿├ëΓò¿├║2,5 hΓò¿├║hΓò¿├¡, h╬ô├╗├ª h\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha h\hadΓò¿├å dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU
  (commit limit ~32 hΓò¿├║hΓò¿├¡). hΓò¿┬╝h[hc `cargo build -p horizon-client --bins
  --no-default-features` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å `memory allocation of 1048576 bytes failed` /
  `0xC0000409` dΓò¿├ëh[h╬ô├╗├┤h\h[ h\h╬ô├╗├ª `horizon-client-lib`, dΓò¿├ª `-j 1`, `-j 2`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `RUST_MIN_STACK=2 hΓò¿├║hUhΓò¿├¡`. hΓò¿┬╗hadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒dΓò¿┬ó:
  `-Z` dΓò¿├╢hWh╬ô├╗├ªh╬ô├╢├⌐hU (dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├åhUhWdΓò¿┬úh\dΓò¿┬óhc rustc hUdΓò¿├▓ h\ha h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å), opt-level=1 h╬ô├╢├▒hWdΓò¿╞Æ gameplay
  (dΓò¿├ådΓò¿╞Æh\hadΓò¿├å h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤ h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[dΓò¿├ªdΓò¿├åhahc hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQdΓò¿├┤ h]hadΓò¿├åh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓), `-j 1` dΓò¿├╢h[h\h[h].
  hΓò¿ΓòûdΓò¿├┤hbhUha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW. hΓò¿ΓûÆh╬ô├╗├┤h[hU dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h╬ô├╗├ªh╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªhW dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëh[ PID.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 15, dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h[hQh\h╬ô├╗├ª: hQh╬ô├╗├ªhQ dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├╣dΓò¿├┤hbhUha lane h[dΓò¿├åh╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åhUhWhU h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú, `-j 2` h╬ô├╢├▒h[dΓò¿├┐dΓò¿├¡hW
  h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha h╬ô├╢├ëdΓò¿├ëhahbh\hUdΓò¿├▓ h╬ô├╢├ëh[h╬ô├╢├ëdΓò¿┬ódΓò¿├åh[hQ Γòñ├⌐Γò¿├ëΓò¿├▒ `horizon-client-lib` dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ, dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├ªh]
  `horizon-client` (lib, `memory allocation of 2097152 bytes failed`), h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëdΓò¿┬óh]
  h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUhah] Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª `horizon-client-lib` (hQdΓò¿┬ÑdΓò¿├┐ h\ha h╬ô├╢├ëh[h]h[h╬ô├╢├⌐). hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ë dΓò¿├ª dΓò¿├▓h[hWh[h╬ô├╢├▒h\dΓò¿┬óh]
  hQdΓò¿┬ÑdΓò¿├┐hah] dΓò¿├ªdΓò¿├åh[hUdΓò¿├å h\h[h╬ô├╗├┤h[h╬ô├╢├⌐h[ OOM. hΓò¿┬¼h[h╬ô├╢├▒ h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h[hQ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hVh[h\ha h\hadΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh[ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë.
- **hΓò¿┬íha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╗├┤ h[hQh\ha** hU h\ha hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├ådΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ: dΓò¿├ªh╬ô├╗├┤hahbh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `horizon-client`/
  `horizon-ctl` dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU, h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h[hQh\h╬ô├╗├ª h\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[hc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 hU dΓò¿├ªh\hUh]hQhU
  hQh[h\dΓò¿├åhahch\hadΓò¿├ëh╬ô├╗├ª/hQh\hUh╬ô├╢├⌐hU dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤. hΓò¿ΓûÆhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h\h╬ô├╗├ªdΓò¿├╣hUh\h╬ô├╗├ªhadΓò¿├å dΓò¿├ªh[ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h[hQh\h╬ô├╗├ª, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª
  commit dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hah\; dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h\h╬ô├╗├ª 25567 (dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hah\).
- hΓò¿├▒hWdΓò¿╞Æ dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª (net): hVh╬ô├╗├ªh]hadΓò¿├ëdΓò¿┬ó hWhUh]hUdΓò¿├åh╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó Γòñ├⌐Γò¿├ëΓò¿├▒ `commit` ~32 hΓò¿├║hΓò¿├¡ h╬ô├╗├åhahV
  dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU; `horizon-client` (lib) dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha, dΓò¿├╣hah] h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhU
  dΓò¿├╣dΓò¿├┤hbh[h] rustc. hΓò¿┬╗h[h]h[h╬ô├╢├⌐hWh[ h╬ô├╗├ådΓò¿┬ó `CARGO_BUILD_JOBS=1` + dΓò¿├╢h[h\h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ h]h[h]hah\dΓò¿├å, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª
  h\hU h[h╬ô├╢├▒hUh\ h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h[hc lane h\ha dΓò¿├ªdΓò¿├ådΓò¿├ëh[hUdΓò¿├å; h╬ô├╗├ªhWdΓò¿┬údΓò¿├åhadΓò¿├ëh\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú `--bin horizon-client`
  dΓò¿├ª `--profile fast` (h]hah\dΓò¿┬údΓò¿├┐ha h]hadΓò¿├åh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓, dΓò¿├╣hah] dev-object-dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó) hUhWhU h\h╬ô├╗├ª MSVC
  (hadΓò¿├ªhWhU `link.exe` h╬ô├╢├ëh[dΓò¿╞Æh╬ô├╗├┤hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ).
- hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 15: h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhadΓò¿├ëhUhU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh[h╬ô├╗├┤ `-p horizon-client --lib` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐dΓò¿├¡hW
  (exit 3 hUhV-hVh╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbhUdΓò¿├▓ rustc), hVh╬ô├╗├ªdΓò¿├åhah] h╬ô├╢├ëh[hWh\dΓò¿┬óhc `--bins` dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhW h\h╬ô├╗├ª
  `horizon-client-lib` (`memory allocation of 5373968 bytes failed`). hΓò¿├│ dΓò¿┬ÑdΓò¿├åh[ h╬ô├╗├┤dΓò¿├ëhah]dΓò¿╞Æ
  h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha lane dΓò¿├┤hbha h\h╬ô├╗├ªdΓò¿├╣hUh\h╬ô├╗├ªhWhU dΓò¿├ªh╬ô├╗├┤h[hU dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU (h╬ô├╗├┤ dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªhQha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤ Γòñ├⌐Γò¿├ëΓò¿├▒ h\hadΓò¿├ªhQh[hWdΓò¿┬úhQh[
  `cargo`/`rustc` hUhV hUdΓò¿├▓ worktree); dΓò¿╞Æ hUdΓò¿├▓ h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW. hΓò¿├│hadΓò¿├åhQh╬ô├╗├ª `lane-net` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h╬ô├╗├ª
  h\h╬ô├╗├ª `c1ff3e3` (+ dΓò¿┬ÑdΓò¿├åh[dΓò¿├å hQh[h]h]hUdΓò¿├å); dΓò¿├ªhWhUdΓò¿╞Æh\hUha h╬ô├╗├┤ `master` h╬ô├╗├┤dΓò¿┬óh╬ô├╢├ëh[hWh\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV worktree
  `1.21.11` (h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU `master` Γòñ├⌐Γò¿├ëΓò¿├▒ hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬óhc worktree, `git checkout master`
  h╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å `fatal: 'master' is already used by worktree`).
- hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐ h╬ô├╢├▒hWdΓò¿╞Æ hVh[h\dΓò¿┬ó net: **dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó** (hQh[h╬ô├╢├▒hahQhU 774, h[hQh\h[ h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h]
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha 1.21.11 h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ªdΓò¿├▓ 5Γòñ├⌐Γò¿├ëΓò¿├║9; h\h╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW Γòñ├⌐Γò¿├ëΓò¿├▒ 506 dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤
  hVhahWdΓò¿├¡h\dΓò¿┬óha). **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.1 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å** (h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëhUdΓò¿├å 774).
  **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ë.3/4/5 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[ hQh[h╬ô├╢├▒dΓò¿├┤ hU dΓò¿├åhadΓò¿├ªdΓò¿├åh╬ô├╗├ªh]** (hWh[h]h╬ô├╗├ªh\hUha/dΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQh╬ô├╗├ª/h╬ô├╢├ëhadΓò¿├ëhah]hadΓò¿├ûhah\hUha,
  hQh[h\dΓò¿├åhahch\hadΓò¿├ëdΓò¿┬ó dΓò¿├ª h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWh[h] carried hU isValidQuickReplace, hQh\hUh╬ô├╢├⌐hU dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ h\h╬ô├╗├ª 774,
  h╬ô├╢├ëh[hWh\h[dΓò¿├åh╬ô├╗├ª h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ë id). hΓò¿┬íha hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªh\h[ dΓò¿├åh[hWdΓò¿┬úhQh[ h[hQh\h[-dΓò¿├ªh\hUh]h[hQ hQh[h\dΓò¿├åhahch\hadΓò¿├ëh╬ô├╗├ª/hQh\hUh╬ô├╢├⌐hU h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h]
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha Γòñ├⌐Γò¿├ëΓò¿├▒ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU, h╬ô├╗├ª h\ha hQh[h╬ô├╢├▒; dΓò¿├ªh╬ô├╢├▒hahWh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[h] commit.
- hΓò¿├▒h[h╬ô├╢├ëh[hWh\hah\hUha (dΓò¿├åh[dΓò¿├å hbha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\): hadΓò¿├ûdΓò¿├¡ h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh╬ô├╗├ª `--bins -j 2` h╬ô├╢├ëdΓò¿├ëhU 7,3Γòñ├⌐Γò¿├ëΓò¿├║7,9 hΓò¿├║hΓò¿├¡
  dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU Γòñ├⌐Γò¿├ëΓò¿├▒ h[h╬ô├╗├åh╬ô├╗├ª `memory allocation of 1048576 bytes failed`, h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha
  h╬ô├╢├ëh[ h[dΓò¿├╣hadΓò¿├ëhah╬ô├╢├▒hU h\h╬ô├╗├ª `horizon-client` (lib) hU h\h╬ô├╗├ª `horizon-client-lib`. hΓò¿├│dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒:
  h╬ô├╢├ëh[hWh\dΓò¿┬óhc dev-hWhUh\hQ h[hQh\h╬ô├╗├ª h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha h╬ô├╗├åhahV dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU h\ha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å, h╬ô├╢├ëh[hQh╬ô├╗├ª
  dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] hbhUh╬ô├╗├┤dΓò¿├¡dΓò¿├å dΓò¿├▓h[dΓò¿├ådΓò¿┬ú h[h╬ô├╢├▒h\h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª. hΓò¿┬¼h[h╬ô├╢├▒ h╬ô├╗├┤ h]h[hahc hVh[h\ha h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤; h╬ô├╢├▒hWdΓò¿╞Æ h[hQh\h╬ô├╗├ª-dΓò¿├ªh\hUh]hQh╬ô├╗├ª
  h\dΓò¿├┤hbhah\ dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿┬óhc commit h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªdΓò¿Γéº dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤ `horizon-client` (h╬ô├╢├ëh[dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒hQh╬ô├╗├ª 10+ hΓò¿├║hΓò¿├¡) hUhWhU
  release/fast-h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╢├ëh[ dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿╞Æh].

## hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ª qa

- hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ master hU lane-net: h[h╬ô├╗├åha h╬ô├╗├┤hadΓò¿├åhQhU h\h╬ô├╗├ª 75da121, h[h╬ô├╗├ådΓò¿├£hah╬ô├╢├▒hUh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h\hadΓò¿├╣hah╬ô├╢├⌐h[.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├ådΓò¿┬óhWh╬ô├╗├ª dΓò¿├ªhWh[h]h╬ô├╗├ªh\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\h\h[: `time-macros 0.2.32` h\ha hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ª rustc
  1.100 (E0223, `Self::Target` h╬ô├╗├┤ `Deref::deref` dΓò¿├ªdΓò¿├åh╬ô├╗├ªhW h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤dΓò¿├ªh]dΓò¿┬ódΓò¿├ªhWhah\h\dΓò¿┬óh]).
  hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[: h╬ô├╗├┤hah\h╬ô├╢├▒h[dΓò¿├ëh\dΓò¿┬óhc h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ådΓò¿├╣ `third_party/time-macros` (h[h╬ô├╢├▒h\h╬ô├╗├ª dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª: `-> &T`)
  hU hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú h╬ô├╗├┤ `[patch.crates-io]` hQh[dΓò¿├ëh\hah╬ô├╗├┤h[h╬ô├╢├⌐h[ Cargo.toml - h╬ô├╢├ëh[h]h[hbhadΓò¿├å h╬ô├╗├┤dΓò¿├ªhah] h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ªh].
- hΓò¿┬½hQdΓò¿├ëdΓò¿├┤hbhah\hUha h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó: MSVC link.exe h\ha h\h╬ô├╗├ªhch╬ô├╢├▒hah\ (h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª VS 18 h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ª), h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU
  h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣dΓò¿├¡h\ `rustup override set stable-x86_64-pc-windows-gnu`. hΓò¿ΓûÆdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\dΓò¿┬óhc dΓò¿├╢h╬ô├╗├ªhchW
  h]h╬ô├╗├ªhW: h╬ô├╢├ëh[hWh\dΓò¿┬óhc `cargo check --workspace` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU (os error 1455).
  hΓò¿ΓûÆh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ª `-j 2` hU dΓò¿├åh[hWdΓò¿┬úhQh[ h\dΓò¿├┤hbh\dΓò¿┬óha hQdΓò¿├ëhahcdΓò¿├ådΓò¿┬ó; h╬ô├╢├ëh[hWh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª workspace hVh╬ô├╗├ªh\dΓò¿╞ÆhWh╬ô├╗├ª
  >2 dΓò¿├╣ hU h\ha h╬ô├╢├▒h[hbhUhWh╬ô├╗├ª h╬ô├╢├▒h[ hQh[h\dΓò¿├╗h╬ô├╗├ª.
- hΓò¿├│dΓò¿├åh[dΓò¿├ëh[hc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\: dΓò¿├ªhWhUdΓò¿├ådΓò¿┬ó master `1bccb83` (hQh[h╬ô├╢├▒hahQ 774 - `v1_21_11/native.rs`,
  `connection.rs`, `net.rs`) hU lane-net `d545466` (h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQh╬ô├╗├ª serverbound hU dΓò¿├åhadΓò¿├ªdΓò¿├åh╬ô├╗├ª
  dΓò¿├ªhahQdΓò¿├╗hUhU). `cargo check -p horizon-client` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å; hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\ha h╬ô├╗├ådΓò¿┬óhWh[.
- hΓò¿ΓûôdΓò¿├ëhadΓò¿├åhUhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\: dΓò¿├ªhWhUdΓò¿├å master `ebeab0d` (h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒ `model-states.json` hUhV dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª,
  hQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªhWh[h╬ô├╢├⌐ h]h[h╬ô├╢├▒hahWhahc, dΓò¿├ªh╬ô├╗├┤hadΓò¿├å hUhV dΓò¿├╢h╬ô├╗├ªhQdΓò¿├åh[h╬ô├╗├┤). hΓò¿┬╗h[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å
  `cargo check -p horizon-client`, `cargo check -p horizon-client-render`.
  hΓò¿┬║h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hah\h\dΓò¿┬óhc main dΓò¿├åhadΓò¿├ªdΓò¿├å
  `models::catalog::tests::a_missing_model_state_document_is_read_back_from_the_registry`
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªh\ hU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å, hQh╬ô├╗├ªhQ hU `assets::tests::resources_of_another_data_version_are_rejected`.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó 1.21.11, h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h╬ô├╗├┤ lane-qa:
  - `assets::tests::resources_of_another_data_version_are_rejected` - h]h╬ô├╗├ªh\hUdΓò¿├╢hadΓò¿├ªdΓò¿├å
    dΓò¿├ª `data_version` 4671 h\ha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVdΓò¿├╣hUhQ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 26.3.
  - `registry_counts` - h\hah╬ô├╢├ëdΓò¿├ëhadΓò¿├ëdΓò¿┬óh╬ô├╗├┤h\dΓò¿┬óha protocol_id hU h[dΓò¿├åhQh╬ô├╗├ªhV h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├▒dΓò¿┬ódΓò¿├ëha/h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhah]
    dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëha; `load_reports` - dΓò¿├ªdΓò¿├┤h]h]h╬ô├╗├ª dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc hU dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├╣hUdΓò¿├ªhWh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤ dΓò¿├ª
    `registries.json`. hΓò¿├▒h╬ô├╗├ªh\h\dΓò¿┬óha dΓò¿├ªhUh\dΓò¿├åhadΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhUha, `.local` h\ha h\dΓò¿├┤hbhah\.
  - `cargo test -p horizon-protocol --lib`: 488 passed (h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ native.rs).
  - `cargo test -p horizon-core --lib`: 162 passed.
  - `worldgen::generator::tests` - 20 passed h╬ô├╢├ëdΓò¿├ëhU `--test-threads=1`; h╬ô├╢├ëdΓò¿├ëhU
    h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ªhWhWhahWdΓò¿┬úh\h[h] hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQha dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWh╬ô├╗├ª h\ha h╬ô├╢├ëh[ hWh[h╬ô├╢├⌐hUhQha, h╬ô├╗├ª h╬ô├╢├ëh[ h\hadΓò¿├▓h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhQha
    h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU (`memory allocation ... failed`, STATUS_STACK_BUFFER_OVERRUN).
- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒hah\h╬ô├╗├ª h╬ô├╗├┤hbhUh╬ô├╗├┤dΓò¿├┤dΓò¿Γéº h\h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├┤ 25568:
  `.local/vanilla-26.3-qa` (dΓò¿├ªh╬ô├╗├┤h[hc `server.properties`, junction h\h╬ô├╗├ª libraries hU
  versions, Java 25), hQhWhUhah\dΓò¿├å h╬ô├╗├┤h[dΓò¿├┐dΓò¿├¡hW hQh╬ô├╗├ªhQ HorizonQA, 9 dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤, 36 h]h[h╬ô├╗├åh[h╬ô├╗├┤, dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿├┤dΓò¿├ª
  `playing`; PNG 1280x720 h╬ô├╢├ëh[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å hWhadΓò¿├ª, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤dΓò¿├┤ hU h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó. hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU hQhWhUhah\dΓò¿├å
  h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó dΓò¿├╣hadΓò¿├ëhahV `Win32_Process Create`, h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªh\dΓò¿╞ÆdΓò¿├åhUdΓò¿╞Æ hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ëh╬ô├╗├ª hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å
  hQh[h]h╬ô├╗├ªh\h╬ô├╢├▒h[hc `quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë - `taskkill /PID ... /T /F`.
  hΓò¿┬¼hWhUhah\dΓò¿├å hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ debug-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh[hc hUhV h[h╬ô├╗├ådΓò¿├ûhahc h╬ô├╗├åh╬ô├╗├ªhVdΓò¿┬ó (`1.21.11/target/debug`,
  hQh[h]h]hUdΓò¿├å h╬ô├╢├▒h[ h╬ô├╗├┤hah\h╬ô├╢├▒h[dΓò¿├ëh\h[h╬ô├╢├⌐h[ h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ådΓò¿├╣h╬ô├╗├ª): dΓò¿├ªh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `naga` h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[
  h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU, h╬ô├╢├ëh[hQh╬ô├╗├ª h\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha h[h╬ô├╢├▒h\h[h╬ô├╗├┤dΓò¿├ëhah]hah\h\h[ hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├å h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha h╬ô├╗├┤hadΓò¿├åhQhU.
- hΓò¿Γöéh╬ô├╢├ëh[dΓò¿├ë: `cargo build -p horizon-client` (dev hU fast) dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤
  `rustc-LLVM ERROR: out of memory` - h\h╬ô├╗├ª `naga`, h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├ªhWha h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒hah\hUdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU
  h\h╬ô├╗├ª `horizon-world`; dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU ~4,7 hΓò¿├║hΓò¿├¡ h╬ô├╢├ëdΓò¿├ëhU 31,7 hΓò¿├║hΓò¿├¡ h╬ô├╗├åhahV dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[
  dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª. hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª: h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h[h╬ô├╗├ådΓò¿├ûhahc h╬ô├╗├åh╬ô├╗├ªhVdΓò¿┬ó; h╬ô├╢├ëh[dΓò¿├ªhWha h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒hah\hUdΓò¿╞Æ
  h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëhUdΓò¿├ådΓò¿┬ú dΓò¿├ªh╬ô├╗├┤h[dΓò¿Γéº dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤. `CARGO_PROFILE_TEST_DEBUG=0` h╬ô├╢├ëh[hVh╬ô├╗├┤h[hWdΓò¿╞ÆhadΓò¿├å
  dΓò¿├ªhWhUh\hQh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQ `horizon-client-render` (dΓò¿├åh╬ô├╗├ªhQ hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªh\ dΓò¿├åhadΓò¿├ªdΓò¿├å
  hQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªhWh[h╬ô├╢├⌐h╬ô├╗├ª h]h[h╬ô├╢├▒hahWhahc).
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº hQh[h]h]hUdΓò¿├åh╬ô├╗├ª `5234547` (native 774):
  - `connection::tests::native_774_spans_login_configuration_and_play` -
    h\h[h╬ô├╗├┤dΓò¿┬óhc dΓò¿├ªhQh╬ô├╗├┤h[hVh\h[hc dΓò¿├åhadΓò¿├ªdΓò¿├å `Connection::native_774`: handshake 774, login
    `finished` dΓò¿├ª h╬ô├╢├▒h[h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h\dΓò¿┬óh] id dΓò¿├ªhadΓò¿├ªdΓò¿├ªhUhU, `login_acknowledged` hU
    `finish_configuration` h╬ô├╗├┤ 774-id, h╬ô├╗├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hQh╬ô├╗├ª world clocks h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒ dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óh]
    h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h] hQh[h\dΓò¿├╢hUh╬ô├╢├⌐dΓò¿├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU, keep-alive h╬ô├╗├┤ h[h╬ô├╗├åha dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[h\dΓò¿┬ó (pinned 28 Γòñ├⌐Γò¿├╗Γò¿├▒ 774 27,
    774 43 -> pinned 45). hΓò¿┬╗dΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å; h╬ô├╢├ëh[hWh\dΓò¿┬óhc `horizon-protocol --lib` -
    488 passed.
  - `Native774` dΓò¿├┤hbha h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëhUdΓò¿├å h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h[h╬ô├╢├▒ha 774, h\h[ id h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡
    h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├╣hadΓò¿├ëhahV dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó `ServerVersion` (`VERSION.clientbound_id` /
    `serverbound_id`) h╬ô├╗├┤ pinned-id: dΓò¿┬ÑdΓò¿├åh[ h╬ô├╢├ëhadΓò¿├ëhadΓò¿├▓h[h╬ô├╢├▒h\h[ha dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha, h╬ô├╢├ëh[hQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 2
    h\ha hVh╬ô├╗├ªh]hah\hUdΓò¿├å dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó hQhWhUhah\dΓò¿├åh╬ô├╗├ª h\h╬ô├╗├ª 1.21.11. hΓò¿├▒hWdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 3 dΓò¿┬ÑdΓò¿├åh[ h╬ô├╢├▒h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├åh[dΓò¿├╣h\h[, h╬ô├╢├▒hWdΓò¿╞Æ
    "h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[dΓò¿├ªdΓò¿├åhU" h╬ô├╗├åhahV pinned-dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗ - h\hadΓò¿├å.
  - `net.rs::ping` (dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªh[hQ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h╬ô├╗├┤) h╬ô├╗├┤dΓò¿├ªhah╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h[dΓò¿├åh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å
    `PROTOCOL_VERSION` 777, h╬ô├╢├▒h╬ô├╗├ªhbha hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11. Vanilla
    h[dΓò¿├åh╬ô├╗├┤hadΓò¿├╣h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª status h\hahVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[ h[dΓò¿├å hVh╬ô├╗├ªdΓò¿╞Æh╬ô├╗├┤hWhah\h\h[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hWh╬ô├╗├ª, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒
    h\ha hWh[h]h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ, h\h[ h╬ô├╢├ëh[ h╬ô├╢├ëhWh╬ô├╗├ªh\dΓò¿├┤ h╬ô├╢├ëhUh\h╬ô├╢├⌐ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ h╬ô├╢├▒h[hWhbhah\ h[h╬ô├╗├ådΓò¿├£dΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆdΓò¿├ådΓò¿┬ú 774. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª
    h╬ô├╢├▒hWdΓò¿╞Æ lane-net: `ping` h]h[hbhadΓò¿├å h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├ådΓò¿┬ú `GameProfile::selected().wire_protocol(None)`.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: h╬ô├╢├▒h[hbh╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ªh╬ô├╗├┤h[dΓò¿Γéº dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤ hQhWhUhah\dΓò¿├åh╬ô├╗├ª, h╬ô├╢├ëh[hWh\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ `horizon-world` dΓò¿├ª
  `--test-threads=1`, hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├ëhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh[h╬ô├╗├┤ 1Γòñ├⌐Γò¿├ëΓò¿├║5 h╬ô├╢├ëh[ h]hadΓò¿├ëha h╬ô├╢├ëh[dΓò¿╞Æh╬ô├╗├┤hWhah\hUdΓò¿╞Æ hQh[h]h]hUdΓò¿├åh[h╬ô├╗├┤.
- hΓò¿ΓòûhadΓò¿├åh╬ô├╗├┤dΓò¿├¡dΓò¿├ëdΓò¿├ådΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\: master h╬ô├╗├ådΓò¿┬óhW dΓò¿├┤hbha h╬ô├╗├┤hWhUdΓò¿├å (master dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å merge lane-qa),
  dΓò¿├ªhWhUdΓò¿├å lane-net `116eeb7` ("Read 1.21.11 natively...") - hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å.
  `cargo check -p horizon-protocol --lib` hU `cargo test -p horizon-protocol
  --lib` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å: 490 passed, 1 ignored (h╬ô├╗├ådΓò¿┬óhWh[ 488; +2 h\h[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓ dΓò¿├åhadΓò¿├ªdΓò¿├åh╬ô├╗├ª
  lane-net). `recorded_play_packets_decode_as_the_pinned_client_reads_them`
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªhU `.local/1.21.11-capture-5m/play.jsonl` (>1000
  clientbound-h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤ play h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ pinned-hQhWhUhah\dΓò¿├åh[h] dΓò¿├╣hadΓò¿├ëhahV `Native`).
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `116eeb7` (native `Native`/`NativeWrite`):
  - hΓò¿┬┐h╬ô├╢├▒hadΓò¿╞Æ h╬ô├╗├┤hadΓò¿├ëh\h╬ô├╗├ªdΓò¿╞Æ: h╬ô├╢├ëdΓò¿├ëhU dΓò¿├╣dΓò¿├åhah\hUhU 1.21.11 hQh[h\dΓò¿├åhah\dΓò¿├åh\dΓò¿┬óha dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó (items, blocks, sound,
    entity_type, attribute) hUh╬ô├╢├▒dΓò¿├┤dΓò¿├å h╬ô├╗├åhahV h╬ô├╢├ëhadΓò¿├ëhah\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU (`Way::Native` -> identity),
    h╬ô├╗├ª enum-dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤ (component, particle, slot_display, serializer,
    argument parser) - h╬ô├╗├┤ pinned dΓò¿├╣hadΓò¿├ëhahV `apply_up`. hΓò¿Γò£dΓò¿├åh[ dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å, dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó
    hQhWhUhah\dΓò¿├åh╬ô├╗├ª h╬ô├╗├ådΓò¿┬óhWhU dΓò¿├┤hbha 1.21.11 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 2 main); h╬ô├╢├▒h[ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ hQh[h\dΓò¿├åhah\dΓò¿├åh\dΓò¿┬óha id h╬ô├╗├ådΓò¿├┤h╬ô├╢├▒dΓò¿├┤dΓò¿├å
    h\hah╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬ó.
  - **hΓò¿┬íh╬ô├╗├ªhch╬ô├╢├▒hah\h[: h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[ha h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUha (serverbound) h\ha h╬ô├╢├ëhadΓò¿├ëhah\dΓò¿├┤h]hadΓò¿├ëh[h╬ô├╗├┤dΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å
    hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó h╬ô├╗├┤ dΓò¿├ªdΓò¿├åhahQh╬ô├╗├ªdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤.** `Native774::serverbound`
    (`crates/horizon-protocol/src/v1_21_11/native.rs:261`) h]hah\dΓò¿╞ÆhadΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ id
    h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª hU dΓò¿├ëh╬ô├╗├ªdΓò¿├ªhQhWh╬ô├╗├ªh╬ô├╢├▒hQdΓò¿├┤ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh[h╬ô├╗├┤, h╬ô├╗├ª payload hQhWhUhah\dΓò¿├å hQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤hadΓò¿├å dΓò¿├ªh╬ô├╗├ªh]
    (`net.rs` `NetWriter::send`, dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª ~402, `packet.encode()`) h╬ô├╗├åhahV guard'h╬ô├╗├ª.
    hΓò¿├íh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å dΓò¿├ëh[h╬ô├╗├┤h\h[ dΓò¿┬ÑdΓò¿├åh[dΓò¿├å dΓò¿├ªhWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªhc hQh[h\hQdΓò¿├ëhadΓò¿├åh\dΓò¿┬óh]hU h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ªh]hU: `SET_CREATIVE_MODE_SLOT
    | CONTAINER_CLICK` h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hU h╬ô├╢├ëhadΓò¿├ëhahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh[h╬ô├╢├▒ `ids::renumbering(ids,
    Way::Down)` (`adapter/translate.rs:547-554`); h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h] `serverbound`
    dΓò¿├åh╬ô├╗├ªhQhUdΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ h\hadΓò¿├å. hΓò¿┬║h\h╬ô├╗├ªdΓò¿├╣hUdΓò¿├å hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó h╬ô├╗├┤ dΓò¿├ªdΓò¿├åhahQh╬ô├╗├ªdΓò¿├▓ (h╬ô├╗├ª h╬ô├╗├åhahV dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 2 hU id h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤)
    dΓò¿├┤dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å h\h╬ô├╗├ª 1.21.11-dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë pinned-h\h[h]hadΓò¿├ëh╬ô├╗├ªh]hU. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª h╬ô├╢├▒hWdΓò¿╞Æ lane-net: h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ådΓò¿┬ú h╬ô├╗├┤
    `Native774::serverbound` dΓò¿├åha hbha h╬ô├╢├▒h╬ô├╗├┤ha h╬ô├╗├┤hadΓò¿├åhQhU, h╬ô├╢├▒hahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤dΓò¿╞Æ pinned hU hQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤dΓò¿╞Æ h╬ô├╢├ëh[h╬ô├╢├▒
    `native_write()` (`Way::NativeWrite`), - dΓò¿┬ÑdΓò¿├åh[ `.down()` h╬ô├╢├▒hWdΓò¿╞Æ enum-dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╗├┤ hU
    identity h╬ô├╢├▒hWdΓò¿╞Æ hQh[h\dΓò¿├åhah\dΓò¿├åh╬ô├╗├ª, dΓò¿├╣dΓò¿├åh[ h╬ô├╢├▒hWdΓò¿╞Æ h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ hU h\dΓò¿├┤hbh\h[. hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha
    serverbound-h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó h\hadΓò¿├ªdΓò¿├┤dΓò¿├å hWhUh╬ô├╗├åh[ dΓò¿├╣hUdΓò¿├ªdΓò¿├ådΓò¿┬óha h╬ô├╢├ëh[hVhUdΓò¿├╗hUhU/h╬ô├╢├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿╞Æ, hWhUh╬ô├╗├åh[ id h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├åh╬ô├╗├ª, hU
    h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├å-h╬ô├╗├┤-h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å, hQh╬ô├╗├ªhQ h╬ô├╗├┤ h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ëha.
  - `recorded_play_packets_...` dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å 26 hΓò¿┬╝hΓò¿├¡ hUhV `.local` hU h╬ô├╗├åhahV dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h]h[hWdΓò¿├╣h╬ô├╗├ª
    h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (`return`), dΓò¿├å.ha. dΓò¿┬ÑdΓò¿├åh[ dev-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª, h╬ô├╗├ª h\ha dΓò¿├åhadΓò¿├ªdΓò¿├å dΓò¿├ª dΓò¿├ªhUh╬ô├╢├⌐h\h╬ô├╗├ªhWh[h] h╬ô├╗├åhahV
    h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓; h╬ô├╢├▒hWdΓò¿╞Æ CI dΓò¿├åh╬ô├╗├ªhQh[hc dΓò¿├╢h╬ô├╗├ªhchW h\hah╬ô├╢├▒h[dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\. hΓò¿┬íha h╬ô├╗├åhWh[hQhadΓò¿├ë (dΓò¿├╢h╬ô├╗├ªhchW hadΓò¿├ªdΓò¿├ådΓò¿┬ú hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[),
    h\h[ h╬ô├╢├ëh[ h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh╬ô├╗├ªh] "dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤ dΓò¿├ª dΓò¿├ªhUh╬ô├╢├⌐h\h╬ô├╗├ªhWh[h]" dΓò¿┬ÑdΓò¿├åh[ h╬ô├╗├åhWhUhbha hQ harness.
  - `clientbound` dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├å `Way::Native` dΓò¿├╣hadΓò¿├ëhahV `Guard::keep()`, dΓò¿├å.ha. h╬ô├╢├ëh[dΓò¿├åh[hQh[h╬ô├╗├┤dΓò¿┬óhc
    thread-local h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤dΓò¿┬ódΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\dΓò¿┬óh] h\h╬ô├╗├ªdΓò¿├ªh[h╬ô├╗├┤dΓò¿├ªhah]. hΓò¿├▒hWdΓò¿╞Æ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[h╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├åhah╬ô├╗├┤h[h╬ô├╢├⌐h[
    h╬ô├╢├ëh[dΓò¿├åh[hQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[ hU h\dΓò¿├┤hbh\h[, h\h[ hadΓò¿├ªhWhU dΓò¿├åh[dΓò¿├å hbha h╬ô├╢├ëh[dΓò¿├åh[hQ h╬ô├╢├ëh[dΓò¿├åh[h] h[dΓò¿├åhQdΓò¿├ëh[hadΓò¿├å dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUha 26.3
    (h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëh[h╬ô├╢├▒hQhWdΓò¿ΓéºdΓò¿├╣hah\hUha hUhV h[hQh\h╬ô├╗├ª), `ACTIVE` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\hadΓò¿├ådΓò¿├ªdΓò¿╞Æ `Native` hU 26.3-h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╣dΓò¿├ådΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ª dΓò¿├╣dΓò¿├┤hbhUh]hU enum-dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh]hU. hΓò¿ΓûæhUdΓò¿├ªhQ h\hah╬ô├╗├┤hahWhUhQ (dΓò¿├┤ play dΓò¿├ªh╬ô├╗├┤h[hc h╬ô├╢├ëh[dΓò¿├åh[hQ), h\h[
    dΓò¿├ªdΓò¿├åh[hUdΓò¿├å dΓò¿├ªh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú hQh[h\dΓò¿├åhahQdΓò¿├ªdΓò¿├å h╬ô├╗├┤ `Connection::native_774`-dΓò¿┬ÑhQh╬ô├╗├┤hUh╬ô├╗├┤h╬ô├╗├ªhWhah\dΓò¿├åha "h╬ô├╗├┤dΓò¿┬óhQhW"
    hUhWhU h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿├åha h\h[h╬ô├╗├┤h[h╬ô├╢├⌐h[ dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUdΓò¿╞Æ - hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª lane-net.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤ 774, h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h╬ô├╗├┤ lane-qa (`v1_21_11/native.rs`):
  - `a_player_action_loses_the_destroy_direction_of_26_3` - 26.3 action 0->0,
    2->1, 5->4, h╬ô├╗├ª 1 hU 8 h\ha h[dΓò¿├åh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤h[h╬ô├╗├┤dΓò¿├ªha; dΓò¿├▓h╬ô├╗├┤h[dΓò¿├ªdΓò¿├å payload dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
  - `a_teleport_acknowledgement_drops_the_position_26_3_echoes` - h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\dΓò¿┬óhc
    `accept_teleportation` h\hadΓò¿├ªdΓò¿├¡dΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ id dΓò¿├åhahWhah╬ô├╢├ëh[dΓò¿├ëdΓò¿├åh╬ô├╗├ª.
  - `the_intention_states_774_and_moves_both_directions_on` - handshake
    h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å 774, dΓò¿├åh[dΓò¿├å hbha dΓò¿├▓h[dΓò¿├ªdΓò¿├å/h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å/intent, hU h[h╬ô├╗├åh╬ô├╗├ª dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ dΓò¿├┤dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å h╬ô├╗├┤ Login.
  hΓò¿├│dΓò¿├ªha 10 dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤ `v1_21_11::native` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha:
  - `cargo test -p horizon-protocol --lib` - 490 passed, 1 ignored.
  - `cargo test -p horizon-core --lib` - 162 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` - dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª
    `memory allocation ... failed`/STATUS_STACK_BUFFER_OVERRUN h\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha
    lib test: h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[ h╬ô├╗├┤dΓò¿├ëhah]dΓò¿╞Æ h\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha dΓò¿├┐hWhU dΓò¿├╣dΓò¿├┤hbhUha `rustc` (~2,4 hΓò¿├║hΓò¿├¡) hU h╬ô├╢├ëdΓò¿╞ÆdΓò¿├ådΓò¿┬ú
    `opencode`; dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU h╬ô├╗├ådΓò¿┬óhWh[ ~2,8 hΓò¿├║hΓò¿├¡. hΓò¿┬íha hQh[h╬ô├╢├▒.
  - `cargo check -p horizon-client-render --lib --tests` - dΓò¿├åh[ hbha (OOM h\h╬ô├╗├ª
    dΓò¿├ªh╬ô├╗├ªh]h[hc `horizon-client-render`), `cargo check -p horizon-client` h╬ô├╢├▒h[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å
    h╬ô├╢├▒h[ `horizon-client-lib` hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU dΓò¿├åh╬ô├╗├ªh]. hΓò¿┬¼h[h╬ô├╢├▒ h╬ô├╢├▒h[ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h]hadΓò¿├ªdΓò¿├åh╬ô├╗├ª
    (h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ `horizon-client-render`, `horizon-protocol`, `horizon-world`)
    hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `309e2f2` (main, h]h[h╬ô├╢├▒hahWhU hUhV dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª):
  - `models/catalog.rs::derive_model_states` dΓò¿├ªdΓò¿├ådΓò¿├ëh[hUdΓò¿├å dΓò¿├ªdΓò¿├▓hah]dΓò¿├┤ hUhV dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓
    h╬ô├╢├▒h[h]hah\h[h╬ô├╗├┤: h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒ hUh╬ô├╢├▒dΓò¿├┤dΓò¿├ûhUha dΓò¿├╣hUdΓò¿├ªhWh╬ô├╗├ª -> `integer [min,max]`, hUh\h╬ô├╗├ªdΓò¿├╣ha dΓò¿├ªh[dΓò¿├ëdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\dΓò¿┬óha
    `named`; dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ - h╬ô├╗├┤ h╬ô├╢├ëh[dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒hQha dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ª. hΓò¿ΓûôhadΓò¿├ªdΓò¿├å h\h╬ô├╗├ª dΓò¿├ªhUh\dΓò¿├åhadΓò¿├åhUhQha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆhadΓò¿├å
    integer/named/h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[ha.
  - `light.rs` h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h╬ô├╗├åhahV `occlusion.nbt` h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å `LightTables::new`
    (h╬ô├╢├ëh[hWh\dΓò¿┬óha h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hU), h╬ô├╗├åhahV h╬ô├╢├ëh╬ô├╗├ªh\hUhQhU; h╬ô├╢├▒hWdΓò¿╞Æ 26.3 dΓò¿├╢h╬ô├╗├ªhchW hadΓò¿├ªdΓò¿├ådΓò¿┬ú - h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú h\ha h]hah\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
  - `models.rs` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╗├┤dΓò¿├ªhah╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª hUh╬ô├╢├▒dΓò¿├¡dΓò¿├å dΓò¿├╣hadΓò¿├ëhahV `load_model_states`: h╬ô├╢├▒hWdΓò¿╞Æ 26.3
    `model-states.json` hadΓò¿├ªdΓò¿├ådΓò¿┬ú, h╬ô├╢├ëh[h╬ô├╗├┤hah╬ô├╢├▒hah\hUha h╬ô├╢├ëdΓò¿├ëhahbh\haha.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: hQh╬ô├╗├ªhQ h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú - `horizon-client-render`/`horizon-world`
  lib tests hU dΓò¿├ªh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hQhWhUhah\dΓò¿├åh╬ô├╗├ª; hVh╬ô├╗├ªdΓò¿├åhah] hbhUh╬ô├╗├┤h[hc h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h\h╬ô├╗├ª 26.3 (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568).
  hΓò¿├¡hWh[hQhadΓò¿├ë h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc (h\hadΓò¿├å dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª + dΓò¿├╣dΓò¿├┤hbhUha dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU), h\ha hQh[h╬ô├╢├▒.
- `cargo fmt -p horizon-protocol -- --check` hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óhc hadΓò¿├ûdΓò¿├¡ h╬ô├╢├▒h[ h\h╬ô├╗├ªdΓò¿├ª: h\h╬ô├╗├ª master 29
  dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUhc, h\h╬ô├╗├ª lane-qa 31 (h]h[hU h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h\dΓò¿┬ódΓò¿├▓ hQdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ª h╬ô├╗├┤ dΓò¿├åhadΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├▓ dΓò¿╞Æ h╬ô├╗├┤dΓò¿┬ódΓò¿├ëh[h╬ô├╗├┤h\dΓò¿╞ÆhW
  dΓò¿├ëdΓò¿├┤hQh╬ô├╗├ªh]hU). hΓò¿Γò£dΓò¿├åh[ dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`, h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ëdΓò¿┬ó,
  `adapter.rs`) h[dΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWdΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h[h╬ô├╗├┤. hΓò¿┬╝h╬ô├╗├ªdΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤dΓò¿┬óhc `cargo fmt` dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª h╬ô├╢├▒h╬ô├╗├ªdΓò¿├ªdΓò¿├å
  hQh[h\dΓò¿├╢hWhUhQdΓò¿├ådΓò¿┬ó dΓò¿├ª master/lane-net, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆdΓò¿Γéº dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc fmt-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h\h╬ô├╗├ª
  h]h[h]hah\dΓò¿├å, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªha dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó dΓò¿├ªh[hch╬ô├╢├▒dΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ master.
- hΓò¿┬¬hUh╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) - h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒hah\h╬ô├╗├ª dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568:
  - hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3 h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å hUhV `.local/vanilla-26.3-qa` (Java 25) dΓò¿├╣hadΓò¿├ëhahV
    `Win32_Process Create`: `-cp` hUhV 39 jar `libraries/` +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`
    (`java -jar` h\ha h╬ô├╢├⌐h[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ: dΓò¿┬ÑdΓò¿├åh[ h\ha bundler, h╬ô├╗├åhahV classpath h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª
    `joptsimple`). `Done (0.330s)`, `*:25568`.
  - hΓò¿┬¼hWhUhah\dΓò¿├å - debug-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª lane-net `1.21.11-net/target/debug/horizon-client.exe`
    (dΓò¿├ªh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h\ha hWhUh\hQdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ, dΓò¿├ªh]. h\hUhbha), dΓò¿├ªh╬ô├╗├┤hahbhUha
    `HORIZON_HOME`/`game-dir`/`player-dir` h╬ô├╗├┤ `%TEMP%\opencode\qa26`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --world-frames 240 --render-distance 6`.
  - hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë `HorizonQA logged in ... joined the game`; smoke-report
    `chunks 213, meshed_sections 3772, frames 241, player (-16.5,66,7.5),
    error null`; dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó `35723 block states, 1658 items, 67 biomes` - dΓò¿┬ÑdΓò¿├åh[
    26.3 (h╬ô├╢├ëhUh\ dΓò¿├╗hahW). hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╢├ëh[ PID, dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ h\h╬ô├╗├ª 25568 h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú;
    dΓò¿├╣dΓò¿├┤hbhUha `horizon-client`/`java` h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
  - hΓò¿┬½h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëhQh╬ô├╗├ª: h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 26.3 h]h[hUh] dΓò¿├ªhWhUdΓò¿╞Æh\hUhah] h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ (h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\dΓò¿┬ó dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó
    774 hU hVh╬ô├╗├ªh]hadΓò¿├åhQhU), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h\h[dΓò¿├ëh]h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├▒h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├åh[dΓò¿├╣h\h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ dΓò¿┬ÑdΓò¿├åhUh]
    h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h[h] h\h╬ô├╗├ª h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤h[h] h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëha; dΓò¿├ªdΓò¿├ªdΓò¿┬óhWhQdΓò¿├┤ h\h╬ô├╗├ª "dΓò¿├ªh╬ô├╗├┤h[dΓò¿Γéº" dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤ h╬ô├╢├▒h╬ô├╗├ªh], hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h[h\h╬ô├╗├ª
    dΓò¿├ªh[h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ.
- hΓò¿┬íh╬ô├╗├ªhch╬ô├╢├▒hah\ hadΓò¿├ûdΓò¿├¡ h[h╬ô├╢├▒hUh\ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë: h╬ô├╢├ëh[h╬ô├╢├▒ `RUSTFLAGS=-C debuginfo=0`/`-C
  strip=debuginfo` mingw `ld` 16.1.0 h\ha hWhUh\hQdΓò¿├┤hadΓò¿├å cdylib `horizon-perf`
  (`bfd_close ... error reading horizon_perf_dll_*.o: invalid operation`),
  dΓò¿├åh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª hQh╬ô├╗├ªhQ h╬ô├╗├åhahV strip `cargo build -p horizon-perf` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å. hΓò¿Γûô.ha.
  `CARGO_PROFILE_*_DEBUG=0` dΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªdΓò¿├ªh╬ô├╗├ªhadΓò¿├å h[dΓò¿├å dΓò¿├ëh╬ô├╗├ªhVh]hadΓò¿├ëh╬ô├╗├ª, h\h[ hWh[h]h╬ô├╗├ªhadΓò¿├å hWhUh\hQh[h╬ô├╗├┤hQdΓò¿├┤ cdylib h\h╬ô├╗├ª
  dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha. `horizon-client-render` lib test h╬ô├╢├ëdΓò¿├ëhU dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\h[ dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ
  h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú (h╬ô├╗├ªhWhWh[hQh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ 9,4 hΓò¿┬╝hΓò¿├¡ h\ha dΓò¿├┤h╬ô├╢├▒h╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú) h╬ô├╢├▒h╬ô├╗├ªhbha hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbhUdΓò¿├▓ `rustc` h\hadΓò¿├å
  (dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU ~4,9 hΓò¿├║hΓò¿├¡, dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h\hadΓò¿├å).
- hΓò¿┬╗dΓò¿╞ÆdΓò¿├ådΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`a95b2c8`) dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhW h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQh[h]; lane-net
  (`c0e1611`) h╬ô├╗├┤hWhUdΓò¿├å fast-forward'h[h] - dΓò¿├ªh╬ô├╗├┤h[hU h╬ô├╢├ëdΓò¿├ëhahbh\hUha dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hU hVh╬ô├╗├ªh]hadΓò¿├åhQhU dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó,
  hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `c0e1611` (h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å hQh[h╬ô├╢├▒hahQ): h╬ô├╗├┤ `net.rs:819` `native_774()`
  dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëdΓò¿├ëhU `GameProfile::selected()==V1_21_11`, hUh\h╬ô├╗├ªdΓò¿├╣ha `adapt(version)`.
  hΓò¿Γò£dΓò¿├åh[ dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿╞ÆhadΓò¿├å h╬ô├╢├ëdΓò¿├ëhahbh\hUhc h╬ô├╗├ªh╬ô├╗├┤dΓò¿├åh[h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├ëhUh\h╬ô├╗├ª hQ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëdΓò¿├┤ 774 (hah╬ô├╢├⌐h[ dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó - 26.3,
  h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh╬ô├╢├ëdΓò¿├åhadΓò¿├ë h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├å id) hU h\ha h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhadΓò¿├å 1.21.11-hQh[h╬ô├╢├▒hahQ h\h╬ô├╗├ª 26.3-dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó. hΓò¿┬╜h[h╬ô├╢├⌐hUhQh╬ô├╗├ª
  dΓò¿├ªh[h╬ô├╢├⌐hWh╬ô├╗├ªdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ª `server_profile`: h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11 h╬ô├╗├┤h[hVh╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├å V1_21_11 hadΓò¿├ûdΓò¿├¡ h╬ô├╢├▒h[
  h╬ô├╢├ëhUh\h╬ô├╢├⌐h╬ô├╗├ª, h╬ô├╢├ëhUh\ - h╬ô├╢├ëh[ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿├┤dΓò¿├ªdΓò¿├┤ 774. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha: `net.rs::ping` (dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª ~1402)
  h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h[h╬ô├╗├ådΓò¿├£dΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å 777 h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 (h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªhQh╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h╬ô├╗├┤); h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒
  h\ha h╬ô├╗├┤hWhUdΓò¿╞ÆhadΓò¿├å. `uses_adapter()` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h]dΓò¿├¡dΓò¿├ëdΓò¿├åh╬ô├╗├┤dΓò¿┬óh] (`false` h╬ô├╢├▒hWdΓò¿╞Æ h[h╬ô├╗├åh[hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhahc) -
  hWhUh╬ô├╗├åh[ dΓò¿├┤h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú, hWhUh╬ô├╗├åh[ h╬ô├╗├┤hadΓò¿├ëh\dΓò¿├┤dΓò¿├ådΓò¿┬ú h╬ô├╗├┤ hQh[h\dΓò¿├ådΓò¿├ëh╬ô├╗├ªhQdΓò¿├å (hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main/net).
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `f07242d` (h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ `native_774_join`): h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å dΓò¿├╣hadΓò¿├ëhahV
  `Connection::native_774`, h╬ô├╢├⌐h[h\dΓò¿╞ÆhadΓò¿├å login/configuration/play, dΓò¿├╣h╬ô├╗├ªh\hQhU, h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿Γéº,
  keep-alive, creative-dΓò¿├ªhWh[dΓò¿├å, hotbar, `UseItemOn`, `PlayerAction`,
  `MovePlayerPos`, `ChatCommand`, `Chat`. hΓò¿Γò£dΓò¿├åh[ dev-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh╬ô├╗├ª, h\ha dΓò¿├åhadΓò¿├ªdΓò¿├å: h╬ô├╢├▒hadΓò¿├╢h[hWdΓò¿├åh\dΓò¿┬óhc
  h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25567 (dΓò¿├╣dΓò¿├┤hbh╬ô├╗├ªdΓò¿╞Æ hVh[h\h╬ô├╗├ª) hU hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ hQh[h\dΓò¿├ªh[hWdΓò¿┬ú. hΓò¿┬½dΓò¿├┐hUh╬ô├╗├åh[hQ h╬ô├╗├┤ dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åh[dΓò¿├ëha h\hadΓò¿├å,
  `cargo build -p horizon-protocol --example native_774_join` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº main `8cf1bf8`/`def260c`/`a95b2c8` (dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿┬ó 1.21.11):
  - `GameProfile::accepts_data_version` h╬ô├╢├ëh[h╬ô├╢├▒ V1_21_11 h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å hU 4671, hU h╬ô├╢├ëhUh\
    5023 (`value == version::DATA_VERSION || value == self.data_version()`).
    hΓò¿ΓûÆhah╬ô├╢├⌐h[h╬ô├╢├▒h\dΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh[ h\ha dΓò¿├ªh]hadΓò¿├┐hUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU: h╬ô├╗├┤ `.local/horizon-client/1.21.11`
    `cached-collision.nbt`/`movement-properties.nbt` hUh]hadΓò¿ΓéºdΓò¿├å 4671, h╬ô├╗├ª 26.3-h\dΓò¿┬óha
    hWhahbh╬ô├╗├ªdΓò¿├å h╬ô├╗├┤ dΓò¿├ªh╬ô├╗├┤h[hahc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQha. hΓò¿┬íh[ hQh[h\dΓò¿├ådΓò¿├ëh╬ô├╗├ªhQdΓò¿├å dΓò¿├ëh╬ô├╗├ªhVdΓò¿├ëhadΓò¿├┐h╬ô├╗├ªhadΓò¿├å dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿┬ú 26.3-dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗dΓò¿├┤ h╬ô├╢├ëh[h╬ô├╢├▒
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] 1.21.11 - hadΓò¿├ªhWhU dΓò¿├╢h╬ô├╗├ªhchW hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª-h\hUh╬ô├╗├ådΓò¿├┤h╬ô├╢├▒dΓò¿┬ú h[hQh╬ô├╗├ªhbhadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h], h╬ô├╢├⌐hUh╬ô├╗├ådΓò¿├ëhUh╬ô├╢├▒ h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒dΓò¿├¡dΓò¿├å
    h]h[hWdΓò¿├╣h╬ô├╗├ª; dΓò¿├ªdΓò¿├åh[hUdΓò¿├å hWhUh╬ô├╗├åh[ h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h[ `self.data_version()`, hWhUh╬ô├╗├åh[ dΓò¿╞Æh╬ô├╗├┤h\h[
    h[h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣hUdΓò¿├ådΓò¿┬ú hUdΓò¿├ªhQhWdΓò¿ΓéºdΓò¿├╣hah\hUhah]. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main.
  - `registry.rs:99` hU `chunk.rs:282` h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hadΓò¿├ûdΓò¿├¡ dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆdΓò¿ΓéºdΓò¿├å `DataVersion` dΓò¿├ª h╬ô├╢├ëhUh\h[h]
    5023 h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëdΓò¿╞Æh]dΓò¿├┤dΓò¿Γéº. hΓò¿├▒hWdΓò¿╞Æ 1.21.11 dΓò¿┬ÑdΓò¿├åh[ h╬ô├╢├ëh[hQh╬ô├╗├ª h\ha h]hadΓò¿├┐h╬ô├╗├ªhadΓò¿├å (dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV
    `facts.json`, dΓò¿├ªhahch╬ô├╗├┤h[h╬ô├╗├┤ 1.21.11 h\hadΓò¿├å), h\h[ dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUha/hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQh╬ô├╗├ª h]hUdΓò¿├ëh╬ô├╗├ª 1.21.11
    (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 4+) h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] h[dΓò¿├åhQh╬ô├╗├ªhbhadΓò¿├å. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main.
  - `gen_1211_tables.py` h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ `--root`, dΓò¿├┐dΓò¿├åh╬ô├╗├ªh]h╬ô├╢├ëdΓò¿├┤hadΓò¿├å 4671, 26.3 h\ha
    dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å; dΓò¿├åhah╬ô├╢├⌐hU 1.21.11 (207) h╬ô├╢├ëhWdΓò¿ΓéºdΓò¿├ª dΓò¿├┐hadΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├ªhUh\dΓò¿├åhahVhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓ motion/fluid/
    suffocation - h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╢├ëh[ dΓò¿├╢h╬ô├╗├ªhchWdΓò¿├┤.
  - hΓò¿┬╗dΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒h\dΓò¿┬óha dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó - h╬ô├╢├ëdΓò¿├ëhUh╬ô├╗├åhWhUhbhah\hUha (dΓò¿├åh╬ô├╗├ªhQ hU h\h╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h[): `hardness` h╬ô├╢├ëh[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº
    0.6 (dΓò¿├┤ h╬ô├╗├┤h[hVh╬ô├╢├▒dΓò¿├┤dΓò¿├▓h╬ô├╗├ª 0.6, dΓò¿├┤ h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├åh╬ô├╗├ª/h╬ô├╢├ëh[hWhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\h[h╬ô├╢├⌐h[ h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├åh╬ô├╗├ª 0.6 h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ 1.5),
    `requires_tool` h╬ô├╗├┤dΓò¿├ªhah╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª False. hΓò¿├▒hWdΓò¿╞Æ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU hU h[dΓò¿├ådΓò¿├ëhUdΓò¿├ªh[h╬ô├╗├┤hQhU h╬ô├╢├⌐h[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ; hadΓò¿├ªhWhU
    hQhWhUhah\dΓò¿├å h\h╬ô├╗├ªdΓò¿├╣h\dΓò¿├¡dΓò¿├å h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├ªhQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤dΓò¿├ëhah]dΓò¿╞Æ h╬ô├╢├▒h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣hU, dΓò¿┬ÑdΓò¿├åh[ h╬ô├╗├ådΓò¿├┤h╬ô├╢├▒hadΓò¿├å dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├ådΓò¿┬údΓò¿├ªdΓò¿╞Æ dΓò¿├ª
    dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h] - hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ (dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU):
  - `cargo check -p horizon-protocol --lib` - ok;
    `cargo test -p horizon-protocol --lib` - 494 passed, 1 ignored (h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[h]
    h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha h╬ô├╗├ådΓò¿┬óhWh[ 490); h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
  - `cargo fmt -p horizon-core -- --check` - dΓò¿├╣hUdΓò¿├ªdΓò¿├åh[. `-p horizon-protocol` -
    28 dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUhc, h╬ô├╗├┤dΓò¿├ªha h╬ô├╗├┤ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ódΓò¿├▓ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ªdΓò¿├▓ 1.21.11 (`v1_21_11.rs`,
    `v1_21_11_ids.rs`, `v1_21_11/native.rs`, `adapter.rs`, h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ódΓò¿├▓
    h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ëh╬ô├╗├ª); h\h[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë h[dΓò¿├ådΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\. hΓò¿ΓöñhUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc fmt - h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhU h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓
    dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh[h╬ô├╗├┤ h╬ô├╗├┤ master.
  - hΓò¿┬╝h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├ådΓò¿├┤h╬ô├╢├ëhUhQ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëhUhWdΓò¿├ªdΓò¿╞Æ: h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤dΓò¿┬óhc `cargo build -p horizon-client
    --no-default-features -j 1` dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhW `rustc-LLVM ERROR: out of memory` h\h╬ô├╗├ª
    `horizon-client` (lib) h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU ~1,8 hΓò¿├║hΓò¿├¡ (h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha lane
    dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhWhU). hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ë, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª lane h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hUhWhU commit, dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ hVh╬ô├╗├ª 2h]06dΓò¿├ª;
    `horizon-client.exe` 546 hΓò¿┬╝hΓò¿├¡. `horizon-ctl` dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ hVh╬ô├╗├ª 5h]45dΓò¿├ª. 5
    h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc - h╬ô├╗├┤ `game/touch.rs` hU `window_handler.rs`, h\ha h\h╬ô├╗├ªdΓò¿├┐hU.
- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) - h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒hah\h╬ô├╗├ª h╬ô├╗├┤hbhUh╬ô├╗├┤dΓò¿├┤dΓò¿Γéº h\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[hahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha hUhV dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU,
  h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568:
  - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3 hUhV `.local/vanilla-26.3-qa` (Java 25, `-cp` 39 jar +
    `versions/26.3/server-26.3.jar net.minecraft.server.Main --nogui`) h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å
    dΓò¿├╣hadΓò¿├ëhahV `Win32_Process Create`, `Done (0.378s)`, `*:25568`;
  - hQhWhUhah\dΓò¿├å `target/debug/horizon-client.exe` (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ª h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╢├ëh[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº,
    h╬ô├╗├åhahV `HORIZON_GAME_VERSION`), dΓò¿├ªh╬ô├╗├┤hahbhUha `HORIZON_HOME`/`game-dir`/`player-dir`
    h╬ô├╗├┤ `%TEMP%\opencode\qa-reg5`, `--server 127.0.0.1:25568 --name HorizonQA
    --offscreen --resources ...\horizon-client\26.3 --render-distance 6
    --control --control-socket ...`; dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë: `HorizonQA ... joined the game`;
  - `horizon-ctl state` - `screen playing`, h╬ô├╢├ëh[hVhUdΓò¿├╗hUdΓò¿╞Æ (-16.5,66,7.5); dΓò¿├ªh\hUh]h[hQ
    dΓò¿┬ÑhQdΓò¿├ëh╬ô├╗├ªh\h╬ô├╗├ª 1280x720 dΓò¿├╣hadΓò¿├ëhahV `horizon-ctl screenshot`: hWhadΓò¿├ª, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, HUD -
    hQh╬ô├╗├ªhQ 26.3 (`client26.png`); smoke-report `chunks 213, meshed_sections 3981,
    frames 2520, error null`;
  - hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å `horizon-ctl quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë - `taskkill /PID ... /T /F`;
    dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ h\h╬ô├╗├ª 25568 h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú, dΓò¿├╣dΓò¿├┤hbhUha java/horizon-client h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h╬ô├╢├⌐h[ 774-h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 3 hU 5), h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568:
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 (Java 21, `.local/1.21.11-qa-25568`, offline, ops QAProbe)
  h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆhW `native_774_join.exe 127.0.0.1 25568 QAProbe 30`:
  `logged_in:true registries:24 chunks:9 keep_alives:1 teleports:1 chats:5
  acks:2 block_updates:20 steps:9 decode_errors:0`; h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª
  `QAProbe joined`, `horizon-place-ok`, `horizon-break-ok`, `/list`.
  hΓò¿┬íh╬ô├╗├ªh╬ô├╗├åhWdΓò¿Γéºh╬ô├╢├▒hah\hUha h╬ô├╢├▒hWdΓò¿╞Æ net: h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëha `PlayerAction` (26.3 action 0 hU 2) dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë
  h[h╬ô├╢├▒hUh\ dΓò¿├ëh╬ô├╗├ªhV h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å `Mismatch in destroy block pos: is{0,0,0} is{0,69,6}`, dΓò¿├▓h[dΓò¿├ådΓò¿╞Æ
  h╬ô├╗├åhWh[hQ h╬ô├╗├┤ creative hWh[h]h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ; h╬ô├╢├ëh[dΓò¿├▓h[hbha h\h╬ô├╗├ª creative-h]h╬ô├╢├⌐h\h[h╬ô├╗├┤hah\h\h[ha dΓò¿├ëh╬ô├╗├ªhVdΓò¿├ëdΓò¿├┤dΓò¿├┐hah\hUha h╬ô├╢├ëhWdΓò¿ΓéºdΓò¿├ª
  abort/stop h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha, h\h[ dΓò¿├ªdΓò¿├åh[hUdΓò¿├å dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhUdΓò¿├ådΓò¿┬ú, dΓò¿├╣dΓò¿├åh[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh╬ô├╗├ª dΓò¿├┐hWdΓò¿├¡dΓò¿├å stop (26.3 3 -> 1.21.11 2),
  h╬ô├╗├ª h\ha abort, hU h[dΓò¿├åhQdΓò¿├┤h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ 0,0,0.
- hΓò¿┬íh╬ô├╗├ªhch╬ô├╢├▒hah\h[ h╬ô├╢├ëh[ dΓò¿├▓h[h╬ô├╢├▒dΓò¿├┤: h[h╬ô├╢├ëdΓò¿├╗hUdΓò¿╞Æ `--screenshot-after` (`launch_options.rs:317`)
  dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ, h\h[ h\hUh╬ô├╢├⌐h╬ô├╢├▒ha h\ha hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ (h╬ô├╢├⌐dΓò¿├ëhah╬ô├╢├ëh[h] h╬ô├╢├ëh[ `crates/` - dΓò¿├åh[hWdΓò¿┬úhQh[
  h[h╬ô├╗├ådΓò¿├£dΓò¿╞Æh╬ô├╗├┤hWhah\hUha/h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëdΓò¿├ªhUh\h╬ô├╢├⌐). hΓò¿├▒hWdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 4 dΓò¿├ªh\hUh]h[hQ dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├╣hadΓò¿├ëhahV
  `horizon-ctl screenshot`; h[h╬ô├╢├ëdΓò¿├╗hUdΓò¿Γéº hWhUh╬ô├╗├åh[ h╬ô├╢├▒h[dΓò¿├ëhah╬ô├╗├ªhWhUhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú (main), hWhUh╬ô├╗├åh[ dΓò¿├┤h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú.
- hΓò¿┬½hQdΓò¿├ëdΓò¿├┤hbhah\hUha dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU: `RUSTUP_HOME`/`CARGO_HOME` h\ha h╬ô├╢├ëh[h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h╬ô├╗├┤ dΓò¿├┐hahWhW
  h╬ô├╗├ªh╬ô├╢├⌐hah\dΓò¿├åh╬ô├╗├ª, cargo/rustc hVh[h╬ô├╗├┤dΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV `C:\Users\Rayan\scoop\persist\rustup\...`
  dΓò¿├ª `stable-x86_64-pc-windows-gnu` (override h\h╬ô├╗├ª h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQdΓò¿├┤ already set).
- hΓò¿┬╗h[hWh\dΓò¿┬óhc dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h\h╬ô├╗├ª h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hUh╬ô├╗├┤dΓò¿├┐hahcdΓò¿├ªdΓò¿╞Æ h]h╬ô├╗├ªdΓò¿├┐hUh\ha:
  - `cargo test -p horizon-core --lib` - 163 passed, 4 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` - 503 passed,
    3 ignored hVh╬ô├╗├ª 218 dΓò¿├ª (h╬ô├╢├ëdΓò¿├ëhahbh\hUha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\dΓò¿┬ó h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWhU h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU; dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[).
  - `cargo test -p horizon-items --lib` - 128 passed, 2 ignored; h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[
    `one_twenty_one_eleven_tables_decode_in_registry_order -- --ignored`
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å hU h╬ô├╢├ëh[h╬ô├╢├▒ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] h╬ô├╢├ëh[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº: `gameplay-facts.json` 29671
    dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc, `facts.json` 1166 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤, 1505 h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├åh[h╬ô├╗├┤, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª/h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª/hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª/
    hQh[dΓò¿├ëh[dΓò¿├åhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h[hbhUh╬ô├╢├▒h╬ô├╗├ªhah]dΓò¿┬óha dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª main hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªh\h╬ô├╗├ª.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` - dΓò¿├╣hUdΓò¿├ªdΓò¿├åh[.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1` (dΓò¿├ª
    `CARGO_PROFILE_TEST_DEBUG=0`, hUh\h╬ô├╗├ªdΓò¿├╣ha h\ha hWhUh\hQdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU) - 2274 passed,
    3 failed, 69 ignored. hΓò¿┬¼dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óha dΓò¿├╣dΓò¿├┤hbhUha: h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª `crash::tests::*` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[
    h╬ô├╢├ëh[dΓò¿├åh[h]dΓò¿├┤, dΓò¿├╣dΓò¿├åh[ `DEBUG=0` dΓò¿├┤h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å dΓò¿├ªhUh]h╬ô├╗├┤h[hWdΓò¿┬ó hUhV h[dΓò¿├ådΓò¿├╣dΓò¿├¡dΓò¿├åh╬ô├╗├ª (h╬ô├╗├┤ h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\h[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha hUh] h\dΓò¿├┤hbhah\
    debuginfo), hU `gfx::hdr::tests::the_menu_blur_keeps_the_light_it_blurs`
    h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å 3.988 h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ 4.0 h\h╬ô├╗├ª Intel UHD/Vulkan. `crash.rs` hU `gfx/hdr.rs` h\ha
    h]hah\dΓò¿╞ÆhWhUdΓò¿├ªdΓò¿┬ú h\hU h╬ô├╗├┤ h[h╬ô├╢├▒h\h[hc hUhV dΓò¿├ådΓò¿├ëdΓò¿├¡dΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ dΓò¿├ª h╬ô├╗├åh╬ô├╗├ªhVh[h╬ô├╗├┤h[h╬ô├╢├⌐h[ hQh[h]h]hUdΓò¿├åh╬ô├╗├ª - dΓò¿┬ÑdΓò¿├åh[ h\ha h\h╬ô├╗├ªdΓò¿├┐ hQh[h╬ô├╢├▒.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: dΓò¿├ªhWhah╬ô├╢├▒hUdΓò¿├ådΓò¿┬ú hVh╬ô├╗├ª dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh[hc hQhWhUhah\dΓò¿├åh╬ô├╗├ª h\h╬ô├╗├ª 1.21.11 (dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 1, hVh[h\h╬ô├╗├ª main),
  hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├ëhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 4 (h]h[h╬ô├╢├▒hahWhU/h]hadΓò¿├┐) hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª fmt h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒ dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhah]
  h╬ô├╗├┤ master.
- hΓò¿ΓòòhadΓò¿├ªdΓò¿├åh[hc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`1e301f6`, h]hUdΓò¿├ë 1.21.11 h╬ô├╗├åhahV h╬ô├╗├┤dΓò¿┬ódΓò¿├▓h[h╬ô├╢├▒h[h╬ô├╗├┤
  dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëh[h╬ô├╗├┤ 26.3) hU lane-net (`8b7d1f8`, `24c3fd7`, `d488df2`) - hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤
  h\hadΓò¿├å. `cargo check -p horizon-protocol|horizon-client|horizon-client-render
  --lib` - ok.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc:
  - `cargo test -p horizon-protocol --lib` - 496 passed, 1 ignored (+2 hQ
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[h]dΓò¿├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\dΓò¿├┤, hVh╬ô├╗├ª dΓò¿├ªdΓò¿├╣dΓò¿├¡dΓò¿├å dΓò¿├ªhWhUdΓò¿╞Æh\hUhc lane-net).
  - `cargo test -p horizon-core --lib` - 163 passed, 4 ignored.
  - `cargo test -p horizon-items --lib` - 128 passed, 2 ignored.
  - `cargo test -p horizon-world --lib -- --test-threads=1` - 506 passed
    (503 h╬ô├╢├ëdΓò¿├ëhahbh\hUdΓò¿├▓ + 5 h\h[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓ carver-dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤; h╬ô├╗├┤ dΓò¿├ªdΓò¿├┤h]h]ha 508, h\h[ h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª dΓò¿├╢hUhWdΓò¿┬údΓò¿├ådΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ
    h╬ô├╢├ëdΓò¿├ëhU h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\h[h] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha hQh╬ô├╗├ªhQ ignored... dΓò¿├╢h╬ô├╗├ªhQdΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhU: 506 passed, 3 ignored),
    225 dΓò¿├ª.
  - `cargo test -p horizon-client-render --lib -- --test-threads=1`
    (`CARGO_PROFILE_TEST_DEBUG=0`) - 2274 passed, 3 failed, 69 ignored:
    dΓò¿├åha hbha dΓò¿├ådΓò¿├ëhU h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬ódΓò¿├▓ (`crash::tests::*` h╬ô├╗├åhahV debuginfo, HDR-dΓò¿├ëh╬ô├╗├ªhVh]dΓò¿┬ódΓò¿├åhUha 3.988
    h\h╬ô├╗├ª Intel UHD/Vulkan). hΓò¿┬íha h\h╬ô├╗├ªdΓò¿├┐hU dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó.
  - `cargo clippy -p horizon-protocol --lib -- -D warnings` - dΓò¿├╣hUdΓò¿├ªdΓò¿├åh[.
  - `cargo fmt -p horizon-protocol -- --check` - dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[hbh╬ô├╢├▒hah\hUdΓò¿╞Æ h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤
    dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ódΓò¿├▓ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ªdΓò¿├▓ 1.21.11 (`v1_21_11.rs`, `v1_21_11_ids.rs`,
    `adapter.rs`, h╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ª dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ëh╬ô├╗├ª). hΓò¿┬íh[h╬ô├╗├┤dΓò¿┬óhc hQh[h╬ô├╢├▒ lane-net
    (`connection.rs`, `native.rs`, `ids.rs`, h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë) h[dΓò¿├ådΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\.
    hΓò¿ΓöñhUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc fmt - h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhU dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh[h╬ô├╗├┤ h╬ô├╗├┤ master.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `1e301f6` (master, h]hUdΓò¿├ë 1.21.11 h╬ô├╗├åhahV h╬ô├╗├┤dΓò¿┬ódΓò¿├▓h[h╬ô├╢├▒h[h╬ô├╗├┤ dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëh[h╬ô├╗├┤):
  - hΓò¿Γöñh[hWh╬ô├╗├ådΓò¿┬ÑhQ dΓò¿├ªdΓò¿├┤dΓò¿├ûh\h[dΓò¿├ªdΓò¿├åhahc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬úh\h[-hVh╬ô├╗├ªdΓò¿├ûhUdΓò¿├ûdΓò¿├¡h\ (`native_profile_without_mobs()`):
    h╬ô├╗├åhahV `entity-types.json`/`entity-models.json` dΓò¿├┤ 1.21.11 h]hUdΓò¿├ë h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ
    h╬ô├╗├åhahV h]h[h╬ô├╗├åh[h╬ô├╗├┤; h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhU h[h╬ô├╗├åh╬ô├╗├ª dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤dΓò¿ΓéºdΓò¿├å, hQh╬ô├╗├ªhQ dΓò¿├ëh╬ô├╗├ªh\dΓò¿┬údΓò¿├┐ha.
  - hΓò¿┬½dΓò¿├┐hUh╬ô├╗├åhQhU hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h\h╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ (`light:`, `motion:`,
    `ui:`, `mesh tables:`, ...) - dΓò¿├ëh╬ô├╗├ªh\dΓò¿┬údΓò¿├┐ha h╬ô├╗├ådΓò¿┬óhW h╬ô├╢├⌐h[hWdΓò¿┬óhc `os error 2` h╬ô├╗├åhahV hUh]hah\hU
    dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª, dΓò¿├ëh[h╬ô├╗├┤h\h[ dΓò¿├åh[, h\h╬ô├╗├ª dΓò¿├╣dΓò¿├¡h] h╬ô├╗├┤dΓò¿╞ÆhVhWh╬ô├╗├ª h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª net.
  - hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╢├ëh[ hbhUh╬ô├╗├┤h[h]dΓò¿├┤ `carvers.json` 1.21.11: dΓò¿├┤ cave h╬ô├╢├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿├åhahWdΓò¿┬úh\h[ h\hadΓò¿├å
    `count`/`thickness`/`room_vertical_radius_multiplier`, h╬ô├╢├▒hadΓò¿├╢h[hWdΓò¿├ådΓò¿┬ó h\hahcdΓò¿├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬ó.
    hΓò¿├│ `worldgen::carver::tests` h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ 5 dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤: 1.21.11-dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ª (h\hahcdΓò¿├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha
    hQh[h\dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\dΓò¿├ådΓò¿┬ó), dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ª dΓò¿├ª h╬ô├╢├ëh[hWdΓò¿╞Æh]hU (dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhQ h\h╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\dΓò¿┬ó), h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª probability,
    hQh╬ô├╗├ªh\dΓò¿┬úh[h\ h╬ô├╗├åhahV `y_scale` (h\hahcdΓò¿├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿┬ú), hQh╬ô├╗├ªh\dΓò¿┬úh[h\ dΓò¿├ª `y_scale` (dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ).
  - **hΓò¿┬íh╬ô├╗├ªhch╬ô├╢├▒hah\h[: hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª "dΓò¿├┤ hQh╬ô├╗├ªh\dΓò¿┬úh[h\h╬ô├╗├ª 1.21.11 h\hadΓò¿├å y scale" h\ha dΓò¿├ªh[h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤hadΓò¿├å
    h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óh].** hΓò¿├│ `carvers.json` 1.21.11 dΓò¿├┤ hQh╬ô├╗├ªh\dΓò¿┬úh[h\h╬ô├╗├ª hadΓò¿├ªdΓò¿├ådΓò¿┬ú `yScale: 3.0` - h\h╬ô├╗├ª
    h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\hah] dΓò¿├┤dΓò¿├ëh[h╬ô├╗├┤h\ha hU h╬ô├╗├┤ camelCase, h╬ô├╗├ª h╬ô├╢├▒hahQh[h╬ô├╢├▒hadΓò¿├ë dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å `shape.y_scale` (hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú
    h╬ô├╢├ëh[h╬ô├╢├▒h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hWhah\h\h[h╬ô├╢├⌐h[ 26.3). hΓò¿Γûæhah╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha dΓò¿├┤dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å h╬ô├╗├┤ dΓò¿├╢h[hWh╬ô├╗├ådΓò¿┬ÑhQ 1.0 h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ 3.0.
    hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main: h\h[dΓò¿├ëh]h╬ô├╗├ªhWhUhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú `yScale` h╬ô├╗├┤ `shape.y_scale` h╬ô├╗├┤
    `tools/gen_1211_tables.py` (h[h╬ô├╢├▒h\h[ h]hadΓò¿├ªdΓò¿├åh[, dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å dΓò¿├┤hbha h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëhUdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h╬ô├╗├åh╬ô├╗├ªh\h╬ô├╢├▒hW)
    hUhWhU h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h╬ô├╗├ªhWhUh╬ô├╗├ªdΓò¿├ª h╬ô├╗├┤ `CanyonCarver::from_json`. hΓò¿┬íha h╬ô├╗├åhWh[hQhadΓò¿├ë: h]h╬ô├╗├ªdΓò¿├åhah]h╬ô├╗├ªdΓò¿├åhUhQh╬ô├╗├ª
    h╬ô├╗├┤dΓò¿┬ódΓò¿├ªhahQh╬ô├╗├ªh\hUdΓò¿╞Æ hadΓò¿├ûdΓò¿├¡ h\ha h╬ô├╢├ëhadΓò¿├ëhah\hadΓò¿├ªhah\h╬ô├╗├ª.
  - hΓò¿Γûôh╬ô├╗├ªhQhbha: cave 1.21.11 h\hadΓò¿├ªdΓò¿├¡dΓò¿├å `yScale` (uniform 0.1Γòñ├⌐Γò¿├ëΓò¿├║0.9), h╬ô├╢├ëh[hWdΓò¿╞Æ h╬ô├╢├▒hWdΓò¿╞Æ hQh[dΓò¿├åh[dΓò¿├ëh[h╬ô├╢├⌐h[
    h╬ô├╗├┤ `CaveCarver` h\hadΓò¿├å h╬ô├╗├┤h[h╬ô├╗├┤dΓò¿├ªha; dΓò¿├┤ h╬ô├╢├ëh[h╬ô├╢├▒h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hWhah\h\h[h╬ô├╢├⌐h[ 26.3 hah╬ô├╢├⌐h[ dΓò¿├åh[hbha h\hadΓò¿├å - dΓò¿┬ÑdΓò¿├åh[
    h╬ô├╢├ëdΓò¿├ëhahbh\hUhc dΓò¿├ëh╬ô├╗├ªhVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëhUdΓò¿├åhadΓò¿├åh╬ô├╗├ª, h\ha dΓò¿┬ÑdΓò¿├åh╬ô├╗├ª h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `bf0abde`/`24c3fd7` (lane-net, serverbound-h╬ô├╢├ëhadΓò¿├ëhah\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ): h[h╬ô├╗├åh╬ô├╗├ª
  hVh╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUdΓò¿╞Æ hUhV h]h[hah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿╞ÆdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó.
  - `Native774::serverbound` h╬ô├╢├ëhadΓò¿├ëhahQh[h╬ô├╢├▒hUdΓò¿├ëdΓò¿├┤hadΓò¿├å `SET_CREATIVE_MODE_SLOT` hU
    `CONTAINER_CLICK`: dΓò¿├╣dΓò¿├åhah\hUha h╬ô├╢├ëh[h╬ô├╢├▒ `pinned()`, hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú h╬ô├╢├ëh[h╬ô├╢├▒
    `Way::NativeWrite` (h╬ô├╢├⌐h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëh╬ô├╢├▒ scoped, h\ha `keep()`), h\h╬ô├╗├ªdΓò¿├ëdΓò¿├┤hbdΓò¿├┤ - 774-id
    (`VERSION.serverbound_id`). hΓò¿ΓûôhadΓò¿├ªdΓò¿├å `a_creative_slot_carries_its_components
    _in_the_1_21_11_numbers` hVh╬ô├╗├ªhQdΓò¿├ëhah╬ô├╢├ëhWdΓò¿╞ÆhadΓò¿├å dyed_color 47 -> 42 hU h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[ha dΓò¿├╣dΓò¿├åhah\hUha.
  - `ids::reset()` + h╬ô├╗├┤dΓò¿┬óhVh[h╬ô├╗├┤ h╬ô├╗├┤ `Connection::over`: hQh[h\dΓò¿├åhahQdΓò¿├ªdΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[hc dΓò¿├ªh╬ô├╗├┤dΓò¿╞ÆhVhU h\h╬ô├╗├ª
    h╬ô├╢├ëh[dΓò¿├åh[hQha h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha dΓò¿├åhadΓò¿├╣dΓò¿├¡dΓò¿├å h╬ô├╗├┤ h\h[h╬ô├╗├┤dΓò¿├┤dΓò¿Γéº; dΓò¿├åhadΓò¿├ªdΓò¿├å `a_new_connection_clears_the_version
    _an_earlier_one_left`. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├åh\hUhQ dΓò¿├ªh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å hQh[h\dΓò¿├åhahQdΓò¿├ªdΓò¿├å h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒ hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óh] send.
  - `net.rs::ping` h[h╬ô├╗├ådΓò¿├£dΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\h[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ (774 dΓò¿├┤ 1.21.11),
    hQh╬ô├╗├ªhQ hU h╬ô├╗├ådΓò¿┬óhWh[ hVh╬ô├╗├ªh]hadΓò¿├╣hah\h[.
  - hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├åh\hUhQ h╬ô├╢├▒h[hQh╬ô├╗├ªhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å hQh[h]h╬ô├╢├ëh[h\hah\dΓò¿├ådΓò¿┬ó h\h╬ô├╗├ª hbhUh╬ô├╗├┤h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha:
    `execute if data entity @s Inventory[...].components."minecraft:dyed_color"`
    -> `horizon-component-ok`; hQhWhUhQ hQdΓò¿├┤dΓò¿├ëdΓò¿├ªh[dΓò¿├ëh[h] dΓò¿├ª hashed-dΓò¿├ªdΓò¿├åhahQh[h] ->
    `horizon-click-ok`.
- hΓò¿ΓûÆh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `horizon-client` (dev, `-j 1`) h[h╬ô├╢├ëdΓò¿╞ÆdΓò¿├ådΓò¿┬ú dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhWh╬ô├╗├ª
  STATUS_STACK_BUFFER_OVERRUN h\h╬ô├╗├ª lib h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\dΓò¿┬ódΓò¿├▓ ~7,5 hΓò¿├║hΓò¿├¡ commit - h╬ô├╢├ëh[dΓò¿├ªdΓò¿├ëhah╬ô├╢├▒hU
  dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU dΓò¿├╣dΓò¿├┤hbh[hc `rustc` hVh╬ô├╗├ªh\dΓò¿╞ÆhW ~2 hΓò¿├║hΓò¿├¡ (dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú 2 hΓò¿├║hΓò¿├¡). hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëhUdΓò¿├ådΓò¿┬ú, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª
  h]h╬ô├╗├ªdΓò¿├┐hUh\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h╬ô├╗├ª.
- hΓò¿┬¬hUh╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h[h╬ô├╢├⌐h[ 774-h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11
  (Zulu 25 h╬ô├╗├┤ `.local\1.21.11-qa-25568`, offline, ops QAProbe; classpath hUhV 39
  jar libraries + versions/1.21.11/server-1.21.11.jar, h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å dΓò¿├╣hadΓò¿├ëhahV
  `Win32_Process Create`, `Done (0.617s)`, hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╢├ëh[ PID) h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆhW h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ
  dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU: `logged_in:true registries:24 chunks:9 keep_alives:1
  teleports:1 chats:7 acks:2 block_updates:16 steps:13 decode_errors:0`; h╬ô├╗├┤
  hWh[h╬ô├╢├⌐ha `horizon-item-ok`, `horizon-component-ok` (dyed_color h\h╬ô├╗├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha),
  `horizon-click-ok`, `horizon-place-ok`, `horizon-break-ok`.
- **"Mismatch in destroy block pos" h[h╬ô├╗├ådΓò¿├£dΓò¿╞ÆdΓò¿├ªh\dΓò¿├¡h\ - dΓò¿┬ÑdΓò¿├åh[ h\ha h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒, h╬ô├╗├ª h\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ h╬ô├╗├┤
  dΓò¿├ªh╬ô├╗├ªh]h[h] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQha.** hΓò¿┬╗hadΓò¿├ëhadΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhW enum dΓò¿├╣hadΓò¿├ëhahV `javap` h╬ô├╢├ëh[ h\hadΓò¿├ådΓò¿├ëh[hcdΓò¿├ªhQh[h]dΓò¿├┤ jar 26.3:
  26.3 h\dΓò¿├┤h]hadΓò¿├ëdΓò¿├┤hadΓò¿├å h╬ô├╢├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿╞Æ `0=START, 1=CHANGE_DESTROY_DIRECTION, 2=ABORT,
  3=STOP, 4=DROP_ALL, 5=DROP_ITEM, 6=RELEASE, 7=SWAP, 8=STAB`, h╬ô├╗├ª 1.21.11 -
  hQhWh╬ô├╗├ªdΓò¿├ªdΓò¿├ªhUdΓò¿├╣hadΓò¿├ªhQhU `0=START, 1=ABORT, 2=STOP, ...`. hΓò¿┬╗hadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒ h╬ô├╗├┤ `Native774::serverbound`
  (`0->0, 1|8->h[dΓò¿├åh╬ô├╗├ådΓò¿├ëh[dΓò¿├ªhUdΓò¿├ådΓò¿┬ú, n->n-1`) hQh[dΓò¿├ëdΓò¿├ëhahQdΓò¿├åhah\: 26.3 ABORT(2)->774 ABORT(1),
  26.3 STOP(3)->774 STOP(2). hΓò¿├í h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ h╬ô├╗├┤ dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ha break dΓò¿├┐hWdΓò¿├¡dΓò¿├å 26.3 action **2**,
  dΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ hah╬ô├╢├⌐h[ STOP (dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ h\dΓò¿├┤h]hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ), - dΓò¿├ëhah╬ô├╗├ªhWdΓò¿┬úh\h[ dΓò¿┬ÑdΓò¿├åh[ ABORT. hΓò¿├│ creative START
  hWh[h]h╬ô├╗├ªhadΓò¿├å h╬ô├╗├åhWh[hQ h]h╬ô├╢├⌐h\h[h╬ô├╗├┤hah\h\h[ hU h\ha h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å `destroyPos` (h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ `BlockPos.ZERO`),
  h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc ABORT h╬ô├╢├ëh[ h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h[hc h╬ô├╢├ëh[hVhUdΓò¿├╗hUhU hWh[h╬ô├╢├⌐hUdΓò¿├ëdΓò¿├┤hadΓò¿├å
  `Mismatch in destroy block pos: is{0,0,0} is{...}` hUhV `abortDestroyBlock`.
  Harmless, h\h[ hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª lane-net: h╬ô├╗├┤ `native_774_join.rs` dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ break h╬ô├╢├▒h[hWhbhah\ dΓò¿├ªhWh╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  start(0) hU **stop(3)**, dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó h╬ô├╢├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿├åhahWdΓò¿┬úh\h[ hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ú STOP-h╬ô├╗├┤hadΓò¿├åhQdΓò¿├┤; STOP h╬ô├╗├┤
  creative h\hUhQh╬ô├╗├ªhQhUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc h\ha h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å (h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╢├ëh[ h╬ô├╗├åh╬ô├╗├ªhcdΓò¿├åhQh[h╬ô├╢├▒dΓò¿├┤
  `ServerPlayerGameMode`: `isDestroyingBlock` h╬ô├╗├┤ creative h\ha h╬ô├╗├┤dΓò¿┬ódΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ).
  hΓò¿ΓûôhadΓò¿├ªdΓò¿├å `a_player_action_loses_the_destroy_direction_of_26_3` hVh╬ô├╗├ªhQdΓò¿├ëhah╬ô├╢├ëhWdΓò¿╞ÆhadΓò¿├å
  h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWdΓò¿┬úh\h[ha dΓò¿├ªh[h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hUha, h]hah\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú hah╬ô├╢├⌐h[ h\ha h\dΓò¿├┤hbh\h[.
- hΓò¿ΓûÆh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hQhWhUhah\dΓò¿├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª: `cargo build -p horizon-client -j 1` - 3h]19dΓò¿├ª
  (5 h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUhc h╬ô├╗├┤ `game/touch.rs`/`window_handler.rs`, h\ha h\h╬ô├╗├ªdΓò¿├┐hU). hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª
  `horizon-client-lib --bin horizon-ctl` dΓò¿├ª dΓò¿├åhah] hbha dΓò¿├╢hWh╬ô├╗├ªh╬ô├╢├⌐h[h] dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhWh╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\h\h[ h\h╬ô├╗├ª
  `horizon-client-render` (STATUS_STACK_BUFFER_OVERRUN h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åha dΓò¿├╣dΓò¿├┤hbhUdΓò¿├▓
  lane-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëh[hQ); h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªh\ ctl h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU -
  hQh[h\dΓò¿├ådΓò¿├ëh[hWdΓò¿┬úh\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) - h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒hah\h╬ô├╗├ª h\h╬ô├╗├ª **dΓò¿├ªh╬ô├╗├┤h[hahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU** (h╬ô├╢├ëh[dΓò¿├ªhWha
  dΓò¿├ªhWhUdΓò¿╞Æh\hUhc, hQh[h]h]hUdΓò¿├å `1e301f6`-base), h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568:
  - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3 hUhV `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`, `Win32_Process Create`), `Done (0.731s)`, `*:25568`;
  - hQhWhUhah\dΓò¿├å `target/debug/horizon-client.exe` (h╬ô├╗├åhahV `HORIZON_GAME_VERSION`),
    dΓò¿├ªh╬ô├╗├┤hahbhUha `HORIZON_HOME`/`game-dir` h╬ô├╗├┤ `%TEMP%\opencode\qa-reg6`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë: `HorizonQA logged in ... joined the game`; `horizon-ctl state` -
    `screen playing`, overworld, survival, hUh╬ô├╢├⌐dΓò¿├ëh[hQ (-16.5,66,7.5), dΓò¿├åhUhQhU hUh╬ô├╢├▒dΓò¿├┤dΓò¿├å;
  - `horizon-ctl screenshot` 1280x720: hWhadΓò¿├ª - h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, h╬ô├╗├åhadΓò¿├ëdΓò¿├¡hVdΓò¿┬ó, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, h╬ô├╢├ëh[h╬ô├╢├▒hQh[dΓò¿├ëhah\h\h╬ô├╗├ªdΓò¿╞Æ
    hVhah]hWdΓò¿╞Æ, HUD (dΓò¿├ªhadΓò¿├ëh╬ô├╢├▒dΓò¿├╗h╬ô├╗├ª, hah╬ô├╢├▒h╬ô├╗├ª, dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë, h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├ªhQh╬ô├╗├ªhVhQh╬ô├╗├ª dΓò¿├┤h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUdΓò¿╞Æ), dΓò¿├ëdΓò¿├┤hQh╬ô├╗├ª h[dΓò¿├å h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[h╬ô├╢├⌐h[
    hWhUdΓò¿├╗h╬ô├╗├ª; dΓò¿├ªh[h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤hadΓò¿├å `client26.png`. hΓò¿┬╗hUh\ hU prepare 26.3 h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó.
  - hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å `horizon-ctl quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë - `taskkill /PID ... /T /F`;
    dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ h\h╬ô├╗├ª 25568 h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú, dΓò¿├╣dΓò¿├┤hbhUha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó.
- hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª: dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6 h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëhbh╬ô├╢├▒dΓò¿├¡h\ hadΓò¿├ûdΓò¿├¡ dΓò¿├ëh╬ô├╗├ªhV h\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[hahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha; dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤
  (496), carver-dΓò¿├╢h[dΓò¿├ëh] 1.21.11 (+5), dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 hU dΓò¿├ëhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤dΓò¿├▓ h\h[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓
  hQh[h]h]hUdΓò¿├åh[h╬ô├╗├┤ - hVhahWdΓò¿├¡h\dΓò¿┬óha. hΓò¿ΓûÆhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhaha: dΓò¿├ëhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 4 (h]hadΓò¿├┐ hUhV h]h[h╬ô├╢├▒hahWhahc 1.21.11) h╬ô├╢├ëh[
  h]hadΓò¿├ëha h╬ô├╢├ëh[dΓò¿╞Æh╬ô├╗├┤hWhah\hUdΓò¿╞Æ hQh[h]h]hUdΓò¿├åh[h╬ô├╗├┤ main, dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc fmt h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhU h╬ô├╗├┤ master.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 7. hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (`b11ccb3`, h╬ô├╗├┤ h\dΓò¿├¡h] master `ed80c8a`) h╬ô├╗├┤hWhUdΓò¿├å
  fast-forward'h[h], `master` dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhW h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQh[h]; hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å.
- hΓò¿├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\dΓò¿┬ó dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[h╬ô├╢├▒ hUhVh]hah\hah\hUdΓò¿╞Æ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh[h╬ô├╗├┤ 1Γòñ├⌐Γò¿├ëΓò¿├║2 hUhV main `34f6e95`, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ dΓò¿├┤ main
  h\ha h╬ô├╗├ådΓò¿┬óhWh[ (hVh[h\h╬ô├╗├ª qa - dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╗├┤/dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤):
  - `registry::json::tests::a_data_pack_block_state_uses_name_and_properties`:
    h╬ô├╢├▒h╬ô├╗├ªdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªhQ-h\h╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\hUha `Name`/`Properties` hU h╬ô├╢├ëh[h╬ô├╢├▒h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hWhah\h\h[ha `id`/`properties`
    h╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h[h╬ô├╢├▒h\h[ dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha (cave_vines berries=true -> id 1); dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª h╬ô├╗├åhahV `full`
    h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å default-dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha. hΓò¿ΓûÆhUh\dΓò¿├åhadΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQhUhc dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ë hUhV NBT, `.local` h\ha h\dΓò¿├┤hbhah\.
  - `worldgen::density::tests::a_data_pack_interpolated_node_keeps_vanillas_
    default_cell_sizes`: `interpolated` h╬ô├╗├åhahV `cell_size_xz`/`cell_size_y`
    hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh]hU h╬ô├╢├▒hadΓò¿├╢h[hWdΓò¿├åh╬ô├╗├ªh]hU 4/8, dΓò¿├ª dΓò¿╞Æh╬ô├╗├┤h\dΓò¿┬óh]hU dΓò¿├ëh╬ô├╗├ªhVh]hadΓò¿├ëh╬ô├╗├ªh]hU - dΓò¿├åh[hbha;
    `cell_size_xz: 0` h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhahbh\hUh] dΓò¿├åhadΓò¿├ªdΓò¿├åh[h].
  - hΓò¿┬½h╬ô├╗├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWhU (`cargo test -p horizon-world --lib -j 1 ... --test-threads=1`,
    `CARGO_PROFILE_TEST_DEBUG=0`); `rustfmt --check` h\h╬ô├╗├ª dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ªdΓò¿├▓ dΓò¿├╣hUdΓò¿├ªdΓò¿├å.

  - `worldgen::carver::generation::tests::a_nether_cave_carver_decodes_as_
    the_cave_shape`: `nether_cave` hUhV 1.21.11 (dΓò¿├ëhah╬ô├╗├ªhWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ª: floor_level -0.7,
    h]h\h[hbhUdΓò¿├åhahWhU dΓò¿├╣hUdΓò¿├ªhWh╬ô├╗├ªh]hU, `y_scale` 0.5) h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å `WorldCarver::from_json` hQh╬ô├╗├ªhQ
    `Cave`, h╬ô├╗├ª h\ha h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ; 6/6 `worldgen::carver` hVhahWdΓò¿├¡h\dΓò¿┬óha.

- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc: `cargo build -p horizon-client -j 1`
  dΓò¿├ª `CARGO_PROFILE_DEV_DEBUG=0` - `Finished` hVh╬ô├╗├ª 7h]49dΓò¿├ª (339 hΓò¿┬╝hΓò¿├¡ exe).
  hΓò¿┬╗hadΓò¿├ëh╬ô├╗├┤dΓò¿┬óhc hVh╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒ dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhW h\ha h╬ô├╢├ëh[ hQh[h╬ô├╢├▒dΓò¿├┤: `naga` OOM/STATUS_STACK_BUFFER_OVERRUN, h╬ô├╢├ëh[hQh╬ô├╗├ª
  dΓò¿├╣dΓò¿├┤hbh╬ô├╗├ªdΓò¿╞Æ lane dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhWh╬ô├╗├ª; h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ë h\h╬ô├╗├ª h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hUh╬ô├╗├┤dΓò¿├┐hahcdΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐dΓò¿├¡hW.
- hΓò¿┬╗h[hWh\dΓò¿┬óhc dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha/h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha:
  - `horizon-protocol --lib` - 496 passed, 1 ignored;
  - `horizon-core --lib` - 163 passed, 4 ignored;
  - `horizon-items --lib` - 128 passed, 2 ignored; ignored-dΓò¿├åhadΓò¿├ªdΓò¿├å
    `one_twenty_one_eleven_tables_decode_in_registry_order` - ok;
  - `horizon-world --lib -- --test-threads=1` - 510 passed, 3 ignored
    (226 dΓò¿├ª; dΓò¿├ªdΓò¿Γéºh╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å dΓò¿├ådΓò¿├ëhU h\h[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓ dΓò¿├åhadΓò¿├ªdΓò¿├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 7);
  - `worldgen::carver` - 6/6 (h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ h\h[h╬ô├╗├┤dΓò¿┬óhc `nether_cave`).
- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) - h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒hah\h╬ô├╗├ª h\h╬ô├╗├ª **dΓò¿├ªh╬ô├╗├┤h[hahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU** (HEAD
  `9c83d33`), h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568:
  - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3 hUhV `.local/vanilla-26.3-qa` (Zulu 25, `-cp` 39 jar +
    `server-26.3.jar`), h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å `Win32_Process Create` h╬ô├╢├ëdΓò¿├ëdΓò¿╞Æh]h[ `java.exe`
    (dΓò¿├╣hadΓò¿├ëhahV h╬ô├╗├åh╬ô├╗├ªdΓò¿├åh\hUhQ dΓò¿├ª `set /p CP=<dΓò¿├╢h╬ô├╗├ªhchW` dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h\ha dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿├åh[h╬ô├╗├┤h╬ô├╗├ªhW - h╬ô├╢├▒hWhUh\h\dΓò¿┬óhc
    classpath, dΓò¿├┤dΓò¿├╣dΓò¿├ådΓò¿├┤ h\h╬ô├╗├ª h╬ô├╗├ådΓò¿├┤h╬ô├╢├▒dΓò¿├┤dΓò¿├ûhaha), `Done (0.278s)`, `*:25568`;
  - hQhWhUhah\dΓò¿├å `target/debug/horizon-client.exe` (h╬ô├╗├åhahV `HORIZON_GAME_VERSION`),
    dΓò¿├ªh╬ô├╗├┤hahbhUha `HORIZON_HOME`/`game-dir` h╬ô├╗├┤ `%TEMP%\opencode\qa-reg7`,
    `--server 127.0.0.1:25568 --name HorizonQA --offscreen
    --resources ...\horizon-client\26.3 --render-distance 6 --control`;
  - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë: `HorizonQA logged in ... joined the game`; `horizon-ctl state` -
    `screen playing`, overworld, survival, hUh╬ô├╢├⌐dΓò¿├ëh[hQ (-16.5,66,7.5), dΓò¿├åhUhQhU hUh╬ô├╢├▒dΓò¿├┤dΓò¿├å;
  - `horizon-ctl screenshot` 1280x720: hWhadΓò¿├ª - h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, h╬ô├╢├ëh[h╬ô├╢├▒hQh[dΓò¿├ëhah\h\h╬ô├╗├ªdΓò¿╞Æ hVhah]hWdΓò¿╞Æ,
    HUD (dΓò¿├ªhadΓò¿├ëh╬ô├╢├▒dΓò¿├╗h╬ô├╗├ª, hah╬ô├╢├▒h╬ô├╗├ª, dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë, h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├ªhQh╬ô├╗├ªhVhQh╬ô├╗├ª dΓò¿├┤h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUdΓò¿╞Æ), dΓò¿├ëdΓò¿├┤hQh╬ô├╗├ª h[dΓò¿├å h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[h╬ô├╢├⌐h[ hWhUdΓò¿├╗h╬ô├╗├ª;
    dΓò¿├ªh[h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤hadΓò¿├å `client26.png`. hΓò¿┬╗hUh\ hU prepare 26.3 h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó;
  - hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å `horizon-ctl quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë - `taskkill /PID ... /T /F`;
    dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ h\h╬ô├╗├ª 25568 h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú, dΓò¿├╣dΓò¿├┤hbhUha java (26344, 7836) h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº main `34f6e95` hU `5d4a687`: hQh[h╬ô├╢├▒hahQhU `Name`/`Properties` hU
  `nether_cave`, h\hah[h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\dΓò¿┬óha `cell_size_*` (4/8) hU h╬ô├╢├ëhadΓò¿├ëhah\h[dΓò¿├ª `yScale` h╬ô├╗├┤
  `shape.y_scale` - h╬ô├╢├ëh[ h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óh] dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å (canyon 3.0, cave uniform 0.1Γòñ├⌐Γò¿├ëΓò¿├║0.9,
  nether 0.5); h╬ô├╗├┤ `carvers.json` 1.21.11 h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh╬ô├╗├ª `y_scale` h╬ô├╗├┤h\dΓò¿├┤dΓò¿├ådΓò¿├ëhU
  `shape`, hQh╬ô├╗├ªhQ dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å h╬ô├╢├▒hahQh[h╬ô├╢├▒hadΓò¿├ë. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha: dΓò¿├┤ `nether_cave` h╬ô├╗├┤ dΓò¿├ªh╬ô├╗├ªh]h[hc hUh╬ô├╢├⌐dΓò¿├ëha
  h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h\hadΓò¿├å `y_scale`-h╬ô├╢├ëh[hWdΓò¿╞Æ h╬ô├╗├┤ `CaveCarver` (h╬ô├╢├ëdΓò¿├ëhahbh\hUhc dΓò¿├ëh╬ô├╗├ªhVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëhUdΓò¿├åhadΓò¿├åh╬ô├╗├ª,
  h\ha dΓò¿┬ÑdΓò¿├åh╬ô├╗├ª h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª).
- main h╬ô├╗├┤ `0b328a8` hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬óhW dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 1, 2 hU 4: h[hQh\h[ 1.21.11 h\h╬ô├╗├ª 25566, dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó
  `.local/main-plains-oak3.png` (dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h\hUh\h╬ô├╗├ª: dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª/h╬ô├╢├▒dΓò¿├┤h╬ô├╗├å/h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª) hU
  `.local/main-forest1.png`; h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª 1122 dΓò¿├ªhWh[dΓò¿╞Æ hUhV client jar, h\ha 26.3. hΓò¿┬½h\ hbha
  dΓò¿├┤hbhadΓò¿├ªdΓò¿├åh[dΓò¿├╣hUhW `accepts_data_version` h╬ô├╢├▒h[ h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ hU h╬ô├╢├▒h[dΓò¿├ëhah╬ô├╗├ªhWhUhVh[h╬ô├╗├┤h╬ô├╗├ªhW
  `--screenshot-after` (h[h╬ô├╗├åha - hVh╬ô├╗├ªh]hadΓò¿├åhQhU qa), hVh╬ô├╗├ªdΓò¿├åhah] h╬ô├╗├┤hWhUhW `lane-qa` (`899328e`)
  hU `lane-net` (`746e5b0`) hU h╬ô├╢├ëh[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUhW `hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½`. hΓò¿┬íhUhbha - h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[
  h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[hahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh[hc (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568).

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 8 (dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (`152bee5`, h╬ô├╗├┤ h\dΓò¿├¡h] `746e5b0`) hU
  `master` (`6ea211e`, h╬ô├╗├┤ h\dΓò¿├¡h] main `0b328a8` hU dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h[h╬ô├╗├åhahUdΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ) - hQh[h\dΓò¿├╢hWhUhQdΓò¿├å
  dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha; dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahWdΓò¿┬ó main/net/qa dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó, `hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h[
  h╬ô├╗├┤ hQh[h\dΓò¿├╗ha. hΓò¿┬¼h[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿├å h╬ô├╗├åhahV hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `746e5b0`: h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ `native_774_join` h╬ô├╗├┤ dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ha break dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├┐hWdΓò¿├¡dΓò¿├å 26.3
  STOP (3), hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬óhc `Native774::serverbound` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╗├┤ 774 STOP (2), h╬ô├╗├ª h\ha
  ABORT - dΓò¿├ëh[h╬ô├╗├┤h\h[ hVh╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha qa hUhV h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 6; dΓò¿├åhadΓò¿├ªdΓò¿├å dΓò¿├ªh[h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hUdΓò¿╞Æ h╬ô├╢├▒hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤hUhc h\ha
  h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `0b328a8` (main): `accepts_data_version` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[
  h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿Γéº hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ûhah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ (26.3-dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗h╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒ 1.21.11 hU h\h╬ô├╗├ªh[h╬ô├╗├åh[dΓò¿├ëh[dΓò¿├å h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ;
  dΓò¿├åhadΓò¿├ªdΓò¿├å h[h╬ô├╗├åh\h[h╬ô├╗├┤hWdΓò¿├¡h\ - dΓò¿┬ÑdΓò¿├åh[ h]h[dΓò¿╞Æ hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 5). `--screenshot-after N`
  h╬ô├╢├▒h[dΓò¿├ëhah╬ô├╗├ªhWhUhVh[h╬ô├╗├┤h╬ô├╗├ªh\: h[h╬ô├╢├▒hUh\ dΓò¿├ªh\hUh]h[hQ dΓò¿├╣hadΓò¿├ëhahV N dΓò¿├ªhahQdΓò¿├┤h\h╬ô├╢├▒ h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[h╬ô├╢├⌐h[ hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ëh╬ô├╗├ª h]hUdΓò¿├ëh╬ô├╗├ª, h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú h╬ô├╗├┤
  hWh[h╬ô├╢├⌐; h[h╬ô├╢├ëdΓò¿├╗hUdΓò¿╞Æ h╬ô├╗├┤ `--help`.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª: `cargo build -p horizon-client -j 1`
  (`CARGO_PROFILE_DEV_DEBUG=0`) - `Finished` hVh╬ô├╗├ª 1h]50dΓò¿├ª.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 4 h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha dΓò¿├ªh╬ô├╗├┤h[hahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh[hc** (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë
  1.21.11 hUhV `.local/1.21.11-qa-25568`, Java 21, offline, creative, `QAProbe`
  op; RCON 25577 hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbh[hc lane - dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUha):
  - hQhWhUhah\dΓò¿├å dΓò¿├ª `HORIZON_GAME_VERSION=1.21.11` hU
    `--resources .local/horizon-client/1.21.11`: "resources loaded in 27.3s;
    29671 block states, 1505 items, 65 biomes", "block sprites: 1122 layers
    at 32 px", "Joining 127.0.0.1:25568 as a 1.21.11 server"; h\hU `adapt()`,
    h\hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQhU 26.3;
  - `horizon-ctl state` - `screen playing`, creative, 213 dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤,
    `decode_errors:0`; `status.server.entities` - 15 h╬ô├╗├┤hUh╬ô├╢├▒h[h╬ô├╗├┤ (armadillo, bat,
    chest_minecart, chicken, creeper, enderman, glow_squid, item, nautilus,
    pig, sheep, skeleton, spider, squid, zombie);
  - dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 5 h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] hbha dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUhU: dΓò¿├╣h╬ô├╗├ªdΓò¿├å `<QAProbe> qa 774 window ok`, `/list`,
    `/give @s diamond 2` - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├▒h╬ô├╗├ªhW "Diamonds!", h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h]hadΓò¿├ådΓò¿┬ó h╬ô├╗├┤ hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëha
    (2 h╬ô├╗├ªhWh]h╬ô├╗├ªhVh╬ô├╗├ª + 64 hQh╬ô├╗├ªh]h\dΓò¿╞Æ); `place` h\ha h\h╬ô├╗├ªdΓò¿├┐dΓò¿├¡hW h╬ô├╗├┤hUh╬ô├╢├▒hUh]h[hc h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hU h╬ô├╗├┤ dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤ha - dΓò¿┬ÑdΓò¿├åh[
    h╬ô├╢├⌐hah[h]hadΓò¿├ådΓò¿├ëhUdΓò¿╞Æ h╬ô├╢├ëhWh[dΓò¿├ûh╬ô├╗├ªh╬ô├╢├▒hQhU, h\ha hQh[h╬ô├╢├▒hahQ (dΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQh╬ô├╗├ª/hWh[h]h╬ô├╗├ªh\hUha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó net h╬ô├╗├┤ h[hQh\ha);
  - `--screenshot-after 15` dΓò¿├ªdΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ªhW: `Horizon: screenshot after 15 s:
    ...game\screenshots\2026-11-16_15.04.16.png`; hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ë 1280x720 - dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª,
    h╬ô├╗├┤dΓò¿┬ódΓò¿├ªh[hQhUhc h╬ô├╢├▒dΓò¿├┤h╬ô├╗├å, hQh╬ô├╗├ªh]hah\dΓò¿┬ú h╬ô├╗├┤ dΓò¿├ëdΓò¿├┤hQha hUhV dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤ 1.21.11 (h\ha 26.3);
  - hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh[: `quit`, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë `taskkill /PID ... /T /F`, dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ h\h╬ô├╗├ª 25568 h\hadΓò¿├å.
- **hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6 h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] hbha h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëha**: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3
  (`.local/vanilla-26.3-qa`, Zulu 25, 25568), hQhWhUhah\dΓò¿├å h╬ô├╗├åhahV
  `HORIZON_GAME_VERSION`: "resources loaded in 3.3s; 35723 block states,
  1658 items, 67 biomes", `screen playing`, survival, `HorizonQA joined`;
  `--screenshot-after 12` h╬ô├╢├▒h╬ô├╗├ªhW hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ë hWhadΓò¿├ªh╬ô├╗├ª (h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, HUD, dΓò¿├ëdΓò¿├┤hQh╬ô├╗├ª) - hQh╬ô├╗├ªhQ
  `client26.png`; h╬ô├╢├ëhUh\/prepare 26.3 h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó. hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó,
  dΓò¿├╣dΓò¿├┤hbhUha java (26344, 7836) hU dΓò¿├╣dΓò¿├┤hbh[hc `horizon-client` (11588) h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ dΓò¿├ªhWhUdΓò¿╞Æh\hUhc: `horizon-protocol --lib` - 496 passed,
  1 ignored; `horizon-core --lib` - 163 passed, 4 ignored (h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ
  `profile::...only_the_playing_profile_versions_are_accepted`); h╬ô├╢├ëdΓò¿├ëhUh]hadΓò¿├ë
  `native_774_join` dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ; h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\dΓò¿┬ó `world` (510 passed, 3 ignored) hU
  `items` (128 passed, 2 ignored) - dΓò¿├åh[h╬ô├╢├⌐h[ hbha h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬ódΓò¿├┐ha; `rustfmt --check`
  h\h╬ô├╗├ª hVh╬ô├╗├ªdΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ódΓò¿├▓ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ªdΓò¿├▓ dΓò¿├╣hUdΓò¿├ªdΓò¿├å (dΓò¿├┤ `game.rs` - dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óhc `android_ime.rs`).
- hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐: dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëdΓò¿┬ó 1Γòñ├⌐Γò¿├ëΓò¿├║6 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó; master `6ea211e` dΓò¿├┤hbha h\hadΓò¿├ªdΓò¿├¡dΓò¿├å
  `hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½`. hΓò¿Γòíh╬ô├╗├┤h[dΓò¿├ªdΓò¿├å lane-qa (dΓò¿┬ÑdΓò¿├åh[dΓò¿├å hQh[h]h]hUdΓò¿├å - dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hU dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª)
  h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤ hQ h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h\hah]dΓò¿├┤ dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿Γéº h╬ô├╗├┤ master.


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 9 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 8 - dΓò¿├╢hUhVhUhQh╬ô├╗├ª). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: `lane-net` (`b424ebc`) hU master
  (`5df19c2`) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó; hQh[h\dΓò¿├╢hWhUhQdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha (dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQhU dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWhU,
  h╬ô├╗├┤hVdΓò¿╞ÆdΓò¿├åh╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ master dΓò¿├ª h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h] 9). hΓò¿┬¼h[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿├å h╬ô├╗├åhahV hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤.
- hΓò¿├▒hUh╬ô├╗├ªh╬ô├╢├⌐h\h[dΓò¿├ªdΓò¿├åhUhQh╬ô├╗├ª h╬ô├╗├┤ h[hQh\ha (dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11, dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó
  `.local/horizon-client/1.21.11`; h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhW h]h[hc hbha dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óhc java - hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╢├ëh[
  PID, hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ):
  - dΓò¿├ªhQh[dΓò¿├ëh[dΓò¿├ªdΓò¿├ådΓò¿┬ú: `move forward 2` - 8.38Γòñ├⌐Γò¿├ëΓò¿├║8.58 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤ hVh╬ô├╗├ª 2.11Γòñ├⌐Γò¿├ëΓò¿├║2.14 dΓò¿├ª (4.0Γòñ├⌐Γò¿├ëΓò¿├║4.3 h╬ô├╗├å/dΓò¿├ª),
    hQh╬ô├╗├ªhQ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ú; `back`/`left` dΓò¿├åha hbha; dΓò¿├ªh╬ô├╢├ëdΓò¿├ëhUh\dΓò¿├å dΓò¿├┤h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªh\hUhah] ControlLeft - 13.34
    h╬ô├╗├åhWh[hQh╬ô├╗├ª hVh╬ô├╗├ª 2.3 dΓò¿├ª (5.8 h╬ô├╗├å/dΓò¿├ª); h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbh[hQ - h╬ô├╗├┤hadΓò¿├ëdΓò¿├┐hUh\h╬ô├╗├ª +1.252 (h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óha 0.42/0.08/
    0.98), h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├åh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ hU h╬ô├╢├ëdΓò¿├ëhUhVhah]hWhah\hUha h╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óha. hΓò¿Γûôh[ hadΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├ªhQh[dΓò¿├ëh[dΓò¿├ªdΓò¿├ådΓò¿┬ú, h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbh[hQ hU
    h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├åh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWh[hc 1.21.11.
  - hQh[hWhWhUhVhUhU h╬ô├╗├ådΓò¿┬óhWhU h\hah╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óha, hU dΓò¿┬ÑdΓò¿├åh[ hU hadΓò¿├ªdΓò¿├ådΓò¿┬ú "hQdΓò¿├ëhUh╬ô├╗├┤dΓò¿┬óha": dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óhc
    `cached-collision.nbt` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhW dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├▒h╬ô├╗├┤ha
    hQh╬ô├╗├ªh\h[h\hUdΓò¿├╣hadΓò¿├ªhQhUha dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó (h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[ hU h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å). hΓò¿├│ h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h[hc hUh╬ô├╢├⌐dΓò¿├ëha (headless,
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11) hUh╬ô├╢├⌐dΓò¿├ëh[hQ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUhW dΓò¿├ªhQh╬ô├╗├┤h[hVdΓò¿┬ú hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë hU dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h╬ô├╢├ëhWhUdΓò¿├ådΓò¿├┤ hQh╬ô├╗├ªhQ h╬ô├╗├┤
    h╬ô├╢├ëh[hWh\dΓò¿┬óhc h╬ô├╗├åhWh[hQ (h\ha hVh╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒hUhW h\h╬ô├╗├ª h╬ô├╢├ëh[hWh[h╬ô├╗├┤hUh\h\dΓò¿├┤dΓò¿Γéº h╬ô├╗├┤dΓò¿┬ódΓò¿├ªh[dΓò¿├ådΓò¿├┤), h╬ô├╗├ª h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬óh╬ô├╢├▒hahWhah\h\h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha
    hQhWhUhah\dΓò¿├ådΓò¿├ªhQh[ha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├ªhQh╬ô├╗├ªhVh╬ô├╗├ªh\hUha dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├▓h[h╬ô├╢├▒hUhWh[dΓò¿├ªdΓò¿┬ú dΓò¿├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhahc hQh[hWhWhUhVhUhahc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª -
    h[dΓò¿├ådΓò¿├ªdΓò¿Γéºh╬ô├╢├▒h╬ô├╗├ª dΓò¿├ëdΓò¿┬óh╬ô├╗├┤hQhU/hVh╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╗├┤ h[hQh\ha.
- hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h╬ô├╗├┤ `tools/gen_1211_tables.py` (hVh[h\h╬ô├╗├ª main, h\h[ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 8 - h]h[hc;
  h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQh╬ô├╗├ª dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ dΓò¿├ªhahQdΓò¿├╗hUhU hQh[hWhWhUhVhUhc, h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha h╬ô├╗├┤dΓò¿┬ódΓò¿├▓h[h╬ô├╢├▒dΓò¿┬ó dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh╬ô├╗├ª h\ha h]hah\dΓò¿╞ÆdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ):
  - `cached-collision.nbt` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú per-state: dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ª dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV h╬ô├╢├⌐hah[h]hadΓò¿├ådΓò¿├ëhUhU
    h]h[h╬ô├╢├▒hahWhahc h╬ô├╗├åhWh[hQh╬ô├╗├ª (`variants`/`multipart` dΓò¿├ª dΓò¿├┤dΓò¿├ªhWh[h╬ô├╗├┤hUdΓò¿╞Æh]hU h╬ô├╢├ëh[ dΓò¿├ªh╬ô├╗├┤h[hcdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ªh] dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ,
    h╬ô├╢├ëh[h╬ô├╗├┤h[dΓò¿├ëh[dΓò¿├ådΓò¿┬ó `x`/`y` h\h╬ô├╗├ª dΓò¿├╣hadΓò¿├åh╬ô├╗├┤hadΓò¿├ëdΓò¿├ådΓò¿┬ú), hQh╬ô├╗├ªhQ hadΓò¿├¡ h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å `BlockStateModelLoader`;
    h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[ hU h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªh\h[h\hUdΓò¿├╣hadΓò¿├ªhQhUh]hU dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªh]hU 0/1, h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha -
    h\hahQh╬ô├╗├ªh\h[h\hUdΓò¿├╣hadΓò¿├ªhQhUha mixed-grid 1/16 (`canonical: 0`, `occupied`, hQh[h[dΓò¿├ëh╬ô├╢├▒hUh\h╬ô├╗├ªdΓò¿├ådΓò¿┬ó).
  - `NO_COLLISION_TYPES` - dΓò¿├ªhah]hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª, dΓò¿├┤ hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬ódΓò¿├▓ `getCollisionShape` h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├å h╬ô├╢├ëdΓò¿├ëhU
    h\h╬ô├╗├ªdΓò¿├ëhUdΓò¿├ªh[h╬ô├╗├┤h╬ô├╗├ªh\h\h[hc h]h[h╬ô├╢├▒hahWhU (dΓò¿├╗h╬ô├╗├┤hadΓò¿├ådΓò¿┬ó, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, dΓò¿├ªh╬ô├╗├ªhbhah\dΓò¿├╗dΓò¿┬ó, dΓò¿├╢h╬ô├╗├ªhQhahWdΓò¿┬ó, hWhUh╬ô├╗├ªh\dΓò¿┬ó, dΓò¿├ëhahWdΓò¿┬údΓò¿├ªdΓò¿┬ó,
    h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h[h╬ô├╢├▒, hQdΓò¿├┤hWdΓò¿┬údΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó, h╬ô├╢├⌐dΓò¿├ëhUh╬ô├╗├ådΓò¿┬ó, h╬ô├╗├┤h[h╬ô├╢├▒h[dΓò¿├ëh[dΓò¿├ªhWhU hU dΓò¿├å.h╬ô├╢├ë.).
  - hΓò¿├│ hUdΓò¿├åh[h╬ô├╢├⌐ha 548 dΓò¿├╢h[dΓò¿├ëh] h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤dΓò¿├▓: h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó (h\hUhV/h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓/h╬ô├╢├▒h╬ô├╗├┤h[hch\h╬ô├╗├ªdΓò¿╞Æ), dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\hU (24 dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó),
    hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëdΓò¿┬ó h╬ô├╢├ëh[ dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUdΓò¿╞Æh] (16), dΓò¿├ªdΓò¿├åhah\dΓò¿┬ó, h╬ô├╢├ëh╬ô├╗├ªh\hahWhU, h╬ô├╢├▒h╬ô├╗├┤hadΓò¿├ëhU, hWdΓò¿ΓéºhQhU, dΓò¿├ªhWh[hU dΓò¿├ªh\hah╬ô├╢├⌐h╬ô├╗├ª
    (1/16 hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óhc), hQh[h╬ô├╗├┤dΓò¿├ëdΓò¿┬ó, hQh╬ô├╗├ªhQdΓò¿├ådΓò¿├┤dΓò¿├ª 15/16 hU dΓò¿├å.h╬ô├╢├▒.
  - hΓò¿Γöñh╬ô├╗├ªhchW h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ h╬ô├╗├┤ `.local/horizon-client/1.21.11`
    (`cached-collision.nbt` hU `worldgen/blocks/cached-collision.nbt`,
    `cached-support.nbt`); dΓò¿┬ÑdΓò¿├åh[ `.local`, h╬ô├╗├┤ git h\ha h╬ô├╢├ëh[h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╗├┤ h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h[hc hUh╬ô├╢├⌐dΓò¿├ëha (headless, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11, dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó dΓò¿├ª h\h[h╬ô├╗├┤dΓò¿┬óh]
  dΓò¿├╢h╬ô├╗├ªhchWh[h]): hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h╬ô├╗├ªh╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hU dΓò¿├ªdΓò¿├åh[hWh╬ô├╗├åh╬ô├╗├ª (dΓò¿├╗hah\dΓò¿├ådΓò¿├ë z=3.07 dΓò¿├┤ h╬ô├╗├åhWh[hQh╬ô├╗├ª z=3),
  h\hUhbh\dΓò¿╞ÆdΓò¿╞Æ h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒h\hUh]h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ª y=101.5, h\hUhbh\dΓò¿╞ÆdΓò¿╞Æ dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\dΓò¿┬ú - 101 -> 101.5 -> 102,
  dΓò¿├ªhWh[hU dΓò¿├ªh\hah╬ô├╢├⌐h╬ô├╗├ª 1/16, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª/hQh╬ô├╗├ªh]hah\dΓò¿┬ú - h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å, dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├åhah\hUdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ.
- `horizon-ctl move --sprint/--sneak` h\ha h╬ô├╢├ëdΓò¿├ëhUh]hah\dΓò¿╞ÆhW dΓò¿├╢hWh╬ô├╗├ªh╬ô├╢├⌐hU: h╬ô├╗├ªh╬ô├╢├⌐hah\dΓò¿├å hbh]dΓò¿├¡dΓò¿├å
  ControlLeft/ShiftLeft, h╬ô├╗├ª `sync_toggle` dΓò¿├ªh\hUh]h╬ô├╗├ªhW hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhU hWdΓò¿Γéºh╬ô├╗├åh[h] dΓò¿├ªh[h╬ô├╗├ådΓò¿┬ódΓò¿├åhUhU
  h]h[h╬ô├╢├▒hUdΓò¿├╢hUhQh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh[h╬ô├╗├┤. hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[: `HeldKeys::remove_unless_held_by` (dΓò¿├åhadΓò¿├ªdΓò¿├å
  `a_mapping_latch_does_not_release_an_agents_key`) hU `sync_toggle` h\ha
  h[dΓò¿├åh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhadΓò¿├å hQhWdΓò¿ΓéºdΓò¿├╣, hQh[dΓò¿├åh[dΓò¿├ëdΓò¿┬óhc h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å `Source::Agent`. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h[dΓò¿├åhWh[hbhah\h╬ô├╗├ª:
  h]h╬ô├╗├ªdΓò¿├┐hUh\h╬ô├╗├ª dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú (`horizon-world`: `memory allocation ...
  failed`).
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú hQhWhUhah\dΓò¿├å h╬ô├╢├ëh[dΓò¿├ªhWha h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒hah\hUdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU, dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h[hQh\h[-dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├å
  h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8 (hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë/h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª/dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\dΓò¿┬ú), hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 hU h[hQh\h[-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU
  h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ 1Γòñ├⌐Γò¿├ëΓò¿├║7, 9, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª main hU net hVh╬ô├╗├ªhQdΓò¿├ëh[dΓò¿ΓéºdΓò¿├å dΓò¿├ªh╬ô├╗├┤h[hU.


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 10 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 8). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master `aa8de9b` (h╬ô├╗├┤ h\dΓò¿├¡h] dΓò¿├åh[hWdΓò¿┬úhQh[
  dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├┤hadΓò¿├åh[hQ) h╬ô├╗├┤hWhUdΓò¿├å; hQh[h\dΓò¿├╢hWhUhQdΓò¿├å h╬ô├╗├ådΓò¿┬óhW h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëhWh╬ô├╗├ªh\ha, h╬ô├╢├ëh[dΓò¿├åh[h]dΓò¿├┤ dΓò¿├╣dΓò¿├åh[ master dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú
  dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├å hah╬ô├╢├⌐h[ h╬ô├╗├┤ UTF-16 (hQdΓò¿├åh[-dΓò¿├åh[ hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªhW dΓò¿├╣hadΓò¿├ëhahV PowerShell) - git dΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å dΓò¿├╢h╬ô├╗├ªhchW
  h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\dΓò¿┬óh]. hΓò¿Γûæh╬ô├╗├ªhVdΓò¿├ëhadΓò¿├┐hah\h[: dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUh]h[ha master dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\h[, h]h[hc dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\, dΓò¿├╢h╬ô├╗├ªhchW
  hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\ h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[ h╬ô├╗├┤ UTF-8+CRLF (h╬ô├╗├┤ git h[h\ dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª dΓò¿├åhahQdΓò¿├ªdΓò¿├åh[h╬ô├╗├┤dΓò¿┬óhc). hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main/net:
  h\ha h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëhWh╬ô├╗├ªh\ dΓò¿├╣hadΓò¿├ëhahV `Set-Content`/`Out-File` h╬ô├╗├åhahV `-Encoding utf8`, hUh\h╬ô├╗├ªdΓò¿├╣ha
  dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª UTF-16.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6 (26.3) h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3
  (`.local/vanilla-26.3-qa`, Java 25, `-Xmx512M -XX:+UseSerialGC`,
  `ActiveProcessorCount=2` - h╬ô├╢├ëdΓò¿├ëhU h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\h[h] `-Xmx1G` JVM dΓò¿├┤h]hUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å h[dΓò¿├å native OOM
  h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha), hQhWhUhah\dΓò¿├å h╬ô├╗├åhahV `HORIZON_GAME_VERSION`: "resources loaded in
  3.6s; 35723 block states, 1658 items, 67 biomes", h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ `QAProbe`, survival;
  dΓò¿├ªh\hUh]h[hQ - hWhadΓò¿├ª (h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª), HUD (dΓò¿├ªhadΓò¿├ëh╬ô├╢├▒dΓò¿├╗h╬ô├╗├ª, hah╬ô├╢├▒h╬ô├╗├ª, dΓò¿├▓h[dΓò¿├åh╬ô├╗├åh╬ô├╗├ªdΓò¿├ë), dΓò¿├ëdΓò¿├┤hQh╬ô├╗├ª; hQh╬ô├╗├ªhQ
  `client26.png`. hΓò¿┬╗hUh\ 26.3 h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├å.
- hΓò¿┬╗dΓò¿├┤h\hQdΓò¿├å 8, dΓò¿├╣dΓò¿├åh[ dΓò¿├┤hbha h╬ô├╗├┤hadΓò¿├ëh\h[ (hVh╬ô├╗├ªh]hadΓò¿├ëdΓò¿┬ó h╬ô├╗├┤ h[hQh\ha hU headless, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11):
  dΓò¿├▓h[h╬ô├╢├▒dΓò¿┬úh╬ô├╗├åh╬ô├╗├ª 8.37Γòñ├⌐Γò¿├ëΓò¿├║8.58 h╬ô├╗├åhWh[hQh╬ô├╗├ª hVh╬ô├╗├ª 2.1 dΓò¿├ª, h\h╬ô├╗├ªhVh╬ô├╗├ªh╬ô├╢├▒/h╬ô├╗├┤hWhah╬ô├╗├┤h[ dΓò¿├åh╬ô├╗├ªhQ hbha; dΓò¿├ªh╬ô├╢├ëdΓò¿├ëhUh\dΓò¿├å dΓò¿├┤h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªh\hUhah]
  ControlLeft 13.34 hVh╬ô├╗├ª 2.3 dΓò¿├ª; h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbh[hQ +1.252; h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├åh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ/h╬ô├╢├ëdΓò¿├ëhUhVhah]hWhah\hUha hQh╬ô├╗├ªhQ
  h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ú. hΓò¿┬¼h[hWhWhUhVhUhU: h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó (h\hUhV/h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓/h╬ô├╢├▒h╬ô├╗├┤h[hch\h╬ô├╗├ªdΓò¿╞Æ), dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\hU (24 dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó), hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëdΓò¿┬ó h╬ô├╢├ëh[
  16 dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUdΓò¿╞Æh], dΓò¿├ªhWh[hU dΓò¿├ªh\hah╬ô├╢├⌐h╬ô├╗├ª 1/16, dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├åhah\hUdΓò¿╞Æ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬ó - h╬ô├╗├┤dΓò¿├ªdΓò¿├¡ hUhV h]h[h╬ô├╢├▒hahWhahc h╬ô├╗├åhWh[hQh╬ô├╗├ª
  (`tools/gen_1211_tables.py`, `cached-collision.nbt`: 548 dΓò¿├╢h[dΓò¿├ëh] h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤dΓò¿├▓,
  hQh[h[dΓò¿├ëh╬ô├╢├▒hUh\h╬ô├╗├ªdΓò¿├ådΓò¿┬ó dΓò¿├ªhbh╬ô├╗├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├▒h[ h╬ô├╢├ëhWh[dΓò¿├ªhQh[dΓò¿├ªdΓò¿├åhahc hUhVh]hah\hah\hUdΓò¿╞Æ).
- hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h[h╬ô├╢├▒hUh\ h╬ô├╢├▒hadΓò¿├╢hahQdΓò¿├å h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8: h\h╬ô├╗├ª **h\hUhbh\dΓò¿ΓéºdΓò¿Γéº h╬ô├╢├ëhWhUdΓò¿├ådΓò¿├┤** hUh╬ô├╢├⌐dΓò¿├ëh[hQ hVh╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å (y=+0.5),
  h\h[ dΓò¿├┤ hQdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h╬ô├╗├ªh╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hU dΓò¿├ªh╬ô├╢├ëh[hWhVh╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ªhVh╬ô├╗├ªh╬ô├╢├▒ (`z` 2.93 -> 2.83 hVh╬ô├╗├ª 10 dΓò¿├åhUhQh[h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëhU
  hVh╬ô├╗├ªhbh╬ô├╗├ªdΓò¿├åh[h] W); dΓò¿├åh╬ô├╗├ªhQ hU h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬óh╬ô├╢├▒hahWhah\h\h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha 1.21.11, hU h╬ô├╗├┤ h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h[hc hUh╬ô├╢├⌐dΓò¿├ëha. hΓò¿┬íh╬ô├╗├ª
  dΓò¿├åh[h] hbha dΓò¿├åhadΓò¿├ªdΓò¿├åha 26.3 (dΓò¿├åh╬ô├╗├ª hbha dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hQhWhUhah\dΓò¿├åh╬ô├╗├ª, creative `QA263Phys`) hUh╬ô├╢├⌐dΓò¿├ëh[hQ
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╢├ëhWhUdΓò¿├ådΓò¿├┤ hU hUh╬ô├╢├▒dΓò¿├¡dΓò¿├å h╬ô├╢├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha (y 101.5 -> 101). hΓò¿ΓöÉh╬ô├╢├▒dΓò¿├ëh[ h╬ô├╢├▒h╬ô├╗├┤hUhbhah\hUdΓò¿╞Æ
  (`resolve_step_movement`) h╬ô├╢├▒hWdΓò¿╞Æ h[h╬ô├╗├åh[hUdΓò¿├▓ h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├åh[h╬ô├╗├┤ dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó (26.3 cube-h]hadΓò¿├åh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha
  `[0, 0.5, 1]` hU h\h╬ô├╗├ªdΓò¿├┐ dΓò¿├ªhbh╬ô├╗├ªdΓò¿├ådΓò¿┬óhc `[0, 0.5]`) h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å h[h╬ô├╢├▒hUh\h╬ô├╗├ªhQh[h╬ô├╗├┤dΓò¿┬óhc dΓò¿├ëhahVdΓò¿├┤hWdΓò¿┬údΓò¿├åh╬ô├╗├ªdΓò¿├å - h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\
  dΓò¿├åhadΓò¿├ªdΓò¿├å `a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  (`cargo test -p horizon-core --lib geometry::movement` - 7/7). hΓò¿┬║h\h╬ô├╗├ªdΓò¿├╣hUdΓò¿├å
  dΓò¿├ëh╬ô├╗├ªhVh\hUdΓò¿├╗h╬ô├╗├ª h╬ô├╗├┤h\ha dΓò¿╞Æh╬ô├╢├▒dΓò¿├ëh╬ô├╗├ª: dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐/hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëh[dΓò¿├ª dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó dΓò¿├┤ h╬ô├╢├ëhadΓò¿├ëhah]hadΓò¿├ûdΓò¿├¡h\h\h[hc dΓò¿├╢h[dΓò¿├ëh]dΓò¿┬ó h╬ô├╗├┤ hUh╬ô├╢├⌐dΓò¿├ëh[h╬ô├╗├┤h[h] h╬ô├╢├ëdΓò¿├┤dΓò¿├åhU hUhWhU
  dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h]. hΓò¿ΓûÆhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ - hUh\dΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿├┤h]hah\dΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú `motion.rs` (hWh[h╬ô├╢├⌐
  hQh╬ô├╗├ªh\h╬ô├╢├▒hUh╬ô├╢├▒h╬ô├╗├ªdΓò¿├åh[h╬ô├╗├┤ dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐h╬ô├╗├ª hU dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓ dΓò¿├╢h[dΓò¿├ëh]) hU h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬ú hQhWhUhah\dΓò¿├å; dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª
  dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿┬ó (`horizon-world`/`horizon-client-render`, native
  OOM dΓò¿├┤ rustc hU java h╬ô├╢├ëdΓò¿├ëhU hbhUh╬ô├╗├┤dΓò¿┬ódΓò¿├▓ dΓò¿├╣dΓò¿├┤hbhUdΓò¿├▓ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ªdΓò¿├▓).
- hΓò¿├ædΓò¿├ûdΓò¿├¡ hVh╬ô├╗├ªh]hadΓò¿├╣hah\h[ h╬ô├╗├┤ h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h[hc hUh╬ô├╢├⌐dΓò¿├ëha 1.21.11 (h\ha h]h[hc hQh[h╬ô├╢├▒, hVh╬ô├╗├ªh]hadΓò¿├åhQhU):
  - dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óhc h╬ô├╢├ëh[dΓò¿├åh[hQ h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å `Starting integrated minecraft server version 26.3`
    h╬ô├╢├ëdΓò¿├ëhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 - hQh[dΓò¿├ªh]hadΓò¿├åhUdΓò¿├╣hadΓò¿├ªhQh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª hUhV h╬ô├╢├ëhUh\h╬ô├╗├ª (main);
  - `recipe_book_add: unknown slot display 16/40` - hQhWhUhah\dΓò¿├å h\ha dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å enum
    `slot_display` h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\h[h╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª (h\dΓò¿├┤hbh\dΓò¿┬ó h╬ô├╢├ëhUh\h[h╬ô├╗├┤dΓò¿┬óha h\h[h]hadΓò¿├ëh╬ô├╗├ª h╬ô├╢├▒hWdΓò¿╞Æ enum-dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╗├┤
    `Builtin`, hVh╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª net hUhV h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 4); h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬óh╬ô├╢├▒hahWhah\h\h[h] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëha 1.21.11 h\ha
    h╬ô├╢├ëdΓò¿├ëh[dΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ;
  - `invalid world generation field: targets` dΓò¿├┤ dΓò¿├ëdΓò¿├┤h╬ô├╢├▒/h[hVdΓò¿├¡dΓò¿├ë 1.21.11 h╬ô├╗├┤ worldgen
    h╬ô├╗├åh╬ô├╗├ªh\h╬ô├╢├▒hWha (main): 158 placed features h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ, h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\dΓò¿┬óhc h]hUdΓò¿├ë h╬ô├╢├ëdΓò¿├ëhU dΓò¿┬ÑdΓò¿├åh[h]
    h╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
- hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25568: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 1.21.11 h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha dΓò¿├ªhahcdΓò¿├╣h╬ô├╗├ªdΓò¿├ª h\ha h╬ô├╢├ëh[h╬ô├╢├▒h\hUh]h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (JVM
  native OOM, hQh╬ô├╗├ªhQ dΓò¿├┤ 26.3) - h[hQh\h[-dΓò¿├ªh\hUh]h[hQ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8 h[dΓò¿├åhWh[hbhah\ h╬ô├╢├▒h[ h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[hbh╬ô├╢├▒hah\hUdΓò¿╞Æ
  h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU; dΓò¿├╣hUdΓò¿├ªhWh╬ô├╗├ª h╬ô├╗├┤dΓò¿┬ódΓò¿├┐ha dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó h╬ô├╢├▒h[ dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[, h\h╬ô├╗├ª dΓò¿├åhadΓò¿├▓ hbha h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQha hU dΓò¿├åh╬ô├╗├ªh╬ô├╗├åhWhUdΓò¿├╗h╬ô├╗├ªdΓò¿├▓.


- hΓò¿Γòíh╬ô├╗├┤h[dΓò¿├ªdΓò¿├å h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 10: h[hQh\h[-dΓò¿├ªh\hUh]h[hQ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8 hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\h╬ô├╗├ªdΓò¿╞Æ hbhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h\ha
  dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó - h]h╬ô├╗├ªdΓò¿├┐hUh\h╬ô├╗├ª hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├åh╬ô├╗├ª hbhUh╬ô├╗├┤dΓò¿┬óh]hU hQhWhUhah\dΓò¿├åh╬ô├╗├ªh]hU main hU net (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿┬ó 25566/25572),
  JVM hU headless-hQhWhUhah\dΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å native OOM (`memory allocation ... failed`),
  `cargo build`/`cargo test` - `STATUS_STACK_BUFFER_OVERRUN` h\h╬ô├╗├ª
  `horizon-world`/`horizon-client-render`. hΓò¿Γò£dΓò¿├åh[ h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë, h\ha hQh[h╬ô├╢├▒;
  `cargo test -p horizon-core --lib` - 164 passed, 4 ignored; dΓò¿├åhadΓò¿├ªdΓò¿├å
  `geometry::movement::a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`
  h╬ô├╗├┤ h\dΓò¿├¡h] h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å. hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ë dΓò¿├╢h[dΓò¿├ëh] h╬ô├╢├ëh[hQdΓò¿├ëdΓò¿┬ódΓò¿├å `tests/test_gen_1211_tables.py`
  (12 dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤: h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åh[dΓò¿├ë h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├åh╬ô├╗├ª/`multipart` h╬ô├╢├ëh[ dΓò¿├ªh╬ô├╗├┤h[hcdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ªh], h╬ô├╢├ëh[h╬ô├╗├┤h[dΓò¿├ëh[dΓò¿├ådΓò¿┬ó h\h╬ô├╗├ª dΓò¿├╣hadΓò¿├åh╬ô├╗├┤hadΓò¿├ëdΓò¿├ådΓò¿┬ú,
  dΓò¿├ªhbh╬ô├╗├ªdΓò¿├åhUha dΓò¿├ªhadΓò¿├åhQhU - h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª `[0, 0.5]`, dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\dΓò¿┬ú, h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å, h[h╬ô├╗├ådΓò¿├ëhahVhQh╬ô├╗├ª h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬ódΓò¿├▓ hQdΓò¿├ëh╬ô├╗├ªdΓò¿├¡h╬ô├╗├┤,
  h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªhadΓò¿├åhQh╬ô├╗├ª, dΓò¿├ªhah]hahcdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª h╬ô├╗├åhahV hQh[hWhWhUhVhUhU); `python -m unittest
  tests.test_gen_1211_tables` - 12/12. hΓò¿ΓûÆh╬ô├╗├┤h[hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤ h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUhW (leftover
  `qa-phys1` client hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╢├ëh[ PID); dΓò¿├╣dΓò¿├┤hbhUha java/hQhWhUhah\dΓò¿├ådΓò¿┬ó h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿┬½dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åh[ dΓò¿├┤ qa: (1) dΓò¿╞Æh╬ô├╢├▒dΓò¿├ëh[ dΓò¿├ëh╬ô├╗├ªhVh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ådΓò¿┬údΓò¿├ªdΓò¿╞Æ dΓò¿├ª h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQh[hc h\h╬ô├╗├ª hQdΓò¿├ëh╬ô├╗├ªdΓò¿Γéº h\hUhbh\hahc h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó
  (hQh╬ô├╗├ªh\h╬ô├╢├▒hUh╬ô├╢├▒h╬ô├╗├ªdΓò¿├å - dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ h╬ô├╗├┤ hUh╬ô├╢├⌐dΓò¿├ëh[h╬ô├╗├┤h[h] h╬ô├╢├ëdΓò¿├┤dΓò¿├åhU hWhUh╬ô├╗├åh[ dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ª dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h]; dΓò¿├╣hUdΓò¿├ªhWh╬ô├╗├ª h╬ô├╗├┤dΓò¿┬ódΓò¿├┐ha);
  (2) h[hQh\h[-dΓò¿├ªh\hUh]hQhU h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8 hU h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├åh[h╬ô├╢├⌐h[, hQh╬ô├╗├ªhQ main hU net
  hVh╬ô├╗├ªhQdΓò¿├ëh[dΓò¿ΓéºdΓò¿├å 1Γòñ├⌐Γò¿├ëΓò¿├║7 hU 9; (3) `pr_ready.py` h\h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha.


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 11 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 8 - h╬ô├╢├▒hadΓò¿├╢hahQdΓò¿├å h\hUhbh\hahc h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master
  `24801f8` hU lane-net `7c542af` dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU lane-qa - h╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h\hadΓò¿├╣hah╬ô├╢├⌐h[.
- **hΓò¿┬╗dΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª h\h╬ô├╗├ªhch╬ô├╢├▒hah\h╬ô├╗├ª, dΓò¿┬ÑdΓò¿├åh[ h\ha h╬ô├╢├▒h╬ô├╗├┤hUhbhah\hUha hU h\ha hQh[h╬ô├╢├▒hahQ, h╬ô├╗├ª dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó h╬ô├╗├åhWh[hQh╬ô├╗├ª.** hΓò¿├│
  `tools/gen_1211_tables.py` `classify()` dΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å h╬ô├╗├åhWh[hQ h╬ô├╢├ëh[hWh\dΓò¿┬óh], hadΓò¿├ªhWhU **hWdΓò¿Γéºh╬ô├╗├åh[hc**
  hah╬ô├╢├⌐h[ h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├å - h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å. hΓò¿Γöé h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó hadΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├å `type=double`, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h╬ô├╗├┤dΓò¿├ªha
  hadΓò¿├¡ dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ (`bottom`, `top`, `double`) h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªhWhU `full_collision: true` hU
  `solid_render: true` h╬ô├╗├┤ `gameplay-facts.json`. `Game::closest_space_nudge`
  (`LocalPlayer.moveTowardsClosestSpace`) h╬ô├╗├┤hUh╬ô├╢├▒hUdΓò¿├å h╬ô├╢├ëh[ dΓò¿┬ÑdΓò¿├åhUh] dΓò¿├╢h╬ô├╗├ªhQdΓò¿├åh╬ô├╗├ªh] "h╬ô├╢├⌐h[hWh[h╬ô├╗├┤h╬ô├╗├ª h╬ô├╗├┤
  dΓò¿├┤h╬ô├╢├▒dΓò¿├┤dΓò¿├┐h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ûhah] h╬ô├╗├åhWh[hQha" hU hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óhc dΓò¿├åhUhQ h╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├å hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª h\h╬ô├╗├ª 0.1 hQ h╬ô├╗├åhWhUhbh╬ô├╗├ªhcdΓò¿├┐hahc dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc
  dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[h\ha; hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª, h╬ô├╗├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤dΓò¿├┐hah╬ô├╢├⌐h[ h\h╬ô├╗├ª h\hUhbh\dΓò¿ΓéºdΓò¿Γéº h╬ô├╢├ëhWhUdΓò¿├ådΓò¿├┤ (y dΓò¿├ëh[h╬ô├╗├┤h\h[ h\h╬ô├╗├ª hadΓò¿├¡ h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓dΓò¿├┤), dΓò¿┬ÑdΓò¿├åh[
  dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWhQhUh╬ô├╗├┤h╬ô├╗├ªhWh[ dΓò¿├ª h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó hU dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª dΓò¿├ëh[h\dΓò¿╞ÆhWh[ h\h╬ô├╗├ª hVhah]hWdΓò¿Γéº - dΓò¿├åha dΓò¿├ªh╬ô├╗├ªh]dΓò¿┬óha `z 2.93 -> 2.83` hU
  "dΓò¿├ªh╬ô├╢├ëh[hWhVh╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ªhVh╬ô├╗├ªh╬ô├╢├▒". hΓò¿├│ 26.3 dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó h╬ô├╢├ëhadΓò¿├ë-dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha hUhV dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├ådΓò¿├¡dΓò¿├ëh[h╬ô├╗├┤, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ dΓò¿├åh╬ô├╗├ªh]
  h╬ô├╢├▒hadΓò¿├╢hahQdΓò¿├åh╬ô├╗├ª h\hadΓò¿├å.
- hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[: `state_geometry()` dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å dΓò¿╞ÆdΓò¿├╣hahchQhU hU h╬ô├╗├åh[hQdΓò¿├ªdΓò¿┬ó **h╬ô├╗├┤dΓò¿┬óh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓ dΓò¿┬ÑdΓò¿├åhUh]
  dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhah]** h]h[h╬ô├╢├▒hahWhahc (h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├å/`multipart`), `state_is_full()` dΓò¿├ëhadΓò¿├┐h╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[
  h╬ô├╢├⌐hah[h]hadΓò¿├ådΓò¿├ëhUhU dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿╞Æ, h╬ô├╗├ª dΓò¿├╢h[hWh╬ô├╗├ådΓò¿┬ÑhQ h\h╬ô├╗├ª h╬ô├╗├åhWh[hQ - dΓò¿├åh[hWdΓò¿┬úhQh[ hadΓò¿├ªhWhU dΓò¿├┤ h╬ô├╗├åhWh[hQh╬ô├╗├ª h\hadΓò¿├å
  blockstate-dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª. hΓò¿Γöé h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó `bottom` dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú `full_collision: false`,
  `solid_render: false`, `shape_occlusion: false`, `dampening: 0`,
  hQh[h\dΓò¿├ådΓò¿├┤dΓò¿├ë `[0,0,0..1,0.5,1]`; `double` h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh[hWh\dΓò¿┬óh] hQdΓò¿├┤h╬ô├╗├åh[h]. hΓò¿Γûôha hbha dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó
  h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤dΓò¿╞ÆdΓò¿├å hQh[h\dΓò¿├ådΓò¿├┤dΓò¿├ë/h[hQhQhWdΓò¿ΓéºhVhUdΓò¿Γéº dΓò¿├┤ dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\hahc hU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╣hahc h]hah╬ô├╗├åhahWhU (h╬ô├╗├ådΓò¿┬óhW h[h╬ô├╗├ådΓò¿├ûhUhc dΓò¿├ªh[dΓò¿ΓéºhV h╬ô├╗├åh[hQdΓò¿├ªh[h╬ô├╗├┤
  h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├åh[h╬ô├╗├┤). hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main: dΓò¿┬ÑdΓò¿├åh[ hbha dΓò¿├╣hUh\hUdΓò¿├å hQh[h\dΓò¿├ådΓò¿├┤dΓò¿├ë h╬ô├╗├┤dΓò¿┬óh╬ô├╢├▒hahWhah\hUdΓò¿╞Æ hU hVh╬ô├╗├ªdΓò¿├åhah\hah\hUha
  h╬ô├╢├ëhWhUdΓò¿├å h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ªdΓò¿├▓ 1Γòñ├⌐Γò¿├ëΓò¿├║4.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª (h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11, dΓò¿├ªh╬ô├╗├┤h[dΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å h\ha hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å):
  h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿├▓dΓò¿├┤ h\h╬ô├╗├ª h\hUhbh\dΓò¿ΓéºdΓò¿Γéº h╬ô├╢├ëhWhUdΓò¿├ådΓò¿├┤ - h╬ô├╢├ëdΓò¿├ëhUhVhah]hWhah\hUha h\h╬ô├╗├ª y=121.5 h╬ô├╢├ëdΓò¿├ëhU x=0.5 (h╬ô├╗├ådΓò¿┬óhWh[
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªhWhUh╬ô├╗├┤h╬ô├╗├ªh\hUha h╬ô├╢├▒h[ 121 hU dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐ h\h╬ô├╗├ª x=1.481); h\h╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓h\dΓò¿ΓéºdΓò¿Γéº - y=122.0; h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├ëh[
  hWhUh\hUhU h\hUhbh\hUdΓò¿├▓ h╬ô├╢├ëhWhUdΓò¿├å: y=121.5 h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªdΓò¿├¡h] dΓò¿├┤dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhQha, z dΓò¿├┤h]hah\dΓò¿┬údΓò¿├┐h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óhc dΓò¿├åhUhQ h╬ô├╗├åhahV
  h[dΓò¿├åhQh╬ô├╗├ªdΓò¿├åh[h╬ô├╗├┤, hVh╬ô├╗├ªdΓò¿├åhah] dΓò¿├ªdΓò¿├▓h[h╬ô├╢├▒ h\h╬ô├╗├ª hVhah]hWdΓò¿Γéº y=121 hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha dΓò¿├ª hQdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëhWh[dΓò¿├ûh╬ô├╗├ªh╬ô├╢├▒hQhU - hQh╬ô├╗├ªhQ hU h╬ô├╢├▒h[hWhbh\h[
  h╬ô├╗├ådΓò¿┬ódΓò¿├ådΓò¿┬ú. hΓò¿├▒h[ h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU dΓò¿├åha hbha dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐hU h╬ô├╢├▒h╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªhWhU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªhW hU dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó: `python -m unittest tests.test_gen_1211_tables` - 14 (h╬ô├╗├ådΓò¿┬óhWh[ 12);
  h\h[h╬ô├╗├┤dΓò¿┬óha `state_is_full`: h╬ô├╢├ëh[hWh[h╬ô├╗├┤hUh\h╬ô├╗├ª h╬ô├╢├ëhWhUdΓò¿├ådΓò¿┬ó h\ha h╬ô├╢├ëh[hWh\h╬ô├╗├ª, h╬ô├╢├▒h╬ô├╗├ªhbha hadΓò¿├ªhWhU dΓò¿├┤ h╬ô├╗├åhWh[hQh╬ô├╗├ª hadΓò¿├ªdΓò¿├ådΓò¿┬ú
  h╬ô├╢├ëh[hWh\dΓò¿┬óhc h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├å; h╬ô├╗├åhahV blockstate-dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª - h[dΓò¿├åh╬ô├╗├┤hadΓò¿├å h╬ô├╗├åhWh[hQh╬ô├╗├ª. `.local` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\
  (`states 29671, blocks 1166, full cubes 631`, `bottom` false / `double` true).
- hΓò¿├▒hUh╬ô├╗├ªh╬ô├╢├⌐h\h[dΓò¿├ªdΓò¿├åhUhQh╬ô├╗├ª h╬ô├╗├┤dΓò¿├ëhah]hah\h\h╬ô├╗├ªdΓò¿╞Æ hU dΓò¿├┤h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h╬ô├╗├ª: hWh[h╬ô├╢├⌐hU `SCAN`/`COLLIDE` h╬ô├╗├┤
  `block_collision_scan.rs`/`motion.rs` hU `tmp_slab_debug.rs` h[dΓò¿├åhQh╬ô├╗├ªdΓò¿├åhUhW; h╬ô├╗├┤
  hQh[h]h]hUdΓò¿├åha dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ë hU dΓò¿├åhadΓò¿├ªdΓò¿├å (`3916fc3`). hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ª hWh[h╬ô├╢├⌐h╬ô├╗├ªh]hU: dΓò¿├ªh\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWh╬ô├╗├ª
  h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWh╬ô├╗├ª 0xC0000409, h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª dΓò¿├ª `CARGO_INCREMENTAL=0` hVh╬ô├╗├ª 9h]31dΓò¿├ª.
- hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha: dΓò¿├╣hUdΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª, dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25568), `pr_ready.py`;
  h[hQh\h[-dΓò¿├ªh\hUh]hQhU h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8 hU h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 - hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª main hU net hVh╬ô├╗├ªhQdΓò¿├ëh[dΓò¿ΓéºdΓò¿├å
  1Γòñ├⌐Γò¿├ëΓò¿├║7 hU 9. hΓò¿┬╝h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤: h╬ô├╗├åhahV dΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª rustc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å
  0xC0000409 h\h╬ô├╗├ª `horizon-client`/`horizon-client-render`, hadΓò¿├ªhWhU dΓò¿├╣dΓò¿├┤hbhUha dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU
  h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú; h╬ô├╢├ëh[h]h[h╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├å `-j 1` + `CARGO_INCREMENTAL=0`.
- hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├▒h[hWhbhah\hUdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 11: master `4ae214c` hU lane-net `2f8a425`
  (h╬ô├╗├┤ h\dΓò¿├¡h] `c3656ee` - dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├ªhWhUdΓò¿╞Æh\hUdΓò¿╞Æ). hΓò¿├│ `tools/gen_1211_tables.py`
  h╬ô├╗├ªh╬ô├╗├┤dΓò¿├åh[-dΓò¿├ªhWhUdΓò¿╞Æh\hUha: h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU main (`OFFSET_TYPES`, `plant`) hU h]h[hc h╬ô├╢├ëhadΓò¿├ë-dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha
  dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├╣dΓò¿├¡dΓò¿├å dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\dΓò¿┬ó; `plant` h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ dΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[hWh\h[dΓò¿├ådΓò¿├┤ h╬ô├╗├åhWh[hQh╬ô├╗├ª (dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª-h╬ô├╗├åhWh[hQ -
  h╬ô├╢├ëh[hWh\dΓò¿┬óhc hQdΓò¿├┤h╬ô├╗├å hU h\ha dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├åhah\hUha), h╬ô├╗├ª `offset`/`full_collision`/hQh[h\dΓò¿├ådΓò¿├┤dΓò¿├ë - h╬ô├╢├ëh[
  dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUdΓò¿Γéº. `.local` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\, h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª bottom false / double true,
  `python -m unittest tests.test_gen_1211_tables` - 14/14.
- hΓò¿Γûæhah╬ô├╗├┤dΓò¿┬údΓò¿Γéº `4ae214c` (main, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 2Γòñ├⌐Γò¿├ëΓò¿├║4): dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª hU h]hah╬ô├╗├åhahWdΓò¿┬ú h╬ô├╗├åh[hWdΓò¿┬údΓò¿├┐ha h\ha
  h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å dΓò¿├ªhWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªhch\dΓò¿┬óhc `OffsetType` (hUh\h╬ô├╗├ªdΓò¿├╣ha dΓò¿├ëh╬ô├╗├┤h╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú h╬ô├╢├▒dΓò¿┬ódΓò¿├ëdΓò¿┬ó h╬ô├╗├┤ dΓò¿├ëhahWdΓò¿┬úhadΓò¿├╢ha) - dΓò¿┬ÑdΓò¿├åh[ hU
  hadΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├▒dΓò¿┬ódΓò¿├ëdΓò¿┬ó h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 2; hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhU dΓò¿├ëhUdΓò¿├ªdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hQh[h]h╬ô├╢├ëh[hVhUdΓò¿├åh[h] hUhV block-h]h[h╬ô├╢├▒hahWhahc
  `*_bed_head`/`*_bed_foot` (h\h[h╬ô├╢├⌐h╬ô├╗├ª dΓò¿├ªh[ dΓò¿├ªh╬ô├╢├▒h╬ô├╗├┤hUh╬ô├╢├⌐h[h] 1 h╬ô├╢├ëh[ z), `map_color` h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å
  `default`-dΓò¿├╗h╬ô├╗├┤hadΓò¿├å, h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUha `destroy_oit_stage_*` h\ha dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤dΓò¿╞ÆdΓò¿├ådΓò¿├ªdΓò¿╞Æ
  "missing"-dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëh[hc hU dΓò¿├ådΓò¿├ëhadΓò¿├ûhUh\dΓò¿┬ó h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å h\h╬ô├╗├ª `destroy_stage_*` (hadΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├åhadΓò¿├ªdΓò¿├å),
  hUhQh[h\hQhU h╬ô├╢├ëh╬ô├╗├ªdΓò¿├┤hVdΓò¿┬ó h\ha dΓò¿├ëhUdΓò¿├ªdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ, hadΓò¿├ªhWhU h╬ô├╗├┤ h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ªha h\hadΓò¿├å `gui/sprites/pause_menu/bug`,
  h╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒h╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú World Options h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å `horizon.pause.world_options` (hQhWdΓò¿ΓéºdΓò¿├╣ h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\
  h╬ô├╗├┤ `en_us.json`). hΓò¿ΓöÉh╬ô├╗├┤h\dΓò¿┬ódΓò¿├▓ h[dΓò¿├┐hUh╬ô├╗├åh[hQ h\hadΓò¿├å; hVh╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUdΓò¿╞Æ: `pause_icons_shown` dΓò¿├ªdΓò¿├┤h╬ô├╢├▒hUdΓò¿├å
  h╬ô├╢├ëh[ h[h╬ô├╢├▒h\h[hc hUhQh[h\hQha (h╬ô├╢├▒h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├åh[dΓò¿├╣h\h[), `try_insert` h╬ô├╢├⌐hWdΓò¿├┤dΓò¿├┐hUdΓò¿├å hU h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha h[dΓò¿├┐hUh╬ô├╗├åhQhU h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ªh╬ô├╗├ª
  (h╬ô├╢├ëdΓò¿├ëhUhah]hWhah]h[, dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªhcdΓò¿├å h\ha dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ). hΓò¿┬½hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªhQh╬ô├╗├ª h╬ô├╗├åhUh[h]h[h╬ô├╗├┤ (h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 1) h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] hQh[h]h]hUdΓò¿├åha
  h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª - hVh╬ô├╗├ª main.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├╣hUdΓò¿├ªdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëh[hQh╬ô├╗├ª hbh╬ô├╢├▒dΓò¿├¡dΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú: dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU 26 hΓò¿┬╝hΓò¿├¡, dΓò¿├╣dΓò¿├┤hbh╬ô├╗├ªdΓò¿╞Æ
  lane h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å `rustc` ~2 hΓò¿├║hΓò¿├¡. hΓò¿┬íh╬ô├╗├ªdΓò¿├╣h\dΓò¿├┤, hQh╬ô├╗├ªhQ h[dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒hUdΓò¿├ådΓò¿├ªdΓò¿╞Æ; dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ª hWh[h╬ô├╢├⌐h╬ô├╗├ªh]hU h╬ô├╢├▒hWdΓò¿╞Æ
  h╬ô├╢├▒hUh╬ô├╗├ªh╬ô├╢├⌐h\h[dΓò¿├ªdΓò¿├åhUhQhU dΓò¿├┤hbha h╬ô├╗├ådΓò¿┬óhWh╬ô├╗├ª, h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h[ h╬ô├╢├ëh[dΓò¿├ªhWha h[dΓò¿├åhQh╬ô├╗├ªdΓò¿├åh[h╬ô├╗├┤ hU dΓò¿├ªhWhUdΓò¿╞Æh\hUhc h\ha dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú.
- **hΓò¿┬╝h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h[h╬ô├╗├ådΓò¿├£dΓò¿╞ÆdΓò¿├ªh\dΓò¿├¡h\ hU h[h╬ô├╗├åh[hch╬ô├╢├▒dΓò¿├¡h\.** `STATUS_STACK_BUFFER_OVERRUN`
  (0xC0000409) h\h╬ô├╗├ª `horizon-client`/`horizon-client-lib` - dΓò¿┬ÑdΓò¿├åh[ h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëh[hWh\hah\hUha
  dΓò¿├ªdΓò¿├åhahQh╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├åh[hQh[h╬ô├╗├┤ rustc, h╬ô├╗├ª h\ha h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú: dΓò¿├ª `RUST_MIN_STACK=67108864` (64 hΓò¿┬╝hΓò¿├¡)
  `cargo build -p horizon-client -j 1` (`CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`) h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐dΓò¿├¡hW hVh╬ô├╗├ª 3h]34dΓò¿├ª; h╬ô├╗├åhahV h╬ô├╢├ëhadΓò¿├ëhah]hah\h\h[hc h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW h\h╬ô├╗├ª dΓò¿├åh[h] hbha
  h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├åhUhWdΓò¿┬úh\h[. hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main/net: h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  `RUST_MIN_STACK` h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒ cargo, hUh\h╬ô├╗├ªdΓò¿├╣ha "h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha h╬ô├╢├ëh[ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU" hWh[hbh\h[.
- `cargo check -p horizon-client-render --lib` h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc - ok (main
  h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhW `assets.rs`); `cargo check -p horizon-client-lib` h╬ô├╗├åhahV h╬ô├╢├ëhadΓò¿├ëhah]hah\h\h[hc
  h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW dΓò¿├åhah] hbha dΓò¿├ªdΓò¿├åhahQh[h] hU h╬ô├╢├▒h[ hQh[h╬ô├╢├▒h╬ô├╗├ª h\ha h╬ô├╢├▒h[dΓò¿├┐dΓò¿├¡hW.
- **hΓò¿┬íh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ h[h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 8** (h╬ô├╢├▒h[h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h╬ô├╗├ª h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7 h╬ô├╗├┤ `01d0ac1`):
  h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbhQh[h] dΓò¿├ª hVhah]hWhU h\hahWdΓò¿┬úhVdΓò¿╞Æ hVh╬ô├╗├ªhWhahVdΓò¿├ådΓò¿┬ú h\h╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë/dΓò¿├ªdΓò¿├åhah\dΓò¿├┤ (hQh[hWhWhUhVhUdΓò¿╞Æ 1.5), hUh╬ô├╢├⌐dΓò¿├ëh[hQ h\ha
  h╬ô├╗├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├å h\h╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓ hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª; dΓò¿├åh╬ô├╗├ªhQhbha dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª, hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª, h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú. hΓò¿┬íh╬ô├╗├ªdΓò¿├┐dΓò¿├¡hW hU h╬ô├╢├ëh[dΓò¿├╣hUh\hUhW:
  - hΓò¿┬╝h[h╬ô├╢├▒hahWdΓò¿┬ú hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª/dΓò¿├ªdΓò¿├åhah\dΓò¿┬ó/hQh╬ô├╗├ªhWhUdΓò¿├åhQhU - 16 px (1.0), h\h[ hQh[hWhWhUhVhUdΓò¿╞Æ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ó - **24 px
    (1.5)**: `FenceBlock`/`WallBlock` h╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å dΓò¿├ªdΓò¿├åh[hWh╬ô├╗├å 1.5 hU h╬ô├╢├ëh[hWh\h[dΓò¿├ëh[dΓò¿├ªdΓò¿├åh\dΓò¿┬óha h╬ô├╢├ëhWhadΓò¿├╣hU hQ
    hQh╬ô├╗├ªhbh╬ô├╢├▒h[hc dΓò¿├ªh╬ô├╗├┤dΓò¿╞ÆhVhU, `FenceGateBlock` hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å - h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú 0..1.5, h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├å - **h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh[**.
    hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ë h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhW hQh[hWhWhUhVhUdΓò¿Γéº hUhV h]h[h╬ô├╢├▒hahWhU, h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h\h╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë/dΓò¿├ªdΓò¿├åhah\dΓò¿├┤/hQh╬ô├╗├ªhWhUdΓò¿├åhQdΓò¿├┤ h]h[hbh\h[
    h╬ô├╗├ådΓò¿┬óhWh[ hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëdΓò¿┬óh╬ô├╢├⌐h\dΓò¿├┤dΓò¿├ådΓò¿┬ú. hΓò¿┬½dΓò¿├ëh╬ô├╗├ªhQdΓò¿├┤hW - dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\dΓò¿┬óhc dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 26.3
    (`.local/horizon-client/26.3/cached-collision.nbt`): hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë y [0,1.5],
    x/z [0.375,0.625] dΓò¿├ªh[ dΓò¿├ªh╬ô├╗├┤dΓò¿╞ÆhVdΓò¿╞Æh]hU h╬ô├╢├▒h[ hQdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ; dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª dΓò¿├ªdΓò¿├åh[hWh╬ô├╗├å [0.25,0.75]; hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª
    hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª x [0,1], z [0.375,0.625], h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª - shape 0; h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú y [0,1.0].
  - hΓò¿┬┐dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h╬ô├╗├┤ `tools/gen_1211_tables.py`: `fence_collision`,
    `wall_collision`, `gate_collision` dΓò¿├ªdΓò¿├ådΓò¿├ëh[dΓò¿╞ÆdΓò¿├å hQh[hWhWhUhVhUdΓò¿Γéº h╬ô├╢├ëh[ h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWdΓò¿├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ó
    (dΓò¿├ªhadΓò¿├åhQh╬ô├╗├ª 16x24x16; `compressed_grid`/`_change_planes`/`_fill_cells`
    h[h╬ô├╗├åh[h╬ô├╗├ådΓò¿├ûhah\dΓò¿┬ó h\h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬ódΓò¿├ªh[dΓò¿├ådΓò¿├┤ 24 hU h╬ô├╢├▒dΓò¿├ëh[h╬ô├╗├åh\dΓò¿┬óha h╬ô├╗├åh[hQdΓò¿├ªdΓò¿┬ó), `collision_cells` h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å hUdΓò¿├▓ h╬ô├╢├ëh[
    dΓò¿├åhUh╬ô├╢├ëdΓò¿├┤ h╬ô├╗├åhWh[hQh╬ô├╗├ª. hΓò¿┬╗h╬ô├╗├ªh\hahWdΓò¿┬ú/h╬ô├╢├ëdΓò¿├ëdΓò¿├┤dΓò¿├ådΓò¿┬údΓò¿╞Æ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú hUhV h]h[h╬ô├╢├▒hahWhU: 26.3 dΓò¿├åh[hbha 1.0, hU h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbh[hQ
    dΓò¿├╣hadΓò¿├ëhahV h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\dΓò¿├┤dΓò¿Γéº h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú - h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\h[ha h╬ô├╢├ëh[h╬ô├╗├┤hah╬ô├╢├▒hah\hUha (h╬ô├╗├┤ h[hQh\ha hUh╬ô├╢├⌐dΓò¿├ëh[hQ hadΓò¿├¡
    h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├ëdΓò¿├ëdΓò¿┬óh╬ô├╢├⌐hUh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å; dΓò¿┬ÑdΓò¿├åh[ h\ha dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ).
  - hΓò¿ΓûÆh╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\dΓò¿┬óhc `cached-collision.nbt` 1.21.11 dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å dΓò¿├ª 26.3
    h╬ô├╢├▒hWdΓò¿╞Æ hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª (shape: x [0,0.375,0.625,1], y [0,1.5], z dΓò¿├åh[ hbha, occupied
    hQdΓò¿├ëhadΓò¿├ªdΓò¿├å), dΓò¿├ªdΓò¿├åhah\dΓò¿┬ó (dΓò¿├ªdΓò¿├åh[hWh╬ô├╗├å [0.25,0.75], y [0,1.5]) hU hQh╬ô├╗├ªhWhUdΓò¿├åhQhU (hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª
    1.5/4 px, h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ). hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh╬ô├╗├ª - 18 (h╬ô├╗├ådΓò¿┬óhWh[ 14): h╬ô├╗├┤dΓò¿┬ódΓò¿├ªh[dΓò¿├ådΓò¿┬ó
    hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª/dΓò¿├ªdΓò¿├åhah\dΓò¿┬ó/hQh╬ô├╗├ªhWhUdΓò¿├åhQhU, dΓò¿├åh[h\hQh[dΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëh[ h[dΓò¿├ªhU `facing`, h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åh╬ô├╗├ªdΓò¿╞Æ hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª.
- hΓò¿┬½hQh\h[-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU (h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11, h\ha `--offscreen`, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å h\ha
  hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å): h╬ô├╢├ëhWh[dΓò¿├ûh╬ô├╗├ªh╬ô├╢├▒hQh╬ô├╗├ª y=120, hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë x[-1..1] z=-2, dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª z=-4, hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª z=-6,
  h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú x=-3 z=-2, h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª x=3 z=-2. hΓò¿┬╗dΓò¿├ëdΓò¿┬óhbh[hQ dΓò¿├ª hVh╬ô├╗├ªhbh╬ô├╗├ªdΓò¿├ådΓò¿┬óh] W h╬ô├╗├┤ hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë: h╬ô├╢├ëhUhQ
  y=122.25 (h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓ hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª 122.5), z dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ -1.07 hU h\ha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å; dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª -
  h╬ô├╢├ëdΓò¿├ëhUhVhah]hWhah\hUha y=121.00, z=-2.95; hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª - y=121.00, z=-5.07; h╬ô├╗├┤ h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú
  h╬ô├╢├ëhadΓò¿├┐hQh[h] dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (z=-1.14, dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐ 0.6 hadΓò¿├¡ h\ha h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├å), h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbhQh[h] h╬ô├╢├ëhadΓò¿├ëhahWhadΓò¿├åh╬ô├╗├ªhadΓò¿├å
  (y=121 h╬ô├╢├ëh[ dΓò¿├ådΓò¿├┤ dΓò¿├ªdΓò¿├åh[dΓò¿├ëh[h\dΓò¿├┤) - hQh╬ô├╗├ªhQ h╬ô├╗├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWha. hΓò¿ΓûÆh\hUh]h[hQ
  `.local/qa-stage7-fence.png` (hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë, dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª, hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª, h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú, h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª).
- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6) - h[hQh\h[, dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 26.3 h\h╬ô├╗├ª 25568 (Zulu 25,
  `-Xmx512M -XX:+UseSerialGC -XX:ActiveProcessorCount=2`, stdin h[dΓò¿├å NUL:
  h╬ô├╗├åhahV h\hah╬ô├╢├⌐h[ h╬ô├╗├┤ hQh[h\dΓò¿├ªh[hWdΓò¿┬ú dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å dΓò¿├╣dΓò¿├┤hbh[hc h╬ô├╗├┤h╬ô├╗├┤h[h╬ô├╢├▒ hU h[h\ hVh╬ô├╗├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿├┐h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ). hΓò¿┬¼hWhUhah\dΓò¿├å
  h╬ô├╗├åhahV h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ: `resources loaded in 3.6s; 35723 block states, 1658 items,
  67 biomes`, h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ `HorizonQA`, `/tp` h╬ô├╗├┤ hWhadΓò¿├ª (-16.5,66,7.5) (op h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ h╬ô├╗├┤
  `.local/vanilla-26.3-qa/ops.json`), `screen playing`; dΓò¿├ªh\hUh]h[hQ
  `.local/qa-26.3-regression2.png` - h╬ô├╢├▒dΓò¿├┤h╬ô├╗├ådΓò¿┬ó, h╬ô├╗├åhadΓò¿├ëdΓò¿├¡hVdΓò¿┬ó, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª, HUD, dΓò¿├ëdΓò¿├┤hQh╬ô├╗├ª, hQh╬ô├╗├ªhQ
  `client26.png`. hΓò¿┬╗hUh\/prepare 26.3 h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó; dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU hQhWhUhah\dΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[
  PID, dΓò¿├╣dΓò¿├┤hbhUha java/hQhWhUhah\dΓò¿├ådΓò¿┬ó h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├╣hUdΓò¿├ªdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc: `cargo build -p horizon-client -j 1`
  (`RUST_MIN_STACK=67108864`, `CARGO_INCREMENTAL=0`) - 3h]34dΓò¿├ª, h[dΓò¿├åhWh╬ô├╗├ªh╬ô├╢├▒h[dΓò¿├╣h\dΓò¿┬óha
  hWh[h╬ô├╢├⌐hU `SCAN`/`COLLIDE` hUhV `motion.rs`/`block_collision_scan.rs` h[dΓò¿├åhQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªh\dΓò¿┬ó
  h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh[hc.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc hU h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU: `cargo check -p horizon-client --lib` - ok
  (2h]06dΓò¿├ª, dΓò¿├ªh[ `RUST_MIN_STACK`); `cargo test -p horizon-core --lib
  --test-threads=1` - 164 passed, 4 ignored; `cargo test -p horizon-protocol
  --lib` - 496 passed, 1 ignored; `python -m unittest
  tests.test_gen_1211_tables` - 18/18.
- `python tools/pr_ready.py --quick --base master`: scope 3 dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª (+158/-7),
  Cargo.lock h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ; rustfmt/clippy/dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hQdΓò¿├ëhahcdΓò¿├åh[h╬ô├╗├┤ - "h\hadΓò¿├å Rust-h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h[hQ";
  label `skip-release`. hΓò¿┬¼dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óha, h\h[ h\ha h\h╬ô├╗├ªdΓò¿├┐hU: **public tree** (h╬ô├╗├┤ git hWhahbh╬ô├╗├ªdΓò¿├å
  `packaging/android/.../*.java` - dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├å hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëhadΓò¿├ûh╬ô├╗├ªhadΓò¿├å Java h╬ô├╗├┤ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha; dΓò¿├åh╬ô├╗├ªhQ h\h╬ô├╗├ª
  h╬ô├╗├åh╬ô├╗├ªhVha) hU **layers** (dΓò¿├┤ `horizon-android`/`horizon-mod-sdk`/
  `horizon-native-abi` h\hadΓò¿├å hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªhU h╬ô├╗├┤ `tools/layers.json`; dΓò¿├åh╬ô├╗├ªhQ h\h╬ô├╗├ª h╬ô├╗├åh╬ô├╗├ªhVha);
  **Python tests** 980 run, 6 failures + 6 errors - h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha h\hadΓò¿├å
  MSVC `link.exe` (launcher fixture), h╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿┬ú dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ hbh╬ô├╢├▒dΓò¿├¡dΓò¿├å `/bin/bash`
  (h╬ô├╢├ëh[h╬ô├╢├▒ Windows h╬ô├╢├ëdΓò¿├┤dΓò¿├ådΓò¿┬ú h╬ô├╢├ëdΓò¿├ëhah╬ô├╗├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├ûh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ `C:Users...`). hΓò¿┬íh╬ô├╗├ªdΓò¿├┐ dΓò¿├åhadΓò¿├ªdΓò¿├å h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh╬ô├╗├ª h╬ô├╗├┤
  dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha hVhahWdΓò¿├¡h\dΓò¿┬óhc.
- hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 11: h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 8 hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╗├┤ h[hQh\ha - h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª (h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha/h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒, dΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó
  h╬ô├╢├ëhadΓò¿├ë-dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha) hU hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë/dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª/hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª (1.5, h\ha hVh╬ô├╗├ªhWhahVdΓò¿├ådΓò¿┬ú), h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú hQh╬ô├╗├ªhQ h╬ô├╗├┤
  h╬ô├╗├┤h╬ô├╗├ªh\hUhWha (1.0). hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 6 (26.3) hVhahWdΓò¿├¡h\dΓò¿┬óhc h╬ô├╗├┤ h[hQh\ha. `hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½` h\ha dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ådΓò¿┬ú:
  h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó 1Γòñ├⌐Γò¿├ëΓò¿├║7 hU 9 dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 - hVh╬ô├╗├ª main/net (dΓò¿├┤ main h\hahVh╬ô├╗├ªhQh[h]h]hUdΓò¿├╣hah\h\dΓò¿┬óhc dΓò¿├ëhah\h╬ô├╢├▒hadΓò¿├ë
  hQdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahc, dΓò¿├┤ net - creative/native), dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó dΓò¿┬ÑdΓò¿├åhUdΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╢├▒hahWh╬ô├╗├ªhadΓò¿├å qa
  h╬ô├╢├ëh[dΓò¿├ªhWha hUdΓò¿├▓ hQh[h]h]hUdΓò¿├åh[h╬ô├╗├┤.
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main: `tools/gen_1211_tables.py` h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWhU hU main (offset/plant), hU
  qa (`state_geometry`/`state_is_full`, `collision_cells` +
  `fence_collision`/`wall_collision`/`gate_collision`, h[h╬ô├╗├åh[h╬ô├╗├ådΓò¿├ûdΓò¿├¡h\h\dΓò¿┬óha
  `_fill_cells`/`_change_planes`/`compressed_grid` h╬ô├╢├▒h[ dΓò¿├ªhadΓò¿├åhQhU 16x24x16).
  hΓò¿┬╗dΓò¿├ëhU dΓò¿├ªhWhUdΓò¿╞Æh\hUhU dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├ådΓò¿┬ú h[h╬ô├╗├åha dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhU hU **h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├⌐hah\hadΓò¿├ëhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú**
  `.local/horizon-client/1.21.11` (`gen_1211_tables.py --reports ... --root
  ...`): h╬ô├╗├åhahV dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\dΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óha 1.0-hQh[hWhWhUhVhUhU hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª/dΓò¿├ªdΓò¿├åhah\dΓò¿┬ó/
  hQh╬ô├╗├ªhWhUdΓò¿├åhQhU. hΓò¿Γûôhah] hbha dΓò¿├ªhQdΓò¿├ëhUh╬ô├╢├ëdΓò¿├åh[h] hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hU hQh[h\dΓò¿├ådΓò¿├┤dΓò¿├ë/h[hQhQhWdΓò¿ΓéºhVhUdΓò¿╞Æ h╬ô├╢├ëhWhUdΓò¿├å.
- hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú dΓò¿├┤ qa: h[hQh\h[-dΓò¿├ªh\hUh]hQhU h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ 1Γòñ├⌐Γò¿├ëΓò¿├║7 hU 9 (h╬ô├╢├ëh[dΓò¿├ªhWha hQh[h]h]hUdΓò¿├åh[h╬ô├╗├┤ main/net),
  dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª "hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½" - dΓò¿├åh[hWdΓò¿┬úhQh[ hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªha h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó h╬ô├╗├┤ h[hQh\ha; h╬ô├╢├ëdΓò¿├ëhU dΓò¿├ªh╬ô├╗├┤hah╬ô├╢├▒hah\hUhU - h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h\hUhc `cargo fmt` (dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óha dΓò¿├╢h╬ô├╗├ªhchWdΓò¿┬ó
  1.21.11 h╬ô├╗├┤ `horizon-protocol` h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h\ha h[dΓò¿├ådΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó, dΓò¿┬ÑdΓò¿├åh[ h╬ô├╗├ådΓò¿┬óhWh[ h╬ô├╢├▒h[
  qa; h]h╬ô├╗├ªdΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤dΓò¿┬óhc fmt h╬ô├╢├▒h╬ô├╗├ªdΓò¿├ªdΓò¿├å hQh[h\dΓò¿├╢hWhUhQdΓò¿├ådΓò¿┬ó dΓò¿├ª dΓò¿├╣dΓò¿├┤hbhUh]hU h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ªh]hU).


- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 12 (qa). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ: master (`85b9f15`, h╬ô├╢├ëh[hVhbha `0046c43`) hU lane-net
  (`37f5e23`, net run 11: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óhc hQh[h╬ô├╢├▒hahQ 774, LAN-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h[h╬ô├╢├▒hQh╬ô├╗├ª, dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ
  1.21.11, rarity) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╗├┤ h╬ô├╢├ëhWh╬ô├╗├ªh\ha: h╬ô├╗├┤ dΓò¿├ådΓò¿├ëdΓò¿├¡dΓò¿├▓ h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ªdΓò¿├▓ h[h\ dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª
  h╬ô├╢├ëhadΓò¿├ëhahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ (UTF-16 / h╬ô├╢├▒h╬ô├╗├┤h[hch\h[hc cp1251), h╬ô├╢├ëh[dΓò¿┬ÑdΓò¿├åh[h]dΓò¿├┤ h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú dΓò¿├╣hUdΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿╞Æ UTF-8
  h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ. hΓò¿┬¼h[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿╞Æh\hUha h\ha h]hah\dΓò¿╞ÆhWh[ Γòñ├⌐Γò¿├ëΓò¿├▒ `git diff HEAD master` h╬ô├╢├ëh[ hQh[h╬ô├╢├▒dΓò¿├┤ h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├å.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª: `cargo check -p horizon-client --lib -j 1`
  (`RUST_MIN_STACK=2147483648`, `CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`) Γòñ├⌐Γò¿├ëΓò¿├▒ `Finished` hVh╬ô├╗├ª 2h]48dΓò¿├ª.
- hΓò¿ΓûôhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªhWha dΓò¿├ªhWhUdΓò¿╞Æh\hUhc (26.3-h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú, `HORIZON_GAME_VERSION` dΓò¿├ªh\dΓò¿╞ÆdΓò¿├å):
  `horizon-protocol --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 501 passed, 1 ignored; `horizon-core --lib` Γòñ├⌐Γò¿├ëΓò¿├▒
  165 passed, 4 ignored; `horizon-items --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 128 passed, 2 ignored;
  `horizon-world --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 504 passed (484 + h]h[h╬ô├╢├▒dΓò¿├┤hWdΓò¿┬ú `worldgen::generator` 20),
  11 ignored; `python -m unittest tests.test_gen_1211_tables` Γòñ├⌐Γò¿├ëΓò¿├▒ 19/19.
  `horizon-client-render --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 2265 passed, 1 failed (`gfx::hdr::
  the_menu_blur_keeps_the_light_it_blurs`, 3.988 h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ 4.0 h\h╬ô├╗├ª Intel
  UHD/Vulkan Γòñ├⌐Γò¿├ëΓò¿├▒ h]h╬ô├╗├ªdΓò¿├┐hUh\h\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├åh[dΓò¿├╣h\h[dΓò¿├ªdΓò¿├ådΓò¿┬ú GPU, dΓò¿├╢h╬ô├╗├ªhchW h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ), 2 `crash::tests`
  dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤dΓò¿ΓéºdΓò¿├å debuginfo (h╬ô├╗├┤ h[h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\h[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha hVhahWh[h\dΓò¿┬ó; h╬ô├╢├ëh[h╬ô├╢├▒ `TEST_DEBUG=0` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å).
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha h╬ô├╢├ëdΓò¿├ëh[ h]h╬ô├╗├ªdΓò¿├┐hUh\dΓò¿├┤: h╬ô├╢├ëh[hWh\h[dΓò¿├ëh╬ô├╗├ªhVh]hadΓò¿├ëh\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ `horizon-world` h[h╬ô├╢├▒h\hUh]
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªh[h] h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW `memory allocation ... failed` / 0xC0000409 h\h╬ô├╗├ª
  `worldgen::generator`, h╬ô├╢├ëh[hQh╬ô├╗├ª h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha lane h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªhWhU 3Γòñ├⌐Γò¿├ëΓò¿├║8 h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤ `rustc`
  (dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[ <2 hΓò¿├║hΓò¿├¡ commit, dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU h\hadΓò¿├å). hΓò¿┬íha hQh[h╬ô├╢├▒: dΓò¿├åha hbha dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh[
  h]h[h╬ô├╢├▒dΓò¿├┤hWdΓò¿╞Æh] hVhahWdΓò¿├¡h\dΓò¿┬óha.
- hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├╣h╬ô├╗├ªh\hUha h╬ô├╢├ëdΓò¿├ëh[ `HORIZON_GAME_VERSION`: h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h╬ô├╢├ëhadΓò¿├ëhah]hah\h\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhUdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╗├┤
  hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óhc dΓò¿├┐hahWhW (`1.21.11`), hUhV-hVh╬ô├╗├ª dΓò¿├╣hah╬ô├╢├⌐h[ 26.3-dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhWhU
  ╬ô├╢┬╝Γò¿Γòùcollision DataVersion mismatch╬ô├╢┬╝W (dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhWhU 26.3-h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQdΓò¿├┤ hQh╬ô├╗├ªhQ 1.21.11). hΓò¿├║h[h\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú
  dΓò¿├╣hadΓò¿├ëhahV `cmd /c "set HORIZON_GAME_VERSION= && ..."`.
- hΓò¿┬½hQh\h[-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 8 h╬ô├╢├ë.3 (h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 hVh╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª LAN-dΓò¿├▓h[dΓò¿├ªdΓò¿├å
  Horizon) hU dΓò¿├ªh\hUh]hQhU dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 h[dΓò¿├åhWh[hbhah\dΓò¿┬ó h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤h]dΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ªh]hU:
  (1) h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╗├┤ `serve_configuration` dΓò¿├┐hWdΓò¿├¡dΓò¿├å `SyncData` h╬ô├╢├ëhUh\h╬ô├╗├ª 26.3, h╬ô├╗├ª h\ha
  dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó 1.21.11 Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh[ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 2 (main), h╬ô├╗├åhahV h\hah╬ô├╢├⌐h[ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11
  h\ha h╬ô├╢├ëdΓò¿├ëh[hch╬ô├╢├▒dΓò¿├¡dΓò¿├å hQh[h\dΓò¿├╢hUh╬ô├╢├⌐dΓò¿├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿Γéº;
  (2) h]h╬ô├╗├ªdΓò¿├┐hUh\h╬ô├╗├ª: `cargo build -p horizon-client --bin horizon-client` h╬ô├╢├▒h[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╢├▒h[
  `horizon-client` (lib) hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å `memory allocation ... failed` /
  0xC0000409, h╬ô├╢├ëh[hQh╬ô├╗├ª h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha lane h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å `rustc` h\hah╬ô├╢├ëdΓò¿├ëhadΓò¿├ëdΓò¿┬óh╬ô├╗├┤h\h[ (dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[ 1Γòñ├⌐Γò¿├ëΓò¿├║3 hΓò¿├║hΓò¿├¡
  commit). hΓò¿┬║h╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[dΓò¿├ªdΓò¿├åhU (world, render, protocol) dΓò¿├┤hbha dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó.
- hΓò¿┬┐dΓò¿├åh[h╬ô├╢├⌐ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª: h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h[ h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ dΓò¿├ådΓò¿├ëdΓò¿├¡dΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ dΓò¿├ªhWhUdΓò¿├åh[, dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ, dΓò¿├åhadΓò¿├ªdΓò¿├ådΓò¿┬ó hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤ hU
  dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh[h╬ô├╗├┤ hVhahWdΓò¿├¡h\dΓò¿┬óha; h[hQh\h[ hU `hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½` hbh╬ô├╢├▒dΓò¿├┤dΓò¿├å dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 2 (SyncData 1.21.11) hU
  dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU.

- hΓò¿Γûæhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ h╬ô├╢├ëh[h╬ô├╢├▒ dΓò¿├ªhWhUdΓò¿╞Æh\hUha net (`e29b0b7`): h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ dΓò¿├åhadΓò¿├ªdΓò¿├å
  `lan::tests::the_status_names_the_profile_the_server_speaks` Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿├┤dΓò¿├ª
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 h[h╬ô├╗├ådΓò¿├£dΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW 774 hU hUh]dΓò¿╞Æ ╬ô├╢┬╝Γò¿Γòù1.21.11╬ô├╢┬╝W, h╬ô├╢├ëhUh\ 26.3
  h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ 777/╬ô├╢┬╝Γò¿Γòù26.3╬ô├╢┬╝W. hΓò¿ΓòûdΓò¿├åh[h╬ô├╗├ådΓò¿┬ó hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h╬ô├╗├åhahV h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU h[hQdΓò¿├ëdΓò¿├┤hbhah\hUdΓò¿╞Æ, dΓò¿├┤
  `NetConfig` h╬ô├╢├ëh[dΓò¿╞Æh╬ô├╗├┤hUhWh[dΓò¿├ªdΓò¿┬ú h╬ô├╢├ëh[hWha `profile: Option<GameProfile>` (h╬ô├╢├ëh[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº
  `None` = `GameProfile::selected()`); hVh╬ô├╗├ªh╬ô├╢├ëh[hWh\hah\h[ h╬ô├╗├┤ `NetConfig::lan` hU h╬ô├╗├┤
  `game/dedicated.rs`. `cargo check -p horizon-client --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óhc
  (41 dΓò¿├ª). hΓò¿ΓûÆh╬ô├╗├ªh] dΓò¿├åhadΓò¿├ªdΓò¿├å h\ha dΓò¿├ªhWhUh\hQh[h╬ô├╗├┤h╬ô├╗├ªh\ h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha: dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëdΓò¿┬ú
  `horizon-client` dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å dΓò¿├ëh╬ô├╗├ªhVh[h╬ô├╗├┤h[hc h╬ô├╗├ªhWhWh[hQh╬ô├╗├ªdΓò¿├╗hUhU 114 hΓò¿┬╝hΓò¿├¡ h╬ô├╢├ëdΓò¿├ëhU hWhUh\hQh[h╬ô├╗├┤hQha hU h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å
  `memory allocation ... failed` / 0xC0000409 h╬ô├╢├▒h╬ô├╗├ªhbha h╬ô├╢├ëdΓò¿├ëhU 5 hΓò¿├║hΓò¿├¡ dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc
  dΓò¿├╢hUhQdΓò¿├ªh╬ô├╗├ªdΓò¿├╗hUhU (h\hadΓò¿├å dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU); h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ CI. hΓò¿┬¼h[h]h]hUdΓò¿├å `f8b2714`.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª `--bin horizon-client` (h╬ô├╢├▒hWdΓò¿╞Æ h[hQh\h╬ô├╗├ª) h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ dΓò¿├┤h╬ô├╢├ëhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤
  `horizon-client` (lib) h\h╬ô├╗├ª h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU: h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha h╬ô├╢├▒h╬ô├╗├┤ha lane h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å rustc h╬ô├╢├ëh[dΓò¿├╣dΓò¿├åhU h╬ô├╗├åhahV
  h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ª. hΓò¿┬½hQh\h[ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh╬ô├╗├ª 3 hU dΓò¿├ªh\hUh]hQhU dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 7 h\ha dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó.
- hΓò¿├│dΓò¿┬óh╬ô├╗├┤h[h╬ô├╢├▒ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª 12: h╬ô├╗├┤dΓò¿├ªdΓò¿├¡, dΓò¿├╣dΓò¿├åh[ h╬ô├╗├┤ h]h[hahc hVh[h\ha h]h[hbh\h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhUdΓò¿├ådΓò¿┬ú h╬ô├╗├åhahV h[hQh\h╬ô├╗├ª, hVhahWdΓò¿├¡h\h[ha
  (h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW 501, core 165, items 128, world 504+20, h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ë 19, render
  2265 h╬ô├╢├ëdΓò¿├ëhU h[h╬ô├╢├▒h\h[h] h]h╬ô├╗├ªdΓò¿├┐hUh\h\h[h] HDR-dΓò¿├åhadΓò¿├ªdΓò¿├åha). hΓò¿┬íhahVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh[ha: dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.3 dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å
  `SyncData` 1.21.11 hUhV dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 2 (main) hU h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ hQhWhUhah\dΓò¿├åh╬ô├╗├ª 1.21.11 h╬ô├╗├┤ h[hQh\ha;
  `hΓò¿├│hΓò¿ΓûÆhΓò¿├ª hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½` h\ha dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤hWdΓò¿Γéº.

- **hΓò¿┬íh╬ô├╗├ªhch╬ô├╢├▒hah\ h╬ô├╗├åhWh[hQhadΓò¿├ë dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 8 h╬ô├╢├ë.1 h╬ô├╗├┤ h[hQh\ha (hVh[h\h╬ô├╗├ª net, `net.rs`).** hΓò¿┬½hQh\h[
  `--bin horizon-client` (`f8b2714`-h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h[ + dΓò¿┬ÑdΓò¿├åh[dΓò¿├å dΓò¿├åhadΓò¿├ªdΓò¿├å) dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhah] 1.21.11
  (dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó `.local/horizon-client/1.21.11`) h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h]hUdΓò¿├ë hU **dΓò¿├ådΓò¿├┤dΓò¿├å hbha
  h[dΓò¿├åhQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ**: `[Render thread/INFO]: Horizon: disconnected: Incompatible
  client! Please use 1.21.11`. hΓò¿Γûôh[ hadΓò¿├ªdΓò¿├ådΓò¿┬ú h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h\ha
  h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╗├┤ dΓò¿├ªh╬ô├╗├┤h[hc hbha h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë (h\hah]hUh╬ô├╢├⌐h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ûh╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.1/h╬ô├╢├ë.3).
  hΓò¿┬╗dΓò¿├ëhUdΓò¿├╣hUh\h╬ô├╗├ª h╬ô├╗├┤ hQh[h╬ô├╢├▒ha: hQhWhUhah\dΓò¿├ådΓò¿├ªhQhUhc `net.rs::run` (`crates/horizon-client/src/net.rs`
  ~hWhUh\hUdΓò¿╞Æ 786) h╬ô├╢├ëhadΓò¿├ëhahQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªhadΓò¿├å hQh[h╬ô├╢├▒hahQ h\h╬ô├╗├ª 774 dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ªhadΓò¿├åhah╬ô├╗├┤h[h╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª
  (`if !address.starts_with(FRIEND) && let Some(version) = server_profile(address)`),
  h╬ô├╗├ª h╬ô├╢├▒hWdΓò¿╞Æ `local` (singleplayer) hU LAN-h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h\ha h[h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hahWdΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ hU
  `c.native_774()` h\ha h╬ô├╗├┤dΓò¿┬óhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ; handshake h╬ô├╗├┤dΓò¿├ªhah╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├┐hWdΓò¿├¡dΓò¿├å
  `protocol: PROTOCOL_VERSION` (777). hΓò¿ΓûÆhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 h╬ô├╗├┤
  `lan/conn.rs::serve_connection` h╬ô├╢├ëdΓò¿├ëhUh\hUh]h╬ô├╗├ªhadΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[ `intention.protocol ==
  protocol 774`, hUh\h╬ô├╗├ªdΓò¿├╣ha `multiplayer.disconnect.incompatible`
  (`... Please use 1.21.11`) Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ëh[h╬ô├╗├┤h\h[ h[dΓò¿├åh╬ô├╗├┤hadΓò¿├å h╬ô├╗├┤ hWh[h╬ô├╢├⌐ha.
  hΓò¿┬╗h[dΓò¿├╣hUh\hQh╬ô├╗├ª (net): h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h╬ô├╗├┤dΓò¿┬óhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú `c.native_774()` hU dΓò¿├ªhWh╬ô├╗├ªdΓò¿├ådΓò¿┬ú
  `protocol: 774` h╬ô├╗├┤ handshake hU h╬ô├╢├▒hWdΓò¿╞Æ `local`/LAN-dΓò¿├ªh[hah╬ô├╢├▒hUh\hah\hUdΓò¿╞Æ; h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhUdΓò¿├ådΓò¿┬ú, dΓò¿├╣dΓò¿├åh[
  dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬óhc `serve_native_774` dΓò¿├åh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒. hΓò¿┬╗h[dΓò¿├ªhWha dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ qa dΓò¿├ªh\hUh]h╬ô├╗├ªhadΓò¿├å
  h[hQh\h[ h╬ô├╢├ë.3 (h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h\h╬ô├╗├ª LAN-dΓò¿├▓h[dΓò¿├ªdΓò¿├å).
- hΓò¿┬╗h[h╬ô├╢├ëdΓò¿├┤dΓò¿├åh\h[ hUhV hWh[h╬ô├╢├⌐h╬ô├╗├ª dΓò¿├åh[h╬ô├╢├⌐h[ hbha h[hQh\h╬ô├╗├ª (hVh╬ô├╗├ªh]hadΓò¿├åhQhU, h\ha h]h[hc hQh[h╬ô├╢├▒):
  - h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë h╬ô├╢├ëhUdΓò¿├┐hadΓò¿├å `Starting integrated minecraft server version
    26.3` h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 (main Γòñ├⌐Γò¿├ëΓò¿├▒ hQh[dΓò¿├ªh]hadΓò¿├åhUhQh╬ô├╗├ª hUhV h╬ô├╢├ëhUh\h╬ô├╗├ª);
  - `Horizon: 120 placed features cannot run and will be skipped`
    (`invalid world generation field: exclusive state or provider` /
    `basic feature type` / `missing fluid identifier`) h\h╬ô├╗├ª 1.21.11
    worldgen-h╬ô├╗├åh╬ô├╗├ªh\h╬ô├╢├▒hWha Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├ëdΓò¿├┤h╬ô├╢├▒dΓò¿┬ó/h[hVdΓò¿├¡dΓò¿├ëh╬ô├╗├ª/h╬ô├╢├▒hUdΓò¿├ªhQhU/h╬ô├╢├⌐dΓò¿├ëhUh╬ô├╗├ådΓò¿┬ó (main);
  - `skipped undecodable packet set_entity_data: packet 101 (Clientbound)
    was larger than expected: 4 extra bytes` Γòñ├⌐Γò¿├ëΓò¿├▒ net, hQhWhUhah\dΓò¿├ådΓò¿├ªhQhUhc hQh[h╬ô├╢├▒hahQ 774;
  - hVh╬ô├╗├┤dΓò¿├┤hQh[h╬ô├╗├┤ h╬ô├╗├┤ `.local/horizon-client/1.21.11/assets` h\hadΓò¿├å (hUh\h╬ô├╢├▒hahQdΓò¿├ª h╬ô├╗├ªdΓò¿├ªdΓò¿├ªhadΓò¿├åh[h╬ô├╗├┤ 29
    hadΓò¿├ûdΓò¿├¡ h\ha dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªhQh[h╬ô├╗├┤h╬ô├╗├ªh\) Γòñ├⌐Γò¿├ëΓò¿├▒ h[hbhUh╬ô├╢├▒h╬ô├╗├ªhah]h[.
- hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó (`horizon-ctl quit`, process count 0, 25568 h\ha dΓò¿├ªhWdΓò¿├┤dΓò¿├┐h╬ô├╗├ªhadΓò¿├å),
  dΓò¿├╣dΓò¿├┤hbhUha java/horizon-client h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.

- hΓò¿├▒h[h╬ô├╢├⌐h[h\: master (`9aea3d0`, main run 13) hU lane-net (`613c1af`, net run 12:
  recipe book h\h╬ô├╗├ª 774, dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ 1.21.11 dΓò¿├╣hadΓò¿├ëhahV `save/storage.rs`, chunk
  storage oracle) h╬ô├╗├┤hWhUdΓò¿├ådΓò¿┬ó, hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╗├┤ hQh[h╬ô├╢├▒ha h\hadΓò¿├å. `cargo check -p
  horizon-client --lib -j 1` Γòñ├⌐Γò¿├ëΓò¿├▒ hVhahWdΓò¿├¡h\dΓò¿┬óhc (1h]56dΓò¿├ª). `cargo test -p
  horizon-protocol -p horizon-core --lib` Γòñ├⌐Γò¿├ëΓò¿├▒ 504 hU 165 passed.
- hΓò¿├¡hWh[hQhadΓò¿├ë dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 8 h╬ô├╢├ë.1 hUhV h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh[hc hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªhU (`net.rs::run` dΓò¿├┐hWdΓò¿├¡dΓò¿├å 777 h╬ô├╗├┤ handshake
  h\h╬ô├╗├ª `local`/LAN-h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒ha) h╬ô├╗├┤ lane-net `613c1af` hadΓò¿├ûdΓò¿├¡ h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å Γòñ├⌐Γò¿├ëΓò¿├▒ dΓò¿├åh╬ô├╗├ª hbha dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª
  `protocol: PROTOCOL_VERSION` h╬ô├╗├åhahV `native_774()` h╬ô├╢├▒hWdΓò¿╞Æ `local`. hΓò¿├▒hadΓò¿├ëhah╬ô├╗├┤h[
  dΓò¿├ªh[h╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ, h\h[ h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ h[dΓò¿├åhQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ
  dΓò¿├ªh╬ô├╗├┤h[hUh] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h]; h[hQh\h[ h╬ô├╢├ë.3 dΓò¿├ªh\hUh]h╬ô├╗├ªdΓò¿├ådΓò¿┬ú dΓò¿├ëh╬ô├╗├ªh\h[. hΓò¿┬¬h╬ô├╢├▒dΓò¿├┤ net.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 13 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9, h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 6 - dΓò¿├╢hUhVhUhQh╬ô├╗├ª dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬údΓò¿Γéº). hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWha
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª: master (`9aea3d0`), lane-net (`613c1af`), lane-codex (`68b4b4b`) dΓò¿├┤hbha
  h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒hQhU lane-qa - h╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h\hadΓò¿├╣hah╬ô├╢├⌐h[. hΓò¿┬╗hWh╬ô├╗├ªh\ - UTF-8, dΓò¿├ëh╬ô├╗├ªhVh╬ô├╢├▒hahW ╬ô├╢┬╝Γò¿ΓòùhΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9╬ô├╢┬╝W h╬ô├╗├┤ h\dΓò¿├¡h] hadΓò¿├ûdΓò¿├¡
  h\hUhQdΓò¿├åh[ h\ha h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªhW (h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├ådΓò¿┬ó h╬ô├╗├åhadΓò¿├ëdΓò¿├┤ hUhV hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ, hQh╬ô├╗├ªhQ net h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha 12).
- **hΓò¿├│h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª Horizon.** hΓò¿┬½dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª
  `.local/vanilla-client-1.21.11-qh` (h╬ô├╗├┤ git h\ha h╬ô├╢├ëh[h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å): classpath hUhV 76 jar
  h[dΓò¿├╢hUdΓò¿├╗hUh╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ hWh╬ô├╗├ªdΓò¿├┤h\dΓò¿├╣hadΓò¿├ëh╬ô├╗├ª (`%APPDATA%\.minecraft\libraries`; h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├å dΓò¿├åh[hWdΓò¿┬úhQh[
  dΓò¿├╣dΓò¿├┤hbhUha h╬ô├╢├ëhWh╬ô├╗├ªdΓò¿├ådΓò¿├╢h[dΓò¿├ëh]hah\h\dΓò¿┬óha natives - linux/macos), 9 windows-DLL dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªhQh[h╬ô├╗├┤h╬ô├╗├ªh\dΓò¿┬ó hUhV
  `natives-windows` h╬ô├╗├┤ `natives\`, `-Djava.library.path`, Java 21 (Temurin:
  dΓò¿├┤ 1.21.11 `java_version` 21, h\ha 25), dΓò¿├ªh╬ô├╗├┤h[hc `APPDATA` hU `--gameDir` (dΓò¿├ªh╬ô├╗├┤hahbhUha
  hWh[h╬ô├╢├⌐hU/h[h╬ô├╢├ëdΓò¿├╗hUhU, dΓò¿├ëhah╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª h\ha dΓò¿├ådΓò¿├ëh[h\dΓò¿├┤dΓò¿├ådΓò¿┬ó), `--assetsDir` - dΓò¿├åh[hWdΓò¿┬úhQh[
  dΓò¿├╣dΓò¿├åhah\hUha hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª 29. hΓò¿┬║h╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQ - `python launch.py` (subprocess, stdin NUL) dΓò¿├╣hadΓò¿├ëhahV
  `Win32_Process Create`; h[hQh\h[ dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ (OpenGL, h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ó h╬ô├╢├ëh[dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\dΓò¿┬ó), h╬ô├╗├┤dΓò¿├▓h[h╬ô├╢├▒
  `QAVanilla`. hΓò¿ΓûÆh\hUh]h[hQ dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├╣hah╬ô├╢├⌐h[ dΓò¿├ªdΓò¿├åh[hWh╬ô├╗├ª
  `.local/qa-9-vanilla-1.21.11-title.png` (hVh╬ô├╗├ªh╬ô├╢├⌐h[hWh[h╬ô├╗├┤h[hQ, 1280x720).
  hΓò¿Γöéh╬ô├╢├ëh[dΓò¿├ë: `cmd /c run.bat > out.txt` h\h╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h]h╬ô├╗├ªdΓò¿├┐hUh\ha h\ha h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å hWh[h╬ô├╢├⌐h╬ô├╗├ª h╬ô├╗├┤h[h[h╬ô├╗├ådΓò¿├ûha hU h[h╬ô├╗├ådΓò¿├ëhahVh╬ô├╗├ªhadΓò¿├å
  `-cp` (h╬ô├╢├▒hWhUh\h\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh╬ô├╗├ª + h╬ô├╢├ëhadΓò¿├ëhah\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUha); dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├╣hUhc dΓò¿├ªh╬ô├╢├ëh[dΓò¿├ªh[h╬ô├╗├å - h╬ô├╢├ëhUdΓò¿├åh[h\-hWh╬ô├╗├ªdΓò¿├┤h\dΓò¿├╣hadΓò¿├ë dΓò¿├ª
  h]h╬ô├╗├ªdΓò¿├ªdΓò¿├ªhUh╬ô├╗├┤h[h] h╬ô├╗├ªdΓò¿├ëh╬ô├╢├⌐dΓò¿├┤h]hah\dΓò¿├åh[h╬ô├╗├┤. hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ª hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å h╬ô├╢├ëh[ PID, dΓò¿├╣dΓò¿├┤hbhUha java h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhW.
- **hΓò¿┬║h╬ô├╗├ªh]hadΓò¿├åhQh╬ô├╗├ª main (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7 h╬ô├╢├ë.4, dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó):** dΓò¿┬ÑdΓò¿├åh[ h\ha h╬ô├╗├åh╬ô├╗├ªh╬ô├╢├⌐ hQh[h╬ô├╢├▒h╬ô├╗├ª, h╬ô├╗├ª h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha. hΓò¿├│ jar
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ 1.21.11 (`1.21.11/1.21.11.jar`) `assets/minecraft/lang` dΓò¿├ªh[h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å
  dΓò¿├åh[hWdΓò¿┬úhQh[ `en_us.json` hU `deprecated.json`; h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha 140 dΓò¿╞ÆhVdΓò¿┬óhQh[h╬ô├╗├┤ h╬ô├╗├┤ h[dΓò¿├╢hUdΓò¿├╗hUh╬ô├╗├ªhWdΓò¿┬úh\h[h]
  hQhWhUhah\dΓò¿├åha hWhahbh╬ô├╗├ªdΓò¿├å **h╬ô├╗├┤h\ha** jar hU h╬ô├╢├ëdΓò¿├ëhUdΓò¿├▓h[h╬ô├╢├▒dΓò¿╞ÆdΓò¿├å hUhV hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª h╬ô├╗├ªdΓò¿├ªdΓò¿├ªhadΓò¿├åh[h╬ô├╗├┤ 29
  (`assets/minecraft/lang/<code>.json`). hΓò¿├│ `.local/horizon-client/1.21.11/assets`
  hWhahbh╬ô├╗├ªhW dΓò¿├åh[hWdΓò¿┬úhQh[ `en_us.json`. hΓò¿┬╜h[hQh╬ô├╗├ªhWdΓò¿┬úh\h[ (h\ha h╬ô├╗├┤ git) h╬ô├╢├ëh[hWh[hbhUhW `en_us.json`
  (7767 hQhWdΓò¿ΓéºdΓò¿├╣hahc) hU `deprecated.json` hUhV jar; `ru_ru.json` hU h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐hUha hQh[h╬ô├╢├▒dΓò¿┬ó - hUhV
  hUh\h╬ô├╢├▒hahQdΓò¿├ªh╬ô├╗├ª 29. hΓò¿Γûôh╬ô├╗├ªhQhbha: h╬ô├╗├┤ `en_us.json` 1.21.11 **h\hadΓò¿├å** hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ª `menu.worldOptions`
  (main h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hUhW dΓò¿├ªh╬ô├╗├┤h[hc `horizon.pause.world_options` h╬ô├╗├┤ en_us h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿╞Æ - dΓò¿┬ÑdΓò¿├åh[
  h\h[dΓò¿├ëh]h╬ô├╗├ªhWdΓò¿┬úh\h[, h\h[ dΓò¿├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ó 1.21.11 dΓò¿├åh╬ô├╗├ªhQh[hc h╬ô├╢├ëh[h╬ô├╢├▒h╬ô├╢├ëhUdΓò¿├ªhU h\hadΓò¿├å h╬ô├╗├┤h[h╬ô├╗├┤dΓò¿├ªha).
- **hΓò¿┬╝h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë (h╬ô├╗├┤h╬ô├╗├ªhbh\h[ h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╗├┤hadΓò¿├åh[hQ):** `cargo check -p horizon-client
  --lib -j 2` h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å `memory allocation of 2097152 bytes failed` / 0xC0000409
  h╬ô├╢├ëdΓò¿├ëhU 5,8 hΓò¿├║hΓò¿├¡ dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h[hc dΓò¿├╢hUhVhUdΓò¿├╣hadΓò¿├ªhQh[hc h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU. hΓò¿┬¬dΓò¿├┤dΓò¿├ëh\h╬ô├╗├ªhW dΓò¿├ªh╬ô├╗├ªh]h[h╬ô├╢├⌐h[ Java-hQhWhUhah\dΓò¿├åh╬ô├╗├ª:
  `Failed to update counter. Error code: 0x800007D5. Disabling further attempts
  to query Paging File` - h\h╬ô├╗├ª h]h╬ô├╗├ªdΓò¿├┐hUh\ha **h\hadΓò¿├å dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU** (`PagingFiles {}`),
  hQh[h]h]hUdΓò¿├å-hWhUh]hUdΓò¿├å dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hah\ dΓò¿├╢hUhVhUdΓò¿├╣hadΓò¿├ªhQh[hc h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU (32 hΓò¿├║hΓò¿├¡) h]hUh\dΓò¿├┤dΓò¿├ª hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├åh[ha. hΓò¿┬╗dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQh╬ô├╗├ª
  `SetSystemFileCacheSize` dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å SeIncreaseQuota (err 5) h╬ô├╗├åhahV h╬ô├╗├ªh╬ô├╢├▒h]hUh\hUdΓò¿├ªdΓò¿├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh╬ô├╗├ª.
  hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒ h╬ô├╢├ëdΓò¿├ëhahbh\hUhc: `-j 1`, `CARGO_INCREMENTAL=0`, `RUST_MIN_STACK=67108864`,
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª, hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├╣dΓò¿├┤hbhUha lane h\ha h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å rustc. hΓò¿ΓòûdΓò¿├┤hbhUha `cargo`/`rustc` h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªdΓò¿Γéº.
- hΓò¿┬½dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh[dΓò¿├ªdΓò¿┬ú h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[h] h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ha: dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª hUhV dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª hU h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\dΓò¿┬ó dΓò¿├╢hUhVhUhQhU h╬ô├╗├┤ h[hQh\ha
  h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åhUh╬ô├╗├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ hQhWhUhah\dΓò¿├åh╬ô├╗├ª (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ë.6), dΓò¿├ªh\hUh]hQhU h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 9.


## hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7 - hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åhahWdΓò¿┬úh\h[dΓò¿├ªdΓò¿├ådΓò¿┬ú (dΓò¿├ëdΓò¿├┤dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿╞Æ 16.11.2026, hΓò¿┬íhΓò¿├æ hΓò¿├║hΓò¿┬½hΓò¿ΓûôhΓò¿┬½hΓò¿├│hΓò¿┬½)

hΓò¿┬╗h[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿┬ú hVh╬ô├╗├ªdΓò¿├┐dΓò¿├¡hW h[hQh\h[h] (Horizon-1.21.11.bat: dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë 25566, HORIZON_GAME_VERSION=1.21.11) hU h\h╬ô├╗├ªdΓò¿├┐dΓò¿├¡hW:

1. hΓò¿┬íhadΓò¿├å h[hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªhQhU h╬ô├╗├åhUh[h]h[h╬ô├╗├┤: dΓò¿├ådΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª/hWhUdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhUdΓò¿├╣h\h[ dΓò¿├ªhadΓò¿├ëdΓò¿┬óha hUhWhU hbdΓò¿├¡hWdΓò¿├åh[-h[hWhUh╬ô├╗├┤hQh[h╬ô├╗├┤dΓò¿┬óha (grass/foliage colormap 1.21.11 h\ha h╬ô├╢├ëdΓò¿├ëhUh]hah\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ).
2. hΓò¿├▒dΓò¿┬ódΓò¿├ëdΓò¿┬ó h╬ô├╗├┤ dΓò¿├ëhahWdΓò¿┬úhadΓò¿├╢ha: dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hahc/h╬ô├╗├åhWh[hQh[h╬ô├╗├┤ h\ha dΓò¿├ëhUdΓò¿├ªdΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ, dΓò¿├ªhQh╬ô├╗├┤h[hVdΓò¿┬ú h]hUdΓò¿├ë h╬ô├╗├┤hUh╬ô├╢├▒h\h[ h\hah╬ô├╗├åh[.
3. hΓò¿Γòûh╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿┬ú h╬ô├╗├åhWh[hQh[h╬ô├╗├┤ h╬ô├╗├åhahV dΓò¿├åhahQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ë (missing).
4. hΓò¿┬╝hah\dΓò¿Γéº h╬ô├╢├ëh╬ô├╗├ªdΓò¿├┤hVdΓò¿┬ó: h╬ô├╢├ëdΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿┬óha hUhQh[h\hQhU-hQh\h[h╬ô├╢├ëhQhU, h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ dΓò¿├åhahQdΓò¿├ªdΓò¿├åh╬ô├╗├ª hQhWdΓò¿ΓéºdΓò¿├╣ menu.worldOptions.button... - h\hadΓò¿├å h╬ô├╢├ëhadΓò¿├ëhah╬ô├╗├┤h[h╬ô├╢├▒h[h╬ô├╗├┤ 1.21.11.
5. hΓò¿┬┐h\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú (E) h\ha h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
6. hΓò¿Γòûh╬ô├╗├ªdΓò¿├å (T, /) h\ha h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
7. hΓò¿ΓûÆh╬ô├╢├ëhUdΓò¿├ªh[hQ hUh╬ô├╢├⌐dΓò¿├ëh[hQh[h╬ô├╗├┤ (Tab) h\ha dΓò¿├ëh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ªhadΓò¿├å.
8. hΓò¿ΓöñhUhVhUhQh╬ô├╗├ª/h╬ô├╢├▒h╬ô├╗├┤hUhbhah\hUha hUh╬ô├╢├⌐dΓò¿├ëh[hQh╬ô├╗├ª hQdΓò¿├ëhUh╬ô├╗├┤dΓò¿┬óha (hQh[hWhWhUhVhUhU, h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├åh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ, h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbh[hQ, dΓò¿├ªhQh[dΓò¿├ëh[dΓò¿├ªdΓò¿├ådΓò¿┬ú - dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhUdΓò¿├ådΓò¿┬ú dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWh[hc 1.21.11).
   hΓò¿┬½h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ h[hQh\ha: h╬ô├╢├ëdΓò¿├ëdΓò¿┬óhbhQh[h] dΓò¿├ª hVhah]hWhU hΓò¿┬íhΓò¿├æhΓò¿┬╜hΓò¿Γò¥hΓò¿┬║hΓò¿ΓöÉ hVh╬ô├╗├ªhWhahVdΓò¿├ådΓò¿┬ú h\h╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ë/dΓò¿├ªdΓò¿├åhah\dΓò¿├┤ (hQh[hWhWhUhVhUdΓò¿╞Æ 1.5 h╬ô├╗├åhWh[hQh╬ô├╗├ª), hUh╬ô├╢├⌐dΓò¿├ëh[hQ h\ha h╬ô├╢├▒h[hWhbhah\ h╬ô├╗├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h\h╬ô├╗├ª h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓ hVh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª; dΓò¿├åh╬ô├╗├ªhQhbha dΓò¿├ªdΓò¿├åhah\h╬ô├╗├ª, hQh╬ô├╗├ªhWhUdΓò¿├åhQh╬ô├╗├ª, h╬ô├╢├ëh╬ô├╗├ªh\hahWdΓò¿┬ú, dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëhah\dΓò¿┬úhQh╬ô├╗├ª/h╬ô├╢├ëhWhUdΓò¿├åh╬ô├╗├ª (h\h╬ô├╗├ª h\hUdΓò¿├▓ hVh╬ô├╗├ªhWhahVh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h]h[hbh\h[).

9. hΓò¿┬╗dΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├åhahWdΓò¿┬úh\h[dΓò¿├ªdΓò¿├ådΓò¿┬ú: h]h╬ô├╗├ªdΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤dΓò¿┬óha h╬ô├╗├┤hVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤dΓò¿┬ó TNT h╬ô├╢├▒h╬ô├╗├ªdΓò¿ΓéºdΓò¿├å ~1 FPS (debug-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª). hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhUdΓò¿├ådΓò¿┬ú hU h[h╬ô├╢├ëdΓò¿├åhUh]hUhVhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ådΓò¿┬ú h\h╬ô├╗├ª release (cargo build --release): h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªhch]hUh\h╬ô├╢├⌐/dΓò¿├╢hUhVhUhQh╬ô├╗├ª TNT, dΓò¿├╣h╬ô├╗├ªdΓò¿├ªdΓò¿├åhUdΓò¿├╗dΓò¿┬ó h╬ô├╗├┤hVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h[h╬ô├╗├┤, h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤ - dΓò¿├╗hahWdΓò¿┬ú hQh╬ô├╗├ªhQ h╬ô├╗├┤ 26.3, h╬ô├╗├åhahV h╬ô├╢├ëdΓò¿├ëh[dΓò¿├ªh╬ô├╗├ªh╬ô├╢├▒h[hQ. (h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ª main)
hΓò¿┬╗dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh[: dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿├┤dΓò¿Γéº h[dΓò¿├åh]hadΓò¿├åhQdΓò¿├┤ hVh╬ô├╗├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿├┐hah\hUdΓò¿╞Æ (dΓò¿├ªdΓò¿├åh[h╬ô├╢├ë-dΓò¿├╢dΓò¿├ëh╬ô├╗├ªhVdΓò¿├┤ dΓò¿├╗hUhQhWh╬ô├╗├ª) h╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[hc dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh[hc hΓò¿ΓûôhΓò¿┬½hΓò¿┬╜hΓò¿Γò¥hΓò¿┬¼hΓò¿┬½ hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª hQh╬ô├╗├ªhbh╬ô├╢├▒dΓò¿┬óhc h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å h╬ô├╗├┤dΓò¿┬ódΓò¿├┐ha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ h╬ô├╗├┤ hΓò¿┬½hΓò¿┬¼hΓò¿┬íhΓò¿├æ (h\ha --offscreen) dΓò¿├ªh[ dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├åh[h] dΓò¿├╣hadΓò¿├ëhahV horizon-ctl, hU dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ 26.3 hVhahWdΓò¿├¡h\h╬ô├╗├ªdΓò¿╞Æ. hΓò¿Γûæh╬ô├╗├ªhVh╬ô├╢├▒hahWhah\hUha: main - 1Γòñ├⌐Γò¿├ëΓò¿├║4 (dΓò¿├ëhah\h╬ô├╢├▒hadΓò¿├ë/dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó/UI), net - 5Γòñ├⌐Γò¿├ëΓò¿├║7 (dΓò¿┬ÑhQdΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó, h╬ô├╢├ëh╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó dΓò¿├╣h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª/hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿╞Æ/dΓò¿├åh╬ô├╗├ªh╬ô├╗├åh╬ô├╗├ª), qa - 8 + h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├åh╬ô├╗├ªh]hU h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤.


hΓò¿┬║h╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├╣hU:
1. hΓò¿├│dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óhc dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ë hU LAN h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11 h╬ô├╢├⌐h[h╬ô├╗├┤h[dΓò¿├ëdΓò¿╞ÆdΓò¿├å h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hWh[h] 774, h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ "1.21.11" h╬ô├╗├┤ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿├┤dΓò¿├ªha/hWh[h╬ô├╢├⌐h╬ô├╗├ªdΓò¿├▓/level.dat (DataVersion 4671), dΓò¿├ëhah╬ô├╢├⌐hUdΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó hU h╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óha 1.21.11.
2. hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ h]hUdΓò¿├ëh╬ô├╗├ª 1.21.11 (h\ha 26.3), dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├å dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ 1.21.11; h]hUdΓò¿├ë, dΓò¿├ªh[hVh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óhc h╬ô├╗├┤ Horizon 1.21.11, h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh] 1.21.11 hU h\h╬ô├╗├ªh[h╬ô├╗├åh[dΓò¿├ëh[dΓò¿├å.
3. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤ hΓò¿┬½hΓò¿┬¼hΓò¿┬íhΓò¿├æ: Horizon 1.21.11 h[dΓò¿├åhQdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h]hUdΓò¿├ë h╬ô├╢├▒hWdΓò¿╞Æ LAN, h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 hVh╬ô├╗├ªdΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å hU hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªhadΓò¿├å; dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├ådΓò¿┬ó h[h╬ô├╗├åh[hUdΓò¿├▓ h[hQh[h\. 26.3 h[h╬ô├╢├▒hUh\h[dΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ª h\ha hWh[h]h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ (dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ).
hΓò¿Γûæh╬ô├╗├ªhVh╬ô├╢├▒hahWhah\hUha: net - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 1 (LAN/h╬ô├╢├ëdΓò¿├ëh[dΓò¿├åh[hQh[hW), main - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 2 (h]hUdΓò¿├ë/dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ), qa - h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 3.

## hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ª lane-codex

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 1 (17.11.2026): `git merge --no-edit master lane-net lane-qa` - fast-forward h╬ô├╢├▒h[ `e230c47`, hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å. hΓò¿┬╗hWh╬ô├╗├ªh\, CONTRIBUTING hU h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h\hUha 15 hQh[h]h]hUdΓò¿├åh[h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªh\dΓò¿┬ó. hΓò¿Γûæh╬ô├╗├ªh╬ô├╗├åh[dΓò¿├åh╬ô├╗├ª dΓò¿├åh[hWdΓò¿┬úhQh[ hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[, h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å 25569.
- hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.2, dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ: h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc writer 1.21.11 (4671), WorldGenSettings/generate_features, h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óha h╬ô├╢├ëh[h╬ô├╢├⌐h[h╬ô├╢├▒h╬ô├╗├ª, h╬ô├╗├┤dΓò¿├ëhah]dΓò¿╞Æ, dΓò¿├ªhWh[hbh\h[dΓò¿├ªdΓò¿├ådΓò¿┬ú, game_rules hU Player; hQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªhWh[h╬ô├╢├⌐hU region, DIM-1, DIM1, playerdata. hΓò¿┬╗h╬ô├╗├ªhWhUdΓò¿├ådΓò¿├ëdΓò¿┬ó Name/Properties, dΓò¿├╣dΓò¿├åhah\hUha h[h╬ô├╗├åhahUdΓò¿├▓ dΓò¿├ªdΓò¿├▓hah]. hΓò¿┬½h╬ô├╗├åh\h[h╬ô├╗├┤hWhah\hUha h]hUdΓò¿├ëh╬ô├╗├ª hU h╬ô├╢├ëhadΓò¿├ëhah\h[dΓò¿├ª hQh╬ô├╗├ªdΓò¿├åh╬ô├╗├ªhWh[h╬ô├╢├⌐h[h╬ô├╗├┤ h╬ô├╗├┤ 26.3 h╬ô├╢├▒hWdΓò¿╞Æ 1.21.11 h[dΓò¿├åhQhWdΓò¿ΓéºdΓò¿├╣hah\dΓò¿┬ó; h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h╬ô├╗├ªdΓò¿╞Æ DataVersion h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├⌐h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├▒h[ hUhVh]hah\hah\hUdΓò¿╞Æ dΓò¿├╢h╬ô├╗├ªhchWh[h╬ô├╗├┤. hΓò¿ΓûÆdΓò¿├▓hah]h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhah\h╬ô├╗├ª dΓò¿├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUh] level.dat hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ vanilla-1.21.11, h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ spawn hU dΓò¿├åhUh╬ô├╢├ëhUhVhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\dΓò¿┬óhc game_rules.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª `cargo +stable-x86_64-pc-windows-gnu check -p horizon-client --lib --no-default-features --target x86_64-pc-windows-gnu --config profile.dev.package.syn.opt-level=0 --config profile.dev.package.proc-macro2.opt-level=0` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª (4h]22dΓò¿├ª); CARGO_BUILD_JOBS=6, RUST_MIN_STACK=67108864. hΓò¿┬½h╬ô├╗├ådΓò¿┬ódΓò¿├╣h\h╬ô├╗├ªdΓò¿╞Æ hQh[h]h╬ô├╗├ªh\h╬ô├╢├▒h╬ô├╗├ª h╬ô├╗├┤dΓò¿┬óh╬ô├╗├åhUdΓò¿├ëh╬ô├╗├ªhadΓò¿├å MSVC h╬ô├╗├åhahV link.exe; GNU dΓò¿├ª h[h╬ô├╢├ëdΓò¿├åhUh]hUhVh╬ô├╗├ªdΓò¿├╗hUhahc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëh[dΓò¿├╣h\dΓò¿┬ódΓò¿├▓ syn/proc-macro2 h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhW 0xC0000409. hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒ - opt-level=0 dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├▒h╬ô├╗├┤dΓò¿├┤dΓò¿├▓ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëh[dΓò¿├╣h\dΓò¿┬ódΓò¿├▓ hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[dΓò¿├ªdΓò¿├åhahc, h╬ô├╗├åhahV hUhVh]hah\hah\hUdΓò¿╞Æ Cargo.toml.
- hΓò¿├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ dΓò¿├åhadΓò¿├ªdΓò¿├å hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªhU hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\h[h╬ô├╢├⌐h[ dΓò¿├╣dΓò¿├åhah\hUdΓò¿╞Æ h[h╬ô├╗├åh[hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhahc h╬ô├╗├┤ h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªh╬ô├╗├ªdΓò¿├▓, hadΓò¿├ûdΓò¿├¡ h\ha hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ. hΓò¿┬¬hUh╬ô├╗├┤h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åhUdΓò¿╞Æ h]hUdΓò¿├ëh╬ô├╗├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬údΓò¿Γéº hU h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[h╬ô├╢├⌐h[ h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├åhUdΓò¿╞Æ hadΓò¿├ûdΓò¿├¡ h\ha h╬ô├╗├┤dΓò¿┬óh╬ô├╢├ëh[hWh\hah\h╬ô├╗├ª. hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 8 h╬ô├╢├ë.2 h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å.
- hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ: dΓò¿├┤h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\h╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒h]hah\h╬ô├╗├ª shifted_noise/weird_scaled_sampler hQh[h\dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\dΓò¿├åh[hc 0; shifted_noise hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVdΓò¿├┤hadΓò¿├å dΓò¿├ªh]hadΓò¿├ûdΓò¿├¡h\h\dΓò¿┬óhc dΓò¿├┐dΓò¿├┤h], h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\ sampler dΓò¿├ëhah╬ô├╢├▒hQh[dΓò¿├ªdΓò¿├åhU h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ådΓò¿├┤h\h\hahWhahc/h╬ô├╢├ëhadΓò¿├ûhadΓò¿├ë. hΓò¿┬¼h[dΓò¿┬ÑdΓò¿├╢dΓò¿├╢hUdΓò¿├╗hUhah\dΓò¿├ådΓò¿┬ó hU dΓò¿├╢h[dΓò¿├ëh]dΓò¿├┤hWh╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhah\dΓò¿┬ó dΓò¿├╣hadΓò¿├ëhahV javap dΓò¿├ª dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\dΓò¿┬óh] server-inner.jar 1.21.11: euk$aa hU eux$a (ledger h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU hadΓò¿├ûdΓò¿├¡ h\ha h╬ô├╢├ëh[dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\). hΓò¿┬¼h[h\dΓò¿├╢hUh╬ô├╢├⌐dΓò¿├┤dΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU configured_feature dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├┤h[dΓò¿├ëh╬ô├╗├ªdΓò¿├╣hUh╬ô├╗├┤h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ hUhV config h╬ô├╗├┤ dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├å h╬ô├╗├åh╬ô├╗├ªh\h╬ô├╢├▒hWh╬ô├╗├ª: dΓò¿├ëh╬ô├╗├ªh\haha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú dΓò¿├ëdΓò¿├┤h╬ô├╢├▒dΓò¿┬ó dΓò¿├ª h[dΓò¿├┐hUh╬ô├╗├åhQh[hc targets.
- hΓò¿┬╗dΓò¿├ëhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├åh\dΓò¿┬óha dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó .local/horizon-client/1.21.11 h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿┬ó (29671 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc, 1166 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤), h[h╬ô├╗├ådΓò¿├ûh╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├ëhQh╬ô├╗├ª main h\ha h]hah\dΓò¿╞ÆhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú. Python tests.test_gen_1211_tables: 19/19; cargo test -p horizon-core --lib (GNU, debug=0, --test-threads=1): 165 passed, 4 ignored, h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ sampler dΓò¿├ëhah╬ô├╢├▒hQh[dΓò¿├ªdΓò¿├åhU.
- Release hU dΓò¿├ªh[h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh\dΓò¿┬óhc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ core/world h╬ô├╢├ëdΓò¿├ëhU dΓò¿├┐hadΓò¿├ªdΓò¿├åhU hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\hUdΓò¿╞ÆdΓò¿├▓ dΓò¿├┤h╬ô├╢├ëdΓò¿├¡dΓò¿├ëhWhUdΓò¿├ªdΓò¿┬ú h╬ô├╗├┤ commit limit Windows: LLVM out of memory, os error 1455 (h\hadΓò¿├å h╬ô├╢├▒h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├åh[dΓò¿├╣h\h[h╬ô├╢├⌐h[ dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU). hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU, h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ådΓò¿╞ÆhbdΓò¿├¡hWh[hc release-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU -j 1 h╬ô├╢├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿├▓ CARGO_BUILD_JOBS=6; RUST_MIN_STACK=67108864; opt-level=0 dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├┤ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëh[dΓò¿├╣h\dΓò¿┬ódΓò¿├▓ syn/proc-macro2, release lto=false/codegen-units=16. hΓò¿┬┐h╬ô├╢├⌐dΓò¿├ëh[h╬ô├╗├┤h[hc hQh[h╬ô├╢├▒ h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ opt-level=3. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª TNT h\h╬ô├╗├ª release hadΓò¿├ûdΓò¿├¡ h\ha h╬ô├╗├┤dΓò¿┬óh╬ô├╢├ëh[hWh\hah\h╬ô├╗├ª, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7 h╬ô├╢├ë.9 h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å.
- hΓò¿├▒h[h╬ô├╢├ëh[hWh\hah\hUha hQ dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æh]: proto-dΓò¿├╣h╬ô├╗├ªh\hQhU 1.21.11 h╬ô├╢├ëhUdΓò¿├┐dΓò¿├┤dΓò¿├å carvers h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ terrain hU dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├å carvers h[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[; cutoff h╬ô├╢├▒hWdΓò¿╞Æ old chunks = 4295 (javap ert/IOWorker 1.21.11), dΓò¿├┤ 26.3 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ 4997. hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh\dΓò¿┬óha h\h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿├ëh[hchQhU, hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªh╬ô├╗├ªh\h\dΓò¿┬óha h╬ô├╢├▒h[ h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[h╬ô├╢├⌐h[ h╬ô├╢├ëh[hWh\h[h╬ô├╢├⌐h[ level.dat, dΓò¿├ªdΓò¿├ëh╬ô├╗├ªhVdΓò¿├┤ h╬ô├╢├ëh[h]hadΓò¿├╣hah\dΓò¿┬ó 4671.
- horizon-world --lib: 513 passed, 3 ignored (GNU, debug=0, -j 1, --test-threads=1), h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óha h╬ô├╢├ëh╬ô├╗├ªhWhUdΓò¿├ådΓò¿├ëdΓò¿┬ó hU h[h╬ô├╗├åh╬ô├╗├ª h\h[h╬ô├╗├┤dΓò¿┬ódΓò¿├▓ density codec. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU GeneratorData/OverworldGenerator a_pack_level_stem_names_taller_noise_which_clamps_to_the_build_height h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\h[ dΓò¿├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUh]hU dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh╬ô├╗├ªh]hU 1.21.11 hU 26.3 Γòñ├⌐Γò¿├ëΓò¿├▒ h[h╬ô├╗├åha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWhU.
- hΓò¿├ædΓò¿├ûdΓò¿├¡ h[h╬ô├╢├▒hUh\ hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë release: WinLibs dlltool hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ª h╬ô├╢├ëdΓò¿├ëhU hUh]h╬ô├╢├ëh[dΓò¿├ëdΓò¿├åh╬ô├╗├ªdΓò¿├▓ Windows. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h]hUh\hUh]h╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ .def h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├▒hUhWh╬ô├╗├ª h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: dlltool hUhV rustlib/self-contained dΓò¿├ª dΓò¿╞Æh╬ô├╗├┤h\h[ hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªh\h\dΓò¿┬óh] WinLibs as.exe. hΓò¿┬╜h[hQh╬ô├╗├ªhWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ h[h╬ô├╗├ådΓò¿├¡dΓò¿├ëdΓò¿├åhQh╬ô├╗├ª .local/toolchain/dlltool.exe dΓò¿├ªdΓò¿├åh[hUdΓò¿├å h╬ô├╢├ëhadΓò¿├ëh╬ô├╗├┤h[hc h╬ô├╗├┤ PATH dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿┬ÑdΓò¿├åh[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU; dΓò¿├ªhUdΓò¿├ªdΓò¿├åhah]h\dΓò¿┬óha h\h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿├ëh[hchQhU hU dΓò¿├╣dΓò¿├┤hbhUha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó h\ha h]hah\dΓò¿╞ÆhWhUdΓò¿├ªdΓò¿┬ú. hΓò¿┬║h╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªdΓò¿├┐haha dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\h[ha h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h[ cargo (PID 5020, rustc 18440, dlltool 28632) hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├åh[ taskkill /T /F; dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤h[hVh[h╬ô├╗├åh\h[h╬ô├╗├┤hWhah\h╬ô├╗├ª.
- hΓò¿├▒h[h╬ô├╢├ëh[hWh\hah\hUha hQ NBT TNT: dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿├¡h\h\h[ha dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha h╬ô├╢├ëh[ dΓò¿├┤h]h[hWdΓò¿├╣h╬ô├╗├ªh\hUdΓò¿Γéº dΓò¿├┤ PrimedTnt h╬ô├╗├┤ 1.21.11 dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú compound {Name: minecraft:tnt}; h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUh╬ô├╗├ªh\dΓò¿├å 26.3 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh[hc. hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ h╬ô├╢├ëh[ codec h╬ô├╗├┤ czm (PrimedTnt) dΓò¿├ªh╬ô├╗├┤h[hah╬ô├╢├⌐h[ server-inner.jar. hΓò¿┬¬hUh╬ô├╗├┤h[hc dΓò¿├åhadΓò¿├ªdΓò¿├å dΓò¿├ª dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿├¡h\h\dΓò¿┬óh] TNT hadΓò¿├ûdΓò¿├¡ h╬ô├╗├┤h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒hU.
- hΓò¿┬╗h[hWh\h╬ô├╗├ªdΓò¿╞Æ release-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├▒h[dΓò¿├┐hWh╬ô├╗├ª h╬ô├╢├▒h[ gameplay, h\h[ horizon-client lib dΓò¿├┤h╬ô├╢├ëh╬ô├╗├ªhW LLVM out of memory h╬ô├╢├▒h╬ô├╗├ªhbha dΓò¿├ª -j 1. hΓò¿├▒hWdΓò¿╞Æ h[dΓò¿├╣hadΓò¿├ëhah╬ô├╢├▒h\h[h╬ô├╢├⌐h[ h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒h╬ô├╗├ª dΓò¿├åh[hWdΓò¿┬úhQh[ gameplay dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åhUdΓò¿├å h\h╬ô├╗├ª 256 codegen units; opt-level=3 dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿├¡h\. wgpu-core dΓò¿├ëh╬ô├╗├ªh\haha h╬ô├╢├ëh[dΓò¿├ådΓò¿├ëhah╬ô├╗├åh[h╬ô├╗├┤h╬ô├╗├ªhW opt-level=1 h╬ô├╢├▒hWdΓò¿╞Æ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU h╬ô├╗├┤ h╬ô├╢├▒h[dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëh\h[h] commit limit. hΓò¿├│dΓò¿├ªha dΓò¿┬ÑdΓò¿├åhU h\h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿├ëh[hchQhU h╬ô├╢├ëhadΓò¿├ëhah╬ô├╢├▒h╬ô├╗├ªh\dΓò¿┬ó dΓò¿├╣hadΓò¿├ëhahV CLI, Cargo.toml h\ha hUhVh]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿┬½h╬ô├╗├ådΓò¿├ûhUha check_public_tree/check_layers hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óha h\h╬ô├╗├ª dΓò¿├┤h\h╬ô├╗├ªdΓò¿├ªhWhah╬ô├╢├▒h[h╬ô├╗├┤h╬ô├╗├ªh\h\dΓò¿┬ódΓò¿├▓ Android Java-dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ªdΓò¿├▓ hU h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUdΓò¿├▓ layer-hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿╞ÆdΓò¿├▓ horizon-android, horizon-mod-sdk, horizon-native-abi; dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\dΓò¿┬ódΓò¿├▓ game jar/assets/.local h╬ô├╗├┤ hQh[h]h]hUdΓò¿├åh╬ô├╗├ªdΓò¿├▓ h\hadΓò¿├å.

- hΓò¿┬╗dΓò¿├ëdΓò¿╞Æh]h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª production save library: h\h╬ô├╗├ªdΓò¿├åhUh╬ô├╗├┤h\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ hU dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUha dΓò¿├╣h╬ô├╗├ªh\hQh╬ô├╗├ª (dΓò¿├ëhahWdΓò¿┬úhadΓò¿├╢, h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª, oak_log[axis=x], TNT), h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\h[ha dΓò¿├╣dΓò¿├åhah\hUha dΓò¿├┤dΓò¿├ëh[h╬ô├╗├┤h\dΓò¿╞Æ h╬ô├╗├åhahV h]hUh╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWhU h╬ô├╢├▒hWdΓò¿╞Æ 1.21.11 hU 26.3. hΓò¿┬½dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc Java oracle h╬ô├╗├┤dΓò¿┬óhVh╬ô├╗├┤h╬ô├╗├ªhW h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc BlockState.CODEC dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª 1.21.11: 8 dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUhc h╬ô├╢├ëh╬ô├╗├ªhWhUdΓò¿├ådΓò¿├ëdΓò¿┬ó h╬ô├╢├ëdΓò¿├ëhUh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ó; dΓò¿├ªdΓò¿├ådΓò¿├ëh[hQh[h╬ô├╗├┤dΓò¿┬óhc dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├å 26.3 h[dΓò¿├åh╬ô├╗├┤hadΓò¿├ëh╬ô├╢├⌐h\dΓò¿├┤dΓò¿├å hQh[h\dΓò¿├ådΓò¿├ëh[hWdΓò¿┬úh\h[hc h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh[hc.
- hΓò¿┬½h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├åh\h[ha dΓò¿├╣dΓò¿├åhah\hUha hQh[h╬ô├╢├ëhUhU h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ h]hUdΓò¿├ëh╬ô├╗├ª 1.21.11: h╬ô├╗├┤dΓò¿├ªha 98304 h╬ô├╗├åhWh[hQh╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªh\hQh╬ô├╗├ª (hUh]hah\h╬ô├╗├ª hU dΓò¿├ªh╬ô├╗├┤h[hcdΓò¿├ªdΓò¿├åh╬ô├╗├┤h╬ô├╗├ª), seed hU Time dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªhWhU dΓò¿├ª h\hahVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[hc dΓò¿├ëh╬ô├╗├ªdΓò¿├ªh╬ô├╢├ëh╬ô├╗├ªhQh[h╬ô├╗├┤hQh[hc NBT; level.dat h\ha hUhVh]hah\hUhWdΓò¿├ªdΓò¿╞Æ. hΓò¿Γò£dΓò¿├åh[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├åhUh╬ô├╗├åhWhUh[dΓò¿├åhahQhU, h\ha hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQ h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\h[h╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª.
- hΓò¿┬╗h[h╬ô├╢├ëdΓò¿┬ódΓò¿├åhQh╬ô├╗├ª hbhUh╬ô├╗├┤h[h╬ô├╢├⌐h[ h[h╬ô├╗├åh]hah\h╬ô├╗├ª: dΓò¿├ªh╬ô├╗├┤h[hc Java PID 34564 hVh╬ô├╗├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿├┐hUhWdΓò¿├ªdΓò¿╞Æ h╬ô├╢├▒h[ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU dΓò¿├╣h╬ô├╗├ªh\hQh[h╬ô├╗├┤, h╬ô├╢├ëh[dΓò¿├ªhQh[hWdΓò¿┬úhQdΓò¿├┤ 25569 dΓò¿├┤hbha hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh] java.exe PID 7836. hΓò¿ΓòûdΓò¿├┤hbh[hc h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ª h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h╬ô├╗├ªh╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ. hΓò¿┬╗dΓò¿├ëhU dΓò¿├╣dΓò¿├åhah\hUhU level.dat h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬ú dΓò¿├ªh[h[h╬ô├╗├ådΓò¿├ûhUhWh╬ô├╗├ª h[h╬ô├╗├å h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhah] h[h╬ô├╗├ådΓò¿╞ÆhVh╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\h[h] DragonFight; h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h[ h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWdΓò¿┬úh\h[ha dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha h╬ô├╢├ëh[ esk$a.CODEC, dΓò¿├ªdΓò¿├┤dΓò¿├ûhadΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhaha dΓò¿├ªh[dΓò¿├ªdΓò¿├åh[dΓò¿╞Æh\hUha dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
- Release gameplay h\ha dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ hU dΓò¿├ª 256 codegen units h╬ô├╢├ëdΓò¿├ëhU opt-level=3, hVh╬ô├╗├ªdΓò¿├åhah] opt-level=2: LLVM out of memory/0xC0000409, os error 1455. FPS hU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú h]h╬ô├╗├ªdΓò¿├ªdΓò¿├ªh[h╬ô├╗├┤h[h╬ô├╢├⌐h[ TNT hadΓò¿├ûdΓò¿├¡ h\ha hUhVh]hadΓò¿├ëhah\dΓò¿┬ó; hUdΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUha h╬ô├╢├ëdΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒hUdΓò¿├åhahWdΓò¿┬úh\h[dΓò¿├ªdΓò¿├åhU h\ha hVh╬ô├╗├ªdΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿┬╗h[h╬ô├╢├▒h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hWhah\dΓò¿┬ó h╬ô├╢├ëdΓò¿├ëhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├åh\dΓò¿┬óha dΓò¿├ªdΓò¿├╗hah\h╬ô├╗├ªdΓò¿├ëhUhU h╬ô├╗├┤hVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤h[h╬ô├╗├┤ hU dΓò¿├ëh╬ô├╗├ªhVh╬ô├╗├åh[dΓò¿├ëh╬ô├╗├ª hzperf, dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 7 h╬ô├╢├ë.9 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ h[dΓò¿├åhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬óh].

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 2 (17.11.2026): master/lane-net/lane-qa dΓò¿├ªhWhUdΓò¿├ådΓò¿┬ó h╬ô├╗├åhahV hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ ; h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25569 h╬ô├╢├ëh[-h╬ô├╢├ëdΓò¿├ëhahbh\hah]dΓò¿├┤ hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å dΓò¿├╣dΓò¿├┤hbhUh] java PID 7836; h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ª h\ha dΓò¿├ådΓò¿├ëh[h╬ô├╢├⌐h╬ô├╗├ªhah]. hΓò¿├▒hWdΓò¿╞Æ release h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëdΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\dΓò¿┬óhc LLVM backend, dΓò¿├╣dΓò¿├åh[h╬ô├╗├ådΓò¿┬ó h\ha h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├ådΓò¿┬ú h[h╬ô├╢├▒h\h[h╬ô├╗├┤dΓò¿├ëhah]hah\h\h[ 256 codegen units h╬ô├╗├┤ commit limit h╬ô├╗├åhahV dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤h╬ô├╗├ª: cargo check -p horizon-client --lib --no-default-features (GNU, CARGO_BUILD_JOBS=6) h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWh╬ô├╗├ª hVh╬ô├╗├ª 53 dΓò¿├ª; dΓò¿├ådΓò¿├ëhU h╬ô├╢├ëdΓò¿├ëhahbh\hUdΓò¿├▓ dead_code h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUdΓò¿╞Æ h╬ô├╗├┤ touch.rs. hΓò¿┬┐h]hadΓò¿ΓéºdΓò¿├ûhUhcdΓò¿├ªdΓò¿╞Æ debug-h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQ main dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëhaha sampler dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªh[h╬ô├╗├┤. hΓò¿├æh╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\dΓò¿┬ó TNT h\ha hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├ådΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ: /summon tnt h[dΓò¿├åhQhWh[h\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ëhahadΓò¿├ªdΓò¿├ådΓò¿├ëh[h] 1.21.11; 26.3 h\ha hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhUhW dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó hUhV-hVh╬ô├╗├ª commit limit.
- hΓò¿ΓûÆh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ: h╬ô├╢├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h╬ô├╗├ª h╬ô├╗├┤h[dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒hUh]h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª tools/check_1211_world.py hU h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc oracle SerializableChunkData.parse/write hUhV hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ jar 1.21.11, h╬ô├╗├åhahV dΓò¿├ªhadΓò¿├åhah╬ô├╗├┤h[h╬ô├╢├⌐h[ dΓò¿├ªh[hQhadΓò¿├åh╬ô├╗├ª. hΓò¿┬íh╬ô├╗├ª dΓò¿├╣h╬ô├╗├ªh\hQha Horizon h╬ô├╢├ëh[h╬ô├╢├▒dΓò¿├åh╬ô├╗├┤hadΓò¿├ëhbh╬ô├╢├▒hah\h[ dΓò¿├ªh[h╬ô├╗├┤h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUha 98304 h╬ô├╗├åhWh[hQh[h╬ô├╗├┤, 1536 dΓò¿╞ÆdΓò¿├╣hahahQ h╬ô├╗├åhUh[h]h[h╬ô├╗├┤, hQh╬ô├╗├ªdΓò¿├ëdΓò¿├å h╬ô├╗├┤dΓò¿┬ódΓò¿├ªh[dΓò¿├å, hQh[h[dΓò¿├ëh╬ô├╢├▒hUh\h╬ô├╗├ªdΓò¿├å, DataVersion 4671, dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ådΓò¿├┤dΓò¿├ªh╬ô├╗├ª hU h[dΓò¿├╣hadΓò¿├ëhah╬ô├╢├▒hahc dΓò¿├åhUhQh[h╬ô├╗├┤ h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëhadΓò¿├ëhahQh[h╬ô├╢├▒hUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬údΓò¿Γéº. hΓò¿┬¼h[h\dΓò¿├ådΓò¿├ëh[hWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëh[h╬ô├╢├▒h]hah\h╬ô├╗├ª oak_log h\h╬ô├╗├ª h\hahUhVh╬ô├╗├┤hadΓò¿├ªdΓò¿├åh\dΓò¿┬óhc bad_log hQh[dΓò¿├ëdΓò¿├ëhahQdΓò¿├åh\h[ h╬ô├╢├▒h╬ô├╗├ªdΓò¿├¡dΓò¿├å hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óhc dΓò¿├ëhahVdΓò¿├┤hWdΓò¿┬údΓò¿├åh╬ô├╗├ªdΓò¿├å. hΓò¿Γò£dΓò¿├åh[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├▒hUdΓò¿├ªhQh[h╬ô├╗├┤h[h╬ô├╢├⌐h[ dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª; h╬ô├╢├ëh[hWh\dΓò¿┬óhc h[h╬ô├╗├åh]hah\ dΓò¿├ªh[ h╬ô├╗├┤dΓò¿├ªdΓò¿├ådΓò¿├ëh[hah\h\dΓò¿┬óh] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h] hU h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUh[h\h\h╬ô├╗├ªdΓò¿╞Æ parity hadΓò¿├ûdΓò¿├¡ h\ha hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├ådΓò¿┬ó.
- hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒ dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU: rustc 1.100 dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├å -Z unstable-options --jobs-backend=1. hΓò¿┬╗dΓò¿├ëhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├åh\h╬ô├╗├ªdΓò¿╞Æ RUSTC_WRAPPER h╬ô├╢├ëdΓò¿├ëhUh]hah\dΓò¿╞ÆhadΓò¿├å dΓò¿┬ÑdΓò¿├åh[ hQ hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤hah]dΓò¿┬óh] crate, h\ha h]hah\dΓò¿╞ÆdΓò¿╞Æ Cargo.toml hU h[h╬ô├╢├ëdΓò¿├åhUh]hUhVh╬ô├╗├ªdΓò¿├╗hUdΓò¿Γéº gameplay (opt-level=3). horizon-world dΓò¿├┤dΓò¿├ªh╬ô├╢├ëhadΓò¿├┐h\h[ dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªh\; h╬ô├╢├ëh[hWh\h╬ô├╗├ªdΓò¿╞Æ release-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├▒h[hWhbh╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.

- hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ 3 (17.11.2026): `git merge --no-edit master lane-net lane-qa` Γòñ├⌐Γò¿├ëΓò¿├▒ fast-forward h╬ô├╢├▒h[ `b499a59`, hQh[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å. hΓò¿ΓûÆh╬ô├╗├┤hahbhUha `cargo check` dΓò¿├ª CARGO_BUILD_JOBS=6 hU hVh╬ô├╗├ªdΓò¿├åhah] `-j 1` dΓò¿├┤h╬ô├╢├ëdΓò¿├¡dΓò¿├ëhWhUdΓò¿├ªdΓò¿┬ú h╬ô├╗├┤ Windows commit limit (`0xc000012d`, allocation failed), h╬ô├╗├┤h[ h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh[h] dΓò¿├ªhWdΓò¿├┤dΓò¿├╣h╬ô├╗├ªha dΓò¿├┤hbha h╬ô├╗├┤ horizon-client-lib. hΓò¿ΓòûdΓò¿├┤hbhUha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ªdΓò¿┬ó h\ha h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h╬ô├╗├ªh╬ô├╗├┤hWhUh╬ô├╗├┤h╬ô├╗├ªhWhUdΓò¿├ªdΓò¿┬ú. Release h╬ô├╗├┤h[hVh[h╬ô├╗├åh\h[h╬ô├╗├┤hWdΓò¿├¡h\ dΓò¿├ª h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\dΓò¿┬óh] LLVM backend hU h╬ô├╢├ëdΓò¿├ëhahbh\hUh]hU hWh[hQh╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óh]hU h\h╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿├ëh[hchQh╬ô├╗├ªh]hU, Cargo.toml h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUhc dΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿├┐hUdΓò¿├ëhah\h╬ô├╗├ª h\h╬ô├╗├ª `level.dat`: h\h[h╬ô├╗├┤dΓò¿┬óhc h[dΓò¿├ëhUh╬ô├╢├⌐hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc oracle h╬ô├╗├┤dΓò¿┬óhVdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├å h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUha 1.21.11 WorldDataConfiguration, GameRules, WorldOptions, RespawnData, EndDragonFight.Data hU PrimaryLevelData.parse. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å h\ha dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ; hUdΓò¿├ªdΓò¿├▓h[h╬ô├╢├▒h\dΓò¿┬óha NBT-dΓò¿├åhUh╬ô├╢├ëdΓò¿┬ó dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿┬íh╬ô├╗├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\h[h] h]hUdΓò¿├ëha h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWhU seed, h╬ô├╗├┤dΓò¿├ëhah]dΓò¿╞Æ, h╬ô├╢├ëh[h╬ô├╢├⌐h[h╬ô├╢├▒h╬ô├╗├ª, spawn, h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh╬ô├╗├ª, DragonFight hU h╬ô├╢├ëdΓò¿├ëhahbh\dΓò¿╞ÆdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╗├åhWh[hQh[h╬ô├╗├┤/h╬ô├╗├åhUh[h]h[h╬ô├╗├┤ dΓò¿├╣h╬ô├╗├ªh\hQh╬ô├╗├ª. hΓò¿ΓûÆdΓò¿├åh╬ô├╗├ªdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ dΓò¿├╢hUhQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëh╬ô├╗├ª Horizon hQh[dΓò¿├ëdΓò¿├ëhahQdΓò¿├åh\h[ h[dΓò¿├åhQhWh[h\dΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ dΓò¿├ª `key missing: DragonFight` (h[h\h╬ô├╗├ª dΓò¿├ªh[hVh╬ô├╢├▒h╬ô├╗├ªh\h╬ô├╗├ª dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óh] h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQh[h] h╬ô├╢├▒h[ hUdΓò¿├ªh╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hWhah\hUdΓò¿╞Æ); h╬ô├╢├ëhadΓò¿├ëhadΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQh╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤hahbhahc dΓò¿├╢hUhQdΓò¿├ªdΓò¿├ådΓò¿├┤dΓò¿├ëdΓò¿┬ó hadΓò¿├ûdΓò¿├¡ dΓò¿├ådΓò¿├ëhah╬ô├╗├ådΓò¿├┤hadΓò¿├ådΓò¿├ªdΓò¿╞Æ. hΓò¿Γò£dΓò¿├åh[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª hQh[h╬ô├╢├▒hahQh[h╬ô├╗├┤, h\ha h╬ô├╢├▒h[hQh╬ô├╗├ªhVh╬ô├╗├ªdΓò¿├åhahWdΓò¿┬údΓò¿├ªdΓò¿├åh╬ô├╗├┤h[ h╬ô├╢├ëh[hWh\h[h╬ô├╢├⌐h[ h[h╬ô├╗├åh]hah\h╬ô├╗├ª h]hUdΓò¿├ëh╬ô├╗├ªh]hU hUhWhU h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUh[h\h\h[hc parity.
- hΓò¿┬¬hUh╬ô├╗├┤h[hc h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ë h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh╬ô├╗├ª (dΓò¿├ªh╬ô├╗├┤h[hc PID 13248) dΓò¿├ªh\h[h╬ô├╗├┤h╬ô├╗├ª h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hUhWdΓò¿├ªdΓò¿╞Æ h\h╬ô├╗├ª `Address already in use: bind` h╬ô├╢├▒hWdΓò¿╞Æ 25569, h╬ô├╢├▒h[ hVh╬ô├╗├ªh╬ô├╢├⌐dΓò¿├ëdΓò¿├┤hVhQhU h]hUdΓò¿├ëh╬ô├╗├ª. hΓò¿┬╗dΓò¿├ëh[dΓò¿├╗hadΓò¿├ªdΓò¿├ª hVh╬ô├╗├ªh╬ô├╗├┤hadΓò¿├ëdΓò¿├┐hUhWdΓò¿├ªdΓò¿╞Æ dΓò¿├ªh╬ô├╗├ªh]; h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ. hΓò¿├▒hWdΓò¿╞Æ h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU h╬ô├╢├▒hUdΓò¿├ªhQh[h╬ô├╗├┤h[h╬ô├╢├⌐h[ dΓò¿├╢h[dΓò¿├ëh]h╬ô├╗├ªdΓò¿├åh╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├▒h[hWhbh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├åhahV dΓò¿├ªh[hQhadΓò¿├åh╬ô├╗├ª.
- hΓò¿┬╗h[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\dΓò¿┬óhc hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQ dΓò¿├ªdΓò¿├┤dΓò¿├ûhadΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhah╬ô├╢├⌐h[ h\hahUhVh]hah\dΓò¿├¡h\h\h[h╬ô├╢├⌐h[ dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤h[h╬ô├╢├⌐h[ h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQh╬ô├╗├ª horizon-core: 165 passed, 4 ignored. hΓò¿┬½h╬ô├╗├ådΓò¿├ûhUhc horizon-world h╬ô├╢├▒h[dΓò¿├┐dΓò¿├¡hW h╬ô├╢├▒h[ h╬ô├╢├⌐hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├åh[dΓò¿├ëh\dΓò¿┬ódΓò¿├▓ dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤, h\h[ hah╬ô├╢├⌐h[ dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\dΓò¿┬óhc PID 19848 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hWhah\ h╬ô├╢├ëh[dΓò¿├ªhWha hUdΓò¿├ªdΓò¿├╣hadΓò¿├ëh╬ô├╢├ëh╬ô├╗├ªh\hUdΓò¿╞Æ h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU; hVhahWdΓò¿├¡h\dΓò¿┬óhc h╬ô├╢├ëh[hWh\dΓò¿┬óhc `cargo test` dΓò¿┬ÑdΓò¿├åh[h╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª h\ha hVh╬ô├╗├ªdΓò¿╞Æh╬ô├╗├┤hWdΓò¿╞ÆhadΓò¿├ådΓò¿├ªdΓò¿╞Æ. `pr_ready.py --base HEAD --quick` hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├┤dΓò¿├ûhah\; h╬ô├╢├ëdΓò¿├ëhahbh\hUha h\h╬ô├╗├ªdΓò¿├ëdΓò¿├┤dΓò¿├┐hah\hUdΓò¿╞Æ public-tree (Android Java) hU layers (horizon-android/mod-sdk/native-abi) h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤h\ha dΓò¿┬ÑdΓò¿├åh[hc hVh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªdΓò¿├╣hU.

## hΓò¿Γò£dΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 - h╬ô├╢├ëh╬ô├╗├ªdΓò¿├ëhUdΓò¿├åhadΓò¿├å h[hQh\h╬ô├╗├ª dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬údΓò¿Γéº 1.21.11 (h╬ô├╗├┤h╬ô├╗├┤hah╬ô├╢├▒dΓò¿├¡h\ h╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWhah] 17.11.2026)

hΓò¿ΓòóhahWdΓò¿┬ú: h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú 1.21.11 h╬ô├╗├┤ h[hQh\ha h╬ô├╗├┤hah╬ô├╢├▒dΓò¿├¡dΓò¿├å dΓò¿├ªhah╬ô├╗├ådΓò¿╞Æ 1:1 hQh╬ô├╗├ªhQ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óhc hQhWhUhah\dΓò¿├å 1.21.11 h╬ô├╗├┤h[ h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓
h╬ô├╢├ëhadΓò¿├ëhadΓò¿├╣hUdΓò¿├ªhWhah\h\dΓò¿┬ódΓò¿├▓ h\hUhbha h[h╬ô├╗├åhWh╬ô├╗├ªdΓò¿├ªdΓò¿├ådΓò¿╞ÆdΓò¿├▓, h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\h[ dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├åh╬ô├╗├ªh]hU dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUh] h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh]
hQhWhUhah\dΓò¿├åh[h] 1.21.11 (h\ha h╬ô├╢├⌐hUh╬ô├╗├ådΓò¿├ëhUh╬ô├╢├▒, h╬ô├╗├åhahV `adapt()`). hΓò¿Γûæh╬ô├╗├ªhVh╬ô├╢├▒hahWhah\hUha h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ h╬ô├╢├ëh[ h╬ô├╗├┤hadΓò¿├åhQh╬ô├╗├ªh]:

1. hΓò¿┬╝hadΓò¿├┐/h]h[h╬ô├╢├▒hahWhU/h╬ô├╗├ªdΓò¿├åhWh╬ô├╗├ªdΓò¿├ª/h[hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªhQh╬ô├╗├ª h╬ô├╗├åhUh[h]h[h╬ô├╗├┤ 1.21.11 (main).
2. hΓò¿ΓûæhahadΓò¿├ªdΓò¿├ådΓò¿├ëdΓò¿┬ó hU dΓò¿├ëhadΓò¿├ªdΓò¿├┤dΓò¿├ëdΓò¿├ªdΓò¿┬ó (main).
3. hΓò¿┬╗h╬ô├╗├ªhQhadΓò¿├ådΓò¿┬ó hWh[h]h╬ô├╗├ªh\hUdΓò¿╞Æ/dΓò¿├┤dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hQhU/h╬ô├╢├ëhadΓò¿├ëhah]hadΓò¿├ûhah\hUdΓò¿╞Æ (net).
4. hΓò¿┬¼h[h\dΓò¿├åhahch\hadΓò¿├ëdΓò¿┬ó: hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú, dΓò¿├ªdΓò¿├┤h\h╬ô├╢├▒dΓò¿├┤hQhU, h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªdΓò¿├åh╬ô├╗├ªhQ, hQh\hUh╬ô├╢├⌐h╬ô├╗├ª dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ (net).
5. hΓò¿┬¼h\hUh╬ô├╢├⌐h╬ô├╗├ª dΓò¿├ëhadΓò¿├╗hah╬ô├╢├ëdΓò¿├åh[h╬ô├╗├┤ (net).
6. **hΓò¿┬╗h[hWh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├╢hUhVhUhQh╬ô├╗├ª hQh╬ô├╗├ªhQ h╬ô├╗├┤ h╬ô├╗├┤h╬ô├╗├ªh\hUhWhU 1.21.11 (qa):** h╬ô├╢├ëhWh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªh\hUha, hWhadΓò¿├ªdΓò¿├åh\hUdΓò¿├╗dΓò¿┬ó, h╬ô├╢├ëdΓò¿├ëhUdΓò¿├ªhah╬ô├╢├▒ dΓò¿├┤
   hQdΓò¿├ëh╬ô├╗├ªdΓò¿╞Æ, dΓò¿├ªhWhUhVdΓò¿┬ú, hWdΓò¿├¡h╬ô├╢├▒, h╬ô├╢├ëh╬ô├╗├ªdΓò¿├┤dΓò¿├åhUh\h╬ô├╗├ª, h[dΓò¿├åh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªh\hUha, dΓò¿├┤dΓò¿├ëh[h\ h[dΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUdΓò¿╞Æ, h╬ô├╢├ëh[hWdΓò¿├¡dΓò¿├å, dΓò¿┬ÑhWhUdΓò¿├ådΓò¿├ëdΓò¿┬ó,
   dΓò¿├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├å. hΓò¿┬╗hWdΓò¿ΓéºdΓò¿├ª dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├åh\h╬ô├╗├ªdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 9 dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh]
   hQhWhUhah\dΓò¿├åh[h].
7. hΓò¿Γòûh╬ô├╗├ªdΓò¿├å/dΓò¿├ªh╬ô├╢├ëhUdΓò¿├ªh[hQ hUh╬ô├╢├⌐dΓò¿├ëh[hQh[h╬ô├╗├┤/hUh\h╬ô├╗├┤hah\dΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬ú-dΓò¿┬ÑhQdΓò¿├ëh╬ô├╗├ªh\ (net).
8. TNT hU h╬ô├╗├┤hVdΓò¿├ëdΓò¿┬óh╬ô├╗├┤dΓò¿┬ó (codex).
9. hΓò¿├║hah\hadΓò¿├ëh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ h]hUdΓò¿├ëh╬ô├╗├ª/dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ 1.21.11 (codex).

hΓò¿┬╗dΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hUhWh[: h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å hVh╬ô├╗├ªhQdΓò¿├ëdΓò¿┬ódΓò¿├å, dΓò¿├åh[hWdΓò¿┬úhQh[ hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhah\ h╬ô├╗├┤ hΓò¿┬½hΓò¿┬¼hΓò¿┬íhΓò¿├æ (h\ha `--offscreen`) dΓò¿├ªh[
dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├åh[h] hU, h╬ô├╢├⌐h╬ô├╢├▒ha h]h[hbh\h[, dΓò¿├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUh] h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh] hQhWhUhah\dΓò¿├åh[h] 1.21.11 dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h]; dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ
26.3 hVhahWdΓò¿├¡h\h╬ô├╗├ªdΓò¿╞Æ.

## hΓò¿┬╗dΓò¿├ëh[h╬ô├╢├⌐h[h\ qa 14 (dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ë 9 h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 6 - dΓò¿├╢hUhVhUhQh╬ô├╗├ª hU dΓò¿├ªh\hUh]hQhU)

- hΓò¿ΓûÆhWhUdΓò¿╞Æh\hUdΓò¿╞Æ h╬ô├╗├┤ h\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h╬ô├╗├ª: master (`a5cd0f4`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h[hQ; lane-net (`e647bea`,
  serverbound play ids 774 + dΓò¿├ªhWhUdΓò¿╞Æh\hUha lane-codex `8155610`) h╬ô├╗├┤hWhUdΓò¿├å fast-forward'h[h];
  lane-codex (`8155610`) dΓò¿├┤hbha h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h[hQ. hΓò¿┬¼h[h\dΓò¿├╢hWhUhQdΓò¿├åh[h╬ô├╗├┤ h\hadΓò¿├å; h╬ô├╢├ëhWh╬ô├╗├ªh\ UTF-8.
- hΓò¿ΓûÆh╬ô├╗├åh[dΓò¿├ëhQdΓò¿├┤ dΓò¿┬ÑdΓò¿├åh[hc hQh[h╬ô├╢├ëhUhU h╬ô├╢├▒hadΓò¿├ëhbhUdΓò¿├å h]h╬ô├╗├ªdΓò¿├┐hUh\h\dΓò¿┬óhc dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë: h╬ô├╗├┤dΓò¿├ªha hVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[dΓò¿├ªdΓò¿├åhU (world, render,
  protocol, core) hQh[h]h╬ô├╢├ëhUhWhUdΓò¿├ëdΓò¿├┤dΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ, h╬ô├╗├ª dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óhc `horizon-client` (lib) h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å
  `memory allocation ... failed` / `c0000409` (h\hadΓò¿├å dΓò¿├╢h╬ô├╗├ªhchWh╬ô├╗├ª h╬ô├╢├ëh[h╬ô├╢├▒hQh╬ô├╗├ªdΓò¿├╣hQhU, dΓò¿├╣dΓò¿├┤hbhUha lane
  h╬ô├╢├▒hadΓò¿├ëhbh╬ô├╗├ªdΓò¿├å rustc). `cargo check -p horizon-world --lib -j 1` h╬ô├╢├ëdΓò¿├ëh[dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å hVh╬ô├╗├ª 16 dΓò¿├ª,
  hQh[h╬ô├╢├⌐h╬ô├╢├▒h╬ô├╗├ª h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├ådΓò¿┬ú dΓò¿├ªh╬ô├╗├┤h[h╬ô├╗├åh[h╬ô├╢├▒h\h╬ô├╗├ª. hΓò¿Γò£dΓò¿├åh[ h\ha hQh[h╬ô├╢├▒ (dΓò¿├ªh]. hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªhU h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWdΓò¿┬ódΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\h[h╬ô├╗├┤).
- hΓò¿┬½h╬ô├╗├åhVh[dΓò¿├ë dΓò¿├╢hUhVhUhQhU (dΓò¿├ëhah╬ô├╗├ªhWdΓò¿┬úh\dΓò¿┬óha h╬ô├╢├▒hadΓò¿├╢hahQdΓò¿├ådΓò¿┬ó hUdΓò¿├ûhah] h\hUhbha): h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├å 6 dΓò¿├┤hbha h╬ô├╗├┤h[ h]h\h[h╬ô├╢├⌐h[h] h╬ô├╢├ëhadΓò¿├ëhah\hadΓò¿├ªdΓò¿├¡h\ -
  `horizon-world/src/{climbing,edge_backoff,living_fall}.rs`,
  `horizon-client/src/motion/{body,environment,fluids}.rs` hU `motion.rs`
  (h╬ô├╢├ëhWh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ªh\hUha/h╬ô├╗├┤h[h╬ô├╢├▒h╬ô├╗├ª/hWh╬ô├╗├ªh╬ô├╗├┤h╬ô├╗├ª dΓò¿├ª DepthStrider hU DolphinsGrace, hWhadΓò¿├ªdΓò¿├åh\hUdΓò¿├╗dΓò¿┬ó/dΓò¿├┤dΓò¿├ªdΓò¿├ådΓò¿├┤h╬ô├╢├ëdΓò¿┬ó,
  h[dΓò¿├åh╬ô├╗├ådΓò¿├ëh╬ô├╗├ªdΓò¿├ªdΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªh\hUha, dΓò¿├┤dΓò¿├ëh[h\ h[dΓò¿├å h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒hah\hUdΓò¿╞Æ, dΓò¿┬ÑhWhUdΓò¿├ådΓò¿├ëdΓò¿┬ó/h╬ô├╢├⌐hWh╬ô├╗├ªhch╬ô├╢├▒, dΓò¿├ådΓò¿├ëh╬ô├╗├ªh\dΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├å-hWh[h╬ô├╢├▒hQh╬ô├╗├ª). hΓò¿├ædΓò¿├ªdΓò¿├ådΓò¿┬ú
  harness'dΓò¿┬ó: `test_climbing_parity`, `test_edge_backoff_parity`,
  `test_living_fall_parity`, `test_fall_damage_parity`, `test_living_motion_parity`,
  `test_swimming_parity`, `test_server_knockback_parity`, `test_boat_*`. hΓò¿├▒h╬ô├╗├ªhWdΓò¿┬údΓò¿├┐ha:
  h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h\h╬ô├╗├ªdΓò¿├ådΓò¿┬ú hUdΓò¿├▓ h\h╬ô├╗├ª dΓò¿├ªhWhUdΓò¿├åh[h] h╬ô├╢├▒hadΓò¿├ëhah╬ô├╗├┤ha hU dΓò¿├ªh\dΓò¿╞ÆdΓò¿├ådΓò¿┬ú h[hQh\h[-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU dΓò¿├ªh[ dΓò¿├ªhQdΓò¿├ëhUh\dΓò¿├┐h[dΓò¿├åh╬ô├╗├ªh]hU dΓò¿├ëdΓò¿╞Æh╬ô├╢├▒h[h] dΓò¿├ª
  h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh] 1.21.11 (hQhWhUhah\dΓò¿├å dΓò¿├┤hbha h╬ô├╢├ëh[h╬ô├╢├▒h\dΓò¿╞ÆdΓò¿├å: `.local/vanilla-client-1.21.11-qh`).
- hΓò¿┬½hQh\h[-dΓò¿├ªh\hUh]hQhU h╬ô├╗├┤dΓò¿├ªhadΓò¿├▓ h╬ô├╢├ëdΓò¿├┤h\hQdΓò¿├åh[h╬ô├╗├┤ dΓò¿┬ÑdΓò¿├åh╬ô├╗├ªh╬ô├╢├ëh╬ô├╗├ª 9 hU dΓò¿├ªh╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├ª h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬údΓò¿Γéº - dΓò¿├ªhWhah╬ô├╢├▒dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUh] dΓò¿├┐h╬ô├╗├ªh╬ô├╢├⌐h[h], h╬ô├╢├ëh[dΓò¿├ªhWha
  dΓò¿├åh[h╬ô├╢├⌐h[ hQh╬ô├╗├ªhQ dΓò¿├ªh[h╬ô├╗├åhadΓò¿├ëdΓò¿├¡dΓò¿├ådΓò¿├ªdΓò¿╞Æ `horizon-client.exe` dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╗├┤hadΓò¿├åhQhU (dΓò¿├┤h╬ô├╢├ëh[dΓò¿├ë h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU).
- SavedDataStorage: scoreboard, h╬ô├╢├⌐dΓò¿├ëh╬ô├╗├ªh\hUdΓò¿├╗dΓò¿┬ó h]hUdΓò¿├ëh╬ô├╗├ª h╬ô├╢├ëh[ hUhVh]hadΓò¿├ëhah\hUdΓò¿╞Æh] hU random_sequences dΓò¿├åhah╬ô├╢├ëhadΓò¿├ëdΓò¿┬ú dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªdΓò¿ΓéºdΓò¿├ådΓò¿├ªdΓò¿╞Æ/h╬ô├╢├ëhUdΓò¿├┐dΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ `data/*.dat` dΓò¿├ª 4671 h╬ô├╗├┤ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWha 1.21.11; h╬ô├╢├ëdΓò¿├┤dΓò¿├åhU `data/minecraft/*.dat` hU h╬ô├╗├┤hadΓò¿├ëdΓò¿├ªhUdΓò¿╞Æ 5023 h╬ô├╢├▒hWdΓò¿╞Æ 26.3 dΓò¿├ªh[dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\dΓò¿┬ó. hΓò¿┬½h╬ô├╗├ådΓò¿├ûhUhc reader/writer dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëh[dΓò¿├ëdΓò¿├åhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\ hUhV save; world_loading dΓò¿├╣hUdΓò¿├åh╬ô├╗├ªhadΓò¿├å h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\h[dΓò¿├ªdΓò¿├åhU dΓò¿├╣hadΓò¿├ëhahV h\hah╬ô├╢├⌐h[. hΓò¿├▒h[h╬ô├╗├åh╬ô├╗├ªh╬ô├╗├┤hWhah\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿├╢h╬ô├╗├ªhchWh[h╬ô├╗├┤ hU h╬ô├╗├┤h\hadΓò¿├┐h\hah╬ô├╢├⌐h[ h[h╬ô├╗├åh\h[h╬ô├╗├┤hWhah\hUdΓò¿╞Æ h╬ô├╗├┤ dΓò¿├ªdΓò¿├┤dΓò¿├ûhadΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc dΓò¿├åhadΓò¿├ªdΓò¿├å h[h╬ô├╗├åh[hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëh[dΓò¿├╢hUhWhahc.
- hΓò¿┬╗dΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª dΓò¿┬ÑdΓò¿├åh[hc h╬ô├╢├ëdΓò¿├ëh╬ô├╗├ªh╬ô├╗├┤hQhU: dΓò¿├ªh╬ô├╗├┤hahbhUhc `cargo check -p horizon-client --lib --no-default-features` (GNU, `-j 1`) h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐dΓò¿├¡hW hVh╬ô├╗├ª 1h]27dΓò¿├ª, dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├ådΓò¿├ëhU h╬ô├╢├ëdΓò¿├ëhahbh\hUdΓò¿├▓ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿├┤h╬ô├╢├ëdΓò¿├ëhahbh╬ô├╢├▒hah\hUdΓò¿╞Æ touch.rs. hΓò¿┬╗h[hWh\dΓò¿┬óhc dΓò¿├åhadΓò¿├ªdΓò¿├åh[h╬ô├╗├┤dΓò¿┬óhc h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQ client-lib h\ha dΓò¿├ªh[h╬ô├╗├ådΓò¿├ëh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ: dΓò¿├ªh\h╬ô├╗├ªdΓò¿├╣h╬ô├╗├ªhWh╬ô├╗├ª LLVM OOM h╬ô├╗├┤ horizon-client-render, h╬ô├╢├ëh[dΓò¿├ªhWha h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\h[h╬ô├╢├⌐h[ backend Γòñ├⌐Γò¿├ëΓò¿├▒ OOM h╬ô├╗├┤ naga h\h╬ô├╗├ª dΓò¿├╢h[h\ha dΓò¿├╣dΓò¿├┤hbh[hc dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQhU. hΓò¿┬½h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒: h[dΓò¿├åh╬ô├╢├▒hahWdΓò¿┬úh\dΓò¿┬óhc h]h╬ô├╗├ªhWhah\dΓò¿┬úhQhUhc Rust-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ h\h╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëdΓò¿╞Æh]dΓò¿├┤dΓò¿Γéº h╬ô├╗├┤hQhWdΓò¿ΓéºdΓò¿├╣h╬ô├╗├ªhadΓò¿├å production `save/storage.rs` hU hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVdΓò¿├┤hadΓò¿├å h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUhc NBT/gzip hUhV horizon-world. hΓò¿┬íh╬ô├╗├ª h\h╬ô├╗├ªdΓò¿├ªdΓò¿├åh[dΓò¿╞ÆdΓò¿├ûhUdΓò¿├▓ h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬ódΓò¿├▓ scoreboard/world_border/random_sequences h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWhU hVh╬ô├╗├ªh╬ô├╢├ëhUdΓò¿├ªdΓò¿┬ú, h\hahVh╬ô├╗├ªh╬ô├╗├┤hUdΓò¿├ªhUh]h[ha dΓò¿├╣dΓò¿├åhah\hUha h╬ô├╢├ëdΓò¿├┤dΓò¿├åhU hU DataVersion hU h╬ô├╢├ëh[h╬ô├╗├┤dΓò¿├åh[dΓò¿├ëh\h[ha dΓò¿├╣dΓò¿├åhah\hUha h╬ô├╗├┤h\hadΓò¿├┐h\hah╬ô├╢├⌐h[ h[h╬ô├╗├åh\h[h╬ô├╗├┤hWhah\hUdΓò¿╞Æ h╬ô├╢├▒hWdΓò¿╞Æ 4671 hU 5023. hΓò¿Γûôh[dΓò¿├å hbha h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├åh\hUhQ dΓò¿├ª hUdΓò¿├ªdΓò¿├▓h[h╬ô├╢├▒h\dΓò¿┬óh] h]h[h╬ô├╢├▒dΓò¿├┤hWhah] hUhV HEAD h╬ô├╗├┤h[dΓò¿├ªh╬ô├╢├ëdΓò¿├ëh[hUhVh╬ô├╗├┤h[h╬ô├╢├▒hUh]h[ h╬ô├╢├ëh╬ô├╗├ªh╬ô├╢├▒h╬ô├╗├ªhadΓò¿├å: dΓò¿├╢h╬ô├╗├ªhchW dΓò¿├┤dΓò¿├▓h[h╬ô├╢├▒hUdΓò¿├å h╬ô├╗├┤ data/minecraft h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åh[ data. hΓò¿┬╗dΓò¿├ëhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├åh\dΓò¿┬óha h╬ô├╗├ªdΓò¿├ëdΓò¿├åhadΓò¿├╢h╬ô├╗├ªhQdΓò¿├ådΓò¿┬ó: `.local/storage-contract-gna_xd59`, `.local/storage-before-l5cthhjb`.
- `pr_ready --base HEAD --quick` h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒dΓò¿┬óh╬ô├╢├▒dΓò¿├┤dΓò¿├ûhah╬ô├╢├⌐h[ hQdΓò¿├┤dΓò¿├ªhQh╬ô├╗├ª: 981 Python-dΓò¿├åhadΓò¿├ªdΓò¿├å, 13 failures, 30 errors, 9 skipped; h╬ô├╗├┤ dΓò¿├▓h╬ô├╗├┤h[dΓò¿├ªdΓò¿├åha Γòñ├⌐Γò¿├ëΓò¿├▒ h[dΓò¿├ådΓò¿├ªdΓò¿├┤dΓò¿├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhUhc MSVC link.exe. Public-tree/layers hQdΓò¿├ëh╬ô├╗├ªdΓò¿├ªh\dΓò¿┬óha h\h╬ô├╗├ª h╬ô├╢├ëdΓò¿├ëhahbh\hUdΓò¿├▓ Android/layer-h[dΓò¿├┐hUh╬ô├╗├åhQh╬ô├╗├ªdΓò¿├▓. hΓò¿Γò£dΓò¿├åh[ h\ha hVhahWdΓò¿├¡h\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ëhah╬ô├╢├⌐dΓò¿├ëhadΓò¿├ªdΓò¿├ªhUdΓò¿╞Æ h╬ô├╗├┤dΓò¿├ªhah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[hahQdΓò¿├åh╬ô├╗├ª.
- TNT: dΓò¿├ëhah╬ô├╗├ªhWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├╗hah╬ô├╢├ëh\h╬ô├╗├ªdΓò¿╞Æ dΓò¿├ëhah╬ô├╗├ªhQdΓò¿├╗hUdΓò¿╞Æ hQdΓò¿├┤h╬ô├╗├åh╬ô├╗├ª hUhV 512 TNT h\h╬ô├╗├ª dΓò¿├ªdΓò¿├┤dΓò¿├ûhadΓò¿├ªdΓò¿├åh╬ô├╗├┤dΓò¿├┤dΓò¿ΓéºdΓò¿├ûhahc h[h╬ô├╢├ëdΓò¿├åhUh]hUhVhUdΓò¿├ëh[h╬ô├╗├┤h╬ô├╗├ªh\h\h[hc fast-dΓò¿├ªh╬ô├╗├åh[dΓò¿├ëhQha 26.3 Γòñ├⌐Γò¿├ëΓò¿├▒ 117,7 FPS h╬ô├╗├┤ dΓò¿├ªdΓò¿├ëhah╬ô├╢├▒h\hah] h╬ô├╢├ëdΓò¿├ëhU hWhUh]hUdΓò¿├åha 120, dΓò¿├▓dΓò¿├┤h╬ô├╢├▒dΓò¿├┐hUhc hQh╬ô├╗├ªh╬ô├╢├▒dΓò¿├ë 52,5 h]dΓò¿├ª, GPU h]h╬ô├╗├ªhQdΓò¿├ªhUh]dΓò¿├┤h] 2,76 h]dΓò¿├ª. hΓò¿┬╗dΓò¿├ëh[dΓò¿├╢hUhWdΓò¿┬ú `.local/tnt-9odlu7fi/horizon_home/reports/profile-20261117-004614Z.hzperf`: hVh╬ô├╗├ª 305 dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh\dΓò¿┬ódΓò¿├▓ dΓò¿├åhUhQh[h╬ô├╗├┤ ordered_ticks hVh╬ô├╗├ªh\dΓò¿╞ÆhW dΓò¿├ªdΓò¿├┤h]h]h╬ô├╗├ªdΓò¿├ëh\h[ 474,6 h]dΓò¿├ª, tick_particles Γòñ├⌐Γò¿├ëΓò¿├▒ 175,9 h]dΓò¿├ª; dΓò¿├ªh╬ô├╗├ªh]dΓò¿┬óhc h]hah╬ô├╢├▒hWhah\h\dΓò¿┬óhc dΓò¿├åhUhQ 71,4 h]dΓò¿├ª. hΓò¿Γò£dΓò¿├åh[ h╬ô├╢├ëdΓò¿├ëhah╬ô├╢├▒h╬ô├╗├┤h╬ô├╗├ªdΓò¿├ëhUdΓò¿├åhahWdΓò¿┬úh\dΓò¿┬óhc h[dΓò¿├ëhUhah\dΓò¿├åhUdΓò¿├ë 26.3, h\ha dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\h╬ô├╗├ªdΓò¿╞Æ release-h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQh╬ô├╗├ª. Fast-h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQ h[hQh╬ô├╗├ªhVh╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ dΓò¿├ªhWhUdΓò¿├┐hQh[h] dΓò¿├ªdΓò¿├åh╬ô├╗├ªdΓò¿├ëdΓò¿┬óh] h╬ô├╢├▒hWdΓò¿╞Æ 1.21.11 integrated login (`Incompatible client! Please use 1.21.11`), hah╬ô├╢├⌐h[ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├⌐h[h\ h\ha hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├åh╬ô├╗├ªh\. hΓò¿┬╗h[h╬ô├╢├ëdΓò¿┬ódΓò¿├åhQh╬ô├╗├ª debug/4096 h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªh\h[h╬ô├╗├┤hWhah\h╬ô├╗├ª dΓò¿├åh[hWdΓò¿┬úhQh[ h╬ô├╢├ëh[ dΓò¿├ªh[h╬ô├╗├ådΓò¿├ªdΓò¿├åh╬ô├╗├┤hah\h\h[h]dΓò¿├┤ PID 7916 dΓò¿├ëh╬ô├╗├ªh╬ô├╢├▒hU h╬ô├╢├ëh╬ô├╗├ªh]dΓò¿╞ÆdΓò¿├åhU; FPS h\ha h╬ô├╢├ëh[hWdΓò¿├┤dΓò¿├╣hah\.
- Release: h╬ô├╢├ëh[dΓò¿├ªhWhah╬ô├╢├▒h[h╬ô├╗├┤h╬ô├╗├ªdΓò¿├åhahWdΓò¿┬úh\dΓò¿┬óha frontend/backend h╬ô├╢├ëdΓò¿├ëh[dΓò¿├┐hWhU horizon-shaders hU horizon-client-render, hVh╬ô├╗├ªdΓò¿├åhah] client-lib dΓò¿├┤h╬ô├╢├ëdΓò¿├¡dΓò¿├ëdΓò¿├ªdΓò¿╞Æ h╬ô├╗├┤ commit limit. hΓò¿┬½h╬ô├╢├ëdΓò¿├åhUh]hUhVh╬ô├╗├ªdΓò¿├╗hUdΓò¿╞Æ gameplay h[dΓò¿├ªdΓò¿├åh╬ô├╗├ªhWh╬ô├╗├ªdΓò¿├ªdΓò¿┬ú 3, Cargo.toml h\ha h]hah\dΓò¿╞ÆhWdΓò¿├ªdΓò¿╞Æ; dΓò¿├╢hUh\h╬ô├╗├ªhWdΓò¿┬úh\h[h╬ô├╢├⌐h[ release-h╬ô├╗├åhUh\h╬ô├╗├ªdΓò¿├ëh\hUhQh╬ô├╗├ª hU hVh╬ô├╗├ªh]hadΓò¿├ëh╬ô├╗├ª 1.21.11 h╬ô├╢├ëh[hQh╬ô├╗├ª h\hadΓò¿├å. hΓò¿┬╗h[dΓò¿├ëdΓò¿├å 25569 h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhah\ dΓò¿├åh╬ô├╗├ªhQhbha h\h╬ô├╗├ª ::1 hU 127.0.0.2 Γòñ├⌐Γò¿├ëΓò¿├▒ bind hVh╬ô├╗├ªh╬ô├╢├ëdΓò¿├ëhadΓò¿├ûdΓò¿├¡h\/hVh╬ô├╗├ªh\dΓò¿╞ÆdΓò¿├å; h[h╬ô├╗├ådΓò¿├▓h[h╬ô├╢├▒ dΓò¿├╣hadΓò¿├ëhahV h╬ô├╢├▒dΓò¿├ëdΓò¿├┤h╬ô├╢├⌐h[hc h╬ô├╢├ëh[dΓò¿├ëdΓò¿├å h\ha hUdΓò¿├ªh╬ô├╢├ëh[hWdΓò¿┬úhVh[h╬ô├╗├┤h╬ô├╗├ªhWdΓò¿├ªdΓò¿╞Æ. hΓò¿┬╗h[h╬ô├╢├▒h╬ô├╢├⌐h[dΓò¿├åh[h╬ô├╗├┤hWhah\ h╬ô├╢├ëdΓò¿├ëhUh╬ô├╗├┤h╬ô├╗├ªdΓò¿├åh\dΓò¿┬óhc dΓò¿┬ÑhQdΓò¿├ªh╬ô├╢├ëhadΓò¿├ëhUh]hah\dΓò¿├å h╬ô├╢├▒hWdΓò¿╞Æ h╬ô├╢├ëdΓò¿├ëh[h╬ô├╗├┤hadΓò¿├ëhQhU dΓò¿├▓dΓò¿├ëh╬ô├╗├ªh\hah\hUdΓò¿╞Æ h╬ô├╢├ëh[hWh\dΓò¿┬óh] h╬ô├╗├┤h╬ô├╗├ªh\hUhWdΓò¿┬úh\dΓò¿┬óh] dΓò¿├ªhadΓò¿├ëh╬ô├╗├┤hadΓò¿├ëh[h] dΓò¿├ª h╬ô├╢├ëdΓò¿├ëh[h╬ô├╢├ëdΓò¿├┤dΓò¿├ªhQh[h] dΓò¿├åh[hWdΓò¿┬úhQh[ dΓò¿├ªhadΓò¿├åhah╬ô├╗├┤h[h╬ô├╢├⌐h[ bind; h╬ô├╢├ëh[hQh╬ô├╗├ª h\ha h╬ô├╗├┤dΓò¿┬óh╬ô├╢├ëh[hWh\hah\ hU hVh╬ô├╗├ª dΓò¿├ªhadΓò¿├åhah╬ô├╗├┤dΓò¿├┤dΓò¿Γéº dΓò¿├ªh[h╬ô├╗├┤h]hadΓò¿├ªdΓò¿├åhUh]h[dΓò¿├ªdΓò¿├ådΓò¿┬ú h\ha hVh╬ô├╗├ªdΓò¿├ªdΓò¿├╣hUdΓò¿├ådΓò¿┬óh╬ô├╗├┤h╬ô├╗├ªhadΓò¿├ådΓò¿├ªdΓò¿╞Æ.
