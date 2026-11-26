# Моды для Android / Mods on Android

[Русский](#русский) · [English](#english)

## Русский

### Что можно и что нельзя

Обычный `.hnmod` с ПК - это **исходники**: патчи horizon-mixins, которые лаунчер вшивает в исходный код игры и
компилирует. На телефоне компилятора нет, поэтому **такой мод на Android не запустится**. На Android работают
только моды с **готовой библиотекой** (`.so`) под `aarch64-linux-android`, написанные на небольшом C ABI
`horizon-native-abi` или на Rust SDK `horizon-mod-sdk`. Один `.hnmod` может содержать и исходники для ПК, и библиотеку для Android.

### Шаг 1. Инструменты (один раз)

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk
# Android NDK: через Android Studio (SDK Manager → NDK) или с developer.android.com/ndk
export ANDROID_NDK_HOME=/путь/к/android-ndk
git clone https://github.com/Rayan-XOO/horizon && cd horizon && git checkout android-port
cargo install --path crates/cargo-horizon-mod
```

### Шаг 2. Создайте крейт

```sh
cargo new --lib my-mod && cd my-mod
```

`Cargo.toml`:

```toml
[package]
name = "my-mod"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
horizon-native-abi = { git = "https://github.com/Rayan-XOO/horizon", branch = "android-port" }
# или path = "../horizon/crates/horizon-native-abi"

[profile.release]
strip = true
panic = "unwind"
```

Для мода на SDK используйте `horizon-mod-sdk` версии 0.4 из `crates/horizon-mod-sdk` в том же исходном дереве.
Пример показывает анимацию руки и предмета. [mods/first-person-demo](../mods/first-person-demo)

### Шаг 3. `horizon-native.json`

Рядом с `Cargo.toml`:

```json
{
  "schema": 1,
  "id": "my_mod",
  "version": "0.1.0",
  "game": "26.3",
  "horizon": "<40-символьный хеш коммита Horizon>",
  "mixins": "0000000000000000000000000000000000000000"
}
```

`id` - латиница, цифры и `_`. Поле `binaries` заполнит сборщик сам.

### Шаг 4. Код

`src/lib.rs` (это `mods/hello-android`):

```rust
use horizon_native_abi::{Host, NativeMod, State, export_mod};

struct Hello { presses: u32 }

impl NativeMod for Hello {
    fn new(host: &mut Host) -> Self {
        host.log("hello from a prebuilt mod");
        Hello { presses: 0 }
    }
    fn hud(&mut self, host: &mut Host, game: &State) {
        if game.in_world {
            host.hud_line("Hello Android", 0xFFFF55);
            host.hud_line(&format!("{:.1} {:.1} {:.1}", game.x, game.y, game.z), 0xFFFFFF);
        }
    }
    fn key(&mut self, _host: &mut Host, key: &str, pressed: bool) {
        if pressed && key == "key.keyboard.h" { self.presses += 1; }
    }
    fn command(&mut self, host: &mut Host, command: &str) -> bool {
        if command != "hello" { return false; }
        host.chat(&format!("Hello from Android! H pressed {} times.", self.presses));
        true
    }
}

export_mod!(Hello);
```

Все методы, кроме `new`, необязательны. Паника внутри мода не роняет игру.

### Шаг 5. Сборка

```sh
cargo horizon-mod android                          # -> target/horizon-mod/my_mod.hnmod
cargo horizon-mod android --bundle my-mod.hnmod    # добавить .so в уже готовый ПК-бандл
cargo horizon-mod android --lib libmine.so         # упаковать .so, собранную иначе
```

Внутри выполняется `cargo ndk -t arm64-v8a -P 26 build --release`, библиотека кладётся в
`bin/aarch64-linux-android/lib<id>.so`, заполняется `binaries`, бандл проверяется.

### Шаг 6. Установка на телефон

- Откройте или «Поделитесь» файлом `.hnmod` с Horizon, или **Профиль → Установить мод**; либо
- скопируйте файл в `Android/data/dev.horizonlab.horizon/files/mods/`.

Перезапустите игру. **Настройки → Моды** - список модов, там же включение/выключение. Если у мода нет
Android-библиотеки, там будет написано почему он не работает. Проверка: зайдите в мир, вверху слева появится
«Hello Android», в чате `/hello`.

### Доступный API (ABI 5 и SDK 0.4)

- Колбэки мода: `tick` (каждый тик клиента), `hud` (каждый кадр HUD, не при F1), `key` (клавиша/кнопка мыши по
  ванильному имени, напр. `key.keyboard.h`), `command` (команда чата без `/`; вернуть `true`, если обработана).
- `Host`: `log`, `chat` (строка в чат), `hud_line(text, rgb)` (строка в блоке мода слева сверху, только в
  `hud`), `data_dir()` (своя папка мода для файлов).
- `State`: `in_world`, `playing`, `x`, `y`, `z`, `yaw`, `pitch`, `ticks`.
- ABI 2: `Host::set_option(key, value)` - опции игры, которыми управляет мод, пока он включён: `entity_culling` (`off`, `sync`, `async`; действует, пока своя настройка игрока выключена) и `hide_occluded_name_tags` (`true`/`false`). Пример - `mods/entity-culling`.
- ABI 3: `Host::run_command(cmd)` - команда от имени игрока (на сервере отправляется как набранная), и в `State`: `aim_hit`/`aim_block`/`aim_point` (блок по взгляду до 200 блоков), `min_y`, `dimension`.
- ABI 4: **SDK-моды** (`crates/horizon-mod-sdk`). Мод на полном SDK Horizon (`input`, `ui`, `render`, `world`, `atlas`, `hud`, `storage`) собирается как `.so` и экспортирует `horizon_sdk_entry` (это делает `horizon_mod_sdk::export_mod!`). Всё своё мод несёт в `.hnmod`: свои шейдеры (WGSL post pass с параметрами и данными, рисуется поверх мира, читает цвет, глубину, камеру и текстуры блоков), звуки, предметы, модели, текстуры и язык (`horizon-mod.toml`, `assets/`, `data/` в том же файле), свой экран (квады, спрайты, предметы, текст, клики и ввод), HUD-панель, тряску камеры, клавиши, толчок/перенос игрока и правку мира напрямую (`world.edit-blocks`, высоты, чтение колонок). Игре для нового мода ничего менять не нужно. Пример - `mods/orbital-laser` (оригинальный Orbital Laser 0.5.10, собранный из исходников без изменений). Работа с миром идёт через сервер одиночной игры и требует уровня оператора 4 (читы включены).
- SDK 0.3 (wire 1, ABI 4 прежний: старые `.hnmod` грузятся и работают как раньше) добавляет сетевые возможности для HUD и чат-модов. `game::latency()` отдаёт пинг игрока до сервера в мс (как строка ping в F3 и Tab), пока сервер не пришлёт свою пробу значения нет; `net::latency_history()` отдаёт последние замеры этого пинга в мс от старого к новым (до 240, тот же журнал, что рисует график F3+3): игра запрашивает пробу и при закрытом графике, так что мод видит историю сразу после входа, а без сервера список пуст; `chat::tell(target, text)` пишет от имени игрока (строка с `/` выполняется как команда, `target` шлёт то же одному игроку через `/tell`), `chat::client(text)` добавляет строку только в собственный чат; `net::available()` сообщает, принимает ли сервер сообщения mod-ов, `net::send(channel, data)` шлёт их серверной половине через `horizon:mod_net`, `net::send_raw(channel, data)` шлёт обычный plugin channel пакет любому серверу; `clipboard::get()` читает системный буфер обмена так же, как его вставляет Ctrl+V (текст, скопированный в игре или в любом другом приложении; пусто, если буфер недоступен), `clipboard::set(text)` копирует свой (как Ctrl+C). SDK 0.4 также даёт моду увидеть исходящую строку чата до отправки: верните `true` из `Mod::wants_player_chat`, затем переопределите `Mod::player_chat(text)` и ответьте через `chat::intercept` - `chat::Action::Send` (без изменений), `Cancel` (строка не уходит) или `Replace(text)` (уходят другие слова). Это включается необязательным экспортом `horizon_sdk_wants_player_chat`, поэтому мод без переопределения ничего не стоит, а старые моды такой вызов не получают. `net::players()` читает список игроков сервера из таб-листа (имя, UUID, режим игры, пинг и признак локального игрока) в порядке вкладок; поле `display_name` каждой записи отдаёт заданное сервером имя в таб-листе (ранг, цвет) обычным текстом, `None`, если сервер его не шлёт или версия игры поддерживает только исходный запрос списка; `net::tab_header()` и `net::tab_footer()` отдают заголовок и подпись этого таб-листа, которые задаёт сервер, обычным текстом; `net::server_brand()` отдаёт строку бренда сервера (её присылает сервер: "vanilla", "Paper", имя прокси). `net::server_address()` отдаёт адрес, к которому подключён игрок (`host` или `host:port`, как в списке серверов); в одиночной игре и без сервера строка пустая. `net::server_links()` отдаёт ссылки, которые сервер опубликовал на этом соединении (`ServerLinks`), в порядке отправки, тот же список, что открывает кнопка "Ссылки сервера..." в меню паузы: для каждой ссылки `ServerLink` есть `label` - подпись так, как её рисует игра, обычным текстом (встроенное имя известного типа, например `Bug Report` или `Community Guidelines`, либо своя подпись сервера), `kind` - id известного типа из десяти встроенных (`ServerLinks.KnownLinkType`) или `None` для своей подписи, и `url` - адрес `http`/`https`, уже прошедший проверку игры, так что мод может показать его в своём меню; без сервера или если сервер ничего не слал список пустой. `net::channels()` отдаёт plugin-каналы, которые сервер зарегистрировал на соединении (`minecraft:register`, снимаются `minecraft:unregister`, тот набор, что объявляют Bukkit, Fabric и прокси), в порядке регистрации и с именами вида `namespace:path`, чтобы вызывающий `net::send_raw` знал, какие каналы сервер уже принимает; без сервера за игроком список пустой. `net::entities()` отдаёт все сущности, которые сервер добавил в уровень клиента и ещё ведёт, по возрастанию id, поэтому чтение стабильно между кадрами: у каждой `Entity` есть сетевой `id`, тип (`kind`, например `minecraft:zombie` или `minecraft:item`), `position`, которую сервер прислал последней (позицию отрисовки клиент сглаживает отдельно), и заданное сервером имя `name` обычным текстом (из `SetEntityData`, у именованного моба, питомца или серверного NPC; `None`, пока имя не задано и после его снятия); так радар, полоса здоровья над мобом или список группы читают посланное сервером, не угадывая по рисунку. Без сервера за игроком список пустой. `net::boss_bars()` отдаёт полосы боссов, которые клиент показывает игроку по пакетам сервера, в порядке добавления: имя обычным текстом, прогресс 0..1 (сглаженный, как рисует HUD), цвет (`pink`, `blue`, `red`, `green`, `yellow`, `purple`, `white`) и стиль (`progress`, `notched_6`, `notched_10`, `notched_12`, `notched_20`); без полос список пустой. `net::titles()` отдаёт заголовок, подзаголовок и строку над хотбаром (action bar), которые сейчас рисует клиент по пакетам сервера (`title`, `subtitle`, `/title actionbar`), обычным текстом; поле `None`, когда там ничего нет или время вышло. `net::server_info()` отдаёт настройки сервера для этого игрока в одном вызове: уровень прав (0..4, как `/op`), сложность (0 мирная .. 3 тяжёлая) и заперта ли она, а также границу мира (`center`, `size` сейчас, `target_size` и `remaining_ticks` в текущем изменении, `status` - `stationary`, `growing` или `shrinking`); без мира за игроком (титул, меню) возвращается `None`. `net::connection()` отдаёт живые параметры соединения, на котором сидит игрок, для HUD сервера или переподключения: дистанцию видимости сервера в чанках, его дистанцию симуляции в чанках и включает ли он проверку подписи чата (клиента с неподписанным чатом он выкидывает); на собственном серверном потоке мира и без удалённого соединения возвращается `None`. `net::scoreboard()` отдаёт сайдбар-скоринг, который HUD показывает справа (`None`, если он не отображается): название цели и её строки обычным текстом (`name`, `score`), уже отсортированные по убыванию очков, скрытые держатели пропущены, не больше 15 строк как в ваниле, с учётом сайдбара команды игрока, как у HUD. `net::teams()` отдаёт команды скоринга (`/team`), которые задал сервер, в порядке добавления: имя, отображаемое имя, цвет (имя в реестре, например `red`, или `None`), префикс и суффикс обычным текстом и список участников; так мод читает ранг и цвет, которыми сервер красит ники, не угадывая по таб-листу. `net::objectives()` отдаёт все цели скоринга, которые сервер задал клиенту, в порядке скоринга: имя, заголовок обычным текстом и слот показа (`sidebar`, `list`, `below_name`, `sidebar.team.<цвет>`) или `None`, если цель нигде не рисуется; `net::objective_scores(name)` отдаёт строки одной цели по её имени, отсортированные как сайдбар (по убыванию очков, затем по имени), скрытые держатели `#...` пропущены, `None`, если такой цели нет (без потолка в 15 строк), так HUD-мод читает данные сервера по имени цели, а не только показанный сайдбар. Плагин-сообщения от сервера моду тоже доступны: верните `true` из `Mod::wants_plugin_messages` (необязательный экспорт `horizon_sdk_wants_plugin_messages`), и игра вызовет `Mod::plugin_message(channel, data)` для каждого входящего `CustomPayloadPacket` на любом сервере, ванильном тоже; собственные каналы Horizon (`horizon:*`) до мода не доходят. Ответ серверной половины своей клиентской на собственном канале мода `mod_id:name` (`native_net_send_to_player`, ответ на `net::send`) доходит до клиента так же, как `Mod::plugin_message`, поэтому мод может послать своей серверной половине и услышать ответ. Серверная половина SDK-мода слышит обычные plugin-пакеты от игроков: верните `true` из `Mod::wants_server_plugin_messages` (необязательный экспорт `horizon_sdk_wants_server_plugin_messages`), затем переопределите `Mod::server_plugin_message(player, channel, data)`, где `player` - UUID игрока как u128; служебные каналы Horizon (`horizon:*`) до мода не доходят. Ответить одному игроку можно через `net::send_to_player(player, channel, data)`: это обычный clientbound `ClientboundCustomPayloadPacket` с каналом `namespace:path` и данными до 1 МиБ, который клиентская половина мода увидит как `Mod::plugin_message`. `net::server_players()` отдаёт список игроков, которые сейчас подключены к серверу, в том порядке, в каком их держит сервер: uuid (тот же, что даёт `server_plugin_message` и принимает `send_to_player`), имя профиля, пинг по keep-alive, режим игры, измерение и уровень прав. В клиентском окне список пуст; старый хост, который не знает этой выборки, тоже отдаёт пустой список. `net::block_id(x, y, z)` называет блок в одной загруженной позиции (`Block { id, state }`, например `minecraft:stone` и числовой state), чтобы мод понимал, на что смотрит или на чём стоит игрок, без обхода всего мира; вне загруженных чанков, дальний рельеф в том числе, возвращается `None`. `world::biome(x, y, z)` называет биом в одной загруженной позиции по его id в реестре (`minecraft:plains`, `minecraft:badlands`, та же кварт-ячейка, что рисует клиент), чтобы мод-биомометр, миникарта или подкраска листвы знали место без догадок; биомы сервера приходят вместе с данными чанка, поэтому вызов работает и на собственном мире, и на сервере, а вне загруженных чанков возвращается `None`. `game::weather()` отдаёт погоду уровня игрока такой, какой её задаёт сервер (`/weather` или его собственный цикл): логические `raining` и `thundering` и уровни `rain` и `thunder` 0..1 (`Level.isRaining`, `getRainLevel`, `getThunderLevel`), чтобы HUD погоды или строка фазы луны читали её без догадок; без мира за игроком возвращается `None`. `world::time_since_rest()` отдаёт, сколько игрок не спал, в игровых тиках (`ServerPlayer.timeSinceRest`, статистика `time_since_rest`), чтобы HUD фантомов или сна читал это напрямую; без мира за игроком или до получения статистики возвращается `None`. `game::hud_visible()` сообщает, рисуется ли обычный HUD (хотбар, здоровье, чат, сайдбар, таб-лист и прочее): `false`, пока его скрывает F1 (`Options.hideGui`); `game::debug_screen()` сообщает, показан ли экран отладки F3; `net::tab_list_visible()` сообщает, поднят ли сейчас таб-лист сервера (тот же, что читает `net::players`), по тому же правилу, что и HUD каждый кадр: клавиша списка удерживается, F1 HUD не скрывает, а в одиночной игре есть другой игрок в списке или сайдбар в слоте `list`. `game::hud_visible` и `net::tab_list_visible` - состояние кадра, по нему мод может включать свои оверлеи, не угадывая по вводу. `hud::hud_layers()` отдаёт те же слои обычного HUD, что игра рисует в этом кадре, в порядке `VanillaLayer::ALL`, чтобы мод повторял её видимость, а не угадывал: при F1 (`Options.hideGui`) список пуст, у наблюдателя остаётся только полоса босса, опция чата решает про чат, а цель, заголовок или полоса босса попадают в него только пока показываются; слои, скрытые через `hud::hide_layer` запущенного мода, отсюда тоже пропадают. Без мира за игроком список пуст, `VanillaLayer::from_id` называет слой по id `gui_layer`. `game::stat(kind, key)` читает одну статистику игрока по её типу и ключу (`minecraft:custom`/`jump`, `minecraft:mined`/`minecraft:stone`, `minecraft:killed`/`minecraft:zombie`), как её показывает экран статистики и читает `/scoreboard`; короткие `custom` или `jump` означают `minecraft:`-вариант, `None` - статистика ни разу не считалась или за игроком нет мира. `net::tab_players()` отдаёт таб-лист ровно в том порядке и виде, в каком его рисует оверлей: строки в `PlayerTabOverlay` порядке (список выше, наблюдатели ниже, затем имя команды и имя профиля без учёта регистра, не больше 80), имя как оно нарисовано с префиксом и суффиксом команды (`getNameForDisplay`), имя команды, признак наблюдателя и порядок строки, который задаёт сервер (`list_order`, большее число рисуется выше; `0`, если сервер его не шлёт и если игра отвечает только исходным запросом таб-листа); пусто, пока список опущен или сервера нет, тем самым он отличается от `net::players`, который читает исходный список сервера. `net::tab_rows()` отдаёт те же строки таб-листа в том же порядке уже готовыми для отрисовки: нарисованное имя, признак наблюдателя, пинг, спрайт иконки пинга (`icon/ping_5`, `icon/ping_unknown`), рисуется ли голова и её спрайт лица, и колонку очков цели из слота `list` (`ScoreCell`: отформатированный текст или число для цели-сердечек, `None` у наблюдателя и без цели в слоте). Мод, который прячет ванильный таб-лист через `hud::hide_layer(VanillaLayer::TabList)`, рисует эти строки обратно тем же видом. SDK 0.4 даёт моду скрыть один слой обычного HUD на кадр, чтобы нарисовать на его месте свои полосы, список или чат: `hud::hide_layer(VanillaLayer::ScoreboardSidebar)` (или `BossOverlay`, `Chat`, `Crosshair`, `Effects`, `Hotbar`, `PlayerHealth`, `TabList`, `Title`); `hud::show_layer` включает слой обратно в том же кадре. Вызывать каждый кадр из `Mod::frame`; кадр без вызова снова рисует слой, и запущенный мод, который его скрыл, важнее мода, который его показывает. Через путь модов идут только эти слои; те же id доходят до нативных хуков `native_gui_layer_pre`/`post`. Входящий чат мод получает, если зарегистрирует его в `init` через `Registration::on_chat()`: тогда игра вызовет `Mod::chat(text)` для каждой строки, которая вот-вот покажется в чате игрока (текст уже с ником отправителя, после ванильных и нативных модов), на любом сервере и в одиночной игре. Вызов только читающий: через `Mod::chat` строку изменить или отменить нельзя (для этого есть `Mod::incoming_chat` ниже, `Mod::player_chat` для исходящих и нативный хук `client_chat_received`); мод, не зарегистрировавший `on_chat`, этих вызовов не получает. Чат-моду, которому нужен не только текст, достаточно вернуть `true` из `Mod::wants_chat_info` (необязательный экспорт `horizon_sdk_wants_chat_info`): тогда игра вызовет `Mod::chat_info(line)` с тем же текстом и тем, что ваниль знает о строке, - `system` (служебное сообщение сервера или игры, не игрок), `overlay` (рисуется в action bar), `sender` (UUID сказавшего игрока в обычной форме с дефисами, пусто для служебной строки и неизвестного отправителя) и `chat_type` (имя типа чата в реестре, например `minecraft:chat` или `minecraft:msg_command_incoming`). Этот opt-in отдельный от `on_chat`, поэтому мод, которому нужен только текст, по-прежнему ничего лишнего не платит. Мод, который хочет изменить или скрыть входящую строку до показа, возвращает `true` из `Mod::wants_incoming_chat` (необязательный экспорт `horizon_sdk_wants_incoming_chat`): тогда игра вызовет `Mod::incoming_chat(text)` с показанным обычным текстом уже после ванильных и нативных модов, и мод ответит через `chat::intercept` - `Cancel` прячет строку, `Replace(text)` показывает вместо неё эти слова обычным текстом (как и у исходящей замены, цвета исходной строки теряются). Решает последний ответивший мод, а мод без ответа строку не трогает; это входящая пара `Mod::player_chat`, и opt-in нужен по той же причине. Мод, который следит за соединением, возвращает `true` из `Mod::wants_disconnect` (необязательный экспорт `horizon_sdk_wants_disconnect`): тогда игра вызовет `Mod::disconnect(reason)`, когда игрока выкидывает с сервера (кик, обрыв сети, перезапуск сервера), где `reason` - сообщение сервера обычным текстом, пусто, если его не было. Для добровольного выхода и закрытия мира одиночной игры вызов не приходит; вызов только читающий, мод может записать причину или закрыть свой HUD. `net::chat_rows()` отдаёт строки, которые сейчас показывает окно чата, от старых к новым (сверху вниз, как их рисует чат): каждая `ChatRow` несёт обычный текст строки (имя отправителя уже спереди) и источник `ChatSource` - `Player` (речь игрока), `Server` (служебная строка сервера или игры) или `Client` (своя строка клиента, которую не прячет настройка чата). Берутся не больше 100 последних строк, проходящих фильтр настройки чата (`visibleMessagesFilter`), чтобы мод, скрывший чат через `hud::hide_layer(VanillaLayer::Chat)`, нарисовал те же строки в том же порядке; при настройке чата Hidden слой не рисуется и список пуст.

- SDK 0.4 добавляет `net::register_channel(channel)` и `net::unregister_channel(channel)` (для нескольких каналов - `register_channels` и `unregister_channels` со срезом имён). Они отправляют серверу пакет `minecraft:register` или `minecraft:unregister` с именами `namespace:path`, разделёнными байтом 0, как это делают клиенты Bukkit и Fabric: сервер и его моды узнают, на каких каналах мод ждёт ответ через `net::send_raw`. Имя может быть до 256 байт и не в пространстве `horizon`; без сервера, с пустым списком или с плохим именем вызов возвращает `false` и ничего не отправляет. Старые моды wire v1 не меняются: пакеты идут через уже существующий `net::send_raw`.
- SDK 0.4 добавляет `net::player_channels(uuid)` для серверной половины мода: список plugin-каналов, которые клиент одного игрока объявил через `minecraft:register` и не отозвал, в порядке регистрации. UUID тот же, что у `net::server_players()` и `Mod::server_plugin_message`; в клиентском окне и на старом хосте список пуст.
- SDK 0.4 добавляет `net::send_to_players(players, channel, data)` и `net::broadcast_to_players(channel, data)` для серверной половины мода: первый шлёт один и тот же plugin-пакет каждому UUID из среза (повторы отбрасываются), второй - всем игрокам из `net::server_players()` в порядке сервера. Каналы `namespace:path`, не в пространстве `horizon`, и не больше 1 МиБ; пустой список, плохое имя или клиентское окно дают `false` без пакета. Оба вызова используют уже существующий ответ хоста `send_to_player`, поэтому версии ABI и wire не меняются, а старые моды работают как раньше.
- SDK 0.3 добавляет позы от первого лица: `render::hand_pose(Hand::Main` или `Hand::Off`, `[x, y, z, pitch, yaw, roll, scale]`) двигает руку, пустую кисть и предмет в этой руке, а `render::item_pose(...)` двигает только предмет поверх позы руки. Координаты в блоках, углы в градусах, масштаб множителем. Позу нужно задавать каждый кадр из `Mod::frame`; кадр без вызова возвращает ванильную позу. Значения вне допустимого диапазона заменяются исходными. Старые моды ABI 4 / wire v1 работают без изменений.

- SDK 0.4 добавляет `render::arm_pose(Hand::Main` или `Hand::Off`, `[x, y, z, pitch, yaw, roll, scale]`): дополнительная поза только для пустой руки и рук, держащих карту, поверх позы этой руки. Предмет продолжает использовать позу руки. Значения и сброс каждый кадр такие же, как у `hand_pose`. Старые моды ABI 4 / wire v1 работают без изменений.
- SDK 0.4 добавляет `render::hand_visible(Hand::Main` или `Hand::Off`, `false`) на кадр: игра не рисует руку, пустую кисть, предмет и карту в этой руке, чтобы мод нарисовал свою модель. Вызов с `true` возвращает ванильную руку. Вызов нужно повторять каждый кадр из `Mod::frame`; кадр без вызова показывает руку. Скрытие действует вместе с позами, старые моды ABI 4 / wire v1 работают без изменений.
- `render::entity_outline(id, Some(color))` задаёт свечение одной сущности на кадр, `None` снимает его.
- SDK 0.3 добавляет метки на мире на кадр: `render::block_highlight(pos, argb, width)` рисует контур одного блока по форме его выделения, ширина ограничена 0.5..4 пикселя; `render::light_marker(pos, block, sky)` показывает числа block light и sky light у блока рядом с теми, что рисует F3. Значения света больше 15 уменьшаются до 15, вызов без обоих чисел ничего не рисует. Метки нужно задавать каждый кадр из `Mod::frame`; на один мод действует предел 64 контура и 64 числа света за кадр. Старые моды ABI 4 / wire v1 работают без изменений.
- SDK 0.3 добавляет имя сущности и частицы на кадр: `render::name_tag(id, Some(visible), Some(text))` показывает или скрывает табличку и меняет её текст, вызов с обоими `None` ничего не меняет, текст обрезается до 256 символов. `render::particle("mymod:spark", at, velocity)` создаёт одну частицу из `assets/mymod/particles/spark.json` внутри `.hnmod`; имя имеет вид `namespace:path` и не длиннее 128 байт, координаты и скорость должны быть конечными. На мод не более 32 частиц за кадр. Старые моды ABI 4 / wire v1 работают без изменений.
- SDK 0.3 добавляет `render::entity_scale(id, Some(factor))`: размер модели сущности меняется только в отрисовке, множитель ограничен 0.01..100, `None` возвращает ванильный размер, нечисловые значения игнорируются. Размеры, столкновения и состояние на сервере не меняются.
- SDK 0.4 добавляет `render::item_part_pose(hand, layer, pose)`: дополнительная поза одного слоя модели предмета в руке от первого лица. Слой задаётся номером с нуля в порядке отрисовки слоёв: основная модель, затем её вложенные части и наложения. `pose` - `[x, y, z, pitch, yaw, roll, sx, sy, sz]` в единицах модели, градусах и множителях размера; поза складывается со преобразованием самого слоя, поэтому можно двигать часть предмета, не трогая остальные. Номера от 32 и больше игнорируются. Позу нужно задавать каждый кадр из `Mod::frame`; кадр без вызова оставляет ванильную позу. Старые моды ABI 4 / wire v1 работают без изменений.
- SDK 0.4 добавляет `render::entity_tint(id, Some(color))`: цвет тела и слоёв модели одной сущности задаётся как `0xAARRGGBB`, альфа становится альфой модели, `None` возвращает ванильные цвета. Цвет задаётся каждый кадр; размеры, столкновения и состояние на сервере не меняются.
- SDK 0.4 добавляет `render::entity_layer(id, model, texture, color, full_bright)`: поверх модели сущности рисуется ещё один слой с её позой. `model` и `texture` не длиннее 128 байт, `color` имеет вид `0xAARRGGBB` или `None` для белого, `full_bright` убирает затемнение. Слои задаются каждый кадр из `Mod::frame`; на мод действует предел 16 слоёв за кадр. Размеры, столкновения и состояние на сервере не меняются.
- SDK 0.4 добавляет `render::entity_part_pose(id, part, pose)`: дополнительная поза одной части модели сущности, например `head`, `right_arm` или `left_leg`, поверх её ванильной анимации и анимации пака. `pose` - `[x, y, z, pitch, yaw, roll, sx, sy, sz]` в единицах модели, градусах и множителях размера. Позу нужно задавать каждый кадр из `Mod::frame`; кадр без вызова оставляет ванильную позу. Значения вне диапазона или нечисловые заменяются исходной позой этой части. На мод действует предел 64 сущности по 32 части каждой за кадр. Размеры, столкновения и состояние на сервере не меняются, старые моды ABI 4 / wire v1 работают без изменений.
- SDK 0.3 добавляет второй проход: `render::set_hand_post` вместе с `set_hand_post_params`, `set_hand_post_data` и `clear_hand_post`. Он рисуется после руки и предмета, до контуров сущностей, пост-эффектов и HUD. Обычный `render::set_post` рисуется после мира, до руки. SDK 0.4 добавляет третий проход: `render::set_hud_pre` вместе с `set_hud_pre_params`, `set_hud_pre_data` и `clear_hud_pre`. Он рисуется после эффектов камеры, прямо перед HUD и его фоном. SDK 0.4 добавляет четвёртый проход: `render::set_hud_post` вместе с `set_hud_post_params`, `set_hud_post_data` и `clear_hud_post`. Он рисуется после HUD и меню на цели HUD; с HDR он видит линейный свет кадра до показа. Проход публикуется каждый кадр из `Mod::frame`; источник и данные пересылаются только при изменении. Порядок проходов фиксирован: мир, первый проход, рука, второй проход, контуры, пост-эффекты, эффекты камеры, третий проход, HUD, четвёртый проход. Старые моды ABI 4 / wire v1 работают без изменений.
- ABI 5 добавляет в конец `State` поля `player_flags`, `time_since_rest` и `attack_strength`. Биты определены в `horizon_native_abi::player_flags`. Для неизвестного времени используется `u32::MAX`.
- SDK 0.4 (wire v2) добавляет `game::player_state()`. Снимок содержит плавание, сон, контакт с водой, падение, полёт на элитрах, приседание, бег, ползание, посадку на транспорт, работу левого и правого вёсел и предмет во второй руке. `time_since_rest` измеряется в игровых тиках и доступно после получения статистики. `attack_strength` меняется от 0 до 1. Если мод использует новый ABI или SDK, клиент запрашивает статистику раз в 100 тиков. Кадры используют последний снимок тика. `input::key_held("key.mouse.left")` читает удержание кнопки, включая сенсорную атаку. Для клавиш используются имена вида `key.keyboard.space`. Готовые библиотеки ABI 4 и wire v1 продолжают загружаться. Хост выбирает формат снимка при загрузке, в том числе для ранних сборок wire v2.
- `game::motion()` читает скорость игрока `[x, y, z]` в блоках за тик, накопленную дистанцию падения в блоках, контакт с землёй и погружение тела и глаз в воду. Контакт с водой или приземление могут сбросить дистанцию падения. Для анимации входа в воду можно сравнить `in_water` с предыдущим тиком. Вызов из колбэка мода возвращает `None` без локального игрока или на старом хосте.
- `game::boat_rowing()` возвращает ID лодки или плота, на котором сидит игрок, и фазы анимации левого и правого весла в радианах. У неподвижного весла фаза `None`. Вызов из `Mod::frame` использует ту же долю тика, что и отрисовка вёсел. Вне лодки или плота и на хосте без этого запроса ответ `None`.
- `game::sleep_state()` читает этап перехода сна из колбэка. `SleepState::Sleeping` содержит координаты изголовья кровати и время в постели до 100 игровых тиков. `SleepState::Waking` содержит от 0 до 9 тиков с момента пробуждения. Затем возвращается `SleepState::Awake`. Без локального игрока или на хосте без этого запроса ответ `None`.
- `input::action_held("key.attack")` проверяет состояние игрового действия с учётом переназначений, режима переключения, контроллера и сенсорных кнопок. Поддерживаются `key.attack`, `key.use`, `key.forward`, `key.back`, `key.left`, `key.right`, `key.jump`, `key.sneak` и `key.sprint`. Вызов читает текущее состояние из колбэка и возвращает `false` вне игрового управления.
- `input::held()` читает предмет в основной руке из последнего снимка тика. Поля `custom_name` и `custom_data` содержат соответствующие компоненты предмета в формате SNBT, если они заданы. Те же поля доступны у предмета во второй руке в `game::player_state()`.
- `input::hand_state()` возвращает ведущую руку, высоту обеих рук от 0 (опущена) до 1 (поднята), руку и прогресс взмаха, а также активное использование предмета. Для использования доступны ID предмета, рука, прошедшие и оставшиеся тики. Если мод обрабатывает использование через `input::claim_items`, оставшееся время равно `None`. Например, мод может отследить еду во второй руке и применить позу в `Mod::frame`.
- `input::hand_frame()` читает в `Mod::frame` интерполированную высоту и прогресс взмаха, которые использует отрисовка от первого лица, и сохранённые в ней стопки до проверки видимости рук. Массивы идут в порядке основная рука, вторая рука. Пока рука опускается при смене предмета, стопка и номер слота ещё могут относиться к прежнему предмету. Вторая рука использует слот 40. Без локального игрока или на хосте без этого запроса ответ `None`.
- `inventory::get()` читает 36 слотов игрока, выбранную ячейку хотбара, броню и вторую руку. Данные предмета включают износ, максимальную прочность и обычные/сохранённые чары. `inventory::menu()` читает видимые слоты открытого контейнера и предмет на курсоре. `inventory::tooltip(slot)` возвращает локализованные текстовые строки с цветом. `game::status_effects()` возвращает активные эффекты, уровень с нуля, оставшиеся тики или `None` для бесконечного эффекта, флаги частиц и значка.
- `inventory::components(slot)` возвращает SNBT с изменениями компонентов конкретной стопки, включая `minecraft:custom_name`, `minecraft:custom_data` и явные удаления. `Slot::Carried` читает стопку на курсоре открытого инвентаря или контейнера и доступен также для `inventory::tooltip`. Для стопки без изменений результат равен `Some("{}")`. Пустой слот, старый хост или ответ больше 256 КиБ дают `None`.
- `inventory::styled_tooltip(slot)` возвращает до 128 строк подсказки стопки в виде списков текстовых фрагментов. Каждый фрагмент содержит свой цвет ARGB, цвет тени, шрифт и начертания. Для встроенных изображений возвращается текстовый заменитель. Вызывайте из колбэка SDK. Пустой слот, старый хост или ответ больше 256 КиБ дают пустой список.
- В `Mod::frame` вызов `hud::overlay` помещает до 512 примитивов поверх хотбара, здоровья с бронёй или эффектов. Координаты считаются от центра GUI. `hud::append_tooltip(item_id, lines)` добавляет до 16 строк к подсказке указанного предмета в том же кадре.
- `input::poll()` получает `Event::Scroll { horizontal, vertical }` с учётом чувствительности колеса и дискретной прокрутки. Обычная обработка колеса продолжается. `input::click_attack()` и `input::click_use()` ставят один клик в обычную очередь игровых действий.
- `camera::get()` возвращает координаты, yaw/pitch и FOV последнего кадра, режим обзора и данные текущей анимации урона. `camera::set_angles(yaw, pitch)` поворачивает камеру, а `camera::look(yaw, pitch)` направляет самого игрока с обычными ограничениями транспорта. `camera::set_perspective` меняет режим как F5. В `Mod::frame` можно задать `set_fov` (1..=179 градусов), `set_third_person_distance` (0..=1024 блока до проверки препятствий) и `set_hurt_scale` (0..=4 от настройки наклона при уроне).
- `resources::read("mymod:animations/player.animation.json")` читает до 16 МиБ из активного набора паков. Файлы из `assets/` включённых модов доступны в том же наборе. Выбранные и серверные паки могут заменить их. `resources::list("mymod", "animations")` возвращает до 4096 отсортированных ID с вложенными файлами. Пустой каталог перечисляет весь namespace. SDK читает ресурсы из `horizon-data.bin` подготовленного набора и из обычных файлов активного дерева. Читайте ресурсы из колбэка мода и обновляйте кэш после изменения `resources::version()`.

### Локальная проверка на Linux

Соберите библиотеку для целевой платформы своего клиента, например `x86_64-unknown-linux-gnu`.
Укажите её в `binaries` файла `horizon-native.json` и положите по тому же пути внутри `.hnmod`,
например `bin/x86_64-unknown-linux-gnu/libfirst_person_demo.so`. Поместите пакет в папку
`mods/` отдельной тестовой игровой директории и запустите клиент с
`HORIZON_PREBUILT_MODS=1` и `--game-dir`, указывающим на эту директорию.

Команда `python3 tools/mod_api_smoke.py` собирает проверочный пакет для текущей
платформы в `.local/mod-api-smoke/first_person_demo.hnmod`. В мире с демо `/fp wave` запускает
взмах пустой руки, а `/fp inspect` поворачивает предмет в основной руке. Для снимков можно
запустить клиент с `--offscreen` под локальным сервером дисплея и вызвать `horizon-ctl screenshot`.

### Ограничения

- ПК-моды из одних исходников (`.hnmod` с mixins) на Android **не работают** - нужна собранная `.so`.
- Набор колбэков и доступ к данным зависят от выбранного интерфейса. Простой C ABI предоставляет `ModTable`, `Host` и `State`. Для действий с миром и отрисовкой используйте описанные выше функции SDK.
- Только arm64 (`aarch64-linux-android`).
- Моды - нативный код без песочницы с правами игры. Ставьте только то, чему доверяете.

## English

### What works and what doesn't

A desktop `.hnmod` is **source**: horizon-mixins patches the launcher compiles into the game. A phone has no
compiler, so **such a mod can't run on Android**. Android runs only mods that carry a **prebuilt library**
(`.so`) for `aarch64-linux-android`, built with the `horizon-native-abi` C interface or the Rust SDK
`horizon-mod-sdk`. One `.hnmod` can hold both the desktop sources and the Android library.

### Step 1. Toolchain (once)

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk
# Android NDK: Android Studio (SDK Manager → NDK) or developer.android.com/ndk
export ANDROID_NDK_HOME=/path/to/android-ndk
git clone https://github.com/Rayan-XOO/horizon && cd horizon && git checkout android-port
cargo install --path crates/cargo-horizon-mod
```

### Step 2. Create the crate

`cargo new --lib my-mod`, then use the same `Cargo.toml` as above: `crate-type = ["cdylib"]` and a
dependency on `horizon-native-abi` (git or path).

### Step 3. `horizon-native.json`

Next to `Cargo.toml`, as in the Russian section: `schema`, `id` (letters, digits, `_`), `version`, `game`,
`horizon`, `mixins`. `binaries` is filled in by the build.

### Step 4. Code

Implement `NativeMod` and call `export_mod!` - see the example above (`mods/hello-android`). Every method but
`new` is optional; a panic stays inside the mod.

### Step 5. Build

`cargo horizon-mod android` → `target/horizon-mod/<id>.hnmod`. `--bundle file.hnmod` adds the library to an
existing desktop bundle; `--lib libmine.so` packs a library built elsewhere.

### Step 6. Install on the phone

Open or share the `.hnmod` with Horizon, or **Profile → Install a mod**, or copy it into
`Android/data/dev.horizonlab.horizon/files/mods/`. Restart; **Options → Mods** lists and toggles mods. In a
world you should see "Hello Android" top left; type `/hello` in chat.

### Available API (ABI 5 and SDK 0.4)

The C ABI provides `tick`, `hud`, `key` and `command` callbacks, host functions and player state.
ABI 4 introduced SDK mods, whose `.hnmod` can include shaders, sounds, items, models, textures, screens
and HUD. Use `crates/horizon-mod-sdk` version 0.4 from the same source tree as the game. The first-person
demo shows how to animate the hand and held item. [mods/first-person-demo](../mods/first-person-demo)

SDK 0.3 (wire 1, ABI 4 unchanged: older mods still load and run) adds the network surfaces a HUD or chat mod uses: `game::latency()` (the player's ping in ms, the tab list's and F3's number, none until the server samples it), `net::latency_history()` (up to 240 recent ping samples in ms, oldest first, from the same logger the F3+3 chart draws; the game asks for samples even with the chart closed, so the history starts on join, and it is empty without a server), `chat::tell(target, text)` (a line as the player: a `/` command runs, a target sends it to that player alone), `chat::client(text)` (a line only in their own chat), `net::available()` and `net::send(channel, data)` (Horizon mod messages to the server mods), `net::send_raw(channel, data)` (a plain plugin channel packet on any server), and `clipboard::get()`/`clipboard::set(text)` (the system clipboard, as the player's Ctrl+V sees it).

SDK 0.4 also adds `net::register_channel(channel)` and `net::unregister_channel(channel)`, or
`register_channels` and `unregister_channels` with a slice of names. They send a
`minecraft:register` or `minecraft:unregister` packet with NUL-separated `namespace:path` names,
as Bukkit and Fabric clients do, so the server and its mods know which channels a mod answers
on through `net::send_raw`. A name is at most 256 bytes and outside Horizon's own `horizon:`
namespace; with no server, an empty list or a bad name the call returns false and queues
nothing. Old wire v1 mods are unaffected: the packet uses the existing `net::send_raw` output.
A server half can also call `net::player_channels(uuid)` to read the channels one player's client
announced with `minecraft:register` and kept, in registration order. The UUID is the one from
`net::server_players()` and `Mod::server_plugin_message`; the list is empty in a client window
and on an old host.

SDK 0.4 can intercept the player's outgoing chat. Return `true` from `Mod::wants_player_chat`
and implement `Mod::player_chat(text)`. Use `chat::intercept` with `chat::Action::Send`,
`Cancel` or `Replace(text)` to send, suppress or replace the line. The game calls only libraries
that opt in through `horizon_sdk_wants_player_chat`.
`net::players()` returns tab-list entries in display order with name, UUID, game mode, ping
and a flag for the local player; each entry's `display_name` is the server's custom tab name
(rank, colour) as plain text. It is `None` when the server sends no custom name or the game
supports only the original player list lookup. `net::tab_header()` and `net::tab_footer()` return the
server's tab list header and footer as plain text; `net::server_brand()` returns the
server's brand string (what the server software reports: "vanilla", "Paper", a proxy's
name); `net::server_address()` returns the address the player connected to (`host` or
`host:port`, as the server list holds it), empty in a single-player world and with no
server. `net::server_links()` returns the links the server published on this connection
(`ServerLinks`), in the order it sent them, the same list the pause menu's "Server
Links..." button opens: each `ServerLink` gives its `label` as the game draws it, as plain
text (the built-in name of a known type, such as `Bug Report` or `Community Guidelines`,
or the server's own custom label), its `kind` (the id of a known type among the ten
built-in `ServerLinks.KnownLinkType`, or `None` for a custom label) and its `url` (an
`http`/`https` address that already passed the game's own check), so a mod can offer the
same links in its own menu; empty with no server or when the server sent none.
`net::channels()` returns the plugin channels the server registered on the
connection (`minecraft:register`, withdrawn again by `minecraft:unregister`, the set
Bukkit, Fabric and proxies announce), in registration order and named `namespace:path`,
so a `net::send_raw` caller knows which channels the server already takes; empty with no
server behind the player. `net::entities()` returns every entity the server has added to
the client's level and still tracks, sorted by id so a read is stable across frames: each
`Entity` gives its network `id`, its type (`kind`, such as `minecraft:zombie` or
`minecraft:item`), the `position` the server last sent (the drawing position is
smoothed separately) and the custom `name` the server set on it as plain text (from
`SetEntityData`, for a named mob, pet or server NPC, `None` until one is set and after
it is cleared), so a radar, a per-mob health bar or a party list reads what the
server sent without guessing from the drawing; empty with no server behind the player.
`net::boss_bars()` returns the boss bars the client shows the player from the
server's packets, in the order they were added: the name as plain text, progress from 0
to 1 (smoothed the way the HUD draws it), colour (`pink`, `blue`, `red`, `green`,
`yellow`, `purple`, `white`) and style (`progress`, `notched_6`, `notched_10`,
`notched_12`, `notched_20`); the list is empty with no bars. `net::titles()` returns
the title, subtitle and action bar the client draws this player now from the server's
packets (`title`, `subtitle`, `/title actionbar`) as plain text; a field is `None` when
nothing is there or its time has run out. `net::server_info()` returns this player's
server settings in one call: the permission level (0..4, the level `/op` grants), the
difficulty (0 peaceful .. 3 hard) and whether it is locked, and the world border
(`center`, the `size` right now, `target_size` and `remaining_ticks` in a size change,
and `status`: `stationary`, `growing` or `shrinking`); it returns `None` with no world
behind the player (the title, a menu). `net::connection()` returns the live facts of the
connection this player is on, for a server-info or reconnect HUD: the server's view
distance in chunks, its simulation distance in chunks, and whether it enforces secure
chat (a client whose chat is unsigned is kicked); `None` on the world's own server thread
or with no remote connection.
`net::scoreboard()` returns the sidebar scoreboard the HUD shows on the right
(`None` when none is displayed): the objective's title and its rows as plain text
(`name`, `score`), already sorted highest score first, hidden holders skipped and capped
at the 15 rows vanilla draws, taking the player's team's sidebar into account like the
HUD. `net::teams()` returns the scoreboard teams the server set (`/team`) in the order it
added them: name, display name, colour (registry name such as `red`, or `None`), prefix
and suffix as plain text, and the member list, so a mod reads the rank and colour a
server colours names with instead of guessing from the tab list. `net::objectives()` returns every scoreboard objective the server gave the client, in scoreboard order: its name, its title as plain text and the display slot showing it (`sidebar`, `list`, `below_name`, `sidebar.team.<colour>`) or `None` when no slot draws it; `net::objective_scores(name)` returns one objective's rows by name, sorted like the sidebar (highest score first, then by name) with the hidden `#...` holders skipped, `None` when no objective has that name (and no 15-row cap), so a HUD mod reads a server's data by objective name, not only the sidebar it shows. A mod can also hear the
server's plugin channel
messages: return `true` from `Mod::wants_plugin_messages` (the optional
`horizon_sdk_wants_plugin_messages` export) and the game calls
`Mod::plugin_message(channel, data)` for each incoming `CustomPayloadPacket` on
any server, a vanilla one included; Horizon's own `horizon:*` channels do not
reach it. A server half's reply to the client half on the mod's own `mod_id:name`
channel (`native_net_send_to_player`, the answer to a `net::send`) reaches the
client the same way, as `Mod::plugin_message`, so a mod can send to its own
server half and hear the answer. A server-side SDK mod also hears players' plain plugin channel packets: return `true` from `Mod::wants_server_plugin_messages` (the optional `horizon_sdk_wants_server_plugin_messages` export), then override `Mod::server_plugin_message(player, channel, data)`, where `player` is the player's UUID as a u128; Horizon's own `horizon:*` channels do not reach it. `net::send_to_player(player, channel, data)` queues a plain clientbound `ClientboundCustomPayloadPacket` to that one player, with a `namespace:path` channel and up to 1 MiB of data, which the mod's client half sees as `Mod::plugin_message`. `net::server_players()` lists the players connected to the server right now, in the order the server keeps them: the UUID (the same value `server_plugin_message` receives and `send_to_player` takes), profile name, keep-alive latency, game mode, dimension and permission level. It is empty in a client window, and an old host without this lookup reports an empty list too.
`net::send_to_players(players, channel, data)` sends the same plain plugin channel packet to each UUID in a slice (repeated UUIDs are sent once), and `net::broadcast_to_players(channel, data)` sends it to every player in `net::server_players()`, in server order. Channels are `namespace:path` outside `horizon:` with at most 1 MiB of data; an empty list, a bad channel or a client window returns `false` and queues nothing. Both use the host output `send_to_player` already has, so ABI and wire versions stay the same and older mods are unaffected.
`net::block_id(x, y, z)` names the block at one loaded position
(`Block { id, state }`, e.g. `minecraft:stone` and its numeric state), so a mod can
tell what a player looks at or stands on without scanning the whole world; it returns
`None` outside the loaded chunks, the distant terrain included.
`world::biome(x, y, z)` names the biome at one loaded position by its registry id
(`minecraft:plains`, `minecraft:badlands`, the quart cell the client draws), so biome
displays, minimaps and leaf-color mods know the spot without guessing; a server's biomes
arrive with the chunk data, so it works on its world and on a server alike, and returns
`None` outside the loaded chunks.
`game::weather()` gives the player's level weather as the server sets it (`/weather` or its
own cycle): `raining` and `thundering` booleans and the levels `rain` and `thunder` 0..1
(`Level.isRaining`, `getRainLevel`, `getThunderLevel`), so a weather HUD or a moon-phase
line reads it without guessing; `None` with no world behind the player.
`world::time_since_rest()` gives how long the player has gone without sleeping, in game
ticks (`ServerPlayer.timeSinceRest`, the `time_since_rest` statistic), so a phantom or sleep
HUD reads it directly; `None` outside a world or before the statistic is known.
A mod that wants the incoming chat registers it with `Registration::on_chat()` in `init`;
the game then calls `Mod::chat(text)` for every line about to show in the player's chat
(the text already carries the sender's name, after vanilla and native mods), on any server
and in a single-player world. The call only reads: a mod cannot change or cancel the line
through `Mod::chat` (for that use `Mod::incoming_chat` below, or the native
`client_chat_received` hook); a mod that does not register `on_chat` never gets these calls.
A chat mod that needs more than the text returns `true` from `Mod::wants_chat_info`
(the optional `horizon_sdk_wants_chat_info` export): the game then calls
`Mod::chat_info(line)` with the same text plus what vanilla knows about the line -
`system` (a server or game notice, not a player), `overlay` (drawn in the action bar),
`sender` (the speaking player's UUID in its hyphenated form, empty for a notice or an
unknown sender) and `chat_type` (the chat type's registry name such as `minecraft:chat`
or `minecraft:msg_command_incoming`). This opt-in is separate from `on_chat`, so a mod
that only wants the text keeps paying nothing extra.
A mod that wants to change or hide an incoming line before it shows returns `true` from
`Mod::wants_incoming_chat` (the optional `horizon_sdk_wants_incoming_chat` export): the
game then calls `Mod::incoming_chat(text)` with the shown plain text, after vanilla and
the native mods shaped it, and the mod answers with `chat::intercept` - `Cancel` hides the
line, `Replace(text)` shows the words instead as plain text (the rewritten line loses the
original colours, the same as a rewritten outgoing line). The last mod that answers
decides; a mod that never answers leaves the line alone. This is the incoming twin of
`Mod::player_chat` and is opt-in for the same reason.
A mod that tracks the connection returns `true` from `Mod::wants_disconnect` (the
optional `horizon_sdk_wants_disconnect` export): the game then calls
`Mod::disconnect(reason)` when the player is dropped from a server (a kick, a network
loss, a server restart), `reason` the server's message as plain text, empty when it gave
none. It is not called for an intentional leave or a single-player world closing; read
only, so a mod can log it or close its own HUD.
`game::hud_visible()` returns whether the vanilla HUD is drawn (hotbar, health, chat,
scoreboard, the tab list and the rest); it is false while F1 hides it (`Options.hideGui`).
`game::debug_screen()` returns whether F3's debug screen is showing.
`net::tab_list_visible()` returns whether the server's tab list (the one `net::players`
reads) is up right now, the same test the HUD runs each frame: the list key held, F1 not
hiding the HUD, and in a single-player world another listed player or a `list`-slot
sidebar. Both `game::hud_visible` and `net::tab_list_visible` are per-frame state a mod can
gate its own overlays on without guessing from input.
SDK 0.4 lets a mod hide a single vanilla HUD layer for a frame, so it can draw its own
bars, list or chat in its place: `hud::hide_layer(VanillaLayer::ScoreboardSidebar)` (or
`BossOverlay`, `Chat`, `Crosshair`, `Effects`, `Hotbar`, `PlayerHealth`, `TabList`,
`Title`). `hud::show_layer` turns one back on within the same frame. Call them every frame
from `Mod::frame`; a frame without a call draws the layer again, and a running mod that
hides a layer wins over one that shows it. Only these layers go through the mod-visible
path; the same ids reach the native `native_gui_layer_pre`/`post` hooks.
`hud::hud_layers()` returns the same layers the game draws this frame, in `VanillaLayer::ALL`
order, so a mod can mirror the game's own visibility instead of guessing: F1 (`Options.hideGui`)
empties the list, a spectator keeps only the boss bar, the chat option decides the chat, and
an objective, a title or a boss bar is listed only while it shows. Layers a running mod's
`hide_layer` took away are absent, so a mod that hides one reads the result of its own call
here as well. Empty with no world behind the player. `VanillaLayer::from_id` maps a `gui_layer`
id back to the enum.
`game::stat(kind, key)` reads one of the player's statistics by its type and key
(`minecraft:custom`/`jump`, `minecraft:mined`/`minecraft:stone`,
`minecraft:killed`/`minecraft:zombie`), the ids the stats screen shows and `/scoreboard`
reads; a bare `custom` or `jump` means the `minecraft:` one, `None` when the statistic was
never counted or no world is behind the player. `net::tab_players()` returns the tab list
exactly as the overlay draws it: rows in `PlayerTabOverlay` order (higher list order first,
spectators last, then team name, then profile name ignoring case, at most 80), each row's
name as drawn with its team's prefix and suffix (`getNameForDisplay`), its team name,
whether it is a spectator and the server's list order for the row (`list_order`, a higher
number draws first; `0` when the server sends none, and when the game only answers the
original tab list lookup); empty while the list is down or with no server, which tells it
apart from `net::players`, the server's own list.
`net::tab_rows()` returns the same tab list rows in the same order, ready to redraw:
the drawn name, whether the row is a spectator, the ping and its icon sprite
(`icon/ping_5`, `icon/ping_unknown`), whether a head is drawn and its face sprite, and
the `list`-slot objective's score column (`ScoreCell`: the formatted text, or the number
for a hearts objective; `None` for a spectator and with no objective in the slot). A mod
that hides the vanilla `VanillaLayer::TabList` draws these rows back the same way.
`net::chat_rows()` returns the lines the chat box shows now, oldest first so they read top to
bottom the way the box draws them: each `ChatRow` gives the plain text (the sender's name
already in front) and its `ChatSource` (`Player` for a player's words, `Server` for a server
or game notice, `Client` for a line the client added itself, which the Chat option never
filters). At most the newest 100 lines that pass the Chat option's
`visibleMessagesFilter` are reported, so a mod hiding `VanillaLayer::Chat` with
`hud::hide_layer` can draw them back in the same order; the list is empty while the Chat
option hides the layer.

SDK 0.3 adds first-person poses: `render::hand_pose(Hand::Main` or `Hand::Off`, `[x, y, z, pitch, yaw, roll, scale]`) moves that hand, its empty
arm and the item it holds, while `render::item_pose(...)` moves only the item on top of the hand pose. Coordinates are
in blocks, angles in degrees, scale is a factor. Set the pose every frame from `Mod::frame`; a frame without a call goes
back to vanilla. Values outside the game's bounds become the identity. SDK 0.4 adds
`render::arm_pose(...)`: an extra pose for the empty arm and the arms under a held map, composed on top of that
hand's pose. The held item keeps the hand's pose. Values, cadence and reset match `hand_pose`, and older ABI 4 /
wire v1 mods keep working. SDK 0.4 also adds
`render::arm_part_pose(hand, part, pose)`: an extra pose for one named part of the first-person arm model,
such as `right_arm`, `left_arm`, `right_sleeve` or `left_sleeve`. `pose` is `[x, y, z, pitch, yaw, roll, sx, sy, sz]`
in model units, degrees and scale factors. Call it every frame from `Mod::frame`; parts not set that frame use the
model's pose. Values outside the game's bounds, or not finite, become identity for that component, and older ABI 4 /
wire v1 mods keep working. SDK 0.4 also adds
`render::item_part_pose(hand, layer, pose)`: an extra pose for one layer of the held item in a first-person hand.
The layer is a zero-based index in the order the game draws item model layers: the root model, then its composite
children and overlays. `pose` is `[x, y, z, pitch, yaw, roll, sx, sy, sz]` in model units, degrees and scale
factors. It composes inside that layer's own display transform, so a mod can move one part of the item while the
rest stays put. Layers from 32 on are ignored. Call it every frame from `Mod::frame`; a frame without a call uses
the item's model pose. Older ABI 4 / wire v1 mods keep working. SDK 0.4 also adds
`render::hand_visible(Hand::Main` or `Hand::Off`, `false`): for one frame the game skips that hand's arm, empty
hand, held item and map, so a mod can draw its own model. Passing `true` brings the vanilla hand back. Call it every
frame from `Mod::frame`; a frame without a call shows the hand. Hiding works together with the pose hooks, and older
ABI 4 / wire v1 mods keep working. `render::entity_outline(id, Some(color))` sets one entity's glow
for the frame, `None` takes it away. It also adds one-frame world overlays: `render::block_highlight(pos, argb, width)`
draws a depth-tested outline in the block's selection shape, with width clamped to 0.5..4 pixels, and
`render::light_marker(pos, block, sky)` shows block or sky light numbers next to the ones F3 draws. Light values above
15 are clamped, and a call with neither value draws nothing. Call them every frame; each mod is capped at 64 outlines
and 64 markers per frame. It can also change one entity's name tag for a frame with
`render::name_tag(id, Some(visible), Some(text))`, and spawn its own particle with
`render::particle("mymod:spark", at, velocity)` from `assets/mymod/particles/spark.json` in its `.hnmod`.
Names are `namespace:path` within 128 bytes, numbers must be finite, tag text is cut to 256 characters,
and each mod is capped at 32 particles a frame. `render::entity_scale(id, Some(factor))` changes only the drawn model
of one entity, with the factor clamped to 0.01..100; `None` restores vanilla and non-finite values are ignored.
Hitboxes and server state stay unchanged. SDK 0.4 adds `render::entity_tint(id, Some(color))`: one entity's body and layer
colours come from `0xAARRGGBB` each frame, with the alpha becoming the model's alpha; `None` restores vanilla.
Size, hitboxes and server state stay unchanged. SDK 0.4 adds
`render::entity_layer(id, model, texture, color, full_bright)`: one more model layer over an entity,
drawn with the entity's pose. `model` and `texture` stay within 128 bytes, `color` is `0xAARRGGBB`
or `None` for white, and `full_bright` skips shading. Layers are set each frame from `Mod::frame`,
with a cap of 16 per mod. Size, hitboxes and server state stay unchanged. SDK 0.4 adds
`render::entity_part_pose(id, part, pose)`: an extra pose for one named part of an entity's model,
such as `head`, `right_arm` or `left_leg`, composed on top of the vanilla and pack animation. `pose`
is `[x, y, z, pitch, yaw, roll, sx, sy, sz]` in model units, degrees and scale factors. Call it
every frame from `Mod::frame`; a frame without a call keeps the model's pose. Out-of-range or
non-finite values become the identity for that component. A mod may pose up to 64 entities with
32 parts each per frame. Size, hitboxes and server state stay unchanged, and older ABI 4 / wire v1
mods keep working. SDK 0.3 also adds a second pass:
`render::set_hand_post` with `set_hand_post_params`, `set_hand_post_data` and `clear_hand_post`. It draws after the hand
and held item, before entity outlines, post effects and the HUD. The usual `render::set_post` draws after the world and
before the hand. SDK 0.4 adds a third pass, `render::set_hud_pre` with `set_hud_pre_params`, `set_hud_pre_data` and
`clear_hud_pre`. It draws after the camera effects, just before the HUD and its backdrop. SDK 0.4 also adds a fourth pass,
`render::set_hud_post` with `set_hud_post_params`, `set_hud_post_data` and `clear_hud_post`. It draws after the HUD and
menus on the HUD target; under HDR it sees the frame's linear light before presentation. The mod publishes each pass on
`Mod::frame`; the source and the data cross the wire only when they change. The order is fixed: world, first pass, hand,
second pass, outlines, post effects, camera effects, third pass, HUD, fourth pass. Older ABI 4 / wire v1 mods keep
working.

ABI 5 appends `player_flags`, `time_since_rest` and `attack_strength` to `State`. Flag bits are defined in
`horizon_native_abi::player_flags`. An unavailable rest timer is `u32::MAX`.

SDK 0.4 (wire v2) adds `game::player_state()`. It reports swimming, sleeping, water contact, falling, elytra
flight, sneaking, sprinting, crawling, riding, left and right boat paddles and the offhand stack. The rest
timer is in game ticks and becomes available once the client receives statistics. The client requests them
every 100 ticks while a mod uses the new ABI or SDK. Attack strength is in
0..=1. Frame callbacks read the latest tick snapshot. `input::key_held("key.mouse.left")` reports a held
button, including touch attack. Keyboard names use the same form as `key.keyboard.space`.

`game::motion()` reads the player's world-space velocity in X, Y and Z (blocks per tick), accumulated
fall distance in blocks, ground contact, and body and eye contact with water. Landing or water contact
can reset the distance. To animate water entry, compare `in_water` with its value on the previous tick.
Call it from a mod callback. It returns `None` when the local player or the host lookup is unavailable.

`game::boat_rowing()` reads the ridden boat or raft's entity ID and the left and right paddle
animation phases in radians. Idle paddles have a `None` phase. A call from `Mod::frame` uses the same
partial tick as the boat renderer. Returns `None` outside a boat or raft or when the host lacks this lookup.

`game::sleep_state()` reads the bed transition during a mod callback. `SleepState::Sleeping` gives the
bed's head block coordinates and time in bed capped at 100 game ticks. `SleepState::Waking`
gives 0 to 9 ticks since waking, followed by `SleepState::Awake`. It returns `None` without a local
player or when the host lacks this lookup.

`resources::read("mymod:animations/player.animation.json")` reads up to 16 MiB from the active pack stack.
The stack includes enabled mods' `assets/` and resolves replacements from selected and server packs.
`resources::list("mymod", "animations")` returns up to 4096 sorted IDs recursively. An empty directory lists
the whole namespace. The SDK reads both the prepared `horizon-data.bin` and loose files in the active tree.
Read resources from a mod callback and refresh cached assets when `resources::version()` changes.

`camera::get()` reads the position, yaw, pitch and FOV of the last world frame, the perspective and current
hurt animation. `camera::set_angles(yaw, pitch)` turns the rendered camera. `camera::look(yaw, pitch)`
turns the player through ordinary input, with vehicle turn limits. `camera::set_perspective` acts like F5.
In `Mod::frame`, a mod can call `set_fov` (1..=179 degrees), `set_third_person_distance`
(0..=1024 blocks before collision clipping) and `set_hurt_scale` (0..=4 times the damage tilt setting).

`input::poll()` yields `Event::Scroll { horizontal, vertical }` with the game's wheel sensitivity and
discrete-scroll setting applied. Normal wheel handling continues. `input::click_attack()` and
`input::click_use()` queue one click through the ordinary play controls.

`input::action_held("key.attack")` reads the live gameplay action with rebinding, toggles, controller
and touch input applied. Supported actions are `key.attack`, `key.use`, `key.forward`, `key.back`,
`key.left`, `key.right`, `key.jump`, `key.sneak` and `key.sprint`. Call it from a mod callback.
It returns `false` when gameplay controls are unavailable.

`input::held()` reads the main-hand stack from the latest tick snapshot. Its `custom_name`
and `custom_data` fields hold the corresponding item components as SNBT when present.
The offhand stack in `game::player_state()` exposes the same fields.

`input::hand_state()` reads handedness, each hand's equip height from 0 (lowered) to 1 (raised),
and the current swing's hand and progress. Sustained item use includes the item ID, hand and elapsed
and remaining ticks. Uses handled through `input::claim_items` report `None` for remaining ticks.
A mod can track offhand eating and apply a pose in `Mod::frame`.

`input::hand_frame()` reads the interpolated equip heights and swing progress used by the
first-person renderer, along with the renderer's cached stacks before visibility checks.
Call it from `Mod::frame`. Arrays are in main/off hand order. A lowering hand can still
report the previous stack and slot during a swap. The offhand uses slot 40.
The call returns `None` without a local player or on a host that lacks this lookup.

`inventory::get()` reads the 36 player slots, selected hotbar slot, armor and offhand, with durability
and applied or stored enchantments. `inventory::menu()` reads the visible slots and cursor stack of the
open container. `inventory::tooltip(slot)` reads its localized text lines and colors.
`inventory::components(slot)` reads the stack's component patch as SNBT, including values such as
`minecraft:custom_name`, `minecraft:custom_data` and explicit component removals. Both calls accept
`Slot::Carried` for the cursor stack while an inventory or container is open. An occupied slot with
an empty patch returns `Some("{}")`. An empty slot, an older host, or a result over 256 KiB returns `None`.
`inventory::styled_tooltip(slot)` reads up to 128 tooltip lines as lists of localized text spans.
Each span includes its ARGB text and shadow colors, font and formatting. Inline objects use their text
fallback. Call it from an SDK callback. An empty slot, an older host, or a reply over 256 KiB returns an empty list.
`game::status_effects()` reads active effects, zero-based amplifier, remaining game ticks (None for
infinite duration), and particle and icon flags. In `Mod::frame`, `hud::overlay` draws up to 512 primitives
from the GUI center after the hotbar, health and armor, or effects layer. `hud::append_tooltip(item_id, lines)`
adds up to 16 lines to that item's tooltip for the frame.
Older ABI 4 / wire v1 mods keep working. The host selects the matching snapshot layout when
loading a library, including early wire v2 builds.
Android builds target arm64. The plain C ABI exposes the `ModTable`, `Host` and `State` described below.
Use the SDK calls above for world and rendering access. Native mods run with the game's permissions.

---

### Local testing on Linux

Build the library for your client's target, for example `x86_64-unknown-linux-gnu`.
Add its path to `binaries` in `horizon-native.json` and put it at the same path inside
the `.hnmod`, for example `bin/x86_64-unknown-linux-gnu/libfirst_person_demo.so`.
Place the bundle in `mods/` in a separate test game directory. Start the client with
`HORIZON_PREBUILT_MODS=1` and point `--game-dir` at that directory.

Run `python3 tools/mod_api_smoke.py` to build a demo bundle for the current host
at `.local/mod-api-smoke/first_person_demo.hnmod`. In a world with the demo, `/fp wave`
animates the empty hand and `/fp inspect` rotates a held item. To capture frames, run
the client with `--offscreen` under a local display server and use `horizon-ctl screenshot`.

# Reference

A `.hnmod` contains `horizon-native.json` and can carry source patches, prebuilt libraries, or both.
The PC launcher applies source patches from `mixins/<id>/` and compiles the patched game
([native-mods.md](native-mods.md)). Android loads the prebuilt library for its target through
`horizon-native-abi` or `horizon-mod-sdk`. Linux can use the same loader for local testing.

## The format

`horizon-native.json` gains `binaries`, target → path in the bundle:

```json
{
  "schema": 1, "id": "hello_android", "version": "0.1.0", "game": "26.3",
  "horizon": "<40-hex commit>", "mixins": "<40-hex commit>",
  "binaries": { "aarch64-linux-android": "bin/aarch64-linux-android/libhello_android.so" }
}
```

A path is always `bin/<target>/<file>`. A bundle may hold both mixins for the PC launcher and prebuilt
libraries. A library-only bundle needs no `horizon-mixin.toml`. On Linux, the prebuilt library loader
is available for local testing with `HORIZON_PREBUILT_MODS=1`.

## The ABI (`horizon-native-abi`, version 5)

The library exports `horizon_mod_entry(&mut Host) -> *const ModTable`. Every type is `#[repr(C)]`.

- `ModTable`: `tick` (each client tick), `hud` (each frame the HUD draws, not under F1), `key` (a key or mouse
  button by vanilla name, `key.keyboard.h`), `command` (a chat command without its slash; true when the mod ran
  it). Each is optional.
- `Host`: `log`, `chat` (a line in chat), `hud_line` (a line of the mod's box in the top left corner, inside
  `hud` only), `data_dir` (the mod's own folder, `horizon-mods/.horizon-mod-data/<id>/`).
- `State`: in a world, playing, the player's position, yaw and pitch, the tick count.
- ABI 2: `Host::set_option(key, value)` - game options a mod drives while it is on: `entity_culling` (`off`, `sync`, `async`; applies while the player's own setting is off) and `hide_occluded_name_tags` (`true`/`false`). See `mods/entity-culling`.
- ABI 3: `Host::run_command(cmd)` - a command as the player (sent like a typed one on a server), and in `State`: `aim_hit`/`aim_block`/`aim_point` (the block in view within 200 blocks), `min_y`, `dimension`. See `mods/orbital-laser`.
- ABI 5 appends `State::player_flags`, `State::time_since_rest` and `State::attack_strength`.
  `horizon_native_abi::player_flags` defines the bits. Rest time is in game ticks, with `u32::MAX`
  for an unknown value. Attack strength ranges from 0 to 1.

In Rust, implement `horizon_native_abi::NativeMod` and call `export_mod!(MyMod)`; panics stay in the mod. The
Native ABI structs grow by appending fields. The game accepts mods built for its ABI version or an older one.
SDK mods use their own wire version. The SDK 0.4 `export_mod!` macro exports `horizon_sdk_wire_version`
alongside `horizon_sdk_entry`. The host drives libraries without the version export through wire v1.

## Build a mod for Android

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk                       # and an NDK: ANDROID_NDK_HOME
cargo install --path crates/cargo-horizon-mod
cd mods/hello-android                         # a cdylib on horizon-native-abi
cargo horizon-mod android                     # -> target/horizon-mod/hello_android.hnmod
cargo horizon-mod android --bundle my-mod.hnmod   # add the library to an existing source bundle
cargo horizon-mod android --lib libmine.so    # pack a library built elsewhere
```

`android` runs `cargo ndk -t arm64-v8a -P 26 build --release`, adds the library as
`bin/aarch64-linux-android/lib<id>.so`, sets `binaries` and checks the result.

## Install on the phone

- Open or share a `.hnmod` (or `.hmod`) with Horizon ("Install mod"), or tap **Profile → Install a mod**; or
- copy it into `Android/data/dev.horizonlab.horizon/files/mods/` (`horizon-native-mods/` works too).

Restart the game. **Options → Mods** lists every bundle: one with an Android library is on until turned
off there (turning it off stops it at once; turning it back on opens it without a restart, once it was
found at start). A bundle with no Android library, or one that fails to open, says why. The library is
copied into the app's own storage before it is opened, since external storage can't run code.

Prebuilt mods run native code with the game's rights, unsandboxed: install only mods you trust.
