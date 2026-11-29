# Отчёт сессии

## Сделано

- Разведка: `ARCHITECTURE.md`. Движок — Rust-клиент 26.3 (протокол 777).
  1.21.11 уже есть как адаптер `ServerVersion::V1_21_11` (протокол 774),
  не как второй клиент.
- План: `PLAN.md`. Второй стек пакетов не пишется: он дублировал бы адаптер.
- M1 закрыт тестом `v1_21_11_handshake_login_compression_and_encryption`:
  handshake на проводе — 774, login hello, compression 64, AES/CFB8,
  пакет больше порога доходит. Таблицы id play/configuration сверены с
  `adapter/v1_21_11.rs`. Прогон: `cargo test -p horizon-protocol --lib
  v1_21_11_handshake_login_compression_and_encryption` — ok.
  Handshake 774 добавлен в существующий список версий адаптера.
- `.gitignore`: `keystore`, `keystore.properties` (рядом с `*.jks`, `*.keystore`).
- Манифест: `versionCode` 40, `versionName` 0.4.9. `package` не менялся.

## Не работает / не собрано

- APK не собран. Нет Android SDK/NDK, нет `link.exe` (MSVC), нет
  `KEYSTORE_PATH` / паролей. Подпись не запускалась. Debug APK тоже не собран:
  `packaging/android/build_apk.sh` требует Linux-хост, cargo-ndk и NDK.
- 26.3 в игре не запускался: нет подготовленных ресурсов `.local/` и нет
  устройства. Код пина 26.3 не менялся.
- M2 не начат: нет jar 1.21.11, data generators не запускались. Id не
  выдумывались.
- M3: сетевой перевод чанка уже был и покрыт `a_26_1_chunk_reads_back_as_26_1_s`.
  Нативный формат чанка 1.21.11 на диске не делался.
- M4–M6 не начаты.

## Дальше

1. Подтвердить развилку в `NOTES.md`: вход на сервер 774 ресурсами 26.3
   (адаптер, уже есть) или свой мир с реестрами 1.21.11 (нужен jar игрока
   и Java на ПК).
2. Положить keystore в переменные окружения и поставить Android SDK/NDK,
   затем `PROFILE=release packaging/android/build_apk.sh` и `apksigner verify`.
3. Не публиковать `horizon-derived.zip`.
