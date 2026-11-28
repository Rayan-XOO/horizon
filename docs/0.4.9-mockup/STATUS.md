# STATUS 0.4.9 (отмечай [x] + короткая заметка, коммит на каждый пункт)

- [x] 1. Разобраться в текущем Android лаунчере и игре: карта функций ниже (Java-файлы, что читает игра, чего нет)
- [x] 2. Перенести макет в assets APK (packaging/android/...), WebView-активити лаунчера, мост `Horizon` (Java @JavascriptInterface), сборка APK проходит: `PROFILE=release` собран `target/android/horizon.apk`, только `assets/launcher`
- [x] 3. Вкладка Играть: версия 26.3, ИГРАТЬ, загрузка ресурсов с прогрессом, проверка файлов, derived pack; повторное нажатие во время загрузки не запускает её заново
- [x] 4. Моды: список/установка/удаление .hnmod; после удаления список обновляется, ошибка удаления не маскируется
- [x] 5. Скины: PNG, руки, библиотека, поиск, экспорт PNG/ZIP, сброс; сброс на Стива больше не перезаписывается скином игры
- [x] 6. Профиль: ник + вход Microsoft; ошибка сохранения ника показывается отдельно от успеха
- [x] 7. Настройки: рендер, дальность, FPS, шрифт, раскладка, папка игры; свой шрифт импортируется через пикер и сохраняется между запусками
- [x] 8. Что нового / Список изменений 0.4.9, версия 0.4.9 везде: добавлен `docs/0.4.9-mockup/CHANGES.md`, в HTML больше нет 0.4.7
- [x] 9. [grok, ветка release/0.4.9-crash] ГОТОВО: HorizonActivity в процессе :game, game.running/crash-last.txt, panic hook + Java handler + ApplicationExitInfo для сигналов/OOM (CrashInfo.java, android_crash.rs). Игра в процессе :game, маркеры запуска/выхода, crash report (panic + сигналы + ошибки init)
- [x] 10. [grok] ГОТОВО: CrashActivity.java (окно как crash-dialog.png, RU/EN через Ui.t), возврат в лаунчер, crash-test.txt (panic|error|native) в папке игры. Окно краша как crash-dialog.png при возврате в лаунчер, кнопки работают, отладочный crash-test
- [x] 11. Менеджер раскладок в лаунчере (сохранение JSON на устройстве, импорт/экспорт); ошибка чтения файла раскладки показывается пользователю
- [x] 12. Игра применяет выбранную раскладку (сенсорный оверлей); проверено: адаптер пишет `touch_layout_v2.json`/`touch_buttons.json`, игра читает их из каталога игры
- [x] 13. Десктоп: окно краша в launcher/ при ненулевом коде выхода; кнопки окна переведены через `tr`
- [x] 14. Финальная сборка PROFILE=release APK без HORIZON_DEFAULT_GAME_VERSION, без ассетов Mojang; список изменений в docs/0.4.9-mockup/CHANGES.md: APK собран повторно, в нём только `assets/launcher` и версия 0.4.9
- [x] 15. Язык RU/EN: переключатель в настройках, все строки лаунчера и окна краша в двух языках: добавлены недостающие словари, статический аудит строк пустой
- [x] 16. Графические настройки в лаунчере (несколько параметров), игра их применяет: пресеты пишут все параметры в `options.txt`/`horizon-graphics.txt`, ручная правка помечает пресет как `custom`
- [x] 17. Анимации из макета сохранены/повторены, нажатия на тач-экране, проверка на телефонном портрете и горизонтали: CSS макета совпадает, добавлена анимация прогресса и viewport для WebView, APK пересобран

## Карта функций

### Текущий Android-лаунчер (`packaging/android/java/dev/horizonlab/horizon/`)
| Файл | Что делает | Есть в макете? |
|---|---|---|
| `SetupActivity.java` | Первый запуск: `nativeReady`/`nativeStatus`, экран загрузки ресурсов (скачивание 26.3, derived pack, прогресс), затем `launch()` → `ProfileActivity` | Да: «Играть» + прогресс + «Требуется проверка» |
| `SetupService.java` | Foreground-сервис, держит загрузку в фоне; уведомление с прогрессом | Нет отдельного экрана (встроено в «Играть») |
| `ProfileActivity.java` | Старый «лаунчер» в одну панель: ник, скин (SkinView), руки, вход Microsoft (Msa), Turnip, вырез, моды, папка игры, логи, бета-вкладка | Нет: макет разносит это по вкладкам Профиль/Скины/Настройки/Моды |
| `SkinView.java` | Рисует скин 16×32 из PNG (фронт) | Нет: макет использует 3D-подобное превью из canvas |
| `Msa.java` | Вход Microsoft: WebView-код → Xbox/XSTS/Minecraft токены, обновление, `horizon-player.txt` | Да: «Войти через Microsoft» |
| `MsaLoginActivity.java` | WebView на login.live.com | Да: за кнопкой входа |
| `ModImportActivity.java` | Установка `.hnmod`/`.hmod` в `mods/`/`horizon-mods/` | Да: вкладка «Моды» |
| `Storage.java` | Папка игры: `Android/data` или `Horizon/` в корне, перенос, права | Да: «Папка игры» в настройках |
| `LogShare.java` | ZIP логов/крашей + шаринг/DocumentsProvider | Частично: кнопка «Открыть папку логов» в окне краша |
| `HorizonActivity.java` | NativeActivity игры + мост клавиатуры; `quit()`/`onDestroy` → `System.exit` | Да: кнопка ИГРАТЬ (запуск) |
| `Turnip.java` | Свой Vulkan-драйвер (экспериментально) | Нет в макете (оставляем в настройках как есть) |
| `Ui.java` | Стиль нативных экранов (кнопки/панели/панорама) | Заменяется HTML/CSS макета |
| `HorizonDocumentsProvider.java` | Файлы папки игры в системном «Файлы» | Да: «Открыть папку» |

### Игра (Rust, что читает лаунчер)
| Данные | Где читается |
|---|---|
| Ник | `horizon-player.txt` (`offline_name.rs`) |
| Скин + руки | `horizon-skin.png` (64×64/64×32), `horizon-skin.txt` `model:slim|classic` (`game/local_skin.rs`) |
| Папка игры | `home-path.txt` (`android_main.rs::shared_home`) |
| Ресурсы/готовность | `resources/horizon-resources.json` + `facts.json` (`android_setup.rs::ready`) |
| Моды | `mods/` (`.hnmod`), `horizon-mods/` (`.hmod`), `horizon-mods.txt` (`mod_list.rs`) |
| Графика: API | `horizon-graphics.txt` `graphicsApi:` (`graphics.rs`), `graphicsApi` в `horizon-graphics.txt` |
| Графика: FPS/дальность | `options.txt` `maxFps`, `renderDistance` (`options_file.rs`) |
| Раскладка сенсора | `touch_layout_v2.json` (`game/touch.rs::TouchLayout`), свои кнопки `touch_buttons.json` |
| Краш-отчёты | `crash-reports/crash-*.txt` (`crash.rs::Report::text`/`save`) |

### Чего нет и что добавляем в 0.4.9
- WebView-лаунчер по макету (вкладки, боковая панель, нижняя навигация) — новый `LauncherActivity` + `assets/launcher/`.
- Мост `Horizon` (`@JavascriptInterface`): профиль, скин, моды, настройки, ресурсы, версия, папка, раскладки, запуск.
- Процесс игры `:game` + маркеры `launch.pending`/`clean exit` + окно краша.
- Библиотека раскладок в лаунчере + нативное применение выбранной раскладки в игре.
- Версия 0.4.9 везде (манифест, `horizon-android` Cargo, тексты).

- [x] 18. Хранение: ассеты приватно / .nomedia, текстуры не в галерее; в общую папку только saves/resourcepacks/shaderpacks/mods/screenshots/logs: ресурсы остаются в приватной папке, переносятся только пользовательские файлы, общая папка помечена `.nomedia`
- [x] 19. Импорт/экспорт/удаление миров из лаунчера: импорт ZIP и папки, экспорт ZIP в `Download/Horizon`, переименование и удаление через мост
- [x] 20. Бинд клавиш (Tab и др.), геймпад, мультитач, свайп сквозь кнопку: кнопка может нажимать клавишу, действие игры (key.playerlist) или кнопку мыши, привязки геймпада и сброс в редакторе
- [x] 21. Моды через лаунчер: пикер .hnmod/.hmod, вкл/выкл/удалить, рабочая "открыть папку": пикер в лаунчере принимает .hnmod/.hmod/.hshader/zip и раскладывает по папкам, вкл/выкл через horizon-mods.txt, удаление, «Открыть папку» открывает папку игры через DocumentsProvider
- [x] 22. Шейдеры: установка с сайта/файла (GH #26): ModImportActivity ставит .hshader и zip с shaders/ в shaderpacks, ресурспак в resourcepacks (патч GH #26), фильтры манифеста на .hshader/.zip
- [x] 23. Онбординг без ПК + понятная ошибка Permission denied: загрузка ресурсов и импорт horizon-derived.zip из лаунчера без ПК; при Permission denied/EACCES/EROFS понятное RU/EN сообщение: что выбрать в «Папка игры» и куда положить zip
- [x] 24. [grok] ГОТОВО: при panic в кадре игра сохраняет мир (save_game_with(true), игрок и вещи в level.dat/playerdata) до выхода (game/autosave.rs guard_panics); в окне краша строка «Мир сохранён». Автосейв перед крашем, сохранение точки выхода и вещей
- [x] 25. Скрыть навбар / вырез в настройках: панель «Экран» в настройках лаунчера: «Скрывать панель навигации в игре» (navbar.txt, HorizonActivity) и «Вырез экрана» (cutout.txt), RU/EN
- [x] 26. Лимит FPS выше 60, дальность, LOD, пресеты в лаунчере: лимит FPS 60/90/120/144/240/без ограничения пишет maxFps и targetFps, дальность, LOD и пресеты уже в лаунчере (пп. 7, 16)
- [ ] 27. x86_64 Android сборка (Chromebook)
- [ ] 28. Выбор раскладки при запуске игры (+ запомнить выбор)
- [ ] 29. Крестик в поиске инвентаря (тач)
