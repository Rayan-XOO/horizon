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

## 4. Архитектура — ждёт подтверждения

Предложен подход (б), см. `STAGE0.md`. Код клиента не начат.
