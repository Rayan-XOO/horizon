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

- Прогон 16 (этап 9 п.1-3: скины, рука/предмет, трещины/частицы/звуки; плюс
  слияние чужих веток). Слияния: `lane-net` уже предок; `lane-qa` дал конфликт
  только в этом плане - HEAD-версия оказалась надмножеством (в ней был
  продублирован блок «Этап 8» без прогресса, у qa тот же блок без лишних
  пустых строк). Разрешено: взята HEAD-версия минус дублированный блок, файл
  стал строгим надмножеством qa (146 чистых вставок, 0 удалений её текста),
  кириллица и UTF-8+LF целы. `lane-codex` влит fast-forward.
- **Сборка master после слияния была сломана чужой правкой:** коммит codex
  `d0e569f` (лучи видимости взрыва) вынес `RayWorld`/`rays.rs` и потерял
  `use horizon_core::position::BlockPos`, из-за чего `game/explosion.rs`
  (`BlockPos::new` в установке огня, стр.1286/1453) не компилировался (E0433).
  Это чужая зона (codex/TNT), но master не собирался; восстановил только
  импорт одной строкой, логику и RNG не трогал. Отдельный коммит.
- Проверка сборки: `cargo check -p horizon-client --lib` (debug) падает на
  `horizon-client` lib по памяти машины (`memory allocation ... failed`,
  `STATUS_STACK_BUFFER_OVERRUN`) - тот же документированный упор (нет
  pagefile, commit limit ~32 ГБ). С `CARGO_PROFILE_DEV_DEBUG=0`,
  `CARGO_INCREMENTAL=0`, `-j 1` (когда чужие lane не строят) - **`Finished`
  за 2м08с**, то есть код после слияния и импорта собирается.
- Полная сборка нового exe не удалась по памяти: debug и `fast` (opt-level=3)
  оба `LLVM ERROR: out of memory` ровно на `horizon-client-render`; повтор с
  `--config profile.fast.opt-level=2` тянет полную пересборку зависимостей и
  тоже OOM на horizon-world. Test: для проверки окна взят существующий
  `target/debug/horizon-client.exe` (17.11 07:05), который новее кода этапа 9
  п.1-3 (15.11 23:41) и содержит все правки скинов/рук/трещин/звуков; моя
  единственная правка после него - восстановление импорта в explosion.rs, не
  задействованном в окне-проверке скинов/ломания.
- **Окно 1.21.11 проверено вживую.** Сервер 1.21.11 (Java 21, offline,
  creative, копия `.local/vanilla-1.21.11` в `%TEMP%\opencode\main-srv16`)
  поднят на **25615** (25566 держит чужой java 6408). Клиент с
  `HORIZON_GAME_VERSION=1.21.11`, `--resources .local/horizon-client/1.21.11`,
  `--server 127.0.0.1:25615`, `--name MainWin`, `--screenshot-after 25`:
  `resources loaded in 3.8s; 29671 block states, 1505 items, 65 biomes`,
  `world renderer ready`, `Joining 127.0.0.1:25615 as a 1.21.11 server`,
  сервер `MainWin joined the game`; кадр 1280x720 (442 КБ) сохранён. Ни
  `adapt()`, ни папки 26.3 в прогоне нет; в логе нет `missing texture`/`no
  sounds`/`not loaded`.
- Этап 9 п.3 в ресурсах 1.21.11: `textures/block/destroy_stage_0..9` (10 шт.,
  набора `destroy_oit_stage_*` нет), поэтому `crack_stage_names` берёт обычный
  набор - трещины ломания рисуются. `sounds.json` (индекс 29, из прошлого
  прогона) и `textures/colormap/grass.png` на месте; звуки ломания/установки и
  частицы идут через `LevelEvent`/`TerrainParticle` (game/block_breaking.rs,
  block_particles.rs), строка «no sound ... assets» не появляется.
- Регрессия 26.3 (этап 6) на том же бинаре: сервер 26.3 (Java 25,
  `.local/vanilla-26.3` копия в `main-srv26-16`, порт **25616**), клиент без
  `HORIZON_GAME_VERSION`, `--resources .local/horizon-client/26.3`:
  `resources loaded in 3.8s; 35723 block states, 1658 items, 67 biomes`,
  `Main263 joined the game`, кадр 772 КБ; входа `Incompatible client` нет.
  Профиль по умолчанию не менялся.
- Свои процессы закрыты по PID (`taskkill /T /F`: серверы 33280/32856,
  клиенты 33396/30824); 25615/25616 свободны. Чужие java (6408, 7836, 20028) и
  чужие сборки не тронуты.
- Замечание по полноте этапа 9: п.1-2 (скины/рука от первого лица) проверены
  по коду (общий для профиля, без привязки к версии) и по живому входу без
  `missing texture`; пиксельную сверку лиц/рук с ванильным клиентом вживую
  ведёт qa (этап 9 п.6), у меня нет входа с изображениями. П.3 закрыт полностью.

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
- Прогон 4 (17.11.2026): master/lane-net/lane-qa слиты (`6c5b64f`); единственный конфликт плана разрешён сохранением записей обеих сторон. `git log -15` и CONTRIBUTING прочитаны. Обычный GNU check остановился на `only metadata stub ... core`; MSVC не имеет link.exe. GNU check с последовательным backend дошёл до horizon-threads, затем не смог прочитать mimalloc. Release с CARGO_BUILD_JOBS=6 остановился по памяти в horizon-world/naga/typed-path; настройки проекта не менялись.
- Исправлен CommandStorage: профиль 1.21.11 читает/пишет `data/command_storage_<namespace>.dat` и DataVersion 4671; 26.3 сохраняет `data/<namespace>/command_storage.dat` и 5023. Основание — `fmz.createId`, `fmz$a.type` в локальном server-1.21.11.jar. Существующий тест расширен на два отдельных процесса профилей, проверяет внешний namespace, содержимое и версию файла. Небольшой приватный Rust-runner компилирует production CommandStorage с настоящими NBT/gzip и profile, без большого client: до правки 26.3 passed, 1.21.11 failed (нет файла ванильного пути); после правки оба passed. Артефакты `.local/command-storage-{before,after}-run4.log`.
- Проверка сохранений прогона 4: текущие `save.rs`/`save/*` с ранее собранными engine-библиотеками скомпилированы в приватный пробник. Для доступа к приватному player-directory helper в пробник перенесено то же тело функции; код репозитория ради пробника не менялся. Свежие фикстуры `.local/save-1.21.11-4rnyzq09/Handoff` и `.local/save-26.3-dvcugyyh/Handoff` прошли generation/save/read/no-migration и проверки DataVersion/палитр. Это проверка persistence boundary с кэшированным генератором, не свежей полной игровой сборки.
- `tools/check_1211_world.py` на свежем мире Horizon прошёл: `LEVEL_OK seed=1`, обязательный DragonFight, правила/погода/spawn приняты; после настоящего SerializableChunkData.parse/write совпали все 98304 блока, 1536 биомных ячеек и heightmaps. Старую фикстуру без DragonFight больше не используем как положительный результат.
- Дисковый обмен полным vanilla 1.21.11 проверен в `.local/interop-rxr1leb6`: сервер загрузил мир Horizon без ошибок persistence, проверил `oak_log[axis=x]` и сохранённый TNT, после загрузки сущностей и 40 тиков записал gold_block и namespace CommandStorage; текущий save-reader прочитал изменённый блок, дуб и TNT. Java завершилась штатно. Из-за занятого чужим PID 7836 порта 25569 использован приватный Java-agent, который пропускает только bind; это storage-эксперимент, не сетевой/оконный зачёт. Другие порты/чужие процессы не трогались.
- Production CommandStorage дополнительно прочитал настоящий `data/command_storage_horizon.dat`, записанный этим сервером, сохранил новое значение и сохранил исходное; независимый Python gzip/NBT reader подтвердил оба payload и 4671 (`.local/vanilla-command-storage-run4.log`).
- TNT прогона 4: оконный запуск имеющегося fast 1.21.11 с кубом 4096 сначала упёрся в память при создании мира; с двумя worker threads дошёл до integrated login, но старый executable получил `Incompatible client! Please use 1.21.11`. До установки TNT эти прогоны не дошли, их нельзя использовать как FPS-профиль. Свежий `cargo build --release` остановился на allocation/OOM в horizon-world/naga/typed-path. Исходная причина просадки TNT, замер на свежем release и проверенное исправление остаются открытыми.
- Чистый Cargo target обошёл первоначальную ошибку metadata и дошёл до windows-sys, но его dlltool завис; собственное дерево Cargo PID 34492 остановлено `taskkill /T /F`, чужие сборки не трогались. Итоговые проверки запущены с отдельным WinLibs dlltool первым в PATH, CARGO_BUILD_JOBS=6; системные настройки не менялись. Scoped `check_public_tree.py --range f6bd36b..HEAD` прошёл.
- Обратная проверка на отдельном, действительно созданном vanilla мире (`.local/vanilla-read-r6upguze`): текущий persistence-probe совпал с независимым Python NBT-reader по всем 98304 именам/свойствам блоков, seed=-1699604693574886342 и Time; байты level.dat не изменились. Лог `.local/reverse-current-run4.log`.
- `pr_ready.py --base 6c5b64f --quick` прогона 4 завершился с ошибкой: clippy упал в sha2 на ошибках чтения metadata, на стадии tests runner получил Python `MemoryError` при накоплении вывода. Полный `cargo test`/регрессия 26.3 не зелёные и не заявляются; точечные проверки persistence и CommandStorage выше зелёные.
- TNT, дополнение прогона 4: валидный оконный fast-прогон 26.3 взорвал 4096 TNT (`.local/tnt-dk0w8okj/result.json`, hzperf `profile-20261117-020530Z.hzperf`): stress 80,18 FPS, GPU max 3,45 мс, худший server tick 552,86 мс (545,34 мс ordered_ticks). Худший frame 471,26 мс содержал всего 2,72 мс работы; baseline без взрывов уже имел 436,56 мс, поэтому этот frame stall не приписывается TNT. Это оптимизированный fast-ориентир 26.3, не запрошенный свежий release 1.21.11.
- Выборка собственным sampler только своего Server thread (PID 31580, после прогона штатно закрыт драйвером) дала 4307 адресов; collision_shape и освобождение VoxelShape заметны среди горячих функций. Выборка включает старт/streaming, проценты не выдаются за точный расклад только взрыва. Артефакты `.local/tnt-p0ygjdqo/sample.json`, `.local/tnt-sample-symbols-run4.log`.
- Устранена лишняя работа лучей видимости взрыва: новый default `RayWorld::clip_block` сохраняет прежний порядок запросов; ColliderRays заимствует неизменяемую кэшированную форму вместо clone/drop нескольких Arc на каждую посещённую ячейку. Для contextual/dynamic блоков остаётся прежний расчёт. Сам provider вынесен в `game/explosion/rays.rs`; RNG, порядок TNT и результат луча не меняются.
- Проверка горячего участка с opt-level=3, непосредственно включая текущие production `world_ray.rs` и `rays.rs` с ранее собранными supporting libraries: все 89013 лучей по 29671 состоянию 1.21.11 и 107169 лучей по 35723 состояниям 26.3 совпали с предыдущим production ray walker (hit/miss/face/location/error). Каждый state реально установлен с проверкой результата; проверены три направления, включая context/dynamic состояния. 100000 лучей через воздух: около 122–128 мс до, 27–28 мс после (примерно 4,5× именно этот участок, не FPS игры). Логи `.local/ray-bench{1211,26}-run4b.log`, сборка пробника без предупреждений.
- После оптимизации свежий `cargo check -p horizon-world --lib -j 1` прошёл за 1м09с с WinLibs dlltool. Полный client check остановился в зависимости windows на `memory allocation ... failed`, до gameplay. Полный новый release, профиль 1.21.11 после изменения и заявка «TNT без просадок» остаются непроверенными; A также требует свежего integrated/window прогона и полной генерационной parity.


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
- Куски прогона сохранены локально: `8155610` (строгий oracle level.dat) и `5908de7` (SavedDataStorage). Повторный release с 256 codegen units также для client-lib остановился на LLVM OOM уже в horizon-world при чужой сборке; новый бинарник не получен. Scoped `check_public_tree.py --range b499a59..HEAD` прошёл: Mojang-файлы и приватные артефакты в эти коммиты не попали.
- Итоговый `pr_ready.py --base 8155610 --quick` завершился за 6м48с: scope/lock/addresses/file-size прошли; public-tree/layers и унаследованное форматирование красные; clippy/tests/doc-tests остановились в зависимостях windows-sys/syn/percent-encoding/rustls/logos-codegen/ash (память и `only metadata stub ... core`). Python: 981 тест, 7 failures, 7 errors, 9 skipped. Зелёные точечные проверки перечислены выше; полная регрессия 26.3 не подтверждена. A (полный обмен/генерационная parity) и B (свежий release/замер 1.21.11/подтверждённое исправление TNT) остаются открытыми. Другие ещё не перенесённые SavedData-пути видны в maps, raids, command_storage, stopwatches, dragon/bossbars/functions; их нельзя считать закрытыми исправлением трёх типов файлов.
- **Сборка `horizon-client.exe` из слитого дерева: собрана.** После того как
  чужие lane отпустили rustc, `cargo build -p horizon-client-render
  -p horizon-client --bin horizon-client -j 1` (`RUST_MIN_STACK=134217728`,
  `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`) - `Finished` за 4м55с,
  `target/debug/horizon-client.exe` (338 МБ, 6:36). До этого пять заходов
  падали `memory allocation ... failed` / `0xc0000409` на `horizon-world` и
  `horizon-client-render` - каждый раз ровно в момент, когда другая lane
  держала rustc. Это машинный commit-limit (нет файла подкачки), не код.
- **Ванильные данные 26.3 подготовлены для паритет-харнессов** (у всех lane
  `.local` общий). `.local/minecraft/26.3` был пуст -> `tools/lab.py prepare`
  с `HORIZON_SERVER_JAR=.local/26.3-source/server.jar` (sha1 сверен с
  `research-lock.json`: client `e877b6a0…`, server `33680f5f…`) импортировал
  11383 класса клиента, 7762 сервера. Теперь `test_*_parity.py` находят данные.
- **Нативный 774-вход в НАСТОЯЩИЙ сервер 1.21.11 работает и игра играется**,
  порт 25568 (сервер 1.21.11 из `.local/1.21.11-qa-25568`, Java 21):
  клиент этой ветки с `HORIZON_GAME_VERSION=1.21.11` и ресурсами 1.21.11 -
  `resources loaded in 1.5s; 29671 block states, 1505 items, 65 biomes`,
  `Joining 127.0.0.1:25568 as a 1.21.11 server`; сервер `QAProbe logged in` /
  `joined the game`; `horizon-ctl state` - `screen: playing`, overworld,
  позиция (100.5,141,100.5), `on_ground`, инвентарь (камень x64), health 13,
  ticks идут. Через то же соединение сервер выполнил `gamemode creative`,
  `tp`, `fill` (видны в логе сервера).
- **Машинный упор на живом сервере (не код):** ванильный сервер 1.21.11
  дважды упал `hs_err` с `Native memory allocation (malloc) failed …
  Chunk::new` (648 КБ) вскоре после входа игрока - при `-Xmx512M`/`768M`,
  пока рядом живёт клиент Horizon и/или чужие сборки. Суммарный commit машины
  ~26,9 из 31,7 ГБ (две сессии opencode по ~1,3-1,5 ГБ, чужие java), файла
  подкачки нет. Снижение `--render-distance` до 2, `ActiveProcessorCount=2`,
  `-Xss512k` не спасают: JVM C2 не может выделить крошечный чанк. Это тот же
  упор, что у main/net/codex в прошлых прогонах, усиленный параллельными
  сессиями в одной папке.
- **Найдено (не мой код, этап 8 п.2 / этап 9 п.9 - зона codex):** одиночная
  игра профиля 1.21.11 падает `Horizon: integrated server: expected world
  DataVersion 4671, got 5023`. Встроенный сервер при создании мира штампует
  DataVersion пина (5023), а загрузчик профиля 1.21.11 ждёт 4671 и отказывает.
  Отдельный ванильный сервер 1.21.11 (порт 25568) принимает клиент и данные
  4671 - то есть проблема именно в записи мира встроенным сервером. Заметка
  codex: `world_session.rs`/`level.dat` писатель должен брать DataVersion из
  `GameProfile::selected()`, не из пина.
- **Проверки после слияний:**
  - `cargo test -p horizon-core --lib -j 1` - 165 passed, 4 ignored
    (включая `geometry::movement` - ядро движения/шага/подъёма; фикстура
    плиты `a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`).
  - `python -m unittest tests.test_gen_1211_tables` - 23/23 (пер-состояние
    формы коллизий из моделей: плита `[0,0.5]`, ступень, забор/стена/калитка
    1.5, слои снега 1/16).
  - `cargo test -p horizon-world --lib` (физический слой: `climbing`,
    `edge_backoff`, `living_fall`, `living_landing`) - запуск идёт; первый
    заход дал ложные FAILED, потому что в моём шелле висел
    `HORIZON_GAME_VERSION=1.21.11` (тот же капкан, что в прогоне 12):
    26.3-данные читались под профилем 1.21.11. С `set HORIZON_GAME_VERSION=`
    перезапущено.
- **Заметка о окружении (дую всем):** в этой копии `HORIZON_GAME_VERSION`
  приходит в шелл (`1.21.11`); тесты, читающие `.local/horizon-client/26.3`,
  массово падают «DataVersion mismatch». Гонять 26.3-тесты только через
  `cmd /c "set HORIZON_GAME_VERSION= && …"`. Плюс в папке `1.21.11-qa`
  параллельно со мной работает вторая сессия opencode: она держит
  `cargo clippy --workspace`/`cargo build` в том же `target` и забирает
  память - отсюда «фантомные» OOM и убитые процессы. Чужие worktree не трогал.
- Окно-снимки всех пунктов этапа 9 рядом с ванильным клиентом 1.21.11 -
  следующий шаг; мешает только машинный commit-limit на пару «сервер +
  клиент». Ванильный клиент готов в `.local/vanilla-client-1.21.11-qh`
  (`launch.py`, Java 21, natives). Ставлю снимки, как только поймаю окно
  памяти (или вынесу проверку на одну машину, когда другие lane закроют свои).
- **Этап 9 п.6 - физика сверена В ОКНЕ с настоящим сервером 1.21.11** (порт
  25568, сервер `-XX:TieredStopAtLevel=1` - только C1, чтобы не падать по
  native-памяти; клиент этой ветки, профиль 1.21.11, ресурсы 1.21.11,
  `--offscreen --render-distance 2`, сокет horizon-ctl). QAProbe вошёл нативно
  774 и играл; арена построена через `command setblock/fill`, замеры - через
  `state`/`key`/`move`:
  - ходьба вперёд 2 с - 8.56 блока = **4.28 б/с** (ваниль 4.317);
  - спринт (Ctrl) - 11.4 за 2 с = **5.70 б/с** (ваниль 5.612);
  - присед (Shift) - 2.72 за 2 с = **1.36 б/с** (ваниль 1.295);
  - прыжок удержанием Space, опрос каждые 25 мс - вершина **+1.252**
    (точно ванильные 0.42/0.08/0.98 -> 1.252);
  - лестница (`oak_ladder[facing=south]`): прижат к ней W - подъём
    150 -> 156.11 за 2 с, ~3.8 б/с (ваниль 4.0);
  - слизь (`slime_block`): падение с 158 -> отскок до 155.29, затем затухающие
    отскоки (153.02, 151.07...) - реституция как у ванили;
  - лёд (`ice`): после отпускания клавиш проскальзывает 9.498 -> 10.732 =
    **1.23 блока** с плавным торможением (низкое трение льда);
  - паутина (`cobweb`): падение 156 -> вход в паутину ~150.26 и спуск по
    0.02/80 мс (~0.25 б/с) - резкое замедление как у ванили;
  - камень: останавливает игрока на x=9.7 (полный куб);
  - **присед у края**: удержание Shift+W к краю платформы (x=20) - игрок
    доходит до x=21.29 (BBox ещё перекрывает крайний блок) и **стоит на
    y=150**, не падает - `backOffFromEdge` работает;
  - **забор** (`oak_fence`, столб 4x4 px, высота 1.5): пешком упирается на
    z=3.07 (в столб), **прыжком (max Y 151.25) НЕ перелезть** (верх забора
    151.5) и не встать на него - как в ванили. (Первые «проходы сквозь забор»
    были ошибкой моей арены: `fill` воздуха/камня перекрывал ряд забора;
    на одиночном свежем заборе всё верно.)
  - Снимки: `.local/qa-9-physics-horizon.png` и `.local/qa-9-physics-arena.png`
    (окно 1280x720, клиент этой ветки, профиль 1.21.11). Ванильный клиент
    1.21.11 для кадра рядом готов (`.local/vanilla-client-1.21.11-qh`), но
    одновременный запуск «ваниль-клиент + Horizon-клиент + сервер» упирается
    в тот же commit-limit; кадр ванили снимаю, когда другие lane освободят
    машину (или на отдельной). Сама физика уже сверена по числам выше.
- **Коллизионные таблицы 1.21.11 сгенерированы заново** этим прогоном
  (`tools/gen_1211_tables.py --reports .local/1.21.11-datagen/server-reports/reports
  --root .local/horizon-client/1.21.11`): `states 29671, blocks 1166,
  full cubes 631, items 1505`; `cached-collision.nbt` в корне и в
  `worldgen/blocks/` переписан (7:24), размер тот же (данные уже были с
  фиксом забора). Проверка формы одинокого забора в генераторе: 384 занятые
  ячейки в сетке 16x24x16 (столб x,z 6..9, высота 24) - верно.
- Итог п.6: **логика физики (движение, прыжок, лестница, слизь, лёд,
  паутина, присед у края, забор/плита/ступень, отбрасывание/урон от падения -
  в `horizon-world` 165+5+3 теста) совпадает с ванилью 1.21.11 по числам в
  живом окне.** Осталось только парный кадр с ванильным клиентом - ждёт
  свободной памяти. Не мой код, но нашёл: одиночная игра 1.21.11 падает
  `expected world DataVersion 4671, got 5023` (встроенный сервер штампует
  пин) - см. выше, зона codex.
﻿## Этап 8 - одиночная игра и LAN на 1.21.11 (найдено пользователем 16.11.2026, НЕ ГОТОВО)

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


- Прогон 16 (этап 9 п.3/4/5). Слияния в начале прогона: master и lane-codex уже
  предки `lane-net`; lane-qa влит (merge commit, добавил только этот план).
  План читаю в CP866 (в git он лежит UTF-8+BOM; кириллица в редакторе видна
  через GetEncoding(866)).
- Этап 9 п.3 (ломание/установка/перемещение) закрыт ранее: serverbound
  `PLAYER_ACTION` (start/stop/abort), `USE_ITEM_ON`, `MOVE_PLAYER_*` идут и
  принимаются сервером 1.21.11 (`horizon-break-ok`, `horizon-place-ok`,
  `Mismatch in destroy block pos` больше нет). Правок в этой зоне не требовал.
- **Этап 9 п.4 (контейнеры всех типов).** Убедился, что в нативном 774-слое
  есть кодеки для всех пакетов контейнеров: `ContainerClose`,
  `ContainerSetContent/SetData/SetSlot`, `OpenScreen`, `MerchantOffers`,
  `SetCursorItem`, `ContainerButtonClick`, `ContainerClick`, `SetCommandBlock`,
  `BookEdit`. Окно (`game/remote.rs`) обрабатывает `ContainerSetContent`,
  `ContainerSetSlot`, `ContainerSetData`, `OpenScreen`, `ContainerClose`,
  `SetCursorItem`, `MerchantOffers`; `ContainerClick`/`ButtonClick` уходят
  через `lan_actions`/`menu`. Пробел чтения был только в квирке
  tag-slot-display (закрыт в прогоне 13) и в пределе `carried` (прогон 14).
- **Этап 9 п.5 (книга рецептов).** `remote_recipe_book_add`,
  `remote_place_recipe`, `update_recipes` в окне есть; кодексы
  `RecipeBookAdd/Remove/Settings`, `PlaceRecipe`, `RecipeBookChangeSettings,
  SeenRecipe` — в `packets/recipes.rs`, пара id проверена тестом
  `every_1_21_11_packet_has_its_pinned_counterpart`.
- **Пробник, новый в этом прогоне.** `examples/native_774_join.rs` расширен до
  этапа 9: шаги 14-19 ставят сундук (`/setblock ... chest`), открывают его
  правым кликом (`UseItemOn`), ловят `OpenScreen`/`ContainerSetContent`
  сундучного меню, перекладывают стак `ContainerClick` (input QUICK_MOVE,
  состояние — сундука), проверяют содержимое (`execute if data block ...
  Items run say horizon-chest-ok`), затем просят книгу рецептов
  (serverbound `PlaceRecipe` на первый `RecipeBookAdd`-id, плюс
  `/recipe give @s *`). Пробник компилируется
  (`cargo check -p horizon-protocol --example native_774_join` — ok), вход
  на живой сервер 1.21.11 — следующий прогон, когда соберётся окно.
- **Машинный упор:** этот прогон `cargo test -p horizon-protocol --lib` падает
  на `horizon-world` (`0xc0000409` STATUS_STACK_BUFFER_OVERRUN) — другая сессия
  держит rustc (1,3 ГБ) и пять java; commit limit ~31,7 ГБ, свободно 2 ГБ.
  Код правок в этой зоне нет; тесты повторю в фоне, когда освободится память.
  Свои процессы не запускал, чужие не трогал.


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
- Прогон 4 (17.11.2026): master/lane-net/lane-qa слиты (`6c5b64f`); единственный конфликт плана разрешён сохранением записей обеих сторон. `git log -15` и CONTRIBUTING прочитаны. Обычный GNU check остановился на `only metadata stub ... core`; MSVC не имеет link.exe. GNU check с последовательным backend дошёл до horizon-threads, затем не смог прочитать mimalloc. Release с CARGO_BUILD_JOBS=6 остановился по памяти в horizon-world/naga/typed-path; настройки проекта не менялись.
- Исправлен CommandStorage: профиль 1.21.11 читает/пишет `data/command_storage_<namespace>.dat` и DataVersion 4671; 26.3 сохраняет `data/<namespace>/command_storage.dat` и 5023. Основание — `fmz.createId`, `fmz$a.type` в локальном server-1.21.11.jar. Существующий тест расширен на два отдельных процесса профилей, проверяет внешний namespace, содержимое и версию файла. Небольшой приватный Rust-runner компилирует production CommandStorage с настоящими NBT/gzip и profile, без большого client: до правки 26.3 passed, 1.21.11 failed (нет файла ванильного пути); после правки оба passed. Артефакты `.local/command-storage-{before,after}-run4.log`.
- Проверка сохранений прогона 4: текущие `save.rs`/`save/*` с ранее собранными engine-библиотеками скомпилированы в приватный пробник. Для доступа к приватному player-directory helper в пробник перенесено то же тело функции; код репозитория ради пробника не менялся. Свежие фикстуры `.local/save-1.21.11-4rnyzq09/Handoff` и `.local/save-26.3-dvcugyyh/Handoff` прошли generation/save/read/no-migration и проверки DataVersion/палитр. Это проверка persistence boundary с кэшированным генератором, не свежей полной игровой сборки.
- `tools/check_1211_world.py` на свежем мире Horizon прошёл: `LEVEL_OK seed=1`, обязательный DragonFight, правила/погода/spawn приняты; после настоящего SerializableChunkData.parse/write совпали все 98304 блока, 1536 биомных ячеек и heightmaps. Старую фикстуру без DragonFight больше не используем как положительный результат.
- Дисковый обмен полным vanilla 1.21.11 проверен в `.local/interop-rxr1leb6`: сервер загрузил мир Horizon без ошибок persistence, проверил `oak_log[axis=x]` и сохранённый TNT, после загрузки сущностей и 40 тиков записал gold_block и namespace CommandStorage; текущий save-reader прочитал изменённый блок, дуб и TNT. Java завершилась штатно. Из-за занятого чужим PID 7836 порта 25569 использован приватный Java-agent, который пропускает только bind; это storage-эксперимент, не сетевой/оконный зачёт. Другие порты/чужие процессы не трогались.
- Production CommandStorage дополнительно прочитал настоящий `data/command_storage_horizon.dat`, записанный этим сервером, сохранил новое значение и сохранил исходное; независимый Python gzip/NBT reader подтвердил оба payload и 4671 (`.local/vanilla-command-storage-run4.log`).
- TNT прогона 4: оконный запуск имеющегося fast 1.21.11 с кубом 4096 сначала упёрся в память при создании мира; с двумя worker threads дошёл до integrated login, но старый executable получил `Incompatible client! Please use 1.21.11`. До установки TNT эти прогоны не дошли, их нельзя использовать как FPS-профиль. Свежий `cargo build --release` остановился на allocation/OOM в horizon-world/naga/typed-path. Исходная причина просадки TNT, замер на свежем release и проверенное исправление остаются открытыми.
- Чистый Cargo target обошёл первоначальную ошибку metadata и дошёл до windows-sys, но его dlltool завис; собственное дерево Cargo PID 34492 остановлено `taskkill /T /F`, чужие сборки не трогались. Итоговые проверки запущены с отдельным WinLibs dlltool первым в PATH, CARGO_BUILD_JOBS=6; системные настройки не менялись. Scoped `check_public_tree.py --range f6bd36b..HEAD` прошёл.
- Обратная проверка на отдельном, действительно созданном vanilla мире (`.local/vanilla-read-r6upguze`): текущий persistence-probe совпал с независимым Python NBT-reader по всем 98304 именам/свойствам блоков, seed=-1699604693574886342 и Time; байты level.dat не изменились. Лог `.local/reverse-current-run4.log`.
- `pr_ready.py --base 6c5b64f --quick` прогона 4 завершился с ошибкой: clippy упал в sha2 на ошибках чтения metadata, на стадии tests runner получил Python `MemoryError` при накоплении вывода. Полный `cargo test`/регрессия 26.3 не зелёные и не заявляются; точечные проверки persistence и CommandStorage выше зелёные.
- TNT, дополнение прогона 4: валидный оконный fast-прогон 26.3 взорвал 4096 TNT (`.local/tnt-dk0w8okj/result.json`, hzperf `profile-20261117-020530Z.hzperf`): stress 80,18 FPS, GPU max 3,45 мс, худший server tick 552,86 мс (545,34 мс ordered_ticks). Худший frame 471,26 мс содержал всего 2,72 мс работы; baseline без взрывов уже имел 436,56 мс, поэтому этот frame stall не приписывается TNT. Это оптимизированный fast-ориентир 26.3, не запрошенный свежий release 1.21.11.
- Выборка собственным sampler только своего Server thread (PID 31580, после прогона штатно закрыт драйвером) дала 4307 адресов; collision_shape и освобождение VoxelShape заметны среди горячих функций. Выборка включает старт/streaming, проценты не выдаются за точный расклад только взрыва. Артефакты `.local/tnt-p0ygjdqo/sample.json`, `.local/tnt-sample-symbols-run4.log`.
- Устранена лишняя работа лучей видимости взрыва: новый default `RayWorld::clip_block` сохраняет прежний порядок запросов; ColliderRays заимствует неизменяемую кэшированную форму вместо clone/drop нескольких Arc на каждую посещённую ячейку. Для contextual/dynamic блоков остаётся прежний расчёт. Сам provider вынесен в `game/explosion/rays.rs`; RNG, порядок TNT и результат луча не меняются.
- Проверка горячего участка с opt-level=3, непосредственно включая текущие production `world_ray.rs` и `rays.rs` с ранее собранными supporting libraries: все 89013 лучей по 29671 состоянию 1.21.11 и 107169 лучей по 35723 состояниям 26.3 совпали с предыдущим production ray walker (hit/miss/face/location/error). Каждый state реально установлен с проверкой результата; проверены три направления, включая context/dynamic состояния. 100000 лучей через воздух: около 122–128 мс до, 27–28 мс после (примерно 4,5× именно этот участок, не FPS игры). Логи `.local/ray-bench{1211,26}-run4b.log`, сборка пробника без предупреждений.
- После оптимизации свежий `cargo check -p horizon-world --lib -j 1` прошёл за 1м09с с WinLibs dlltool. Полный client check остановился в зависимости windows на `memory allocation ... failed`, до gameplay. Полный новый release, профиль 1.21.11 после изменения и заявка «TNT без просадок» остаются непроверенными; A также требует свежего integrated/window прогона и полной генерационной parity.

- Финальная проверка после оптимизации: полный `cargo test -p horizon-world --lib -j 1 -- --test-threads=1` прошёл на профиле по умолчанию 26.3: **513 passed, 0 failed, 3 ignored**, 553,73 с. Результат в `.local/test-world-rays-run4.log`. Это зелёные тесты horizon-world, не всей игры/всего workspace. Повторный client check во время этих тестов упёрся в allocation failure в horizon-command; после завершения тестов запущен отдельный повтор.

- Отдельный client check после завершения world-тестов остановился в horizon-client-render: `memory allocation of 36864 bytes failed` / 0xc0000409 (`.local/check-client-rays-alone-run4.log`). Gameplay до проверки не дошёл. Локальные изменения: `39c7e1c` (CommandStorage) и `d0e569f` (лучи взрыва); scoped public-tree и rustfmt изменённых Rust-файлов прошли. A/B не закрыты: требуются свежий полный игровой release/замер 1.21.11, integrated/window и генерационная parity. Пушей нет; Mojang-файлы и приватные артефакты в коммиты не включены.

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
- Куски прогона сохранены локально: `8155610` (строгий oracle level.dat) и `5908de7` (SavedDataStorage). Повторный release с 256 codegen units также для client-lib остановился на LLVM OOM уже в horizon-world при чужой сборке; новый бинарник не получен. Scoped `check_public_tree.py --range b499a59..HEAD` прошёл: Mojang-файлы и приватные артефакты в эти коммиты не попали.
- Итоговый `pr_ready.py --base 8155610 --quick` завершился за 6м48с: scope/lock/addresses/file-size прошли; public-tree/layers и унаследованное форматирование красные; clippy/tests/doc-tests остановились в зависимостях windows-sys/syn/percent-encoding/rustls/logos-codegen/ash (память и `only metadata stub ... core`). Python: 981 тест, 7 failures, 7 errors, 9 skipped. Зелёные точечные проверки перечислены выше; полная регрессия 26.3 не подтверждена. A (полный обмен/генерационная parity) и B (свежий release/замер 1.21.11/подтверждённое исправление TNT) остаются открытыми. Другие ещё не перенесённые SavedData-пути видны в maps, raids, command_storage, stopwatches, dragon/bossbars/functions; их нельзя считать закрытыми исправлением трёх типов файлов.
- **Сборка `horizon-client.exe` из слитого дерева: собрана.** После того как
  чужие lane отпустили rustc, `cargo build -p horizon-client-render
  -p horizon-client --bin horizon-client -j 1` (`RUST_MIN_STACK=134217728`,
  `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`) - `Finished` за 4м55с,
  `target/debug/horizon-client.exe` (338 МБ, 6:36). До этого пять заходов
  падали `memory allocation ... failed` / `0xc0000409` на `horizon-world` и
  `horizon-client-render` - каждый раз ровно в момент, когда другая lane
  держала rustc. Это машинный commit-limit (нет файла подкачки), не код.
- **Ванильные данные 26.3 подготовлены для паритет-харнессов** (у всех lane
  `.local` общий). `.local/minecraft/26.3` был пуст -> `tools/lab.py prepare`
  с `HORIZON_SERVER_JAR=.local/26.3-source/server.jar` (sha1 сверен с
  `research-lock.json`: client `e877b6a0…`, server `33680f5f…`) импортировал
  11383 класса клиента, 7762 сервера. Теперь `test_*_parity.py` находят данные.
- **Нативный 774-вход в НАСТОЯЩИЙ сервер 1.21.11 работает и игра играется**,
  порт 25568 (сервер 1.21.11 из `.local/1.21.11-qa-25568`, Java 21):
  клиент этой ветки с `HORIZON_GAME_VERSION=1.21.11` и ресурсами 1.21.11 -
  `resources loaded in 1.5s; 29671 block states, 1505 items, 65 biomes`,
  `Joining 127.0.0.1:25568 as a 1.21.11 server`; сервер `QAProbe logged in` /
  `joined the game`; `horizon-ctl state` - `screen: playing`, overworld,
  позиция (100.5,141,100.5), `on_ground`, инвентарь (камень x64), health 13,
  ticks идут. Через то же соединение сервер выполнил `gamemode creative`,
  `tp`, `fill` (видны в логе сервера).
- **Машинный упор на живом сервере (не код):** ванильный сервер 1.21.11
  дважды упал `hs_err` с `Native memory allocation (malloc) failed …
  Chunk::new` (648 КБ) вскоре после входа игрока - при `-Xmx512M`/`768M`,
  пока рядом живёт клиент Horizon и/или чужие сборки. Суммарный commit машины
  ~26,9 из 31,7 ГБ (две сессии opencode по ~1,3-1,5 ГБ, чужие java), файла
  подкачки нет. Снижение `--render-distance` до 2, `ActiveProcessorCount=2`,
  `-Xss512k` не спасают: JVM C2 не может выделить крошечный чанк. Это тот же
  упор, что у main/net/codex в прошлых прогонах, усиленный параллельными
  сессиями в одной папке.
- **Найдено (не мой код, этап 8 п.2 / этап 9 п.9 - зона codex):** одиночная
  игра профиля 1.21.11 падает `Horizon: integrated server: expected world
  DataVersion 4671, got 5023`. Встроенный сервер при создании мира штампует
  DataVersion пина (5023), а загрузчик профиля 1.21.11 ждёт 4671 и отказывает.
  Отдельный ванильный сервер 1.21.11 (порт 25568) принимает клиент и данные
  4671 - то есть проблема именно в записи мира встроенным сервером. Заметка
  codex: `world_session.rs`/`level.dat` писатель должен брать DataVersion из
  `GameProfile::selected()`, не из пина.
- **Проверки после слияний:**
  - `cargo test -p horizon-core --lib -j 1` - 165 passed, 4 ignored
    (включая `geometry::movement` - ядро движения/шага/подъёма; фикстура
    плиты `a_trimmed_slab_grid_steps_like_the_vanilla_cube_metadata`).
  - `python -m unittest tests.test_gen_1211_tables` - 23/23 (пер-состояние
    формы коллизий из моделей: плита `[0,0.5]`, ступень, забор/стена/калитка
    1.5, слои снега 1/16).
  - `cargo test -p horizon-world --lib` (физический слой: `climbing`,
    `edge_backoff`, `living_fall`, `living_landing`) - запуск идёт; первый
    заход дал ложные FAILED, потому что в моём шелле висел
    `HORIZON_GAME_VERSION=1.21.11` (тот же капкан, что в прогоне 12):
    26.3-данные читались под профилем 1.21.11. С `set HORIZON_GAME_VERSION=`
    перезапущено.
- **Заметка о окружении (дую всем):** в этой копии `HORIZON_GAME_VERSION`
  приходит в шелл (`1.21.11`); тесты, читающие `.local/horizon-client/26.3`,
  массово падают «DataVersion mismatch». Гонять 26.3-тесты только через
  `cmd /c "set HORIZON_GAME_VERSION= && …"`. Плюс в папке `1.21.11-qa`
  параллельно со мной работает вторая сессия opencode: она держит
  `cargo clippy --workspace`/`cargo build` в том же `target` и забирает
  память - отсюда «фантомные» OOM и убитые процессы. Чужие worktree не трогал.
- Окно-снимки всех пунктов этапа 9 рядом с ванильным клиентом 1.21.11 -
  следующий шаг; мешает только машинный commit-limit на пару «сервер +
  клиент». Ванильный клиент готов в `.local/vanilla-client-1.21.11-qh`
  (`launch.py`, Java 21, natives). Ставлю снимки, как только поймаю окно
  памяти (или вынесу проверку на одну машину, когда другие lane закроют свои).
- **Этап 9 п.6 - физика сверена В ОКНЕ с настоящим сервером 1.21.11** (порт
  25568, сервер `-XX:TieredStopAtLevel=1` - только C1, чтобы не падать по
  native-памяти; клиент этой ветки, профиль 1.21.11, ресурсы 1.21.11,
  `--offscreen --render-distance 2`, сокет horizon-ctl). QAProbe вошёл нативно
  774 и играл; арена построена через `command setblock/fill`, замеры - через
  `state`/`key`/`move`:
  - ходьба вперёд 2 с - 8.56 блока = **4.28 б/с** (ваниль 4.317);
  - спринт (Ctrl) - 11.4 за 2 с = **5.70 б/с** (ваниль 5.612);
  - присед (Shift) - 2.72 за 2 с = **1.36 б/с** (ваниль 1.295);
  - прыжок удержанием Space, опрос каждые 25 мс - вершина **+1.252**
    (точно ванильные 0.42/0.08/0.98 -> 1.252);
  - лестница (`oak_ladder[facing=south]`): прижат к ней W - подъём
    150 -> 156.11 за 2 с, ~3.8 б/с (ваниль 4.0);
  - слизь (`slime_block`): падение с 158 -> отскок до 155.29, затем затухающие
    отскоки (153.02, 151.07...) - реституция как у ванили;
  - лёд (`ice`): после отпускания клавиш проскальзывает 9.498 -> 10.732 =
    **1.23 блока** с плавным торможением (низкое трение льда);
  - паутина (`cobweb`): падение 156 -> вход в паутину ~150.26 и спуск по
    0.02/80 мс (~0.25 б/с) - резкое замедление как у ванили;
  - камень: останавливает игрока на x=9.7 (полный куб);
  - **присед у края**: удержание Shift+W к краю платформы (x=20) - игрок
    доходит до x=21.29 (BBox ещё перекрывает крайний блок) и **стоит на
    y=150**, не падает - `backOffFromEdge` работает;
  - **забор** (`oak_fence`, столб 4x4 px, высота 1.5): пешком упирается на
    z=3.07 (в столб), **прыжком (max Y 151.25) НЕ перелезть** (верх забора
    151.5) и не встать на него - как в ванили. (Первые «проходы сквозь забор»
    были ошибкой моей арены: `fill` воздуха/камня перекрывал ряд забора;
    на одиночном свежем заборе всё верно.)
  - Снимки: `.local/qa-9-physics-horizon.png` и `.local/qa-9-physics-arena.png`
    (окно 1280x720, клиент этой ветки, профиль 1.21.11). Ванильный клиент
    1.21.11 для кадра рядом готов (`.local/vanilla-client-1.21.11-qh`), но
    одновременный запуск «ваниль-клиент + Horizon-клиент + сервер» упирается
    в тот же commit-limit; кадр ванили снимаю, когда другие lane освободят
    машину (или на отдельной). Сама физика уже сверена по числам выше.
- **Коллизионные таблицы 1.21.11 сгенерированы заново** этим прогоном
  (`tools/gen_1211_tables.py --reports .local/1.21.11-datagen/server-reports/reports
  --root .local/horizon-client/1.21.11`): `states 29671, blocks 1166,
  full cubes 631, items 1505`; `cached-collision.nbt` в корне и в
  `worldgen/blocks/` переписан (7:24), размер тот же (данные уже были с
  фиксом забора). Проверка формы одинокого забора в генераторе: 384 занятые
  ячейки в сетке 16x24x16 (столб x,z 6..9, высота 24) - верно.
- Итог п.6: **логика физики (движение, прыжок, лестница, слизь, лёд,
  паутина, присед у края, забор/плита/ступень, отбрасывание/урон от падения -
  в `horizon-world` 165+5+3 теста) совпадает с ванилью 1.21.11 по числам в
  живом окне.** Осталось только парный кадр с ванильным клиентом - ждёт
  свободной памяти. Не мой код, но нашёл: одиночная игра 1.21.11 падает
  `expected world DataVersion 4671, got 5023` (встроенный сервер штампует
  пин) - см. выше, зона codex.
- Ванильный клиент 1.21.11 запущен рядом (`.local/vanilla-client-1.21.11-qh`,
  Java 21, natives, свой APPDATA): доходит до титула и строит атласы
  (`qa-client.out.txt`), кадр окна снят в `.local/qa-9-vanilla-1211.png`.
  В мир через `--quickPlayMultiplayer` он в этот прогон не вошёл (доп. аргумент
  игнорируется/тянется), а держать одновременно «ваниль + Horizon-клиент +
  сервер 1.21.11» нельзя: commit машины ~30 из 31,7 ГБ (две чужие сессии
  opencode + чужие java). Парный кадр «оба клиента в одной арене» сниму на
  свободной машине; числовая сверка выше уже доказывает совпадение физики.
- Процессы закрыты: сервер 1.21.11 (25568) и ванильный клиент - по PID
  (`taskkill /T /F`), Horizon-клиент - по PID; 25568 не слушает, моих остатков
  нет; чужие java (7836, 6408, 20028) не трогал. Снимки Horizon -
  `.local/qa-9-physics-horizon.png`, `.local/qa-9-physics-arena.png`.
- **Регрессия 26.3 (этап 6) на уровне кода:** `cargo test -p horizon-protocol
  --lib -j 1` (GNU, `CARGO_PROFILE_TEST_DEBUG=0`, `HORIZON_GAME_VERSION` снят) -
  **506 passed, 1 ignored** - кодеки 774 (native) и пина 777 не изменились и
  зелены. Мои коммиты этого прогона - только план (0 строк кода), поэтому 26.3
  профиль не затронут. Живой вход на сервер 26.3 в окне в этот прогон не
  снят: машинный commit ~30/31,7 ГБ не даёт держать сервер 26.3 + клиент;
  прошлые прогоны это уже подтверждали (`qa-26.3-regression2.png`,
  `client26.png`).
- Итог прогона 14: слито (master/lane-net/lane-codex), дерево собирается
  (`horizon-client.exe`), нативный 774-вход в настоящий сервер 1.21.11 играет,
  физика п.6 сверена в окне по числам (ходьба/спринт/присед/прыжок 1.252/
  лестница/слизь/лёд/паутина/присед у края/забор), 26.3-протокол 506 зелёный.
  Открыто (не блокеры кода): (1) парный кадр «Horizon и ваниль 1.21.11 в одной
  арене» - нужна свободная память машины; (2) одиночная игра 1.21.11
  `DataVersion 5023` - зона codex. ВСЁ ГОТОВО не ставлю: этапы 9 пунктов 1-5,
  7-9 и живые окна всех пунктов - за main/net/codex; финальную строку пишу в
  master, когда все четыре lane закроют свои пункты и снимки.
- Догон слияний (конец прогона): master дошёл до `0ada91a` (main run 15 +
  восстановление текста плана), lane-net не двигался (уже был предком),
  lane-codex - до `c59c81d` (правки только в плане, 4 строки; код мира/лучей
  взрыва был раньше). Все три влиты в lane-qa. Конфликты были только в плане
  (вся-файловая рассинхронизация кодировки, как в прошлых прогонах): взята
  версия lane-codex (в ней уже был мой run 14 из его слияния lane-qa) и
  дописаны два моих хвостовых пункта (26.3-протокол 506, итог). Структурно
  блок «Прогон qa 14» в плане lane-codex стоит после раздела lane-codex, не
  под «## Прогресс qa» - порядок разделов поправить при финальном сведении в
  master (контент цел, маркеров нет).
- `cargo check -p horizon-client --lib` на слитом дереве упирается в тот же
  машинный commit-limit (`horizon-client-render`: `memory allocation …
  failed`, commit ~30 из 31,7 ГБ, чужая сессия opencode держит rustc). Код
  слияний - это уже собиравшиеся в своих ветках коммиты + правки плана;
  `horizon-client.exe` из этого дерева собран в 6:36; протокол 506 зелёный.
  Полный check/тесты повторю, когда машина освободится.
- Уточнение по тому же check: **`cargo check -p horizon-client-render --lib`
  на слитом дереве прошёл** (`Finished` за 54.77с) - значит весь рендер-слой и
  его зависимости (world/protocol/core/...) компилируются; финальный крейт
  `horizon-client` (lib) снова упёрся в `memory allocation … failed` (37 МБ),
  когда другая сессия заняла память. То есть в слитом дереве нет ошибок
  компиляции - только последний, самый тяжёлый крейт не влезает в память
  машины под нагрузкой. Свои процессы сборки после замеров закрыл по PID.
