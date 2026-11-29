# Архитектура Horizon (этот форк)

Клиент Minecraft Java Edition на Rust (wgpu). Зафиксированная версия движка — **26.3**
(протокол 777, DataVersion 5023). Android-сборка лаунчера — `packaging/android`,
`versionName` 0.4.9 (`versionCode` 40, поверх 0.4.8), `package` `dev.horizonlab.horizon`.
Итоговое приложение не содержит JVM. Java нужна только на ПК, один раз, чтобы
прогнать официальные экспортёры по jar игрока.

Не класть в репозиторий и в APK jar, декомпилированные исходники и ассеты Mojang
(`.local/`, `*.jar`). Поведение берётся из протокола, подготовленных JSON и тестов.

## Слои

Движок не зависит от слоя Horizon. Проверка: `tools/check_layers.py`.

| Слой | Где | Что |
|---|---|---|
| Движок | `horizon-core`, `horizon-world`, `horizon-protocol`, `horizon-assets`, `horizon-items`, `horizon-command`, `horizon-client-core`, `horizon-client-input`, `horizon-client-render`, `horizon-client` | Симуляция, мир, сеть, рендер, ввод, геймплей |
| Платформа | `horizon-platform`, `horizon-system` | То, что слой Horizon может звать у движка |
| Horizon | `launcher/`, `horizon-cosmetics`, `horizon-friends`, `packaging/android` | Лаунчер, косметика, Android-оболочка |

Игра: `crates/horizon-client`. Библиотека геймплея — `src/game.rs` и `src/game/`.
Исполняемый файл тонкий (`src/main.rs` → `entry::main`). На Android вход —
`src/android_main.rs`, библиотека `libhorizon.so` (`crates/horizon-android`).

## Где логика версии

Единственный пин движка: `crates/horizon-core/src/version.rs` (генерируется
`tools/gen_version_consts.py`, руками не править).

| Константа | 26.3 |
|---|---|
| `VERSION_ID` / `VANILLA_VERSION` | `26.3` |
| `PROTOCOL_VERSION` | 777 |
| `DATA_VERSION` | 5023 |
| `RESOURCE_PACK_FORMAT` | (97, 1) |
| `DATA_PACK_FORMAT` | (121, 0) |
| `JAVA_VERSION` | 25 |

`research-lock.json` фиксирует SHA-1 манифеста, клиента и сервера 26.3.
`horizon-prepare` и первый запуск Android читают этот файл и отказываются от
чужого jar.

Старые протоколы не заменяют пин. Они переводятся в пакеты 26.3 адаптером
`crates/horizon-protocol/src/adapter.rs` (`ServerVersion`). 1.21.11 — это
`ServerVersion::V1_21_11`, протокол **774** (`adapter/v1_21_11.rs`). Включено
только при `HORIZON_OLDER_SERVERS=1`. Клиенту всё равно нужны подготовленные
ресурсы **26.3** (`docs/native-client.md`).

## Протокол

`horizon-protocol`: кадры, zlib, шифрование AES/CFB8, RSA, пакеты состояний
handshake / status / login / configuration / play.

- Кадр: `frame.rs` (длина VarInt, сжатие выше порога, zlib level 2).
- Соединение: `connection.rs` (`set_compression`, `enable_encryption`, `adapt`,
  `serve_older`).
- Пакеты 26.3: `packets/{handshake,status,login,configuration,play}.rs`, id в `ids.rs`.
- Клиент: `crates/horizon-client/src/net.rs` шлёт handshake с `PROTOCOL_VERSION`
  (777). Если статус-пинг сказал, что сервер старше, и флаг включён, `adapt`
  подменяет номер протокола в handshake и перенумеровывает пакеты
  (`adapter/session.rs`).

Сжатие и шифрование не зависят от номера протокола: порог приходит пакетом
login compression, ключ — общий секрет после login hello.

## Реестры, чанки, NBT

Реестры протокола (id блоков, предметов, сущностей) для 26.3 — подготовленные
файлы и `horizon-protocol/src/ids.rs`. Для 1.21.11 таблицы перевода уже
сгенерированы: `adapter/v1_21_11_ids.rs` (из отчётов обеих версий,
`tools/generate_registry_id_adapter.py`). Примеры из этого файла, не выдуманные:

| Реестр | 1.21.11 | 26.3 |
|---|---|---|
| состояния блоков | 29671 | 35723 |
| `item` | 1505 | 1658 |
| `entity_type` | 157 | 161 |
| `block` | 1166 | 1286 |
| `data_component_type` | 104 | 122 |

Чанки по сети: `horizon-protocol/src/chunk.rs` (палитры, heightmap, свет).
Мир на диске: `horizon-world` (`nbt.rs`, `region.rs`, `datafix/`).
DataVersion сохранённого мира поднимается фиксерами до 5023. Отдельного
DataVersion 1.21.11 в этом дереве нет (см. NOTES.md).

Секция чанка 1.21.11 не содержит счётчик жидкостей, который 26.1 добавил после
числа непустых блоков. Перевод: `adapter/translate.rs` модуль `v1_21_11`.
Остальной столбец (heightmap, палитры, свет) совпадает с 26.1.

## Рендер, ввод, аудио

Не зависят от номера протокола, зависят от подготовленных ресурсов 26.3.

- Рендер: `horizon-client-render` (`gfx.rs`, `mesher.rs`, `streaming.rs`, атласы,
  модели из ресурспака).
- Ввод: `horizon-client-input`; на Android ещё `game/touch.rs`, `game/android_input.rs`,
  `game/android_ime.rs`.
- Аудио: `audio.rs` / cpal, на Android AAudio.

Модели блоков и атласы читаются из папки ресурсов игрока, не из APK.

## Android-слой и выбор версии

Сборка без Gradle: `packaging/android/build_apk.sh` (`cargo ndk`, aapt2, zipalign,
подпись). Манифест: `packaging/android/AndroidManifest.xml`. Java только оболочка:
`SetupActivity` (первый запуск), `HorizonActivity` (NativeActivity + IME),
профиль, MSA, импорт модов.

Первый запуск (`crates/horizon-client/src/android_setup.rs`):

1. Версия берётся только из вшитого `research-lock.json` → сейчас всегда 26.3.
2. Качает version JSON, client jar (SHA-1 пина), индекс ассетов и нужные ассеты
   с piston-meta / piston-data. Каждый файл сверяется по SHA-1.
3. Из jar распаковывает то, что можно без Java (`horizon_prepare::device`).
4. Остальное (факты, коллизии, модели сущностей, отчёты data generator) — из
   `horizon-derived.zip`.

Отдельного экрана выбора версии нет. Десктопный лаунчер (`launcher/src/backend.rs`,
`game_version`) тоже читает `research-lock.json` установленной сборки Horizon и
кладёт ресурсы в `.local/horizon-client/<версия>`. Сейчас это тоже 26.3.

## horizon-derived.zip

`packaging/android/make_derived_pack.sh` пакует подготовленную папку
`.local/horizon-client/26.3`, кроме того, что телефон берёт из jar и индекса
ассетов (`horizon_prepare::device::JAR_OUTPUTS` плюс `asset-index.json`).
Телефон берёт zip по `HORIZON_DERIVED_URL` или из `files/horizon-derived.zip`.
Это производное от игры Mojang: в репозиторий и в публикацию не класть.

## Что уже на Rust, что нет

На Rust: протокол 777, адаптер протоколов до 1.20.2 включительно (в том числе
774), рендер, ввод, аудио, чанки, NBT, datafix, геймплей, LAN/сервер, Android
native activity, загрузка файлов Mojang на телефон.

На Java, только на ПК: экспортёры в `mods/horizon/src/test/java/dev/horizonlab/parity`
(их зовёт `horizon-prepare`), тесты MSA (`packaging/android/tests`).
В APK JVM нет.

## Отличия 1.21.11 от 26.3

Пометки: **код** — отличие в этом дереве; **данные** — таблицы/отчёты, которые
генерируются, а не зашиты логикой. Неизвестное не дописано (NOTES.md).

| Тема | Отличие | Пометка |
|---|---|---|
| Протокол | 774 против 777. Handshake/status/login id совпадают. Configuration: у 1.21.11 нет пакета, который у 26.3 идёт как id 10 (`post_effects`); дальше id сдвинуты. Play: часть id сдвинута, часть пакетов 26.3 на 774 отсутствует (`adapter/v1_21_11.rs`) | код |
| Handshake | Клиент пишет 777, адаптер подменяет на `version.protocol()` перед отправкой | код |
| Сжатие, шифрование | Те же кадр, порог и AES/CFB8. От версии не зависят | код |
| Login / configuration layout | Login и команды команды уложены как в 26.1, не как отдельный шаг 1.21.11. Реестра `minecraft:world_clock` в 1.21.11 нет; адаптер синтезирует часы оверворлда | код |
| Play layout | От 26.1 отличаются четыре вещи: секция чанка без счётчика жидкостей; время — три поля (game time, day time, ticking), не список часов; у AgeableMob нет boolean, который 26.1 вставил в entity data на индекс 17; `interact` — один пакет с action, а не отдельные interact/attack | код |
| Реестры и состояния блоков | Другие размеры и id (таблица выше). Перевод — `v1_21_11_ids.rs` | данные |
| Компоненты предметов | До 26.1 записи реестров в компонентах — EitherHolder, сопротивление урону — тег, в компонентах лежат ItemStack, не шаблоны (`adapter.rs`, `BEFORE_26_1`) | код |
| Чанки на диске / NBT | Сетевой столбец переводится. DataVersion 1.21.11 в дереве не записан. Сохранения поднимаются фиксерами к 5023, если версия известна фиксам | данные (не записано) |
| Рендер | Отдельного рендера 1.21.11 нет. Меши, атласы и модели читают ресурсы 26.3. Модели 1.21.11 — другой ресурспак, его надо готовить, не хардкодить | данные |
| Ресурспак | Формат 26.3 — (97, 1). Формат 1.21.11 в дереве не записан | данные (не записано) |
| Выбор версии | И Android, и десктопный лаунчер берут одну версию из `research-lock.json`. Переключателя на 1.21.11 нет | код |

Вывод для плана: отдельный стек пакетов 1.21.11 писать не нужно. Он уже говорит
протоколом 774 через адаптер. Чего нет — собственного мира, реестров и
ресурсов 1.21.11 вместо перевода в 26.3, и выбора этой версии в лаунчере.
