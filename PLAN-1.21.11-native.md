# Нативный клиент 1.21.11


## Этап 8 — одиночная игра и LAN на 1.21.11 (найдено пользователем 16.11.2026, НЕ ГОТОВО)

Проверка пользователя: локальный мир, созданный в Horizon с HORIZON_GAME_VERSION=1.21.11 и открытый для LAN, ванильный клиент 1.21.11 не пускает: «Клиент несовместим! Используйте 26.3». Причина в коде: встроенный сервер и LAN-хост берут PROTOCOL_VERSION/GAME_VERSION из пина 26.3 (horizon-core/src/version.rs VANILLA_VERSION="26.3", horizon-protocol lib.rs), lan/conn.rs отказывает всем, кроме 777; world_session.rs пишет «Starting integrated minecraft server version 26.3». То есть в профиле 1.21.11 нативен только клиент к внешнему серверу, а одиночный мир всё ещё движок 26.3.

Задачи:
1. Встроенный сервер и LAN в профиле 1.21.11 говорят протоколом 774, версия «1.21.11» в статусе/логах/level.dat (DataVersion 4671), регистры и данные 1.21.11.
2. Генерация мира 1.21.11 (не 26.3), формат сохранения 1.21.11; мир, созданный в Horizon 1.21.11, открывается ванильным 1.21.11 и наоборот.
3. Проверка в ОКНЕ: Horizon 1.21.11 открывает мир для LAN, ванильный клиент 1.21.11 заходит и играет; скриншоты обоих окон. 26.3 одиночная игра не ломается (регрессия).
Разделение: net — пункт 1 (LAN/протокол), main — пункт 2 (мир/сохранения), qa — пункт 3.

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
  в этом плане; плана в master и в моей копии был в UTF-16, поэтому git принял
  его за бинарное. Взял чистый план lane-qa (он теперь UTF-8+CRLF, как в её
  прогоне 10) и дописал свои заметки ниже; код слит без конфликтов.
- Сборка в этой копии по-прежнему упирается в стек потоков rustc: три агента
  собирают одновременно, страничного файла нет (~4,5–5 ГБ свободной).
  `cargo build -p horizon-client-lib --bin horizon-ctl -j 1` (DEBUG=0)
  падает на codegen `horizon-world` (`memory allocation ... failed`,
  `STATUS_STACK_BUFFER_OVERRUN`). Обход qa (прогон 11) — `RUST_MIN_STACK`:
  попробую на следующем прогоне. Полную сборку и окно-проверки повторю, когда
  другие lane освободят память.
- Проверено без полной сборки: `cargo check -p horizon-protocol --lib` — ok;
  `cargo test -p horizon-protocol --lib native::` — 13/13 (добавлен тест ниже).
- Закрыта дыра прошлых прогонов в кодеке 774: `advancements` переписывал
  NBT-текст и иконку дисплея через `Template::write`, из-за чего длина иконки
  (компоненты предмета) при перекодировании могла меняться и сдвигать хвост
  пакета. Теперь байты дисплея (два NBT и иконка) копируются как есть
  (`taken()`), переносится только позиция вкладки. Тест
  `advancement_tab_positions_move_out_of_the_display` проверяет сдвиг +8 байт
  (два float для записи без дисплея) и разбор результата пин-клиентом.
- Этап 7, пункт 5 (инвентарь E в creative): причина — у профиля 1.21.11
  `creative-tabs.json` = `[]`, а `creative-inventory.json` нет, поэтому
  `Creative::load` давал ноль вкладок и экран открывался пустым. Добавлен
  `Creative::add_missing_tabs`: если вкладок нет, строятся вкладка inventory,
  категория со всеми предметами из `items.json` профиля (без air) и вкладка
  поиска; тест `an_empty_creative_export_falls_back_to_the_item_registry`.
  Путь загрузки — `resource_loader.rs` `Creative::load(root)` с корнем профиля,
  так что 26.3 не затрагивается (там вкладки есть в `creative-inventory.json`).
- Этапы 7, пункты 6–7 (чат T, список игроков Tab) и этап 8 (пункт 1 —
  LAN/встроенный сервер на 774) упираются в окно-проверку, которая без сборки
  невозможна; в коде пути T/Tab — это 26.3-код без правок (`play_keys.rs`,
  `game/scoreboard.rs` `draw_tab_list`, `horizon-client-render/tab_list.rs`),
  данные идут из 774-потока, который декодируется (`decode_errors:0`). Вслепую
  не менял, чтобы не сломать 26.3; проверю в окне на следующем прогоне.
- Этап 8, пункт 1, что выяснено для следующего прогона (заметка, не код):
  LAN-хост берёт `PROTOCOL_VERSION`/`GAME_VERSION` из пина (`lan/mod.rs`
  `status_json`, `lan/conn.rs` accept-login), поэтому в профиле 1.21.11
  рекламирует 777/26.3 и отвергает 774 как `incompatible`. Просто рекламировать
  774 нельзя: серверная сторона (`hub`) говорит 777-кодеками, а путь «older
  client» (`older_clients_play=false`) намеренно закрыт — нужен нативный
  774-серверный слой (clientbound-кодирование 774 + serverbound-декодирование
  774 на данных 1.21.11), иначе окно получит ложную версию. Это отдельная
  работа на несколько дней (как в плане, этап 8).


## Прогресс main

- Прогон 12 (после слияний). Слияния: lane-qa (1d4d347) влит в master (e43a79c);
  lane-net уже был предком master. Конфликт только в этом плане: lane-qa пишет
  разделы main/net/qa в своей версии, а в master уже был большой раздел main.
  При сведении в master раздел main восстановлен из master (ниже), разделы
  net/qa - из lane-qa, файл один в UTF-8.
- В рабочем дереве уже были несохранённые правки (композита кровати) - добавлены
  отдельным коммитом.
- **Кровати подключены целиком.** 1.21.11 рисует кровать BedRenderer-ом из
  	extures/entity/bed/<цвет>.png; подключено и в мире (Kind::Bed, head/foot
  по part), и в предмете (ed_head/ed_foot из ed_part). Скрипт
  gen_1211_tables.py теперь ставит lock_entity: true для minecraft:bed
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
  --resources .local/horizon-client/1.21.11: esources loaded in 2.2s; 29671
  block states, 1505 items, 65 biomes, lock sprites: 1112 layers,
  Joining 127.0.0.1:25596 as a 1.21.11 server, MainWin joined the game;
  state - playing, creative, тики идут; скриншоты в
  %TEMP%\opencode\main-play; кровать в креативном инвентаре (слот 900).
  Сервер и клиент закрыты по PID; чужие java не тронуты.
- Мелочи: в game/touch.rs импорт osk теперь #[cfg(target_os = "android")],
  в game/window_handler.rs параметр event_loop у suspended помечен
  llow(unused_variables) вне Android - сборка без предупреждений.
- Осталось по зоне main: пункт 9 этапа 7 (TNT/производительность на release:
  нужна release-сборка и замер, памяти на машине под неё нет). Остальное по
  этапу 7 (5-7) - зона net; пункты 1-4 проверены и закрыты.
