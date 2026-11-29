# Вопросы

## 1. DataVersion 1.21.11 — закрыт

`4671`.

Источник: запись `version.json` внутри клиентского jar
(`1.21.11/1.21.11.jar`, zip-entry `version.json`, поле `world_version`).
Классы jar не читались. Это не отчёт data generator: генераторы не
запускались, Java 21 нет.

## 2. Форматы паков 1.21.11 — закрыт

Ресурспак `(75, 0)`, датапак `(94, 1)`.

Источник: тот же `version.json`, объект `pack_version`
(`resource_major` / `resource_minor`, `data_major` / `data_minor`).

## 3. Jar и SHA-1 — частично закрыт

Файлы лежат в `1.21.11/`, не в `.local/1.21.11-source`.

| Что | Значение | Источник |
|---|---|---|
| client sha1 | `ba2df812c2d12e0219c489c4cd9a5e1f0760f5bd` | `1.21.11/1.21.11.json` `downloads.client.sha1` |
| client size | 31152600 | тот же json |
| локальный jar | тот же sha1 и size | SHA-1 файла `1.21.11/1.21.11.jar` |
| server sha1 | `64bb6d763bed0a9f1d632ec347938594144943ed` | `downloads.server.sha1` |
| server url | `https://piston-data.mojang.com/v1/objects/64bb6d763bed0a9f1d632ec347938594144943ed/server.jar` | `downloads.server.url` |
| server size | 56327581 | `downloads.server.size` |
| asset index | id `29`, sha1 `39cafd4fd3edc4a1e3c2f20bd83ea3382dab43f1` | `assetIndex` |
| Java | major 21, component `java-runtime-delta` | json `javaVersion` и `version.json` `java_version` |
| protocol | 774 | `version.json` `protocol_version` (совпадает с адаптером) |
| id / stable | `1.21.11`, stable | `version.json` |
| build_time | `2025-12-09T12:20:42+00:00` | `version.json` |

Серверный jar не скачивался. Data generators не запускались.

Java 21 в системе нет. Есть Java 8 (`1.8.0_503`) и JDK 25
(`C:\Program Files\Eclipse Adoptium\jdk-25.0.4.101-hotspot`).
Генераторы на них не запускались.

## 5. Сверка play-id с `--reports --server`

Команда Java 21, вывод только в `.local/1.21.11-datagen`:

`java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --server --output .local/1.21.11-datagen/server-reports`

`--help` генератора: `--server` значит «включить серверные генераторы», не поднять сервер.
`packets.json` этого прогона побайтно совпал с прогоном `--reports` без `--server` (18374 байта).

Play-id в `crates/horizon-protocol/src/v1_21_11_ids.rs` против этого `packets.json`:
clientbound 139/139, serverbound 66/66, расхождений имён и номеров нет.

Вопрос: отчёт даёт только `protocol_id`. Раскладки полей play-пакетов в нём нет.
Не выводить их из 26.3. Разбор — только по записанному проводу и отдельному тесту.

Прогон 20 с на `127.0.0.1:25566`: `player:Horizon packets:752 keep_alives:1 pings:0`.
Запись: `.local/1.21.11-capture/play.jsonl` (не в git).
Keep-alive id 43, 8 байт `0000000003947029`, ответ id 27 с теми же байтами.
Play ping за эти 20 с сервер не прислал. Обработчик есть, проводом не подтверждён.

`stdout.log`:
`Horizon[/127.0.0.1:42414] logged in with entity id 370`
`Horizon joined the game`
через 20 с `Horizon lost connection: Disconnected` (наш выход, не кик по таймауту).

Обрыв на 20 с закрывал клиент: в записи нет пакета `disconnect`, сервер пишет
`Disconnected`, не причину кика. Пятиминутный прогон (310 с):
`Horizon[/127.0.0.1:16847] logged in` в 12:38:22, `lost connection: Disconnected`
в 12:43:32. Клиент: `keep_alives:20`, `close: client closed after hold`.
Keep-alive: 20 входящих id 43 и 20 ответов id 27 с тем же payload.
Play ping за прогон не пришёл, pong не отправлялся.

## 6. Секции чанка с записи сервера

`v1_21_11_chunks` по `.local/1.21.11-capture-5m/play.jsonl`:
`chunks:213 failed:0 sections:5112 non_empty_blocks:8527316`
`first:0:-1 sections:24`

Буфер секций читается без счётчика жидкостей и кончается ровно на 24 секциях.
Свет: четыре маски как число long и сами long, затем два списка слоёв по 2048 байт.
Проверено на записи: `chunks:213 failed:0 leftover:0`. Формула первого пакета
36+2+13*2050=26688 совпала с хвостом после `ChunkData`. Heightmaps 639, block
entities 535.

## 4. Архитектура — закрыт

Подход (б): два профиля в одном бинаре. Пин `version.rs` остаётся 26.3.
`HORIZON_GAME_VERSION=1.21.11` выбирает `GameProfile::V1_21_11` (протокол 774,
без адаптера). Окно игры пока не переключается: его кодеки всё ещё 777.

## 7. Почему чанки пропадали — закрыт

Повторный вход Horizon не получал `chunk_batch_start`, хотя `game_event` 13
(LEVEL_CHUNKS_LOAD_START) приходил. `set_health` в той записи: health 0.
Сервер не шлёт мир мёртвому игроку. Ответ: `client_command` id 11, action 0
(respawn, тот же varint, что в пине). После этого на 25566:
`chunks:426 failed:0`, keep-alive 1, карта
`.local/1.21.11-world/surface.ppm` (57615 байт). Конфигурация 774 уже
совпадала с `packets.json` (select_known_packs clientbound 14, не 15 как в 26.3).
