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

## Прогресс net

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
- Дальше: юнит-тесты кодеков/реестров 1.21.11 и регрессия 26.3 (этап 6).
