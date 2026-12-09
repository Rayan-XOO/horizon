'use strict';
/* Horizon launcher page (docs/0.4.9-mockup/launcher-ui-0.5.0-v2.html).
   The drawing and the motion are the mock's; what the mock only pretended to do goes through
   the Android bridge (`Horizon`), which owns the files the game reads. */
const $ = id => document.getElementById(id);
const H = window.Horizon;
const PAGE_ORDER = ['home', 'versions', 'mods', 'skins', 'news', 'profile', 'settings', 'controls'];

/* ---- local launcher state (library of skins and layouts, language) ---- */
const DEFAULTS = { lang: '', skins: [], activeSkin: 'steve', skinChosen: false, layouts: [], activeLayout: '', layout: '', fontMode: 'pixel' };
let L;
try { L = Object.assign({}, DEFAULTS, JSON.parse(localStorage.getItem('horizon-launcher') || '{}')); }
catch (e) { L = Object.assign({}, DEFAULTS); }
function saveLocal() {
  try { localStorage.setItem('horizon-launcher', JSON.stringify(L)); return true; }
  catch (e) { toast(t('Хранилище переполнено или недоступно', 'Storage is full or unavailable')); return false; }
}

/* ---- the native state, pushed by the bridge ---- */
let N = {};
let booted = false;

/* ---- text ---- */
const RU = { lang: 'ru' };
let lang = 'ru';
const DICT = [
  ['+ Добавить PNG', '+ Add PNG'],
  ['+ Добавить кнопку', '+ Add button'],
  ['+ Создать', '+ Create'],
  ['+ Установить', '+ Install'],
  ['26.3 · около 525 МБ', '26.3 · about 525 MB'],
  ['3–16 символов: латиница, цифры и _', '3–16 characters: letters, digits and _'],
  ['Classic · крестовина', 'Classic · D-pad'],
  ['HORIZON • ПРЕДПРОСМОТР', 'HORIZON • PREVIEW'],
  ['Horizon в корне памяти', 'Horizon in the storage root'],
  ['Horizon для Android', 'Horizon for Android'],
  ['Horizon — неофициальный проект. Не связан с Mojang или Microsoft и не одобрен ими.', 'Horizon is an unofficial project. Not affiliated with or endorsed by Mojang or Microsoft.'],
  ['LOD (дальняя прорисовка)', 'LOD (far rendering)'],
  ['Modern · джойстик', 'Modern · joystick'],
  ['PvP', 'PvP'],
  ['АКТИВНЫЙ СКИН', 'ACTIVE SKIN'],
  ['Авто', 'Auto'],
  ['Аккаунт Microsoft', 'Microsoft account'],
  ['Без ограничения', 'Unlimited'],
  ['Библиотека скинов', 'Skin library'],
  ['Быстрые', 'Fast'],
  ['Быстрые действия', 'Quick actions'],
  ['Вернуть стандартный', 'Reset to default'],
  ['Вертикальная синхронизация', 'VSync'],
  ['Управление в игре', 'Controls in the game'],
  ['Выбери способ передвижения и раскладку кнопок.', 'Pick how you move and the button layout.'],
  ['Кнопки (крестовина)', 'Buttons (D-pad)'],
  ['Запомнить и больше не спрашивать', 'Remember and don\'t ask again'],
  ['Спрашивать раскладку при запуске', 'Ask for the layout on launch'],
  ['Экран', 'Screen'],
  ['Скрывать панель навигации в игре', 'Hide the navigation bar in the game'],
  ['Вырез экрана', 'Display cutout'],
  ['По краям экрана', 'Short edges'],
  ['Не заходить под камеру', 'Stay clear of the camera'],
  ['Всегда под камеру', 'Draw under the camera'],
  ['Взять предмет', 'Pick item'],
  ['Войти через Microsoft', 'Sign in with Microsoft'],
  ['Все', 'All'],
  ['Все новости ›', 'All news ›'],
  ['Все релизы на GitHub ↗', 'All releases on GitHub ↗'],
  ['Выбросить предмет', 'Drop item'],
  ['Вход по коду устройства для лицензионных серверов.', 'Device-code sign-in for licensed servers.'],
  ['Введи клавишу или команду', 'Enter a key or command'],
  ['Выбери действие. Можно добавить несколько кнопок одного типа.', 'Pick an action. You can add several buttons of one kind.'],
  ['Выбери игровое ядро', 'Choose the game core'],
  ['Выбери кнопку', 'Pick a button'],
  ['Выбранная кнопка', 'Selected button'],
  ['Выбранная раскладка', 'Selected layout'],
  ['Выбрать', 'Choose'],
  ['Выкл', 'Off'],
  ['Геймпад', 'Gamepad'],
  ['Графика', 'Graphics'],
  ['Генерация кадров', 'Frame generation'],
  ['Динамическое разрешение', 'Dynamic resolution'],
  ['Целевой FPS', 'Target FPS'],
  ['Телефон, баланс', 'Phone, balanced'],
  ['Телефон, производительность', 'Phone, performance'],
  ['Дальность прорисовки', 'Render distance'],
  ['Движение', 'Movement'],
  ['Достижения', 'Advancements'],
  ['Джойстик', 'Joystick'],
  ['Добавить кнопку', 'Add button'],
  ['Добавить свою', 'Add custom'],
  ['Действие', 'Action'],
  ['Другие версии потребуют отдельных ядер и ресурсов. Сейчас в прототипе доступна 26.3.', 'Other versions need their own cores and resources. Only 26.3 is available now.'],
  ['Дублировать', 'Duplicate'],
  ['Загрузить', 'Download'],
  ['Загрузить панель', 'Load toolbar'],
  ['Закрыть', 'Close'],
  ['ИГРАТЬ', 'PLAY'],
  ['Играть', 'Play'],
  ['Игровые ресурсы', 'Game resources'],
  ['Изменения сохраняются автоматически', 'Changes are saved automatically'],
  ['Импорт', 'Import'],
  ['Импорт ZIP', 'Import ZIP'],
  ['Импорт папки', 'Import folder'],
  ['Имя игрока', 'Player name'],
  ['Качество', 'Quality'],
  ['Команда', 'Command'],
  ['Интерфейс', 'Interface'],
  ['Использовать раскладку', 'Use this layout'],
  ['Как в Bedrock', 'Like Bedrock'],
  ['Классическая', 'Classic'],
  ['Клавиша / команда', 'Key / command'],
  ['Кнопка может вращать камеру', 'The button can turn the camera'],
  ['Кнопки геймпада', 'Gamepad buttons'],
  ['Копировать', 'Copy'],
  ['Крестовина', 'D-pad'],
  ['Локальный профиль', 'Local profile'],
  ['Максимальная производительность', 'Maximum performance'],
  ['Масштаб интерфейса', 'GUI scale'],
  ['Масштаб разрешения рендера', 'Render resolution scale'],
  ['Меньше', 'Lower'],
  ['Минимум', 'Minimum'],
  ['Модель рук', 'Arm model'],
  ['Миры', 'Worlds'],
  ['Моды', 'Mods'],
  ['Мои раскладки', 'My layouts'],
  ['Мультитач включён: несколько пальцев работают одновременно', 'Multitouch is on: several fingers work at once'],
  ['Название', 'Name'],
  ['Нет', 'None'],
  ['Плавная камера', 'Smooth camera'],
  ['Полный экран', 'Fullscreen'],
  ['Нет миров', 'No worlds'],
  ['Новое имя', 'New name'],
  ['Настрой внешний вид кнопок перед запуском.', 'Adjust the buttons before you play.'],
  ['Настройки', 'Settings'],
  ['Нативные моды', 'Native mods'],
  ['Нативные моды Horizon (.hnmod). Устанавливай только доверенные файлы.', 'Horizon native mods (.hnmod). Only install files you trust.'],
  ['Нативный Rust-клиент • неофициальный проект', 'A native Rust client • an unofficial project'],
  ['Неофициальный проект', 'Unofficial project'],
  ['Непрозрачность', 'Opacity'],
  ['Не удалось прочитать файл раскладки', 'Could not read the layout file'],
  ['Не удалось сохранить привязку геймпада', 'Could not save the gamepad bind'],
  ['Не удалось сбросить привязки', 'Could not reset the binds'],
  ['Облака', 'Clouds'],
  ['Обновление 0.4.9', 'Update 0.4.9'],
  ['Общая непрозрачность', 'Overall opacity'],
  ['Ограничение FPS', 'FPS limit'],
  ['Оригинальные файлы игры не входят в сборку. Импортируй свой шрифт для личного использования.', "The game's own files are not bundled. Import your own font for personal use."],
  ['Открыть папку', 'Open folder'],
  ['Отмена', 'Cancel'],
  ['Папка игры', 'Game folder'],
  ['Папка игры в корне памяти, нативные моды, сенсорное управление и загрузка ресурсов в приложении.', 'Game folder in the storage root, native mods, touch controls and in-app resource download.'],
  ['Папка: saves', 'Folder: saves'],
  ['Переименовать', 'Rename'],
  ['Пиксельный Horizon', 'Horizon pixel'],
  ['Подключить свой шрифт (TTF / WOFF2)', 'Use your own font (TTF / WOFF2)'],
  ['Плавное освещение', 'Smooth lighting'],
  ['Полные', 'Full'],
  ['Понятно', 'Got it'],
  ['Последний релиз', 'Latest release'],
  ['Предпросмотр', 'Preview'],
  ['Пресет', 'Preset'],
  ['Производительность', 'Performance'],
  ['Профиль', 'Profile'],
  ['Пустая', 'Empty'],
  ['Радиальное меню', 'Radial menu'],
  ['Размер', 'Size'],
  ['Раскладка', 'Layout'],
  ['Текстуры кнопок', 'Button textures'],
  ['Выбери набор, нарисуй свой и делись им. Нажми на кнопку, чтобы её перерисовать.', 'Pick a set, draw your own and share it. Tap a button to redraw it.'],
  ['Набор', 'Set'],
  ['+ Свой набор', '+ My own set'],
  ['↑ Импорт', '↑ Import'],
  ['↓ Экспорт', '↓ Export'],
  ['Поделиться', 'Share'],
  ['Карандаш', 'Pencil'],
  ['Ластик', 'Eraser'],
  ['Пипетка', 'Picker'],
  ['Заливка', 'Fill'],
  ['Цвет', 'Colour'],
  ['Отменить', 'Undo'],
  ['Загрузить PNG', 'Load PNG'],
  ['Как было', 'Restore'],
  ['Готово', 'Done'],
  ['Использовать набор', 'Use this set'],
  ['Настроить кнопки', 'Edit buttons'],
  ['Раскладки сохраняются на устройстве. JSON предназначен для обмена в этом лаунчере; для игры нужен нативный адаптер.', 'Layouts are saved on the device. JSON is for sharing in this launcher; the game uses the selected one.'],
  ['Раскладки управления', 'Control layouts'],
  ['Расположение кнопок ›', 'Button placement ›'],
  ['Рендер', 'Renderer'],
  ['Русский', 'Russian'],
  ['Сбалансированный', 'Balanced'],
  ['Сбросить', 'Reset'],
  ['Сбросить привязки', 'Reset binds'],
  ['Свайп проходит сквозь кнопку', 'Swipe passes through buttons'],
  ['Смена предмета', 'Swap offhand'],
  ['Свой', 'Custom'],
  ['Своя', 'Custom'],
  ['Своя клавиша / надпись', 'Custom key / label'],
  ['Свой шрифт', 'Custom font'],
  ['Системный', 'System'],
  ['Скины', 'Skins'],
  ['Скрыть', 'Hide'],
  ['Создавай свои раскладки, делись ими и настраивай кнопки прямо на экране.', 'Create your own layouts, share them and place buttons right on the screen.'],
  ['Сохранить', 'Save'],
  ['Сохранить панель', 'Save toolbar'],
  ['Сохраняй любимые скины и меняй их одним нажатием. PNG 64×64 или 64×32.', 'Keep your favourite skins and switch with one tap. PNG 64×64 or 64×32.'],
  ['Социальные функции', 'Social interactions'],
  ['Список изменений', 'Changelog'],
  ['Список игроков (Tab)', 'Player list (Tab)'],
  ['Стандарт', 'Standard'],
  ['Слот', 'Slot'],
  ['Стив', 'Steve'],
  ['Тонкая', 'Slim'],
  ['Требуется проверка', 'Check needed'],
  ['Эмодзи', 'Emote'],
  ['Удалить', 'Delete'],
  ['Удалить кнопку', 'Delete button'],
  ['Ультра', 'Ultra'],
  ['Управление', 'Controls'],
  ['Частицы', 'Particles'],
  ['Управление .hnmod', '.hnmod management'],
  ['Управление скином ›', 'Manage skin ›'],
  ['Установки', 'Versions'],
  ['Файлы игры', 'Game files'],
  ['Что нового', "What's new"],
  ['Шаблон', 'Template'],
  ['Шрифт', 'Font'],
  ['Экран', 'Screen'],
  ['Экспорт', 'Export'],
  ['Язык', 'Language'],
  ['← Назад', '← Back'],
  ['↑ Импорт JSON', '↑ Import JSON'],
  ['↓ Все раскладки', '↓ All layouts'],
  ['↓ Экспорт JSON', '↓ Export JSON'],
  ['↻ Вид сзади', '↻ Back view'],
  ['▤　ЧТО НОВОГО', "▤　WHAT'S NEW"],
  ['☷　НАСТРОЙКИ', '☷　SETTINGS']
];
const ATTR_DICT = [
  ['Макет игрового экрана', 'Game screen layout'],
  ['Настройки', 'Settings'],
  ['Повернуть персонажа', 'Rotate the character'],
  ['Поиск скинов', 'Search skins'],
  ['Предпросмотр персонажа', 'Character preview'],
  ['Например F6', 'For example F6'],
  ['Например Tab или /give', 'For example Tab or /give'],
  ['Поиск скинов…', 'Search skins…']
];
const EN = new Map(DICT.map(([ru, en]) => [en, ru]));
const RU2EN = new Map(DICT);
const ATTR_EN = new Map(ATTR_DICT.map(([ru, en]) => [en, ru]));
const RU2EN_ATTR = new Map(ATTR_DICT);
const textNodes = [];
const attrNodes = [];
function captureText() {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode: n => (n.parentElement && /^(SCRIPT|STYLE)$/.test(n.parentElement.tagName))
      ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT
  });
  let n;
  while ((n = walker.nextNode())) {
    const raw = n.nodeValue;
    const key = raw.trim();
    if (!key) continue;
    if (RU2EN.has(key) || EN.has(key)) textNodes.push({ node: n, ru: raw, key: RU2EN.has(key) ? key : EN.get(key) });
  }
  document.querySelectorAll('[placeholder],[aria-label],[title]').forEach(el => {
    for (const name of ['placeholder', 'aria-label', 'title']) {
      const v = el.getAttribute(name);
      if (!v) continue;
      const key = v.trim();
      if (RU2EN_ATTR.has(key) || ATTR_EN.has(key)) attrNodes.push({ el, name, ru: RU2EN_ATTR.has(key) ? key : ATTR_EN.get(key) });
    }
  });
}
const RU2UK = new Map([
  ['PvP', 'PvP'],
  ['Оригинальные файлы игры не входят в сборку. Импортируй свой шрифт для личного использования.', 'Оригінальні файли гри не входять до збірки. Імпортуй свій шрифт для особистого використання.'],
  ['Что нового', 'Що нового'],
  ['▤　ЧТО НОВОГО', '▤　ЩО НОВОГО'],
  ['+ Добавить PNG', '+ Додати PNG'],
  ['+ Добавить кнопку', '+ Додати кнопку'],
  ['+ Создать', '+ Створити'],
  ['+ Установить', '+ Встановити'],
  ['26.3 · около 525 МБ', '26.3 · близько 525 МБ'],
  ['3–16 символов: латиница, цифры и _', '3–16 символів: латиниця, цифри та _'],
  ['Classic · крестовина', 'Classic · хрестовина'],
  ['HORIZON • ПРЕДПРОСМОТР', 'HORIZON • ПОПЕРЕДНІЙ ПЕРЕГЛЯД'],
  ['Horizon в корне памяти', 'Horizon у корені пам\'яті'],
  ['Horizon для Android', 'Horizon для Android'],
  ['Horizon — неофициальный проект. Не связан с Mojang или Microsoft и не одобрен ими.', 'Horizon — неофіційний проєкт. Не пов\'язаний з Mojang або Microsoft і не схвалений ними.'],
  ['LOD (дальняя прорисовка)', 'LOD (далеке промальовування)'],
  ['Modern · джойстик', 'Modern · джойстик'],
  ['АКТИВНЫЙ СКИН', 'АКТИВНИЙ СКІН'],
  ['Авто', 'Авто'],
  ['Аккаунт Microsoft', 'Акаунт Microsoft'],
  ['Без ограничения', 'Без обмеження'],
  ['Библиотека скинов', 'Бібліотека скінів'],
  ['Быстрые', 'Швидкі'],
  ['Быстрые действия', 'Швидкі дії'],
  ['Вернуть стандартный', 'Повернути стандартний'],
  ['Вертикальная синхронизация', 'Вертикальна синхронізація'],
  ['Управление в игре', 'Керування в грі'],
  ['Выбери способ передвижения и раскладку кнопок.', 'Обери спосіб пересування та розкладку кнопок.'],
  ['Кнопки (крестовина)', 'Кнопки (хрестовина)'],
  ['Запомнить и больше не спрашивать', 'Запам\'ятати й більше не питати'],
  ['Спрашивать раскладку при запуске', 'Питати розкладку під час запуску'],
  ['Экран', 'Екран'],
  ['Скрывать панель навигации в игре', 'Приховувати панель навігації в грі'],
  ['Вырез экрана', 'Виріз екрана'],
  ['По краям экрана', 'По краях екрана'],
  ['Не заходить под камеру', 'Не заходити під камеру'],
  ['Всегда под камеру', 'Завжди під камеру'],
  ['Взять предмет', 'Взяти предмет'],
  ['Войти через Microsoft', 'Увійти через Microsoft'],
  ['Все', 'Усі'],
  ['Все новости ›', 'Усі новини ›'],
  ['Все релизы на GitHub ↗', 'Усі релізи на GitHub ↗'],
  ['Выбросить предмет', 'Викинути предмет'],
  ['Вход по коду устройства для лицензионных серверов.', 'Вхід за кодом пристрою для ліцензійних серверів.'],
  ['Введи клавишу или команду', 'Введи клавішу або команду'],
  ['Выбери действие. Можно добавить несколько кнопок одного типа.', 'Обери дію. Можна додати кілька кнопок одного типу.'],
  ['Выбери игровое ядро', 'Обери ігрове ядро'],
  ['Выбери кнопку', 'Обери кнопку'],
  ['Выбранная кнопка', 'Вибрана кнопка'],
  ['Выбранная раскладка', 'Вибрана розкладка'],
  ['Выбрать', 'Вибрати'],
  ['Выкл', 'Вимк'],
  ['Геймпад', 'Геймпад'],
  ['Графика', 'Графіка'],
  ['Генерация кадров', 'Генерація кадрів'],
  ['Динамическое разрешение', 'Динамічна роздільність'],
  ['Целевой FPS', 'Цільовий FPS'],
  ['Телефон, баланс', 'Телефон, баланс'],
  ['Телефон, производительность', 'Телефон, продуктивність'],
  ['Дальность прорисовки', 'Дальність промальовування'],
  ['Движение', 'Рух'],
  ['Достижения', 'Досягнення'],
  ['Джойстик', 'Джойстик'],
  ['Добавить кнопку', 'Додати кнопку'],
  ['Добавить свою', 'Додати свою'],
  ['Действие', 'Дія'],
  ['Другие версии потребуют отдельных ядер и ресурсов. Сейчас в прототипе доступна 26.3.', 'Інші версії потребуватимуть окремих ядер і ресурсів. Зараз у прототипі доступна 26.3.'],
  ['Дублировать', 'Дублювати'],
  ['Загрузить', 'Завантажити'],
  ['Загрузить панель', 'Завантажити панель'],
  ['Закрыть', 'Закрити'],
  ['ИГРАТЬ', 'ГРАТИ'],
  ['Играть', 'Грати'],
  ['Игровые ресурсы', 'Ігрові ресурси'],
  ['Изменения сохраняются автоматически', 'Зміни зберігаються автоматично'],
  ['Импорт', 'Імпорт'],
  ['Импорт ZIP', 'Імпорт ZIP'],
  ['Импорт папки', 'Імпорт теки'],
  ['Имя игрока', 'Ім\'я гравця'],
  ['Качество', 'Якість'],
  ['Команда', 'Команда'],
  ['Интерфейс', 'Інтерфейс'],
  ['Использовать раскладку', 'Використати розкладку'],
  ['Как в Bedrock', 'Як у Bedrock'],
  ['Классическая', 'Класична'],
  ['Клавиша / команда', 'Клавіша / команда'],
  ['Кнопка может вращать камеру', 'Кнопка може обертати камеру'],
  ['Кнопки геймпада', 'Кнопки геймпада'],
  ['Копировать', 'Копіювати'],
  ['Крестовина', 'Хрестовина'],
  ['Локальный профиль', 'Локальний профіль'],
  ['Максимальная производительность', 'Максимальна продуктивність'],
  ['Масштаб интерфейса', 'Масштаб інтерфейсу'],
  ['Масштаб разрешения рендера', 'Масштаб роздільності рендера'],
  ['Меньше', 'Менше'],
  ['Минимум', 'Мінімум'],
  ['Модель рук', 'Модель рук'],
  ['Миры', 'Світи'],
  ['Моды', 'Моди'],
  ['Мои раскладки', 'Мої розкладки'],
  ['Мультитач включён: несколько пальцев работают одновременно', 'Мультитач увімкнено: кілька пальців працюють одночасно'],
  ['Название', 'Назва'],
  ['Нет', 'Ні'],
  ['Плавная камера', 'Плавна камера'],
  ['Полный экран', 'Повний екран'],
  ['Нет миров', 'Немає світів'],
  ['Новое имя', 'Нове ім\'я'],
  ['Настрой внешний вид кнопок перед запуском.', 'Налаштуй вигляд кнопок перед запуском.'],
  ['Настройки', 'Налаштування'],
  ['Нативные моды', 'Нативні моди'],
  ['Нативные моды Horizon (.hnmod). Устанавливай только доверенные файлы.', 'Нативні моди Horizon (.hnmod). Встановлюй лише перевірені файли.'],
  ['Нативный Rust-клиент • неофициальный проект', 'Нативний Rust-клієнт • неофіційний проєкт'],
  ['Неофициальный проект', 'Неофіційний проєкт'],
  ['Непрозрачность', 'Непрозорість'],
  ['Не удалось прочитать файл раскладки', 'Не вдалося прочитати файл розкладки'],
  ['Не удалось сохранить привязку геймпада', 'Не вдалося зберегти прив\'язку геймпада'],
  ['Не удалось сбросить привязки', 'Не вдалося скинути прив\'язки'],
  ['Облака', 'Хмари'],
  ['Обновление 0.4.9', 'Оновлення 0.4.9'],
  ['Общая непрозрачность', 'Загальна непрозорість'],
  ['Ограничение FPS', 'Обмеження FPS'],
  ['Открыть папку', 'Відкрити теку'],
  ['Отмена', 'Скасувати'],
  ['Папка игры', 'Тека гри'],
  ['Папка игры в корне памяти, нативные моды, сенсорное управление и загрузка ресурсов в приложении.', 'Тека гри в корені пам\'яті, нативні моди, сенсорне керування та завантаження ресурсів у застосунку.'],
  ['Папка: saves', 'Тека: saves'],
  ['Переименовать', 'Перейменувати'],
  ['Пиксельный Horizon', 'Піксельний Horizon'],
  ['Подключить свой шрифт (TTF / WOFF2)', 'Підключити свій шрифт (TTF / WOFF2)'],
  ['Плавное освещение', 'Плавне освітлення'],
  ['Полные', 'Повні'],
  ['Понятно', 'Зрозуміло'],
  ['Последний релиз', 'Останній реліз'],
  ['Предпросмотр', 'Попередній перегляд'],
  ['Пресет', 'Пресет'],
  ['Производительность', 'Продуктивність'],
  ['Профиль', 'Профіль'],
  ['Пустая', 'Порожня'],
  ['Радиальное меню', 'Радіальне меню'],
  ['Размер', 'Розмір'],
  ['Раскладка', 'Розкладка'],
  ['Текстуры кнопок', 'Текстури кнопок'],
  ['Выбери набор, нарисуй свой и делись им. Нажми на кнопку, чтобы её перерисовать.', 'Обери набір, намалюй свій і ділися ним. Торкнися кнопки, щоб її перемалювати.'],
  ['Набор', 'Набір'],
  ['+ Свой набор', '+ Свій набір'],
  ['↑ Импорт', '↑ Імпорт'],
  ['↓ Экспорт', '↓ Експорт'],
  ['Поделиться', 'Поділитися'],
  ['Карандаш', 'Олівець'],
  ['Ластик', 'Гумка'],
  ['Пипетка', 'Піпетка'],
  ['Заливка', 'Заливка'],
  ['Цвет', 'Колір'],
  ['Отменить', 'Скасувати дію'],
  ['Загрузить PNG', 'Завантажити PNG'],
  ['Как было', 'Як було'],
  ['Использовать набор', 'Використати набір'],
  ['Настроить кнопки', 'Налаштувати кнопки'],
  ['Раскладки сохраняются на устройстве. JSON предназначен для обмена в этом лаунчере; для игры нужен нативный адаптер.', 'Розкладки зберігаються на пристрої. JSON призначений для обміну в цьому лаунчері; для гри потрібен нативний адаптер.'],
  ['Раскладки управления', 'Розкладки керування'],
  ['Расположение кнопок ›', 'Розташування кнопок ›'],
  ['Рендер', 'Рендер'],
  ['Русский', 'Російська'],
  ['Сбалансированный', 'Збалансований'],
  ['Сбросить', 'Скинути'],
  ['Сбросить привязки', 'Скинути прив\'язки'],
  ['Свайп проходит сквозь кнопку', 'Свайп проходить крізь кнопку'],
  ['Смена предмета', 'Зміна предмета'],
  ['Свой', 'Свій'],
  ['Своя', 'Своя'],
  ['Своя клавиша / надпись', 'Своя клавіша / напис'],
  ['Свой шрифт', 'Свій шрифт'],
  ['Системный', 'Системна'],
  ['Скины', 'Скіни'],
  ['Скрыть', 'Приховати'],
  ['Создавай свои раскладки, делись ими и настраивай кнопки прямо на экране.', 'Створюй свої розкладки, ділися ними й налаштовуй кнопки просто на екрані.'],
  ['Сохранить', 'Зберегти'],
  ['Сохранить панель', 'Зберегти панель'],
  ['Сохраняй любимые скины и меняй их одним нажатием. PNG 64×64 или 64×32.', 'Зберігай улюблені скіни й змінюй їх одним натисканням. PNG 64×64 або 64×32.'],
  ['Социальные функции', 'Соціальні функції'],
  ['Список изменений', 'Список змін'],
  ['Список игроков (Tab)', 'Список гравців (Tab)'],
  ['Стандарт', 'Стандарт'],
  ['Слот', 'Слот'],
  ['Стив', 'Стів'],
  ['Тонкая', 'Тонка'],
  ['Требуется проверка', 'Потрібна перевірка'],
  ['Эмодзи', 'Емодзі'],
  ['Удалить', 'Видалити'],
  ['Удалить кнопку', 'Видалити кнопку'],
  ['Ультра', 'Ультра'],
  ['Управление', 'Керування'],
  ['Частицы', 'Частинки'],
  ['Управление .hnmod', 'Керування .hnmod'],
  ['Управление скином ›', 'Керування скіном ›'],
  ['Установки', 'Встановлення'],
  ['Файлы игры', 'Файли гри'],
  ['Шаблон', 'Шаблон'],
  ['Шрифт', 'Шрифт'],
  ['Экспорт', 'Експорт'],
  ['Язык', 'Мова'],
  ['← Назад', '← Назад'],
  ['↑ Импорт JSON', '↑ Імпорт JSON'],
  ['↓ Все раскладки', '↓ Усі розкладки'],
  ['↓ Экспорт JSON', '↓ Експорт JSON'],
  ['↻ Вид сзади', '↻ Вигляд ззаду'],
  ['☷　НАСТРОЙКИ', '☷　НАЛАШТУВАННЯ'],
  ['Макет игрового экрана', 'Макет ігрового екрана'],
  ['Повернуть персонажа', 'Повернути персонажа'],
  ['Поиск скинов', 'Пошук скінів'],
  ['Предпросмотр персонажа', 'Попередній перегляд персонажа'],
  ['Например F6', 'Наприклад F6'],
  ['Например Tab или /give', 'Наприклад Tab або /give'],
  ['Поиск скинов…', 'Пошук скінів…'],
  ['Новый лаунчер по макету: вкладки Играть, Установки, Моды, Скины, Список изменений, боковая панель и нижняя навигация на телефоне.', 'Новий лаунчер за макетом: вкладки Грати, Встановлення, Моди, Скіни, Список змін, бічна панель і нижня навігація на телефоні.'],
  ['Менеджер раскладок управления: создать, копировать, переименовать, удалить, импорт/экспорт JSON, джойстик/крестовина, превью 20:9, 16:9, 4:3; размер, прозрачность, скрыть, дублировать, добавить кнопку. Игра применяет выбранную раскладку.', 'Менеджер розкладок керування: створити, копіювати, перейменувати, видалити, імпорт/експорт JSON, джойстик/хрестовина, превʼю 20:9, 16:9, 4:3; розмір, прозорість, приховати, дублювати, додати кнопку. Гра застосовує вибрану розкладку.'],
  ['Графические настройки в лаунчере пишут в те же опции, что читает игра: рендер Vulkan/GLES3, пресет, дальность, LOD, лимит FPS до 260, масштаб разрешения и интерфейса, облака, частицы, плавное освещение, VSync.', 'Графічні налаштування в лаунчері пишуть у ті самі опції, що читає гра: рендер Vulkan/GLES3, пресет, дальність, LOD, ліміт FPS до 260, масштаб роздільності та інтерфейсу, хмари, частинки, плавне освітлення, VSync.'],
  ['Скины: библиотека, поиск, PNG 64×64/64×32, модель рук, превью и вид сзади, экспорт PNG и ZIP, сброс на Стива.', 'Скіни: бібліотека, пошук, PNG 64×64/64×32, модель рук, превʼю та вигляд ззаду, експорт PNG і ZIP, скидання на Стіва.'],
  ['Моды и паки: установка .hnmod, .hmod, .hshader и zip с shaders/ или pack.mcmeta, включение и удаление, рабочая кнопка «Открыть папку».', 'Моди й паки: встановлення .hnmod, .hmod, .hshader і zip з shaders/ або pack.mcmeta, увімкнення й видалення, робоча кнопка «Відкрити теку».'],
  ['Профиль: ник 3–16 символов и вход Microsoft, как раньше.', 'Профіль: нік 3–16 символів і вхід Microsoft, як раніше.'],
  ['Миры: импорт из ZIP или папки через системный пикер, экспорт в ZIP в `Download/Horizon`, переименование и удаление из лаунчера.', 'Світи: імпорт із ZIP або теки через системний пікер, експорт у ZIP у `Download/Horizon`, перейменування й видалення з лаунчера.'],
  ['Управление: произвольные клавиши и команды на кнопках (включая Tab и список игроков), привязки геймпада, мультитач и глобальный свайп сквозь кнопки.', 'Керування: довільні клавіші й команди на кнопках (зокрема Tab і список гравців), прив\'язки геймпада, мультитач і глобальний свайп крізь кнопки.'],
  ['Папка игры: Android/data или Horizon в корне памяти, перенос одним нажатием.', 'Тека гри: Android/data або Horizon у корені пам\'яті, перенесення одним натисканням.'],
  ['Два языка интерфейса: русский и английский, по умолчанию язык системы.', 'Три мови інтерфейсу: російська, англійська й українська, за замовчуванням мова системи.'],
  ['Хранилище переполнено или недоступно', 'Сховище переповнене або недоступне'],
  ['Вход выполнен: ', 'Вхід виконано: '],
  ['Вход не выполнен: ', 'Вхід не виконано: '],
  ['Игрок', 'Гравець'],
  ['Готово', 'Готово'],
  ['Проверить', 'Перевірити'],
  ['Файлы игры на месте', 'Файли гри на місці'],
  ['Загрузка', 'Завантаження'],
  ['Загрузка…', 'Завантаження…'],
  ['Ошибка', 'Помилка'],
  ['Повторить', 'Повторити'],
  ['Файлы игры готовы', 'Файли гри готові'],
  [' МБ', ' МБ'],
  ['Загрузка остановилась', 'Завантаження зупинилося'],
  ['Подготовка', 'Підготовка'],
  ['Скачивание игры', 'Завантаження гри'],
  ['Распаковка', 'Розпакування'],
  ['Звуки, шрифты и языки', 'Звуки, шрифти й мови'],
  ['Данные Horizon', 'Дані Horizon'],
  ['Нет доступа к папке игры. Android не даёт писать в Android/data или в корень памяти. Откройте Настройки → Папка игры и выберите «Android/data» или выдайте Horizon доступ ко всем файлам. Пакет horizon-derived.zip можно положить в «Загрузки» и импортировать кнопкой «Импорт», ПК не нужен.', 'Немає доступу до теки гри. Android не дає писати в Android/data або в корінь пам\'яті. Відкрийте Налаштування → Тека гри й виберіть «Android/data» або надайте Horizon доступ до всіх файлів. Пакет horizon-derived.zip можна покласти в «Завантаження» й імпортувати кнопкою «Імпорт», ПК не потрібен.'],
  ['Закончилось место на телефоне.', 'Закінчилося місце на телефоні.'],
  ['Не найден пакет данных Horizon. Импортируйте horizon-derived.zip и нажмите «Загрузить».', 'Не знайдено пакет даних Horizon. Імпортуйте horizon-derived.zip і натисніть «Завантажити».'],
  ['Файл на сервере не найден (404). Обновите Horizon.', 'Файл на сервері не знайдено (404). Оновіть Horizon.'],
  ['Сервер не отдал файл. Подождите или смените сеть.', 'Сервер не віддав файл. Зачекайте або змініть мережу.'],
  ['Сервер загрузки временно недоступен.', 'Сервер завантаження тимчасово недоступний.'],
  ['Защищённое соединение не установилось. Проверьте дату и время.', 'Захищене з\'єднання не встановилося. Перевірте дату й час.'],
  ['Пакет данных повреждён. Удалите horizon-derived.zip и повторите.', 'Пакет даних пошкоджено. Видаліть horizon-derived.zip і повторіть.'],
  ['Файл скачался с ошибкой. Нажмите «Повторить».', 'Файл завантажився з помилкою. Натисніть «Повторити».'],
  ['Нет связи с сервером. Проверьте интернет.', 'Немає зв\'язку із сервером. Перевірте інтернет.'],
  ['Что-то пошло не так. Нажмите «Повторить», загрузка продолжится.', 'Щось пішло не так. Натисніть «Повторити», завантаження продовжиться.'],
  ['Сначала загрузите файлы игры.', 'Спершу завантажте файли гри.'],
  ['Архив на месте', 'Архів на місці'],
  [' Б', ' Б'],
  [' КБ', ' КБ'],
  [' ГБ', ' ГБ'],
  ['Мир импортирован', 'Світ імпортовано'],
  ['Импорт мира', 'Імпорт світу'],
  ['Экспорт мира', 'Експорт світу'],
  ['Мир экспортирован', 'Світ експортовано'],
  ['Переименовать мир', 'Перейменувати світ'],
  ['Не удалось переименовать', 'Не вдалося перейменувати'],
  ['Мир переименован', 'Світ перейменовано'],
  ['Удалить мир', 'Видалити світ'],
  ['Удалить «', 'Видалити «'],
  ['Не удалось удалить', 'Не вдалося видалити'],
  ['Мир удалён', 'Світ видалено'],
  ['Выбрана версия 26.3', 'Вибрано версію 26.3'],
  ['Скин игры', 'Скін гри'],
  ['Стандартный скин · ', 'Стандартний скін · '],
  ['↻ Вид спереди', '↻ Вигляд спереду'],
  ['✓ Используется', '✓ Використовується'],
  ['Стандартный', 'Стандартний'],
  ['Тонкие руки', 'Тонкі руки'],
  ['Переименовать ', 'Перейменувати '],
  ['Название скина', 'Назва скіна'],
  ['Удалить ', 'Видалити '],
  ['Удалить скин «', 'Видалити скін «'],
  ['Скин удалён', 'Скін видалено'],
  ['Скины не найдены', 'Скіни не знайдено'],
  ['Не удалось применить скин', 'Не вдалося застосувати скін'],
  ['Выбран скин: ', 'Вибрано скін: '],
  ['Сохранено: ', 'Збережено: '],
  ['Файл слишком большой', 'Файл завеликий'],
  ['Ошибка чтения', 'Помилка читання'],
  ['Неверный файл', 'Неправильний файл'],
  ['Неверный PNG', 'Неправильний PNG'],
  ['Повреждённый PNG', 'Пошкоджений PNG'],
  ['Нужен PNG 64×64 или 64×32', 'Потрібен PNG 64×64 або 64×32'],
  ['Добавлено: ', 'Додано: '],
  [' · Не принято: ', ' · Не прийнято: '],
  [' · Уже в библиотеке', ' · Уже в бібліотеці'],
  ['Выйти из аккаунта', 'Вийти з акаунта'],
  ['Ник: 3–16 символов, только латиница, цифры и _', 'Нік: 3–16 символів, лише латиниця, цифри та _'],
  ['Не удалось сохранить имя', 'Не вдалося зберегти ім\'я'],
  ['Имя сохранено', 'Ім\'я збережено'],
  ['Вышли из аккаунта', 'Вийшли з акаунта'],
  [' чанков', ' чанків'],
  ['Не удалось прочитать шрифт', 'Не вдалося прочитати шрифт'],
  ['Шрифт подключён', 'Шрифт підключено'],
  ['Моды не установлены', 'Моди не встановлено'],
  ['Включить ', 'Увімкнути '],
  [' · нативный', ' · нативний'],
  ['Удалено', 'Видалено'],
  ['Установлено', 'Встановлено'],
  ['Не удалось установить', 'Не вдалося встановити'],
  ['Выбрано', 'Вибрано'],
  ['Прыжок', 'Стрибок'],
  ['Инвентарь', 'Інвентар'],
  ['Предыдущий слот', 'Попередній слот'],
  ['Следующий слот', 'Наступний слот'],
  ['Взаимодействие', 'Взаємодія'],
  ['Атака', 'Атака'],
  ['Спринт', 'Спринт'],
  ['Присед', 'Присід'],
  ['Камера (F5)', 'Камера (F5)'],
  ['Чат', 'Чат'],
  ['Скриншот (F2)', 'Скріншот (F2)'],
  ['Скрыть HUD (F1)', 'Приховати HUD (F1)'],
  ['Неверный список кнопок (до 64)', 'Неправильний список кнопок (до 64)'],
  ['Некорректная кнопка', 'Некоректна кнопка'],
  ['Неизвестное действие: ', 'Невідома дія: '],
  ['Без названия', 'Без назви'],
  ['Своя клавиша', 'Своя клавіша'],
  ['✓ Сохранено на устройстве', '✓ Збережено на пристрої'],
  ['Не удалось сохранить на устройстве', 'Не вдалося зберегти на пристрої'],
  ['Кнопки не добавлены', 'Кнопки не додано'],
  [' (скрыта)', ' (прихована)'],
  ['Показать', 'Показати'],
  ['Редактировать', 'Редагувати'],
  ['Сбросить только текущую раскладку?', 'Скинути лише поточну розкладку?'],
  ['Максимум 64 кнопки', 'Максимум 64 кнопки'],
  ['Максимум 40 раскладок', 'Максимум 40 розкладок'],
  ['Новая раскладка', 'Нова розкладка'],
  ['Копировать раскладку', 'Копіювати розкладку'],
  ['Переименовать раскладку', 'Перейменувати розкладку'],
  [' — копия', ' — копія'],
  ['Удалить раскладку «', 'Видалити розкладку «'],
  ['Неподдерживаемый формат раскладки', 'Непідтримуваний формат розкладки'],
  ['Лимит библиотеки — 40 раскладок', 'Ліміт бібліотеки — 40 розкладок'],
  ['Импортировано: ', 'Імпортовано: '],
  ['Импорт отклонён: ', 'Імпорт відхилено: '],
  ['Раскладка выбрана — игра применит её при запуске', 'Розкладку вибрано — гра застосує її під час запуску'],
  ['Выбор', 'Вибір'],
]);
/** The page's text in the chosen language: Russian is the source, English and Ukrainian are looked up. */
function tr3(ru, en) { return lang === 'en' ? en : lang === 'uk' ? (RU2UK.get(ru) || ru) : ru; }
function t(ru, en) { return tr3(ru, en); }
function sysLang() { const n = (navigator.language || 'ru').toLowerCase(); return n.startsWith('uk') ? 'uk' : n.startsWith('ru') ? 'ru' : 'en'; }

function applyLang() {
  document.documentElement.lang = lang;
  for (const { node, ru, key } of textNodes) {
    const lead = ru.match(/^\s*/)[0], trail = ru.match(/\s*$/)[0];
    node.nodeValue = lead + tr3(key, RU2EN.get(key) || key) + trail;
  }
  for (const { el, name, ru } of attrNodes) {
    el.setAttribute(name, tr3(ru, RU2EN_ATTR.get(ru) || ru));
  }
  for (const [id, text] of Object.entries(DYNAMIC)) {
    const el = $(id);
    if (el) el.textContent = tr3(text[0], text[1]);
  }
  if (N.version) document.title = 'Horizon ' + N.version;
}
const DYNAMIC = {};
function setText(id, ru, en) { DYNAMIC[id] = [ru, en]; const el = $(id); if (el) el.textContent = tr3(ru, en); }

/* ---- toast and dialog (the mock's own) ---- */
function toast(s) {
  const el = $('toast');
  el.textContent = s;
  el.style.display = 'block';
  el.classList.remove('motion-toast');
  void el.offsetWidth;
  el.classList.add('motion-toast');
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { el.style.display = 'none'; }, 2600);
}
let dialogDone = null;
function showDialog(title, text, ok, cancel, input, done) {
  dialogDone = done || null;
  $('dialogTitle').textContent = title;
  $('dialogText').textContent = text;
  $('dialogInputWrap').hidden = !input;
  $('dialogInput').value = input || '';
  $('dialogCancel').hidden = !cancel;
  $('closeDialog').textContent = ok;
  $('dialog').showModal();
  if (input) $('dialogInput').focus();
}
function dialog(title, text) {
  showDialog(title, text, t('Понятно', 'Got it'), false, false, null);
}
function askText(title, text, value) {
  return new Promise(resolve => showDialog(title, text, t('Сохранить', 'Save'), true, value, resolve));
}
function askConfirm(title, text, ok) {
  return new Promise(resolve => showDialog(title, text, ok, true, false, resolve));
}
function finishDialog(value) {
  const done = dialogDone;
  dialogDone = null;
  if (done) done(value);
  if ($('dialog').open) $('dialog').close();
}
$('closeDialog').onclick = () => finishDialog($('dialogInputWrap').hidden ? true : $('dialogInput').value.trim());
$('dialogCancel').onclick = () => finishDialog($('dialogInputWrap').hidden ? false : null);
$('dialog').addEventListener('close', () => {
  const done = dialogDone;
  dialogDone = null;
  if (done) done(null);
});

/* ---- the bridge ---- */
let seq = 0;
const pending = new Map();
function nativeCall(action, payload = {}) {
  if (!H || typeof H.request !== 'function') return Promise.resolve({ error: 'no bridge' });
  const id = 'r' + (++seq);
  return new Promise(resolve => {
    pending.set(id, resolve);
    try {
      H.request(JSON.stringify({ action, payload, id }));
    } catch (e) {
      pending.delete(id);
      resolve({ error: 'bridge' });
    }
    setTimeout(() => {
      if (pending.has(id)) { pending.delete(id); resolve({ error: 'timeout' }); }
    }, 20000);
  });
}
function fire(action, payload = {}) {
  if (!H || typeof H.request !== 'function') return false;
  try {
    H.request(JSON.stringify({ action, payload }));
    return true;
  } catch (e) {
    return false;
  }
}

/* ---- navigation (the mock's go) ---- */
let currentPage = null;
function go(p, record = true) {
  if (!$('' + p) || !$('' + p).classList.contains('page')) p = 'home';
  if (currentPage === p) return;
  const back = currentPage !== null && PAGE_ORDER.indexOf(p) < PAGE_ORDER.indexOf(currentPage);
  document.querySelectorAll('.page').forEach(x => {
    x.classList.remove('motion-in', 'motion-back');
    x.classList.toggle('hidden', x.id !== p);
  });
  document.querySelectorAll('[data-go]').forEach(x => {
    const edition = x.classList.contains('edition');
    const nav = x.matches('.tabs button,footer button,.sidefoot button');
    const active = edition || (nav && (x.dataset.go === p
      || (p === 'controls' && x.dataset.go === 'settings')
      || (p === 'versions' && x.closest('footer') && x.dataset.go === 'home')));
    x.classList.toggle('active', active);
    if (x.tagName === 'BUTTON' && nav) {
      if (active) x.setAttribute('aria-current', 'page'); else x.removeAttribute('aria-current');
    }
    if (edition) x.setAttribute('aria-current', 'true');
  });
  const target = $('' + p);
  target.querySelectorAll('.panel,.newsgrid article,.sectionhead').forEach((x, i) =>
    x.style.setProperty('--delay', Math.min(i * 35, 140) + 'ms'));
  target.classList.add('motion-in');
  if (back) target.classList.add('motion-back');
  currentPage = p;
  window.scrollTo(0, 0);
  if (location.hash !== '#' + p) {
    try { history[record ? 'pushState' : 'replaceState'](null, '', '#' + p); }
    catch (e) { location.hash = p; }
  }
  const tab = document.querySelector('.tabs button.active');
  if (tab) {
    const n = tab.parentElement;
    n.scrollLeft = tab.offsetLeft - n.offsetLeft - (n.clientWidth - tab.offsetWidth) / 2;
  }
  if (p === 'skins') renderLibrary();
  if (p === 'mods') renderMods();
  if (p === 'controls') renderTouch();
}
document.addEventListener('click', e => {
  const el = e.target.closest('[data-go]');
  if (el) go(el.dataset.go);
});
window.addEventListener('hashchange', () => go(location.hash.slice(1), false));
window.addEventListener('popstate', () => go(location.hash.slice(1), false));
document.addEventListener('keydown', e => {
  if ((e.key === 'Enter' || e.key === ' ') && e.target.matches('[role=button][data-go]')) {
    e.preventDefault();
    go(e.target.dataset.go);
  }
});

/* ---- the page's API for the bridge ---- */
window.HorizonUI = {
  state(json) {
    // The bridge passes a JS object literal (LauncherActivity.call); a string comes from Horizon.state().
    try { N = (typeof json === 'string' ? JSON.parse(json) : json) || {}; } catch (e) { N = {}; }
    if (!booted) {
      booted = true;
      boot();
    }
    render();
  },
  onResult(id, json) {
    const r = pending.get(id);
    if (!r) return;
    pending.delete(id);
    r(json);
  },
  setup(json) {
    try { onSetup(typeof json === 'string' ? JSON.parse(json) : json); } catch (e) { }
  },
  signedIn(name) {
    toast(t('Вход выполнен: ', 'Signed in: ') + name);
    refresh();
  },
  signInFailed(error) {
    toast(t('Вход не выполнен: ', 'Sign-in failed: ') + error);
  },
  back() {
    if (window.closeLayoutStudio && window.closeLayoutStudio()) return;
    if (pickerOpen()) return closePicker();
    const order = ['home', 'profile', 'settings', 'skins', 'mods', 'versions', 'news', 'controls'];
    if (currentPage === 'controls') return go('settings');
    if (currentPage && currentPage !== 'home') return go('home');
    if (window.history.length > 1) window.history.back();
  },
  notify: s => toast(s),
  go: p => {
    if (p === 'studio' && window.openLayoutStudio) {
      go('controls');
      return window.openLayoutStudio(true);
    }
    go(p);
  }
};

function refresh() { fire('refresh'); }

/* ---- what the page shows from the native state ---- */
function boot() {
  captureText();
  lang = L.lang || (N.language || '') || sysLang();
  applyLang();
  render();
}
function render() {
  if (!booted) return;
  const nick = N.nick || '';
  $('sideName').textContent = nick || t('Игрок', 'Player');
  $('topName').textContent = nick || t('Игрок', 'Player');
  if ($('nick') && document.activeElement !== $('nick')) $('nick').value = nick;
  const v = N.version || '0.4.9.1';
  const ver = document.querySelector('.sidefoot small');
  if (ver) ver.innerHTML = 'Horizon • ' + v + '<br>' + t('Неофициальный проект', 'Unofficial project');
  renderPlay();
  renderWorlds();
  renderSettings();
  renderProfile();
  renderSkins();
  renderMods();
  renderVersions();
  renderChangelog();
  renderControls();
}

/* ---- Play ---- */
function renderPlay() {
  const ready = !!N.ready;
  const status = $('status');
  const btn = $('download');
  const text = $('progressText');
  if (!status) return;
  if (ready) {
    status.textContent = t('Готово', 'Ready');
    btn.textContent = t('Проверить', 'Check');
    text.textContent = t('Файлы игры на месте', 'The game files are in place');
    $('bar').style.width = '100%';
  } else if (setupRunning) {
    status.textContent = t('Загрузка', 'Downloading');
    btn.textContent = t('Загрузка…', 'Downloading…');
  } else if (setupError) {
    status.textContent = t('Ошибка', 'Error');
    btn.textContent = t('Повторить', 'Retry');
    text.textContent = setupError;
  } else {
    status.textContent = t('Требуется проверка', 'Check needed');
    btn.textContent = t('Загрузить', 'Download');
    text.textContent = t('Нажмите «Загрузить», чтобы получить файлы игры.', 'Tap Download to get the game files.');
  }
  $('packName').textContent = N.derived ? 'horizon-derived.zip ✓' : 'horizon-derived.zip';
}
let setupRunning = false;
let setupError = '';
const progressTrack = $('bar').parentElement;
const syncMotion = () => {
  const v = parseFloat($('bar').style.width) || 0;
  progressTrack.classList.toggle('is-loading', setupRunning && v > 0 && v < 100);
};
const progressObserver = new MutationObserver(syncMotion);
progressObserver.observe($('bar'), { attributes: true, attributeFilter: ['style'] });
syncMotion();
function onSetup(s) {
  setupRunning = s.state === 'run';
  setupError = s.state === 'error' ? friendlyError(s.error || '') : '';
  if (s.state === 'done') {
    setupRunning = false;
    toast(t('Файлы игры готовы', 'The game files are ready'));
    refresh();
  }
  const permille = Math.max(0, Math.min(1000, s.permille | 0));
  $('bar').style.width = (permille / 10) + '%';
  const stage = stageName(s.stage);
  if (s.state === 'run') {
    $('status').textContent = t('Загрузка', 'Downloading');
    $('download').textContent = (permille / 10) + '%';
    let line = stage + '  ' + (permille / 10) + '%';
    if (s.bytesTotal > 0) line += '  ·  ' + (s.bytes >> 20) + ' / ' + (s.bytesTotal >> 20) + t(' МБ', ' MB');
    $('progressText').textContent = line;
  } else if (s.state === 'error') {
    $('status').textContent = t('Загрузка остановилась', 'The download stopped');
    $('download').textContent = t('Повторить', 'Retry');
    $('progressText').textContent = setupError;
  } else if (s.state === 'done') {
    renderPlay();
  }
  syncMotion();
}
function stageName(s) {
  switch (s) {
    case 'version': case 'index': return t('Подготовка', 'Preparing');
    case 'client': return t('Скачивание игры', 'Downloading the game');
    case 'extract': return t('Распаковка', 'Unpacking');
    case 'assets': return t('Звуки, шрифты и языки', 'Sounds, fonts and languages');
    case 'derived': return t('Данные Horizon', 'Horizon data');
    case 'done': return t('Готово', 'Ready');
    default: return t('Подготовка', 'Preparing');
  }
}
function noAccess(raw) {
  const e = String(raw || '');
  if (!/Permission denied|EACCES|EPERM|os error 13|Operation not permitted|Read-only file system|EROFS|SecurityException/i.test(e)) return '';
  return t('Нет доступа к папке игры. Android не даёт писать в Android/data или в корень памяти. Откройте Настройки → Папка игры и выберите «Android/data» или выдайте Horizon доступ ко всем файлам. Пакет horizon-derived.zip можно положить в «Загрузки» и импортировать кнопкой «Импорт», ПК не нужен.',
    'No access to the game folder. Android does not let Horizon write to Android/data or the storage root. Open Settings → Game folder and pick Android/data, or give Horizon all files access. Put horizon-derived.zip in Downloads and import it with the Import button; no PC needed.');
}
function errText(raw) { return noAccess(raw) || raw; }
function friendlyError(raw) {
  if (noAccess(raw)) return noAccess(raw);
  const e = (raw || '').replace(/https?:\/\/\S+/g, '');
  if (e.includes('No space') || e.includes('ENOSPC')) return t('Закончилось место на телефоне.', 'The phone ran out of space.');
  if (e.startsWith('No derived pack')) return t('Не найден пакет данных Horizon. Импортируйте horizon-derived.zip и нажмите «Загрузить».', 'The Horizon data pack was not found. Import horizon-derived.zip and tap Download.');
  if (e.includes('status code 404') || e.includes('status code 410')) return t('Файл на сервере не найден (404). Обновите Horizon.', 'A file is missing on the server (404). Update Horizon.');
  if (e.includes('status code 403') || e.includes('status code 429')) return t('Сервер не отдал файл. Подождите или смените сеть.', 'The server refused the file. Wait or switch networks.');
  if (e.includes('status code 5')) return t('Сервер загрузки временно недоступен.', 'The download server is down for now.');
  if (e.includes('certificate') || e.includes('TLS') || e.includes('tls')) return t('Защищённое соединение не установилось. Проверьте дату и время.', 'A secure connection failed. Check the date and time.');
  if (e.includes('zip') || e.includes('Zip') || e.includes('archive')) return t('Пакет данных повреждён. Удалите horizon-derived.zip и повторите.', 'The data pack is damaged. Delete horizon-derived.zip and retry.');
  if (e.includes('SHA-1')) return t('Файл скачался с ошибкой. Нажмите «Повторить».', 'A file arrived damaged. Tap Retry.');
  if (e.includes('Dns') || e.includes('onnect') || e.includes('timed out') || e.includes('Network')) return t('Нет связи с сервером. Проверьте интернет.', 'Could not reach the server. Check the connection.');
  return t('Что-то пошло не так. Нажмите «Повторить», загрузка продолжится.', 'Something went wrong. Tap Retry; the download continues.');
}
function startGame() { fire('launch', { version: '26.3', name: N.nick || '' }); }
$('play').onclick = () => {
  if (!N.ready) {
    toast(t('Сначала загрузите файлы игры.', 'Download the game files first.'));
    go('home');
    return;
  }
  if (L.skipLaunchAsk) return startGame();
  options($('launchLayout'), profiles.map(p => [p.id, p.name]), activeProfile.id);
  $('launchMove').value = touch.preset === 'dpad' ? 'dpad' : 'joystick';
  $('launchRemember').checked = false;
  paintLaunch();
  $('launchDialog').showModal();
};
$('launchLayout').onchange = () => {
  const p = profiles.find(q => q.id === $('launchLayout').value);
  if (p) $('launchMove').value = p.layout.preset === 'dpad' ? 'dpad' : 'joystick';
  paintLaunch();
};
function paintLaunch() {
  const move = $('launchMove');
  const picks = $('launchMoveBtns');
  if (picks && move) {
    for (const b of picks.querySelectorAll('button')) b.classList.toggle('sel', b.dataset.move === move.value);
  }
  const box = $('launchLayoutBtns');
  const sel = $('launchLayout');
  if (!box || !sel) return;
  box.replaceChildren();
  for (const o of sel.options) {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = o.textContent;
    b.classList.toggle('sel', o.value === sel.value);
    b.onclick = () => {
      if (sel.value !== o.value) {
        sel.value = o.value;
        sel.dispatchEvent(new Event('change', { bubbles: true }));
      } else paintLaunch();
    };
    box.append(b);
  }
}
const launchMoveBtns = $('launchMoveBtns');
if (launchMoveBtns) launchMoveBtns.addEventListener('click', e => {
  const b = e.target.closest('button');
  if (!b || !b.dataset.move) return;
  $('launchMove').value = b.dataset.move;
  paintLaunch();
});
$('launchCancel').onclick = () => $('launchDialog').close();
// The layout editor from the dialog every start shows: players looked for it under Settings.
$('launchEdit').onclick = () => { $('launchDialog').close(); go('controls'); };
$('launchGo').onclick = () => {
  const id = $('launchLayout').value;
  if (id && id !== activeProfile.id) selectProfile(id);
  const move = $('launchMove').value === 'dpad' ? 'dpad' : 'joystick';
  if (touch.preset !== move) change(() => { touch.preset = move; });
  else if (L.appliedLayout !== appliedKey()) applyLayout();
  if ($('launchRemember').checked) { L.skipLaunchAsk = true; saveLocal(); if ($('askLayout')) $('askLayout').checked = false; }
  $('launchDialog').close();
  startGame();
};
if ($('askLayout')) {
  $('askLayout').checked = !L.skipLaunchAsk;
  $('askLayout').onchange = () => { L.skipLaunchAsk = !$('askLayout').checked; saveLocal(); };
}
$('download').onclick = () => {
  if (setupRunning) return;
  if (N.ready && !setupRunning) {
    refresh();
    toast(t('Файлы игры на месте', 'The game files are in place'));
    return;
  }
  if (fire('downloadResources', { version: '26.3' })) {
    setupRunning = true;
    setupError = '';
    $('status').textContent = t('Загрузка', 'Downloading');
    $('download').textContent = t('Загрузка…', 'Downloading…');
  }
};
$('packBtn').onclick = async () => {
  const r = await nativeCall('pick', { kind: 'derived' });
  if (r && r.ok) {
    toast(r.message || t('Архив на месте', 'The archive is in place'));
    refresh();
  } else if (r && r.error && r.error !== 'cancelled') {
    dialog(t('Derived pack', 'Derived pack'), errText(r.error));
  }
};
function worldSize(n) {
  const v = Number(n) || 0;
  if (v < 1024) return v + t(' Б', ' B');
  if (v < 1048576) return Math.round(v / 1024) + t(' КБ', ' KB');
  if (v < 1073741824) return (v / 1048576).toFixed(v < 10485760 ? 1 : 0) + t(' МБ', ' MB');
  return (v / 1073741824).toFixed(1) + t(' ГБ', ' GB');
}
function worldDate(ms) {
  const d = new Date(Number(ms) || 0);
  if (isNaN(d.getTime())) return '';
  return d.toLocaleDateString();
}
function renderWorlds() {
  const root = $('worldList');
  if (!root) return;
  root.replaceChildren();
  const worlds = Array.isArray(N.worlds) ? N.worlds : [];
  if (!worlds.length) {
    root.textContent = t('Нет миров', 'No worlds');
    return;
  }
  for (const w of worlds) {
    const name = w.name || '';
    const row = document.createElement('div');
    row.className = 'line modrow';
    const tile = document.createElement('span');
    tile.className = 'tile';
    tile.textContent = '▣';
    const info = document.createElement('div');
    info.className = 'grow';
    const label = document.createElement('b');
    label.textContent = name;
    const meta = document.createElement('small');
    meta.textContent = worldSize(w.size) + (w.modified ? ' · ' + worldDate(w.modified) : '');
    info.append(label, meta);
    const rename = document.createElement('button');
    rename.textContent = t('Переименовать', 'Rename');
    rename.onclick = () => renameWorld(name);
    const exp = document.createElement('button');
    exp.textContent = t('Экспорт', 'Export');
    exp.onclick = () => exportWorld(name);
    const del = document.createElement('button');
    del.textContent = t('Удалить', 'Delete');
    del.onclick = () => deleteWorld(name);
    row.append(tile, info, rename, exp, del);
    root.append(row);
  }
}
async function importWorld(kind) {
  const r = await nativeCall('pick', { kind });
  if (r && r.ok) {
    toast(r.message || t('Мир импортирован', 'World imported'));
    refresh();
  } else if (r && r.error && r.error !== 'cancelled') {
    dialog(t('Импорт мира', 'World import'), errText(r.error));
  }
}
async function exportWorld(name) {
  const r = await nativeCall('exportWorld', { name });
  if (r && r.error) dialog(t('Экспорт мира', 'World export'), errText(r.error));
  else if (r && (r.ok || r.path)) toast(r.message || t('Мир экспортирован', 'World exported'));
}
async function renameWorld(name) {
  const to = await askText(t('Переименовать мир', 'Rename world'), t('Новое имя', 'New name'), name);
  if (!to || to === name) return;
  const r = await nativeCall('renameWorld', { name, to });
  if (r && r.error) dialog(t('Не удалось переименовать', 'Could not rename'), errText(r.error));
  else { refresh(); toast(t('Мир переименован', 'World renamed')); }
}
async function deleteWorld(name) {
  const ok = await askConfirm(t('Удалить мир', 'Delete world'), t('Удалить «', 'Delete “') + name + '»?', t('Удалить', 'Delete'));
  if (!ok) return;
  const r = await nativeCall('deleteWorld', { name });
  if (r && r.error) dialog(t('Не удалось удалить', 'Could not delete'), errText(r.error));
  else { refresh(); toast(t('Мир удалён', 'World deleted')); }
}
if ($('worldImport')) $('worldImport').onclick = () => importWorld('world');
if ($('worldFolder')) $('worldFolder').onclick = () => importWorld('worldFolder');
$('choose').onclick = () => { go('home'); toast(t('Выбрана версия 26.3', 'Version 26.3 is selected')); };
const STEVE={id:'steve',name:'Стив',arms:'classic',src:'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAFDUlEQVR42u2a20sUURzH97G0LKMotPuWbVpslj1olJXdjCgyisowsSjzgrB0gSKyC5UF1ZNQWEEQSBQ9dHsIe+zJ/+nXfM/sb/rN4ZwZ96LOrnPgyxzP/M7Z+X7OZc96JpEISfWrFhK0YcU8knlozeJKunE4HahEqSc2nF6zSEkCgGCyb+82enyqybtCZQWAzdfVVFgBJJNJn1BWFgC49/VpwGVlD0CaxQiA5HSYEwBM5sMAdKTqygcAG9+8coHKY/XXAZhUNgDYuBSPjJL/GkzVVhAEU5tqK5XZ7cnFtHWtq/TahdSw2l0HUisr1UKIWJQBAMehDuqiDdzndsP2EZECAG1ZXaWMwOCODdXqysLf++uXUGv9MhUHIByDOijjdiSAoH3ErANQD73C7TXXuGOsFj1d4YH4OTJAEy8y9Hd0mCaeZ5z8dfp88zw1bVyiYhCLOg1ZeAqC0ybaDttHRGME1DhDeVWV26u17lRAPr2+mj7dvULfHw2q65fhQRrLXKDfIxkau3ZMCTGIRR3URR5toU38HbaPiMwUcKfBAkoun09PzrbQ2KWD1JJaqswjdeweoR93rirzyCMBCmIQizqoizZkm2H7iOgAcHrMHbbV9KijkUYv7qOn55sdc4fo250e+vUg4329/Xk6QB/6DtOws+dHDGJRB3XRBve+XARt+4hIrAF4UAzbnrY0ve07QW8uHfB+0LzqanMM7qVb+3f69LJrD90/1axiEIs6qIs21BTIToewfcSsA+Bfb2x67OoR1aPPzu2i60fSNHRwCw221Suz0O3jO+jh6V1KyCMGse9721XdN5ePutdsewxS30cwuMjtC860T5JUKpXyKbSByUn7psi5l+juDlZYGh9324GcPKbkycaN3jUSAGxb46IAYPNZzW0AzgiQ5tVnzLUpUDCAbakMQXXrOtX1UMtHn+Q9/X5L4wgl7t37r85OSrx+TYl379SCia9KXjxRpiTjIZTBFOvrV1f8ty2eY/T7XJ81FQAwmA8ASH1ob68r5PnBsxA88/xAMh6SpqW4HRnLBrkOA9Xv5wPAZjAUgOkB+SHxgBgR0qSMh0zmZRsmwDJm1gFg2PMDIC8/nAHIMls8x8GgzOsG5WiaqREgYzDvpTwjLDy8NM15LpexDEA3LepjU8Z64my+8PtDCmUyRr+fFwA2J0eAFYA0AxgSgMmYBMZTwFQnO9RNAEaHOj2DXF5UADmvAToA2ftyxZYA5BqgmZZApDkdAK4mAKo8GzPlr8G8AehzMAyA/i1girUA0HtYB2CaIkUBEHQ/cBHSvwF0AKZFS5M0ZwMQtEaEAmhtbSUoDADH9ff3++QZ4o0I957e+zYAMt6wHkhzpjkuAcgpwNcpA7AZDLsvpwiuOkBvxygA6Bsvb0HlaeKIF2EbADZpGiGzBsA0gnwQHGOhW2snRpbpPexbAB2Z1oicAMQpTnGKU5ziFKc4xSlOcYpTnOIUpzgVmgo+XC324WfJAdDO/+ceADkCpuMFiFKbApEHkOv7BfzfXt+5gpT8V7rpfYJcDz+jAsB233r6yyBsJ0mlBCDofuBJkel4vOwBFPv8fyYAFPJ+wbSf/88UANNRVy4Awo6+Ig2gkCmgA5DHWjoA+X7AlM//owLANkX0w0359od++pvX8fdMAcj3/QJ9iJsAFPQCxHSnQt8vMJ3v2wCYpkhkAOR7vG7q4aCXoMoSgG8hFAuc/grMdAD4B/kHl9da7Ne9AAAAAElFTkSuQmCC',builtin:true,w:64,h:64};

/* ---- skins: the library in localStorage, the active one on disk ---- */
const collection = () => [STEVE, ...(Array.isArray(L.skins) ? L.skins : [])];
const activeSkin = () => collection().find(x => x.id === L.activeSkin) || STEVE;
let backView = false;
const draws = new WeakMap();
function drawSkin(canvas, item, back = false) {
  const token = {};
  draws.set(canvas, token);
  const c = canvas.getContext('2d');
  c.clearRect(0, 0, canvas.width, canvas.height);
  c.imageSmoothingEnabled = false;
  const im = new Image();
  im.onload = () => {
    if (draws.get(canvas) !== token) return;
    item.w = im.width;
    item.h = im.height;
    const modern = im.height === 64;
    const a = modern && item.arms === 'slim' ? 3 : 4;
    const scale = Math.min(canvas.width / 16, canvas.height / 32);
    const ox = (canvas.width - 16 * scale) / 2, oy = (canvas.height - 32 * scale) / 2;
    const part = (sx, sy, w, h, x, y, mirror = false) => {
      c.save();
      c.translate(ox + x * scale + (mirror ? w * scale : 0), oy + y * scale);
      if (mirror) c.scale(-1, 1);
      c.drawImage(im, sx, sy, w, h, 0, 0, w * scale, h * scale);
      c.restore();
    };
    const limb = (u, v, w, x, y, mirror = false) => { part(u + (back ? 2 * w + 4 : 4), v + 4, w, 12, x, y, mirror); };
    part(back ? 24 : 8, 8, 8, 8, 4, 0);
    part(back ? 56 : 40, 8, 8, 8, 4, 0);
    part(back ? 32 : 20, 20, 8, 12, 4, 8);
    if (modern) part(back ? 32 : 20, 36, 8, 12, 4, 8);
    const right = back ? 12 : 4 - a, left = back ? 4 - a : 12;
    limb(40, 16, a, right, 8);
    limb(modern ? 32 : 40, modern ? 48 : 16, a, left, 8, !modern);
    if (modern) {
      limb(40, 32, a, right, 8);
      limb(48, 48, a, left, 8);
    }
    const rleg = back ? 8 : 4, lleg = back ? 4 : 8;
    limb(0, 16, 4, rleg, 20);
    limb(modern ? 16 : 0, modern ? 48 : 16, 4, lleg, 20, !modern);
    if (modern) {
      limb(0, 32, 4, rleg, 20);
      limb(0, 48, 4, lleg, 20);
    }
  };
  im.src = item.src;
}
function renderSkins() {
  if (N.skin && !(L.skins || []).some(s => s.src === N.skin)) {
    L.skins = L.skins || [];
    L.skins.push({ id: 'game', name: t('Скин игры', 'Game skin'), src: N.skin, arms: N.arms || 'classic', w: 64, h: 64 });
    if (!L.skinChosen) L.activeSkin = 'game';
    saveLocal();
  }
  skinView();
  renderLibrary();
}
function skinView() {
  const item = activeSkin();
  $('skinLabel').textContent = item.builtin ? t('Стив', 'Steve') : item.name;
  $('skinDetails').textContent = (item.builtin ? t('Стандартный скин · ', 'Default skin · ') : '') + 'PNG ' + (item.w || 64) + '×' + (item.h || 64);
  $('arms').value = item.arms;
  $('arms').disabled = !!item.builtin || item.h === 32;
  drawSkin($('skinCanvas'), item, backView);
  $('flipSkin').textContent = backView ? t('↻ Вид спереди', '↻ Front view') : t('↻ Вид сзади', '↻ Back view');
}
function renderLibrary() {
  const root = $('skinLibrary');
  if (!root) return;
  const q = $('skinSearch').value.trim().toLowerCase();
  root.replaceChildren();
  $('skinCount').textContent = '(' + collection().length + ')';
  for (const item of collection().filter(x => (x.name + (x.builtin ? ' Steve Стив' : '')).toLowerCase().includes(q))) {
    const card = document.createElement('article');
    card.className = 'skin-card' + (item.id === activeSkin().id ? ' chosen' : '');
    const select = document.createElement('button');
    select.className = 'skin-select';
    select.setAttribute('aria-pressed', String(item.id === activeSkin().id));
    const c = document.createElement('canvas');
    c.width = 64;
    c.height = 104;
    drawSkin(c, item);
    const title = document.createElement('b');
    title.textContent = item.builtin ? t('Стив', 'Steve') : item.name;
    const detail = document.createElement('small');
    detail.textContent = item.id === activeSkin().id ? t('✓ Используется', '✓ In use')
      : item.builtin ? t('Стандартный', 'Default') : item.arms === 'slim' ? t('Тонкие руки', 'Slim arms') : t('Классическая', 'Classic');
    select.append(c, title, detail);
    select.onclick = () => activateSkin(item.id);
    card.append(select);
    if (!item.builtin) {
      const controls = document.createElement('div');
      controls.className = 'skin-card-actions';
      const edit = document.createElement('button');
      edit.textContent = '✎';
      edit.setAttribute('aria-label', t('Переименовать ', 'Rename ') + item.name);
      edit.onclick = () => {
        const n = prompt(t('Название скина', 'Skin name'), item.name);
        if (n && n.trim()) {
          item.name = n.trim().slice(0, 60);
          saveLocal();
          skinView();
          renderLibrary();
        }
      };
      const del = document.createElement('button');
      del.textContent = '×';
      del.setAttribute('aria-label', t('Удалить ', 'Delete ') + item.name);
      del.onclick = async () => {
        if (!confirm(t('Удалить скин «', 'Delete skin “') + item.name + '»?')) return;
        L.skins = (L.skins || []).filter(s => s.id !== item.id);
        if (L.activeSkin === item.id) {
          L.activeSkin = 'steve';
          L.skinChosen = true;
          await nativeCall('setSkin', { png: STEVE.src, arms: 'classic' });
        }
        saveLocal();
        skinView();
        renderLibrary();
        toast(t('Скин удалён', 'Skin deleted'));
      };
      controls.append(edit, del);
      card.append(controls);
    }
    root.append(card);
  }
  if (!root.children.length) root.textContent = t('Скины не найдены', 'No skins found');
}
async function activateSkin(id) {
  const item = collection().find(x => x.id === id);
  if (!item) return;
  L.activeSkin = id;
  L.skinChosen = true;
  saveLocal();
  skinView();
  renderLibrary();
  const r = await nativeCall('setSkin', { png: item.src, arms: item.arms });
  if (r && r.error) toast(t('Не удалось применить скин', 'Could not apply the skin'));
  else toast(t('Выбран скин: ', 'Skin selected: ') + (item.builtin ? t('Стив', 'Steve') : item.name));
}
$('skinSearch').oninput = renderLibrary;
$('flipSkin').onclick = () => { backView = !backView; skinView(); };
$('resetSkin').onclick = () => activateSkin('steve');
$('arms').onchange = () => {
  const item = activeSkin();
  if (item.builtin || item.h === 32) return;
  item.arms = $('arms').value;
  saveLocal();
  nativeCall('setSkin', { png: item.src, arms: item.arms });
  skinView();
  renderLibrary();
};
function downloadBlob(blob, name) {
  const url = URL.createObjectURL(blob), a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}
function pngBytes(item) { return Uint8Array.from(atob(item.src.split(',')[1]), c => c.charCodeAt(0)); }
function fileName(name) { return name.replace(/[\\/:*?"<>|\x00-\x1f]/g, '_').replace(/^\.+|\.+$/g, '').trim() || 'skin'; }
$('saveSkinPng').onclick = async () => {
  const item = activeSkin();
  const name = fileName(item.builtin ? 'steve' : item.name) + '.png';
  const base64 = item.src.split(',')[1];
  const r = await nativeCall('saveFile', { name, mime: 'image/png', base64 });
  if (r && r.path) toast(t('Сохранено: ', 'Saved: ') + r.path);
  else downloadBlob(new Blob([pngBytes(item)], { type: 'image/png' }), name);
};
$('skinBtn').onclick = () => $('skinFile').click();
function loadPNG(f) {
  return new Promise((resolve, reject) => {
    if (f.size > 1024 * 1024) return reject(Error(t('Файл слишком большой', 'The file is too big')));
    const r = new FileReader();
    r.onerror = () => reject(Error(t('Ошибка чтения', 'Read error')));
    r.onload = () => {
      const data = String(r.result);
      let bytes;
      try { bytes = Uint8Array.from(atob(data.split(',')[1]), x => x.charCodeAt(0)); }
      catch (e) { return reject(Error(t('Неверный файл', 'Invalid file'))); }
      if ([137, 80, 78, 71, 13, 10, 26, 10].some((v, i) => bytes[i] !== v)) return reject(Error(t('Неверный PNG', 'Not a PNG')));
      const src = 'data:image/png;base64,' + data.split(',')[1];
      const im = new Image();
      im.onerror = () => reject(Error(t('Повреждённый PNG', 'Damaged PNG')));
      im.onload = () => {
        if (im.width !== 64 || ![32, 64].includes(im.height)) return reject(Error(t('Нужен PNG 64×64 или 64×32', 'A 64×64 or 64×32 PNG is needed')));
        const c = document.createElement('canvas');
        c.width = im.width;
        c.height = im.height;
        c.getContext('2d').drawImage(im, 0, 0);
        resolve({
          id: Date.now().toString(36) + Math.random().toString(36).slice(2),
          name: f.name.replace(/\.png$/i, '').slice(0, 60),
          src: c.toDataURL('image/png'),
          arms: 'classic', w: im.width, h: im.height
        });
      };
      im.src = src;
    };
    r.readAsDataURL(f);
  });
}
$('skinFile').onchange = async e => {
  const files = [...e.target.files];
  e.target.value = '';
  let count = 0, fail = 0, last = null;
  for (const f of files) {
    try {
      const item = await loadPNG(f);
      const duplicate = collection().find(s => s.src === item.src);
      if (duplicate) { last = duplicate.id; continue; }
      if ((L.skins || []).length >= 80) { fail++; continue; }
      L.skins = L.skins || [];
      L.skins.push(item);
      saveLocal();
      last = item.id;
      count++;
    } catch (e) { fail++; }
  }
  if (last) await activateSkin(last);
  renderLibrary();
  toast(t('Добавлено: ', 'Added: ') + count + (fail ? t(' · Не принято: ', ' · Rejected: ') + fail : '')
    + (count === 0 && !fail ? t(' · Уже в библиотеке', ' · Already in the library') : ''));
};
function crc32(a) {
  let c = 0xffffffff;
  for (const b of a) {
    c ^= b;
    for (let i = 0; i < 8; i++) c = (c >>> 1) ^ ((c & 1) ? 0xedb88320 : 0);
  }
  return (c ^ 0xffffffff) >>> 0;
}
function zipSkins() {
  const enc = new TextEncoder(), chunks = [], central = [], names = new Set();
  let offset = 0;
  const header = n => { const b = new Uint8Array(n); return [b, new DataView(b.buffer)]; };
  const items = collection();
  for (const item of items) {
    const base = fileName(item.builtin ? 'steve' : item.name);
    let name = base + '.png', i = 2;
    while (names.has(name.toLowerCase())) name = base + '-' + i++ + '.png';
    names.add(name.toLowerCase());
    const n = enc.encode(name), data = pngBytes(item), crc = crc32(data);
    const [l, v] = header(30);
    v.setUint32(0, 0x04034b50, true);
    v.setUint16(4, 20, true);
    v.setUint16(6, 2048, true);
    v.setUint16(12, 33, true);
    v.setUint32(14, crc, true);
    v.setUint32(18, data.length, true);
    v.setUint32(22, data.length, true);
    v.setUint16(26, n.length, true);
    chunks.push(l, n, data);
    const [d, w] = header(46);
    w.setUint32(0, 0x02014b50, true);
    w.setUint16(4, 20, true);
    w.setUint16(6, 20, true);
    w.setUint16(8, 2048, true);
    w.setUint16(14, 33, true);
    w.setUint32(16, crc, true);
    w.setUint32(20, data.length, true);
    w.setUint32(24, data.length, true);
    w.setUint16(28, n.length, true);
    w.setUint32(42, offset, true);
    central.push(d, n);
    offset += l.length + n.length + data.length;
  }
  const [end, e] = header(22);
  e.setUint32(0, 0x06054b50, true);
  e.setUint16(8, items.length, true);
  e.setUint16(10, items.length, true);
  e.setUint32(12, central.reduce((s, c) => s + c.length, 0), true);
  e.setUint32(16, offset, true);
  return new Blob([...chunks, ...central, end], { type: 'application/zip' });
}
$('exportSkins').onclick = async () => {
  const blob = zipSkins();
  const buf = new Uint8Array(await blob.arrayBuffer());
  let binary = '';
  for (let i = 0; i < buf.length; i += 0x8000) binary += String.fromCharCode.apply(null, buf.subarray(i, i + 0x8000));
  const r = await nativeCall('saveFile', { name: 'horizon-skins.zip', mime: 'application/zip', base64: btoa(binary) });
  if (r && r.path) toast(t('Сохранено: ', 'Saved: ') + r.path);
  else downloadBlob(blob, 'horizon-skins.zip');
};

/* ---- profile ---- */
function renderProfile() {
  const chip = document.querySelector('#profile .panel small');
  if (N.licensed) {
    $('msa').textContent = t('Выйти из аккаунта', 'Sign out');
  } else {
    $('msa').textContent = t('Войти через Microsoft', 'Sign in with Microsoft');
  }
  if (chip) void chip;
}
$('saveNick').onclick = async () => {
  const n = $('nick').value.trim();
  if (!/^[A-Za-z0-9_]{3,16}$/.test(n)) return toast(t('Ник: 3–16 символов, только латиница, цифры и _', 'Name: 3–16 characters, letters, digits and _ only'));
  const r = await nativeCall('setProfile', { name: n });
  if (r && r.error) return toast(t('Не удалось сохранить имя', 'Could not save the name'));
  toast(t('Имя сохранено', 'Name saved'));
};
$('nick').addEventListener('keydown', e => { if (e.key === 'Enter') $('saveNick').click(); });
$('msa').onclick = () => {
  if (N.licensed) { fire('signOut'); toast(t('Вышли из аккаунта', 'Signed out')); }
  else fire('signInMicrosoft');
};

/* ---- settings: graphics, controls, folder, language, font ---- */
let settingS = {};
function renderSettings() {
  settingS = N.settings || {};
  const r = settingS.renderer || 'auto';
  const renderer = $('renderer');
  if (renderer) {
    renderer.value = r === 'opengl' ? 'opengl' : r === 'vulkan' ? 'vulkan' : 'auto';
  }
  if ($('distance')) {
    $('distance').value = settingS.distance || 12;
    $('distanceValue').textContent = (settingS.distance || 12) + t(' чанков', ' chunks');
  }
  if ($('fps')) $('fps').value = String(settingS.fps || 120);
  if ($('resolution')) {
    $('resolution').value = settingS.resolution || 100;
    $('resolutionValue').textContent = (settingS.resolution || 100) + '%';
  }
  if ($('ao')) $('ao').checked = settingS.ao !== false;
  if ($('clouds')) $('clouds').value = String(settingS.clouds === false ? 'false' : settingS.clouds || 'true');
  if ($('particles')) $('particles').value = String(settingS.particles || 0);
  if ($('guiScale')) $('guiScale').value = String(settingS.guiScale || 0);
  if ($('vsync')) $('vsync').checked = settingS.vsync !== false;
  if ($('hideNav')) $('hideNav').checked = settingS.hideNav !== false;
  if ($('cutout')) $('cutout').value = settingS.cutout || 'short';
  if ($('preset')) {
    const p = settingS.preset || 'balanced';
    $('preset').value = p;
    if ($('preset').value !== p) $('preset').value = 'custom';
  }
  if ($('frameGeneration')) $('frameGeneration').value = (settingS.frameGeneration === 'timewarp' || settingS.frameGeneration === 'fsr3.1') ? 'timewarp' : 'off';
  if ($('dynamicResolution')) $('dynamicResolution').checked = settingS.dynamicResolution === true || settingS.dynamicResolution === 'true';
  if ($('targetFps')) $('targetFps').value = String(settingS.targetFps > 0 ? settingS.targetFps : 60);
  if ($('lodDistance')) {
    $('lodDistance').value = settingS.lodDistance || 0;
    $('lodDistanceValue').textContent = (settingS.lodDistance || 0) ? (settingS.lodDistance + t(' чанков', ' chunks')) : t('Выкл', 'Off');
  }
  if ($('folderLabel')) $('folderLabel').textContent = N.home || '';
  if ($('folder')) $('folder').value = settingS.folder === 'shared' ? 'shared' : 'private';
  if ($('fontMode')) $('fontMode').value = L.fontMode === 'system' ? 'system' : L.fontMode === 'custom' ? 'custom' : 'pixel';
  if ($('language')) $('language').value = L.lang || N.language || '';
  syncLayoutSelect();
}
const SETTINGS = ['renderer', 'distance', 'fps', 'resolution', 'ao', 'clouds', 'particles', 'guiScale', 'vsync', 'preset', 'lodDistance', 'hideNav', 'cutout', 'frameGeneration', 'dynamicResolution', 'targetFps'];
const PRESET_KEYS = ['distance', 'resolution', 'clouds', 'particles', 'lodDistance', 'dynamicResolution', 'targetFps'];
for (const key of SETTINGS) {
  const el = $(key);
  if (!el) continue;
  el.addEventListener('input', () => { writeSetting(key, el); });
  el.addEventListener('change', () => { writeSetting(key, el); });
}
function writeSetting(key, el) {
  let value;
  if (el.type === 'checkbox') value = el.checked;
  else value = el.value;
  if (key === 'distance') $('distanceValue').textContent = value + t(' чанков', ' chunks');
  if (key === 'resolution') $('resolutionValue').textContent = value + '%';
  if (key === 'lodDistance') $('lodDistanceValue').textContent = Number(value) ? (value + t(' чанков', ' chunks')) : t('Выкл', 'Off');
  settingS[key] = value;
  fire('setSetting', { key, value });
  if (key !== 'preset' && PRESET_KEYS.includes(key) && $('preset') && $('preset').value !== 'custom') {
    $('preset').value = 'custom';
    settingS.preset = 'custom';
    fire('setSetting', { key: 'preset', value: 'custom' });
  }
}
$('editControls').onclick = () => go('controls');
$('openFolder').onclick = () => fire('openGameFolder', { rel: '' });
$('folder').onchange = async () => {
  const kind = $('folder').value;
  fire('setFolder', { kind });
};
$('language').onchange = () => {
  L.lang = $('language').value;
  saveLocal();
  lang = L.lang || sysLang();
  applyLang();
  render();
};
$('fontMode').onchange = () => setFont($('fontMode').value);
function setFont(mode) {
  L.fontMode = mode;
  saveLocal();
  document.documentElement.dataset.font = mode === 'system' ? 'system' : mode === 'custom' ? 'custom' : 'pixel';
  fire('setSetting', { key: 'font', value: mode });
}
$('fontImport').onclick = async () => {
  const r = await nativeCall('pick', { kind: 'font' });
  if (!r || r.error !== undefined || !r.ok) {
    if (r && r.error && r.error !== 'cancelled') toast(t('Не удалось прочитать шрифт', 'Could not read the font'));
    return;
  }
  await loadSavedFont(true);
  setFont('custom');
  toast(t('Шрифт подключён', 'Font loaded'));
};
async function loadSavedFont(force) {
  if (!N.fontFile) return;
  const r = await nativeCall('font');
  if (!r || !r.base64) return;
  try {
    const bytes = Uint8Array.from(atob(r.base64), c => c.charCodeAt(0));
    const font = new FontFace('UserGameFont', bytes.buffer);
    await font.load();
    document.fonts.add(font);
    if (force || L.fontMode === 'custom') document.documentElement.dataset.font = 'custom';
  } catch (e) { }
}
setTimeout(loadSavedFont, 800);

/* ---- mods ---- */
function renderMods() {
  const root = $('modList');
  if (!root) return;
  root.replaceChildren();
  const mods = Array.isArray(N.mods) ? N.mods : [];
  if (!mods.length) {
    root.textContent = t('Моды не установлены', 'No mods installed');
    return;
  }
  for (const m of mods) {
    const row = document.createElement('div');
    row.className = 'line modrow';
    const check = document.createElement('input');
    check.type = 'checkbox';
    check.checked = !!m.enabled;
    check.setAttribute('aria-label', t('Включить ', 'Enable ') + m.name);
    check.onchange = () => fire('toggleMod', { id: m.id, enabled: check.checked, kind: m.kind });
    const name = document.createElement('span');
    name.className = 'grow';
    name.textContent = m.name + (m.kind === 'native' ? t(' · нативный', ' · native') : '');
    const del = document.createElement('button');
    del.textContent = t('Удалить', 'Delete');
    del.onclick = async () => {
      if (!confirm(t('Удалить «', 'Delete “') + m.file + '»?')) return;
      const r = await nativeCall('removeFile', { folder: m.folder, file: m.file });
      if (r && r.error) return;
      refresh();
      toast(t('Удалено', 'Deleted'));
    };
    row.append(check, name, del);
    root.append(row);
  }
}
$('modBtn').onclick = async () => {
  const r = await nativeCall('pick', { kind: 'pack' });
  if (r && r.ok) toast(r.message || t('Установлено', 'Installed'));
  else if (r && r.error && r.error !== 'cancelled') dialog(t('Не удалось установить', 'Could not install'), errText(r.error));
};

/* ---- versions ---- */
function renderVersions() {
  const btn = $('choose');
  if (!btn) return;
  btn.textContent = N.ready ? t('Выбрано', 'Selected') : t('Выбрать', 'Choose');
}

/* ---- changelog ---- */
const CHANGES = [
  ['Новый лаунчер по макету: вкладки Играть, Установки, Моды, Скины, Список изменений, боковая панель и нижняя навигация на телефоне.', 'A new launcher from the mock: Play, Versions, Mods, Skins, Changelog tabs, a side panel and bottom navigation on the phone.'],
  ['Менеджер раскладок управления: создать, копировать, переименовать, удалить, импорт/экспорт JSON, джойстик/крестовина, превью 20:9, 16:9, 4:3; размер, прозрачность, скрыть, дублировать, добавить кнопку. Игра применяет выбранную раскладку.', 'A control layout manager: create, copy, rename, delete, import/export JSON, joystick/D-pad, 20:9, 16:9 and 4:3 previews; size, opacity, hide, duplicate, add a button. The game applies the chosen layout.'],
  ['Графические настройки в лаунчере пишут в те же опции, что читает игра: рендер Vulkan/GLES3, пресет, дальность, LOD, лимит FPS до 260, масштаб разрешения и интерфейса, облака, частицы, плавное освещение, VSync.', 'Graphics settings in the launcher write the options the game reads: Vulkan/GLES3, preset, render distance, LOD, an FPS limit up to 260, render and GUI scale, clouds, particles, smooth lighting, VSync.'],
  ['Скины: библиотека, поиск, PNG 64×64/64×32, модель рук, превью и вид сзади, экспорт PNG и ZIP, сброс на Стива.', 'Skins: a library, search, 64×64/64×32 PNG, arm model, preview and back view, PNG and ZIP export, reset to Steve.'],
  ['Моды и паки: установка .hnmod, .hmod, .hshader и zip с shaders/ или pack.mcmeta, включение и удаление, рабочая кнопка «Открыть папку».', 'Mods and packs: install .hnmod, .hmod, .hshader and a zip with shaders/ or pack.mcmeta, enable and delete, a working Open folder button.'],
  ['Профиль: ник 3–16 символов и вход Microsoft, как раньше.', 'Profile: a 3–16 character name and Microsoft sign-in, as before.'],
  ['Миры: импорт из ZIP или папки через системный пикер, экспорт в ZIP в `Download/Horizon`, переименование и удаление из лаунчера.', 'Worlds: import from a ZIP or a folder through the system picker, export to a ZIP in `Download/Horizon`, rename and delete from the launcher.'],
  ['Управление: произвольные клавиши и команды на кнопках (включая Tab и список игроков), привязки геймпада, мультитач и глобальный свайп сквозь кнопки.', 'Controls: arbitrary keys and commands on buttons (including Tab and the player list), gamepad binds, multitouch and a global swipe-through setting.'],
  ['Папка игры: Android/data или Horizon в корне памяти, перенос одним нажатием.', 'Game folder: Android/data or Horizon in the storage root, moved with one tap.'],
  ['Два языка интерфейса: русский и английский, по умолчанию язык системы.', 'Two interface languages, Russian and English, the system language by default.'],
  ['Анимации макета сохранены: переходы вкладок, нажатия кнопок, диалоги и прогресс.', "The mock's animations are kept: tab transitions, button presses, dialogs and progress."]
];
function renderChangelog() {
  const panel = document.querySelector('#news .panel');
  if (!panel) return;
  const v = N.version || '0.4.9.1';
  panel.replaceChildren();
  const tag = document.createElement('span');
  tag.className = 'tag';
  tag.textContent = v;
  const h = document.createElement('h2');
  h.textContent = t('Horizon для Android', 'Horizon for Android');
  panel.append(tag, h);
  const ul = document.createElement('ul');
  ul.className = 'changes';
  for (const [ru, en] of CHANGES) {
    const li = document.createElement('li');
    li.textContent = tr3(ru, en);
    ul.append(li);
  }
  panel.append(ul);
  const a = document.createElement('a');
  a.href = 'https://github.com/Rayan-XOO/horizon/releases';
  a.target = '_blank';
  a.rel = 'noopener';
  a.textContent = t('Все релизы на GitHub ↗', 'All releases on GitHub ↗');
  panel.append(a);
}

/* ---- control layouts (the mock's manager, saved as the game's files) ---- */
const touchLabels = {
  move: ['Движение', 'Movement'], up: ['Вперёд', 'Forward'], down: ['Назад', 'Back'],
  left: ['Влево', 'Left'], right: ['Вправо', 'Right'], blank: ['Центр крестовины', 'D-pad centre'],
  jump: ['Прыжок', 'Jump'], sneak: ['Присед', 'Sneak'], sprint: ['Спринт', 'Sprint'],
  attack: ['Атака', 'Attack'], use: ['Взаимодействие', 'Use'], place: ['Поставить блок', 'Place block'],
  mine: ['Разрушить блок', 'Break block'], inventory: ['Инвентарь', 'Inventory'], pause: ['Пауза', 'Pause'],
  gear: ['Настройки', 'Settings'], chat: ['Чат', 'Chat'], F5: ['Камера (F5)', 'Camera (F5)'],
  slotPrev: ['Предыдущий слот', 'Previous slot'], slotNext: ['Следующий слот', 'Next slot'],
  hotbar: ['Быстрый выбор', 'Quick select'], back: ['Назад / Esc', 'Back / Esc'], menu: ['Меню', 'Menu'],
  F1: ['Скрыть HUD (F1)', 'Hide HUD (F1)'], F2: ['Скриншот (F2)', 'Screenshot (F2)'],
  F3: ['Отладка (F3)', 'Debug (F3)'], playerlist: ['Список игроков (Tab)', 'Player list (Tab)'],
  drop: ['Выбросить', 'Drop'], more: ['Ещё', 'More'],
  custom: ['Своя клавиша', 'Custom key']
};
const PAD_DEFAULTS = {
  'key.jump': 'south', 'key.drop': 'down', 'key.swapOffhand': 'west', 'key.inventory': 'north',
  'pad.hotbarPrevious': 'lb', 'pad.hotbarNext': 'rb', 'key.use': 'lt', 'key.attack': 'rt',
  'key.sprint': 'ls', 'key.sneak': 'rs', 'key.togglePerspective': 'select',
  'key.pickItem': 'left', 'key.chat': 'up', 'pad.radial': 'right'
};
const PAD_ACTIONS = Object.keys(PAD_DEFAULTS).concat([
  'key.advancements', 'key.playerlist', 'key.command', 'key.screenshot', 'key.toggleGui',
  'key.smoothCamera', 'key.emote', 'key.fullscreen', 'key.socialInteractions',
  'key.quickActions', 'key.saveToolbarActivator', 'key.loadToolbarActivator'
]).concat(Array.from({ length: 9 }, (_, i) => 'key.hotbar.' + (i + 1)));
const PAD_BUTTONS = ['none', 'south', 'east', 'west', 'north', 'lb', 'rb', 'lt', 'rt',
  'select', 'ls', 'rs', 'up', 'down', 'left', 'right'];
const PAD_LABELS = {
  'key.jump': () => t('Прыжок', 'Jump'), 'key.drop': () => t('Выбросить предмет', 'Drop item'),
  'key.swapOffhand': () => t('Смена предмета', 'Swap offhand'),
  'key.inventory': () => t('Инвентарь', 'Inventory'),
  'pad.hotbarPrevious': () => t('Предыдущий слот', 'Previous slot'),
  'pad.hotbarNext': () => t('Следующий слот', 'Next slot'),
  'key.use': () => t('Взаимодействие', 'Use'), 'key.attack': () => t('Атака', 'Attack'),
  'key.sprint': () => t('Спринт', 'Sprint'), 'key.sneak': () => t('Присед', 'Sneak'),
  'key.togglePerspective': () => t('Камера (F5)', 'Camera (F5)'),
  'key.pickItem': () => t('Взять предмет', 'Pick item'), 'key.chat': () => t('Чат', 'Chat'),
  'pad.radial': () => t('Радиальное меню', 'Radial menu'),
  'key.advancements': () => t('Достижения', 'Advancements'),
  'key.playerlist': () => t('Список игроков (Tab)', 'Player list (Tab)'),
  'key.command': () => t('Команда', 'Command'),
  'key.screenshot': () => t('Скриншот (F2)', 'Screenshot (F2)'),
  'key.toggleGui': () => t('Скрыть HUD (F1)', 'Hide HUD (F1)'),
  'key.smoothCamera': () => t('Плавная камера', 'Smooth camera'),
  'key.emote': () => t('Эмодзи', 'Emote'), 'key.fullscreen': () => t('Полный экран', 'Fullscreen'),
  'key.socialInteractions': () => t('Социальные функции', 'Social interactions'),
  'key.quickActions': () => t('Быстрые действия', 'Quick actions'),
  'key.saveToolbarActivator': () => t('Сохранить панель', 'Save toolbar'),
  'key.loadToolbarActivator': () => t('Загрузить панель', 'Load toolbar')
};
function padLabel(action) {
  if (PAD_LABELS[action]) return PAD_LABELS[action]();
  return t('Слот', 'Slot') + ' ' + action.slice(action.lastIndexOf('.') + 1);
}
function padButtonLabel(button) {
  return button === 'none' ? t('Нет', 'None') : button.toUpperCase();
}
const clone = x => JSON.parse(JSON.stringify(x));
const uid = () => (globalThis.crypto && crypto.randomUUID ? crypto.randomUUID() : Date.now().toString(36) + Math.random().toString(36).slice(2));
const clamp = (n, min, max, def) => typeof n === 'number' && Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : def;
function makeItem(action, x = 50, y = 50, scale = 1, icon = '', bind = '') {
  return { id: uid(), action, icon, bind, x, y, scale, size: 100, alpha: 85, hidden: false, inMore: false, camera: ['attack', 'use'].includes(action) };
}
function freshTouch(template = 'modern') {
  // Two thumbs (+ optional index): left = move, right = jump/attack/use, rare actions in «Ещё».
  if (template === 'empty') {
    return { preset: 'joystick', aspect: 'wide', global: 100, noPassThrough: true, lookRight: true, stickSprint: false, stickMode: 'fixed', zone: 300, items: [], template };
  }
  const dpad = template === 'classic';
  const item = (action, x, y, size, extra = {}) => Object.assign(makeItem(action, x, y, 1, action === 'playerlist' ? 'TAB' : ''), { size }, extra);
  const items = [
    item('move', dpad ? 18 : 17, dpad ? 73 : 75, 120, { scale: dpad ? 1.7 : 1.85 }),
    // Above the D-pad's forward diagonals, which show while forward is held.
    item('sneak', 31, dpad ? 40 : 55, 120),
    ...(dpad ? [item('sprint', 7, 40, 120)] : []),
    item('inventory', 66, 91, 120),
    item('attack', 72, 55, 125),
    item('use', 72, 78, 125),
    item('jump', 88, 70, 160),
    item('pause', 96, 9, 120),
    item('more', 91, 9, 120),
    item('chat', 86, 9, 120),
    item('F1', 62, 22, 120, { inMore: true }),
    item('F2', 73, 22, 120, { inMore: true }),
    item('F3', 83, 22, 120, { inMore: true }),
    item('F5', 94, 22, 120, { inMore: true }),
    item('playerlist', 73, 36, 120, { inMore: true }),
    item('gear', 83, 36, 120, { inMore: true }),
    item('drop', 34, 91, 120)
  ];
  if (template === 'pvp') for (const i of items) if (['attack', 'jump'].includes(i.action)) i.size = Math.max(i.size, 155);
  return {
    preset: dpad ? 'dpad' : 'joystick', aspect: 'wide', global: 100,
    // The joystick appears under the thumb; «Фиксированный» in the editor pins it.
    noPassThrough: true, lookRight: true, stickSprint: !dpad, stickMode: dpad ? 'fixed' : 'floating', zone: 300, items, template
  };
}
function parseTouch(raw) {
  if (!raw || !Array.isArray(raw.items) || raw.items.length > 64) throw Error(t('Неверный список кнопок (до 64)', 'Bad button list (up to 64)'));
  const layout = {
    preset: raw.preset === 'dpad' ? 'dpad' : 'joystick',
    aspect: ['wide', 'normal', 'tablet'].includes(raw.aspect) ? raw.aspect : 'wide',
    global: clamp(raw.global, 20, 100, 100),
    noPassThrough: raw.noPassThrough === true,
    lookRight: raw.lookRight !== false,
    stickSprint: raw.stickSprint === true,
    stickMode: ['floating', 'follow'].includes(raw.stickMode) ? raw.stickMode : 'fixed',
    zone: clamp(raw.zone, 100, 600, 300),
    template: ['modern', 'classic', 'pvp', 'empty'].includes(raw.template) ? raw.template : 'modern',
    items: raw.items.map(i => {
      if (!i || typeof i !== 'object') throw Error(t('Некорректная кнопка', 'Bad button'));
      const a = i.action || i.id;
      const action = Object.prototype.hasOwnProperty.call(touchLabels, a) ? a
        : typeof a === 'string' && a.startsWith('custom-') ? 'custom' : null;
      if (!action) throw Error(t('Неизвестное действие: ', 'Unknown action: ') + String(a).slice(0, 40));
      return Object.assign(makeItem(action), {
        icon: typeof i.icon === 'string' ? i.icon.slice(0, 8) : '',
        bind: typeof i.bind === 'string' ? i.bind.slice(0, 80) : '',
        x: clamp(i.x, 0, 100, 50), y: clamp(i.y, 0, 100, 50), scale: clamp(i.scale, .5, 2, 1),
        size: clamp(i.size, 45, 200, 100), alpha: clamp(i.alpha, 15, 100, 85),
        hidden: i.hidden === true, inMore: i.inMore === true, camera: i.camera === true
      });
    })
  };
  ensureChat(layout);
  ensureDrop(layout);
  return layout;
}
/** Chat, More and Pause sit in one tight top-right row (equal 5% spacing), Chat just left of More. */
const TOP_Y = 9, TOP_CHAT_X = 86, TOP_MORE_X = 91, TOP_PAUSE_X = 96;
const OLD_CHAT_X = 72, OLD_MORE_X = 83, OLD_PAUSE_X = 94;
function nearPct(v, t) { return Math.abs(Number(v) - t) <= 1.5; }
function atPct(item, x, y) {
  return !!(item && !item.inMore && !item.hidden && nearPct(item.x, x) && nearPct(item.y, y));
}
function placeTop(item, x, y) {
  let c = false;
  if (item.x !== x) { item.x = x; c = true; }
  if (item.y !== y) { item.y = y; c = true; }
  if (item.inMore) { item.inMore = false; c = true; }
  if (item.hidden) { item.hidden = false; c = true; }
  if (!(item.size >= 45)) { item.size = 120; c = true; }
  return c;
}
function needsTopRowMigrate(items) {
  if (!Array.isArray(items)) return false;
  const chat = items.find(i => i && i.action === 'chat');
  const more = items.find(i => i && i.action === 'more');
  const pause = items.find(i => i && i.action === 'pause');
  const buried = !chat || chat.inMore || chat.hidden;
  return buried || (atPct(chat, OLD_CHAT_X, TOP_Y) && (!more || atPct(more, OLD_MORE_X, TOP_Y)) && (!pause || atPct(pause, OLD_PAUSE_X, TOP_Y)));
}
function ensureChat(layout) {
  if (!layout || layout.template === 'empty' || !Array.isArray(layout.items)) return false;
  let chat = layout.items.find(i => i.action === 'chat');
  const more = layout.items.find(i => i.action === 'more');
  const pause = layout.items.find(i => i.action === 'pause');
  const buried = !chat || chat.inMore || chat.hidden;
  const moveMore = atPct(more, OLD_MORE_X, TOP_Y);
  const movePause = atPct(pause, OLD_PAUSE_X, TOP_Y);
  const oldRow = (atPct(chat, OLD_CHAT_X, TOP_Y) || buried) && (!more || moveMore) && (!pause || movePause);
  let changed = false;
  if (!chat) {
    layout.items.push(Object.assign(makeItem('chat', TOP_CHAT_X, TOP_Y, 1), { size: 120 }));
    chat = layout.items[layout.items.length - 1];
    changed = true;
  } else if (buried) {
    chat.inMore = false;
    chat.hidden = false;
    if (!(chat.size >= 45)) chat.size = 120;
    changed = true;
  }
  if (oldRow) {
    if (placeTop(chat, TOP_CHAT_X, TOP_Y)) changed = true;
    if (moveMore && placeTop(more, TOP_MORE_X, TOP_Y)) changed = true;
    if (movePause && placeTop(pause, TOP_PAUSE_X, TOP_Y)) changed = true;
  } else if (buried && more && !more.inMore && !more.hidden) {
    if (placeTop(chat, Math.max(0, more.x - 5), more.y)) changed = true;
  } else if (buried) {
    if (placeTop(chat, TOP_CHAT_X, TOP_Y)) changed = true;
  }
  return changed;
}
const DROP_X = 34, DROP_Y = 91, OLD_DROP_X = 94, OLD_DROP_Y = 36;
function isStockBuriedDrop(item) {
  return !!(item && item.inMore && !item.hidden && nearPct(item.x, OLD_DROP_X) && nearPct(item.y, OLD_DROP_Y));
}
function needsDropMigrate(items) {
  if (!Array.isArray(items)) return false;
  const drop = items.find(i => i && i.action === 'drop');
  return !drop || isStockBuriedDrop(drop);
}
function ensureDrop(layout) {
  if (!layout || layout.template === 'empty' || !Array.isArray(layout.items)) return false;
  let drop = layout.items.find(i => i && i.action === 'drop');
  if (!drop) {
    layout.items.push(Object.assign(makeItem('drop', DROP_X, DROP_Y, 1), { size: 120 }));
    return true;
  }
  if (isStockBuriedDrop(drop)) {
    drop.x = DROP_X;
    drop.y = DROP_Y;
    drop.inMore = false;
    drop.hidden = false;
    if (!(drop.size >= 45)) drop.size = 120;
    return true;
  }
  return false;
}
function makeProfile(name, layout) {
  return { id: uid(), name: String(name).trim().slice(0, 60) || t('Без названия', 'Untitled'), layout };
}
let profiles = [];
let chatMigrated = false;
if (Array.isArray(L.layouts)) {
  for (const p of L.layouts.slice(0, 40)) {
    try {
      const rawItems = p.layout && Array.isArray(p.layout.items) ? p.layout.items : [];
      const needsRow = needsTopRowMigrate(rawItems);
      const needsDrop = needsDropMigrate(rawItems);
      const item = makeProfile(p.name, parseTouch(p.layout));
      if (typeof p.id === 'string' && !profiles.some(q => q.id === p.id)) item.id = p.id;
      profiles.push(item);
      if ((needsRow || needsDrop) && item.layout.template !== 'empty') chatMigrated = true;
    } catch (e) { }
  }
}
if (!profiles.length) {
  profiles = ['modern', 'classic', 'pvp'].map((tpl, i) =>
    makeProfile([t('Modern', 'Modern'), t('Classic', 'Classic'), 'PvP'][i], freshTouch(tpl)));
}
// The hotbar arrows pressed PageUp / PageDown, which the game binds to nothing: they only
// took space next to the hotbar. Gone from every saved layout and from the palette.
const DEAD_ACTIONS = new Set(['slotPrev', 'slotNext']);
for (const p of profiles) {
  const items = p.layout && Array.isArray(p.layout.items) ? p.layout.items : null;
  if (!items) continue;
  const kept = items.filter(i => !DEAD_ACTIONS.has(i && i.action));
  if (kept.length !== items.length) p.layout.items = kept;
}
let activeProfile = profiles.find(p => p.id === L.activeLayout) || profiles[0];
let touch = activeProfile.layout;
let selected = touch.items[0] ? touch.items[0].id : null;
let preview = false;
let moreOpen = false;
let padBinds = {};
let padLoaded = false;
const screen = $('touchScreen');
function currentTouch() { return touch.items.find(x => x.id === selected) || null; }
function itemLabel(i) {
  if (i.action === 'custom') return i.bind || i.icon || t('Своя клавиша', 'Custom key');
  const label = touchLabels[i.action];
  return label ? tr3(label[0], label[1]) : i.action;
}
function spriteFor(action) {
  if (action === 'move') return touch.preset === 'dpad' ? 'dpad' : 'joystick-combined';
  if (action === 'playerlist') return 'playerlist';
  if (action === 'more') return 'menu';
  return action === 'custom' ? 'custom' : action;
}
function persist() {
  L.layouts = profiles;
  L.activeLayout = activeProfile.id;
  L.layout = activeProfile.name;
  const ok = saveLocal();
  $('layoutStatus').textContent = ok
    ? t('✓ Сохранено на устройстве', '✓ Saved on the device')
    : t('Не удалось сохранить на устройстве', 'Could not save on the device');
  return ok;
}
function options(el, list, value) {
  if (!el) return;
  el.replaceChildren();
  for (const [v, text] of list) {
    const op = document.createElement('option');
    op.value = v;
    op.textContent = text;
    el.append(op);
  }
  el.value = value || '';
}
function syncProfiles() {
  const list = profiles.map(p => [p.id, p.name]);
  options($('touchProfile'), list, activeProfile.id);
  options($('layout'), list, activeProfile.id);
  if ($('layoutCount')) $('layoutCount').textContent = profiles.length + ' / 40';
  if ($('layoutDelete')) $('layoutDelete').disabled = profiles.length === 1;
}
function syncLayoutSelect() {
  const list = profiles.map(p => [p.id, p.name]);
  options($('layout'), list, activeProfile.id);
}
function selectProfile(id) {
  const p = profiles.find(q => q.id === id);
  if (!p) return;
  activeProfile = p;
  touch = p.layout;
  selected = touch.items[0] ? touch.items[0].id : null;
  preview = false;
  syncProfiles();
  renderTouch();
  persist();
  applyLayout();
}
function updateInspector() {
  const it = currentTouch();
  if (!$('touchName')) return;
  $('touchName').textContent = it ? itemLabel(it) : t('Кнопки не добавлены', 'No buttons added');
  $('touchCount').textContent = touch.items.length + ' / 64';
  options($('touchSelect'), touch.items.map((i, n) => [i.id, (n + 1) + '. ' + itemLabel(i) + (i.hidden ? t(' (скрыта)', ' (hidden)') : '')]), selected);
  for (const id of ['touchSize', 'touchAlpha', 'touchHide', 'touchCamera', 'touchDuplicate', 'touchDelete', 'touchSelect', 'touchBind']) {
    if ($(id)) $(id).disabled = !it || preview;
  }
  if ($('touchAdd')) $('touchAdd').disabled = preview;
  if ($('touchBindWrap')) $('touchBindWrap').hidden = !(it && it.action === 'custom');
  if ($('touchBind')) $('touchBind').value = it && it.action === 'custom' ? (it.bind || '') : '';
  if ($('touchPassThrough')) $('touchPassThrough').checked = !touch.noPassThrough;
  $('touchSize').value = it ? it.size : 100;
  $('touchSizeValue').textContent = it ? it.size + '%' : '—';
  $('touchAlpha').value = it ? it.alpha : 85;
  $('touchAlphaValue').textContent = it ? it.alpha + '%' : '—';
  $('touchGlobal').value = touch.global;
  $('touchGlobalValue').textContent = touch.global + '%';
  $('touchHide').textContent = it && it.hidden ? t('Показать', 'Show') : t('Скрыть', 'Hide');
  $('touchCamera').checked = !!(it && it.camera);
  $('touchPreset').value = touch.preset;
  if (typeof syncStickOptions === 'function') syncStickOptions();
  $('touchAspect').value = touch.aspect;
  screen.dataset.aspect = touch.aspect;
  screen.classList.toggle('preview-only', preview);
  $('touchPreview').setAttribute('aria-pressed', String(preview));
  $('touchPreview').textContent = preview ? t('Редактировать', 'Edit') : t('Предпросмотр', 'Preview');
}
function position(it, b, commit = false) {
  const w = screen.clientWidth, h = screen.clientHeight;
  if (!w || !h) return;
  const px = Math.min(49, b.offsetWidth / 2 / w * 100), py = Math.min(49, b.offsetHeight / 2 / h * 100);
  const x = clamp(it.x, px, 100 - px, 50), y = clamp(it.y, py, 100 - py, 50);
  if (commit) { it.x = x; it.y = y; }
  b.style.left = x + '%';
  b.style.top = y + '%';
}
function markSelected(root, b, it) {
  selected = it.id;
  root.querySelectorAll('.touch-button').forEach(n => n.classList.toggle('selected', n === b && !preview));
  updateInspector();
}
function renderTouch() {
  updateInspector();
  const root = $('touchItems');
  if (!root) return;
  root.replaceChildren();
  for (const it of touch.items) {
    if (preview && it.hidden) continue;
    if (it.inMore && !moreOpen) continue;
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'touch-button' + (it.id === selected && !preview ? ' selected' : '')
      + (it.hidden ? ' touch-hidden' : '') + (it.action === 'move' ? ' move-control' : '');
    b.dataset.control = it.id;
    b.dataset.action = it.action;
    b.setAttribute('aria-label', itemLabel(it));
    b.title = itemLabel(it);
    b.style.setProperty('--size', it.size * it.scale / 100);
    b.style.setProperty('--alpha', it.alpha * touch.global / 10000);
    b.style.left = it.x + '%';
    b.style.top = it.y + '%';
    const icon = document.createElement('span');
    icon.dataset.sprite = spriteFor(it.action);
    if (it.action === 'custom') icon.textContent = it.icon || it.bind.slice(0, 8);
    b.append(icon);
    if (it.action === 'move' && touch.preset !== 'dpad' && touch.stickMode !== 'fixed' && !preview) {
      // The joystick's zone: where a touch makes the stick appear (game: radius = stick radius x zone).
      const radius = Math.max(6, Math.min(44, 13 * (it.size * it.scale / 100) * 1.6)) * touch.zone / 100;
      const ring = document.createElement('div');
      ring.className = 'stick-zone';
      ring.style.width = ring.style.height = (radius * 2 / 560 * 100) + 'cqw';
      b.append(ring);
    }
    if (!preview) {
      // A corner handle: drag it out to grow the button, in to shrink it (the size slider moves too).
      const grip = document.createElement('div'); // div: not a span (icon stretch) and not an i (progress-bar styles)
      grip.className = 'touch-resize';
      grip.setAttribute('aria-hidden', 'true');
      let rs = null;
      grip.onpointerdown = e => {
        e.preventDefault(); e.stopPropagation();
        rs = { x: e.clientX, y: e.clientY, size: it.size, w: b.getBoundingClientRect().width || 1 };
        grip.setPointerCapture(e.pointerId);
      };
      grip.onpointermove = e => {
        if (!rs) return;
        e.stopPropagation();
        const d = ((e.clientX - rs.x) + (e.clientY - rs.y)) / 2;
        const size = Math.round(Math.max(45, Math.min(200, rs.size * (rs.w + d) / rs.w)) / 5) * 5;
        if (size === it.size) return;
        it.size = size;
        b.style.setProperty('--size', it.size * it.scale / 100);
        position(it, b, true);
        $('touchSize').value = it.size;
        $('touchSizeValue').textContent = it.size + '%';
      };
      grip.onpointerup = grip.onpointercancel = grip.onlostpointercapture = e => {
        e.stopPropagation();
        if (rs) { rs = null; persist(); applyLayout(); }
      };
      b.append(grip);
    }
    root.append(b);
    position(it, b);
    let drag = null;
    b.onpointerdown = e => {
      if (preview || e.button !== 0) return;
      if (e.target.closest && e.target.closest('.touch-resize')) return;
      e.preventDefault();
      markSelected(root, b, it);
      drag = { x: e.clientX, y: e.clientY, ox: parseFloat(b.style.left), oy: parseFloat(b.style.top), moved: false };
      b.setPointerCapture(e.pointerId);
    };
    b.onpointermove = e => {
      if (!drag) return;
      // A touch that barely moves is a tap, not a drag: nothing slides by accident.
      if (!drag.moved) {
        if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 8) return;
        drag.moved = true;
      }
      it.x = drag.ox + (e.clientX - drag.x) / screen.clientWidth * 100;
      it.y = drag.oy + (e.clientY - drag.y) / screen.clientHeight * 100;
      position(it, b, true);
    };
    b.onpointerup = b.onpointercancel = b.onlostpointercapture = e => {
      if (it.action === 'more' && drag && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 12) {
        drag = null;
        moreOpen = !moreOpen;
        renderTouch();
        return;
      }
      if (drag) { const moved = drag.moved; drag = null; if (moved) { persist(); applyLayout(); } }
    };
    b.onkeydown = e => {
      if (preview || !['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
      e.preventDefault();
      markSelected(root, b, it);
      it.x += e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
      it.y += e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
      position(it, b, true);
      persist();
    };
    b.onclick = () => { if (!preview) markSelected(root, b, it); };
  }
}
function change(fn) { fn(); renderTouch(); persist(); applyLayout(); }
/** Hands the selected layout to the game (touch_layout_v2.json + touch_buttons.json). */
function applyLayout() {
  fire('saveLayout', { name: activeProfile.name, layout: touch });
  L.appliedLayout = appliedKey();
  saveLocal();
}
/** What the game was last given, so Play does not hand the same layout over again. */
function appliedKey() {
  return JSON.stringify({ id: activeProfile.id, layout: touch });
}
// Play used to write the launcher's layout every time, so a layout edited in the game
// (its own editor) was lost on the next start. Now Play writes it only when it changed
// here. Updating from an older launcher: the game already has the layout it was given.
if (L.appliedLayout === undefined && Array.isArray(L.layouts) && L.layouts.length) {
  L.appliedLayout = appliedKey();
  saveLocal();
}
if (typeof chatMigrated !== 'undefined' && chatMigrated) {
  chatMigrated = false;
  persist();
  applyLayout();
}
function renderPad() {
  const root = $('padRows');
  if (!root) return;
  root.replaceChildren();
  for (const action of PAD_ACTIONS) {
    const row = document.createElement('label');
    row.className = 'pad-row';
    const name = document.createElement('span');
    name.textContent = padLabel(action);
    const select = document.createElement('select');
    select.dataset.padAction = action;
    for (const button of PAD_BUTTONS) {
      const op = document.createElement('option');
      op.value = button;
      op.textContent = padButtonLabel(button);
      select.append(op);
    }
    select.value = padBinds[action] || PAD_DEFAULTS[action] || 'none';
    select.onchange = async () => {
      const r = await nativeCall('setPadBind', { action, button: select.value });
      if (r && r.error) toast(t('Не удалось сохранить привязку геймпада', 'Could not save the gamepad bind') + ': ' + r.error);
      else padBinds[action] = select.value;
    };
    row.append(name, select);
    root.append(row);
  }
}
async function loadPad(force = false) {
  if (!force && padLoaded) return;
  padLoaded = true;
  const r = await nativeCall('getPadBinds');
  if (r && Array.isArray(r.binds)) {
    padBinds = {};
    for (const row of r.binds) if (PAD_ACTIONS.includes(row.action) && PAD_BUTTONS.includes(row.button)) padBinds[row.action] = row.button;
  }
  renderPad();
}
function renderControls() {
  if (!$('touchScreen')) return;
  syncProfiles();
  renderTouch();
  loadPad();
}
$('touchProfile').onchange = e => selectProfile(e.target.value);
$('layout').oninput = e => selectProfile(e.target.value);
$('touchSelect').onchange = e => { selected = e.target.value; renderTouch(); };
$('touchPreset').onchange = e => change(() => { touch.preset = e.target.value; });
$('touchAspect').onchange = e => change(() => { touch.aspect = e.target.value; });
$('touchSize').oninput = e => { if (currentTouch()) change(() => { currentTouch().size = +e.target.value; }); };
$('touchAlpha').oninput = e => { if (currentTouch()) change(() => { currentTouch().alpha = +e.target.value; }); };
$('touchGlobal').oninput = e => change(() => { touch.global = +e.target.value; });
$('touchCamera').onchange = e => { if (currentTouch()) change(() => { currentTouch().camera = e.target.checked; }); };
$('touchPassThrough').onchange = e => change(() => { touch.noPassThrough = !e.target.checked; });
$('touchBind').onchange = e => { if (currentTouch()) change(() => { currentTouch().bind = e.target.value.trim().slice(0, 80); }); };
$('touchHide').onclick = () => { if (currentTouch()) change(() => { currentTouch().hidden = !currentTouch().hidden; }); };
$('touchPreview').onclick = () => { preview = !preview; renderTouch(); };
$('touchReset').onclick = () => {
  if (!confirm(t('Сбросить только текущую раскладку?', 'Reset only the current layout?'))) return;
  activeProfile.layout = freshTouch(touch.template);
  selectProfile(activeProfile.id);
};
function addItem(i) {
  if (touch.items.length >= 64) return toast(t('Максимум 64 кнопки', 'At most 64 buttons'));
  touch.items.push(i);
  selected = i.id;
  preview = false;
  renderTouch();
  persist();
  applyLayout();
  $('touchAddDialog').close();
}
$('touchDelete').onclick = () => {
  if (!currentTouch()) return;
  const idx = touch.items.findIndex(i => i.id === selected);
  change(() => {
    touch.items.splice(idx, 1);
    selected = touch.items[Math.min(idx, touch.items.length - 1)] ? touch.items[Math.min(idx, touch.items.length - 1)].id : null;
  });
};
$('touchDuplicate').onclick = () => {
  const it = currentTouch();
  if (it) addItem(Object.assign(clone(it), { id: uid(), x: Math.min(95, it.x + 5), y: Math.min(95, it.y + 5) }));
};
/* ---- full-screen layout studio + joystick mode ---- */
(function studioSetup() {
  const screenEl = $('touchScreen');
  const toolbar = document.querySelector('.editor-toolbar');
  const inspector = document.querySelector('.touch-inspector');
  const manager = document.querySelector('.layout-manager');
  if (!screenEl || !toolbar || !inspector || !manager) return;
  const css = document.createElement('style');
  css.textContent = `
#touchStudio{position:fixed;inset:0;z-index:60;display:flex;flex-direction:column;background:#141815;padding:env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left)}
#touchStudio[hidden]{display:none!important}
body.studio-on{overflow:hidden}
.studio-quick{position:absolute;z-index:5;top:max(6px,env(safe-area-inset-top));left:50%;transform:translateX(-50%);display:flex;align-items:center;gap:10px;max-width:calc(100% - 16px);padding:4px 6px 4px 10px;background:#141815e8;border:2px solid #000;box-shadow:inset 0 0 0 1px #ffffff22}
.studio-quick .q-name{font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:22vw}
.studio-quick label{display:flex;align-items:center;gap:6px;margin:0;font-size:11px;white-space:nowrap}
.studio-quick label b{min-width:34px;text-align:right;font-size:11px}
.studio-quick input[type=range]{width:min(120px,14vw);touch-action:none}
.studio-quick button{min-height:28px;padding:2px 10px;font-size:12px;white-space:nowrap}
.studio-top{position:absolute;z-index:6;top:calc(max(6px,env(safe-area-inset-top)) + 44px);right:8px;width:min(560px,calc(100% - 16px));max-height:calc(100% - 60px);overflow-y:auto;overscroll-behavior:contain;touch-action:pan-y;-webkit-overflow-scrolling:touch;padding:8px;background:#141815f2;border:2px solid #000;display:flex;flex-direction:column;gap:6px}
.studio-top[hidden]{display:none!important}
.studio-top .editor-toolbar{display:flex;flex-wrap:wrap;gap:6px;align-items:end;margin:0}
.studio-top .editor-toolbar>*{flex:1 1 120px;min-width:0}
.studio-top .touch-inspector{display:flex;flex-wrap:wrap;gap:4px 12px;margin:0;padding:6px 8px}
.studio-top .touch-inspector>*{flex:1 1 210px;min-width:0;margin:0}
.studio-top .touch-inspector>.sectionhead,.studio-top .touch-inspector>.editor-fields{flex-basis:100%}
.studio-top .touch-inspector>.sectionhead{margin:0}
.studio-top .touch-inspector>small{display:none}
.studio-top .editor-fields{display:flex;flex-wrap:wrap;gap:4px 12px;margin:0}
.studio-top .editor-fields>label{flex:1 1 150px}
.studio-top button,.studio-top select{min-height:30px;padding:3px 8px;font-size:12px}
.studio-top input[type=range]{touch-action:pan-y}
.studio-top .layout-actions,.studio-top .touch-actions{margin:0}
.studio-stage{position:absolute;inset:0;display:flex;justify-content:center;align-items:center;overflow:hidden}
#touchStudio .touch-screen{--ar:2.1;margin:0;height:100%;width:auto;max-width:100%;max-height:100%;aspect-ratio:var(--ar);touch-action:none}
.touch-button .stick-zone{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);border:2px dashed #9ce96d99;border-radius:50%;background:#9ce96d14;pointer-events:none;z-index:-1}
`;
  document.head.append(css);
  const studio = document.createElement('div');
  studio.id = 'touchStudio';
  studio.hidden = true;
  // Like Standoff 2: the preview is the whole screen, one slim bar on top holds
  // what is changed all the time (the selected button's size and opacity),
  // everything else opens under More.
  const quick = document.createElement('div');
  quick.className = 'studio-quick';
  const qName = document.createElement('b');
  qName.className = 'q-name';
  const done = document.createElement('button');
  done.className = 'green';
  done.type = 'button';
  done.textContent = t('Готово', 'Done');
  const more = document.createElement('button');
  more.type = 'button';
  more.textContent = t('Ещё', 'More');
  more.setAttribute('aria-expanded', 'false');
  quick.append(qName);
  for (const id of ['touchSize', 'touchAlpha']) {
    const label = $(id) && $(id).closest('label');
    if (label) quick.append(label);
  }
  quick.append(more, done);
  const top = document.createElement('div');
  top.className = 'studio-top';
  top.hidden = true;
  const showMore = on => { top.hidden = !on; more.setAttribute('aria-expanded', String(on)); };
  more.onclick = () => showMore(top.hidden);
  const syncName = () => { qName.textContent = $('touchName') ? $('touchName').textContent : ''; };
  if ($('touchName') && window.MutationObserver) new MutationObserver(syncName).observe($('touchName'), { childList: true, characterData: true, subtree: true });
  const stage = document.createElement('div');
  stage.className = 'studio-stage';
  // The screen format picker is gone: the preview takes the phone's own shape.
  const aspectLabel = toolbar.querySelector('#touchAspect');
  if (aspectLabel && aspectLabel.closest('label')) aspectLabel.closest('label').hidden = true;
  top.append(toolbar, inspector);
  stage.append(screenEl);
  studio.append(stage, quick, top);
  document.body.append(studio);
  const open = document.createElement('button');
  open.type = 'button';
  open.className = 'green wide';
  open.id = 'studioOpen';
  open.textContent = t('Открыть редактор раскладки', 'Open the layout editor');
  manager.after(open);
  // Opened from the game (its gear menu): closing it goes back into the game.
  let fromGame = false;
  const setOpen = on => {
    if (!on && fromGame) {
      fromGame = false;
      setTimeout(startGame, 0);
    }
    studio.hidden = !on;
    document.body.classList.toggle('studio-on', on);
    if (on) { showMore(false); fitStudio(); renderTouch(); syncName(); }
  };
  // The preview has the shape of the phone held sideways, so buttons sit where they will in the game.
  const fitStudio = () => {
    const long = Math.max(window.innerWidth, window.innerHeight), short = Math.max(1, Math.min(window.innerWidth, window.innerHeight));
    screenEl.style.setProperty('--ar', String(Math.max(1.3, Math.min(2.4, long / short))));
  };
  window.addEventListener('resize', () => { if (!studio.hidden) fitStudio(); });
  open.onclick = () => setOpen(true);
  done.onclick = () => { if ($('touchSave')) $('touchSave').click(); setOpen(false); };
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && !studio.hidden && !$('touchAddDialog').open) setOpen(false); });
  window.closeLayoutStudio = () => { if (studio.hidden) return false; setOpen(false); return true; };
  window.openLayoutStudio = game => { fromGame = !!game; setOpen(true); };

  // Joystick mode and zone (the game: fixed, floating under the finger, or following it).
  const fields = inspector.querySelector('.editor-fields');
  const wrap = document.createElement('div');
  wrap.id = 'stickOptions';
  const modeLabel = document.createElement('label');
  modeLabel.append(t('Режим джойстика', 'Joystick mode'));
  const mode = document.createElement('select');
  mode.id = 'touchStickMode';
  for (const [v, ru, en] of [['fixed', 'Фиксированный', 'Fixed'], ['floating', 'Плавающий (появляется под пальцем)', 'Floating (appears under the finger)'], ['follow', 'Следует за пальцем', 'Follows the finger']]) {
    const o = document.createElement('option');
    o.value = v;
    o.textContent = t(ru, en);
    mode.append(o);
  }
  modeLabel.append(mode);
  const zoneLabel = document.createElement('label');
  const zoneValue = document.createElement('b');
  zoneValue.id = 'touchZoneValue';
  zoneLabel.append(t('Зона джойстика ', 'Joystick zone '), zoneValue);
  const zone = document.createElement('input');
  zone.type = 'range';
  zone.id = 'touchZone';
  zone.min = 100; zone.max = 600; zone.step = 25;
  zoneLabel.append(zone);
  wrap.append(modeLabel, zoneLabel);
  (fields || inspector).after(wrap);
  mode.onchange = e => change(() => { touch.stickMode = e.target.value; });
  zone.oninput = e => change(() => { touch.zone = +e.target.value; });
})();
function syncStickOptions() {
  const wrap = $('stickOptions');
  if (!wrap) return;
  wrap.hidden = touch.preset === 'dpad';
  $('touchStickMode').value = touch.stickMode || 'fixed';
  $('touchZone').value = touch.zone || 300;
  $('touchZoneValue').textContent = (touch.zone || 300) + '%';
  $('touchZone').parentElement.hidden = (touch.stickMode || 'fixed') === 'fixed';
}
const palette = $('touchPalette');
if (palette) {
  for (const action of Object.keys(touchLabels)) {
    if (action === 'custom' || DEAD_ACTIONS.has(action)) continue;
    const b = document.createElement('button');
    b.type = 'button';
    const icon = document.createElement('span');
    icon.dataset.sprite = action === 'move' ? 'joystick-combined' : action;
    const label = document.createElement('small');
    const pair = touchLabels[action];
    label.textContent = tr3(pair[0], pair[1]);
    b.append(icon, label);
    b.onclick = () => addItem(makeItem(action, 50, 50, action === 'move' ? 1.9 : 1, action === 'playerlist' ? 'TAB' : ''));
    palette.append(b);
  }
}
$('touchAdd').onclick = () => {
  $('touchCustomLabel').value = '';
  $('touchCustomBind').value = '';
  $('touchAddDialog').showModal();
};
$('touchAddCancel').onclick = () => $('touchAddDialog').close();
$('touchAddCustom').onclick = () => {
  const bind = $('touchCustomBind').value.trim().slice(0, 80);
  const label = $('touchCustomLabel').value.trim() || bind.replace(/^key\./, '').slice(0, 8) || '?';
  if (bind) addItem(makeItem('custom', 50, 50, 1, label, bind));
  else toast(t('Введи клавишу или команду', 'Enter a key or command'));
};
let nameMode = 'new';
function nameDialog(mode) {
  if (mode !== 'rename' && profiles.length >= 40) return toast(t('Максимум 40 раскладок', 'At most 40 layouts'));
  nameMode = mode;
  $('layoutNameTitle').textContent = {
    new: t('Новая раскладка', 'New layout'),
    copy: t('Копировать раскладку', 'Copy layout'),
    rename: t('Переименовать раскладку', 'Rename layout')
  }[mode];
  $('layoutNameInput').value = mode === 'new' ? '' : activeProfile.name + (mode === 'copy' ? t(' — копия', ' — copy') : '');
  $('layoutTemplateLabel').hidden = mode !== 'new';
  $('layoutNameDialog').showModal();
  $('layoutNameInput').focus();
}
$('layoutNew').onclick = () => nameDialog('new');
$('layoutCopy').onclick = () => nameDialog('copy');
$('layoutRename').onclick = () => nameDialog('rename');
$('layoutNameCancel').onclick = () => $('layoutNameDialog').close();
$('layoutNameForm').onsubmit = e => {
  e.preventDefault();
  const name = $('layoutNameInput').value.trim();
  if (!name) return;
  if (nameMode === 'rename') {
    activeProfile.name = name;
    syncProfiles();
    persist();
  } else {
    const p = makeProfile(name, nameMode === 'copy' ? parseTouch(touch) : freshTouch($('layoutTemplate').value));
    profiles.push(p);
    selectProfile(p.id);
  }
  $('layoutNameDialog').close();
};
$('layoutDelete').onclick = () => {
  if (profiles.length <= 1) return;
  if (!confirm(t('Удалить раскладку «', 'Delete layout “') + activeProfile.name + '»?')) return;
  const index = profiles.indexOf(activeProfile);
  profiles.splice(index, 1);
  selectProfile(profiles[Math.min(index, profiles.length - 1)].id);
};
function packProfile(p) { return { name: p.name, layout: clone(p.layout) }; }
function exportJson(data, name) {
  const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
  const base64 = btoa(unescape(encodeURIComponent(JSON.stringify(data, null, 2))));
  nativeCall('saveFile', { name: fileName(name) + '.json', mime: 'application/json', base64 }).then(r => {
    if (r && r.path) toast(t('Сохранено: ', 'Saved: ') + r.path);
    else downloadBlob(blob, fileName(name) + '.json');
  });
}
$('touchExport').onclick = () => exportJson(Object.assign({ format: 'horizon-layout-v2' }, packProfile(activeProfile)), activeProfile.name);
$('layoutExportAll').onclick = () => exportJson({ format: 'horizon-layout-library-v2', profiles: profiles.map(packProfile) }, 'horizon-layouts');
$('layoutImport').onclick = async () => {
  const r = await nativeCall('pick', { kind: 'layout' });
  if (!r || !r.text) {
    if (r && r.error && r.error !== 'cancelled') toast(t('Не удалось прочитать файл раскладки', 'Could not read the layout file'));
    return;
  }
  try {
    const raw = JSON.parse(r.text);
    let entries;
    if (raw && raw.format === 'horizon-layout-v2') entries = [raw];
    else if (raw && raw.format === 'horizon-layout-library-v2' && Array.isArray(raw.profiles)) entries = raw.profiles;
    else if (raw && raw.format === 'horizon-web-mock-v1') entries = [{ name: t('Импорт', 'Import'), layout: raw }];
    else throw Error(t('Неподдерживаемый формат раскладки', 'Unsupported layout format'));
    if (!entries.length || profiles.length + entries.length > 40) throw Error(t('Лимит библиотеки — 40 раскладок', 'The library holds at most 40 layouts'));
    const incoming = entries.map(p => makeProfile(p.name || t('Импорт', 'Import'), parseTouch(p.layout)));
    profiles.push(...incoming);
    selectProfile(incoming[0].id);
    toast(t('Импортировано: ', 'Imported: ') + incoming.length);
  } catch (err) {
    toast(t('Импорт отклонён: ', 'Import rejected: ') + err.message);
  }
};
$('touchSave').onclick = () => {
  if (persist()) {
    applyLayout();
    toast(t('Раскладка выбрана — игра применит её при запуске', 'Layout selected; the game applies it when it starts'));
  }
};
$('padReset').onclick = async () => {
  const r = await nativeCall('resetPadBinds');
  if (r && r.error) toast(t('Не удалось сбросить привязки', 'Could not reset the binds') + ': ' + r.error);
  else { padBinds = {}; renderPad(); }
};
if (screen && window.ResizeObserver) new ResizeObserver(() => { if (screen.clientWidth) renderTouch(); }).observe(screen);
document.documentElement.dataset.font = L.fontMode === 'system' ? 'system' : L.fontMode === 'custom' ? 'custom' : 'pixel';
go(location.hash.slice(1) || 'home', false);
if (H && typeof H.request === 'function') H.request(JSON.stringify({ action: 'refresh', payload: {} }));

/* ---- the one picker for every choice (the owner's texture, picker/*.png) ---- */
let pickSel = null, pickTouch = null;
function pickerOpen() { return !!$('hpick') && !$('hpick').hidden; }
function closePicker() {
  const h = $('hpick');
  if (h) {
    try { if (h.matches(':popover-open')) h.hidePopover(); } catch (_) {}
    h.hidden = true;
    if (!h.hasAttribute('popover')) h.setAttribute('popover', 'manual');
    if (h.parentElement && h.parentElement.tagName === 'DIALOG') document.body.appendChild(h);
  }
  pickSel = null;
}
function pickerTitle(sel) {
  const label = sel.closest('label');
  if (label) {
    for (const n of label.childNodes) if (n.nodeType === 3 && n.nodeValue.trim()) return n.nodeValue.trim();
  }
  const panel = sel.closest('.panel');
  const h = panel && panel.querySelector('h2');
  return h ? h.textContent.trim() : t('Выбор', 'Choice');
}
function openPicker(sel) {
  if (!sel || sel.disabled || !sel.options.length) return;
  pickSel = sel;
  $('hpickTitle').textContent = pickerTitle(sel);
  $('hpickCancel').textContent = t('Отмена', 'Cancel');
  const list = $('hpickList');
  list.replaceChildren();
  let current = null;
  for (const o of sel.options) {
    if (o.hidden) continue;
    const row = document.createElement('button');
    row.type = 'button';
    row.className = 'hpick-row' + (o.value === sel.value ? ' sel' : '');
    row.textContent = o.textContent;
    row.disabled = o.disabled;
    row.onclick = () => {
      const changed = sel.value !== o.value;
      sel.value = o.value;
      closePicker();
      if (changed) {
        sel.dispatchEvent(new Event('input', { bubbles: true }));
        sel.dispatchEvent(new Event('change', { bubbles: true }));
      }
    };
    if (o.value === sel.value) current = row;
    list.append(row);
  }
  const h = $('hpick');
  const dialog = sel.closest('dialog');
  // A modal dialog is its own top layer. A sibling popover on Android WebView
  // (S25) draws behind it, so the rows never take the tap. Parent the picker
  // into the open dialog instead.
  if (dialog && dialog.open) {
    if (h.parentElement !== dialog) dialog.appendChild(h);
    try { if (h.matches(':popover-open')) h.hidePopover(); } catch (_) {}
    // [popover]:not(:popover-open) is display:none !important, which would hide
    // the list inside the dialog. Drop the attribute while it lives there.
    h.removeAttribute('popover');
  } else {
    if (h.parentElement && h.parentElement.tagName === 'DIALOG') document.body.appendChild(h);
    if (!h.hasAttribute('popover')) h.setAttribute('popover', 'manual');
  }
  h.hidden = false;
  if (!(dialog && dialog.open)) {
    try { if (h.showPopover && !h.matches(':popover-open')) h.showPopover(); } catch (_) {}
  }
  if (current) current.scrollIntoView({ block: 'nearest' });
}
/* ---- a tap is a tap: a swipe that scrolls a list never clicks what it started on ---- */
function tapSlop() { return 10 * Math.max(1, Math.min(3, window.devicePixelRatio || 1)) / (window.devicePixelRatio || 1) + 4; }
const tapGuard = { down: false, x: 0, y: 0, t: 0, moved: false, until: 0 };
document.addEventListener('pointerdown', e => {
  if (e.pointerType === 'mouse') { tapGuard.down = false; return; }
  Object.assign(tapGuard, { down: true, x: e.clientX, y: e.clientY, t: Date.now(), moved: false });
}, { capture: true, passive: true });
document.addEventListener('pointermove', e => {
  if (tapGuard.down && Math.hypot(e.clientX - tapGuard.x, e.clientY - tapGuard.y) > tapSlop()) tapGuard.moved = true;
}, { capture: true, passive: true });
// The browser takes the finger over for scrolling: what follows is not a tap.
// Android WebView cancels the pointer on a <select> inside a modal dialog before
// the native list can open. A finger that did not move is still a tap.
document.addEventListener('pointercancel', () => { if (tapGuard.down && tapGuard.moved) tapGuard.until = Date.now() + 350; }, { capture: true, passive: true });
document.addEventListener('scroll', () => { if (tapGuard.down) { tapGuard.moved = true; tapGuard.until = Date.now() + 120; } }, { capture: true, passive: true });
document.addEventListener('pointerup', () => {
  if (!tapGuard.down) return;
  tapGuard.down = false;
  if (Date.now() - tapGuard.t > 450) tapGuard.moved = true;
  if (tapGuard.moved) tapGuard.until = Date.now() + 350;
}, { capture: true, passive: true });
document.addEventListener('click', e => {
  if (Date.now() > tapGuard.until) return;
  // The layout editor's own drags handle themselves.
  if (e.target.closest && e.target.closest('#touchItems, #hpick, #launchDialog')) return;
  e.preventDefault();
  e.stopImmediatePropagation();
}, true);
function selectOf(e) { return e.target && e.target.closest ? e.target.closest('select') : null; }
document.addEventListener('touchstart', e => {
  const s = selectOf(e);
  pickTouch = s ? { s, x: e.touches[0].clientX, y: e.touches[0].clientY, t: Date.now() } : null;
}, { capture: true, passive: true });
document.addEventListener('touchend', e => {
  if (!pickTouch) return;
  const p = pickTouch, c = e.changedTouches[0];
  pickTouch = null;
  e.preventDefault();
  if (Math.abs(c.clientX - p.x) < tapSlop() && Math.abs(c.clientY - p.y) < tapSlop() && Date.now() - p.t < 450 && !tapGuard.moved) openPicker(p.s);
}, { capture: true, passive: false });
document.addEventListener('mousedown', e => {
  const s = selectOf(e);
  if (!s) return;
  e.preventDefault();
  s.blur();
  openPicker(s);
}, true);
document.addEventListener('click', e => { if (selectOf(e)) e.preventDefault(); }, true);
document.addEventListener('keydown', e => {
  if (pickerOpen() && e.key === 'Escape') { e.preventDefault(); closePicker(); return; }
  const s = selectOf(e);
  if (s && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); openPicker(s); }
}, true);
$('hpickCancel').onclick = closePicker;
$('hpickClose').onclick = closePicker;
$('hpick').addEventListener('click', e => { if (e.target === $('hpick')) closePicker(); });

/* ---- button textures: sets the player picks, draws, and shares ----
   A set maps a control's texture name to a PNG. The game reads the applied set from
   `touch_skin/` in its folder (saveTouchSkin); a name the set leaves out keeps Horizon's own.
   Built in: Horizon's (empty), «Серые» (Horizon's recoloured, made here), and Bedrock's, which
   is downloaded from Mojang's public samples onto this device when chosen: never shipped. */
const SKIN_NAMES = ['up', 'down', 'left', 'right', 'sneak', 'jump', 'sprint', 'attack', 'use', 'mine', 'place',
  'inventory', 'drop', 'chat', 'pause', 'menu', 'gear', 'F1', 'F2', 'F3', 'F5', 'playerlist', 'hotbar',
  'slotPrev', 'slotNext', 'back', 'blank', 'custom', 'dpad', 'joystick', 'knob', 'joystick-combined'];
const SKIN_STORE = 'horizon-button-sets';
const SKIN_PX = 96;
const SKIN_GRID = 32;
let skinSets;
try { skinSets = JSON.parse(localStorage.getItem(SKIN_STORE) || '{"active":"std","sets":[]}'); }
catch (e) { skinSets = { active: 'std', sets: [] }; }
if (!Array.isArray(skinSets.sets)) skinSets.sets = [];
const SKIN_BUILTIN = [
  { id: 'std', name: () => t('Horizon (стандартные)', 'Horizon (standard)') },
  { id: 'grey', name: () => t('Серые', 'Grey') },
  { id: 'bedrock', name: () => t('Bedrock (скачать)', 'Bedrock (download)') }
];
let skinEditing = null;
function saveSkinSets() {
  try { localStorage.setItem(SKIN_STORE, JSON.stringify(skinSets)); return true; }
  catch (e) { toast(t('Хранилище переполнено: удалите лишние наборы', 'Storage is full: delete some sets')); return false; }
}
function skinSet(id) { return skinSets.sets.find(s => s.id === id); }
function loadImage(src) {
  return new Promise(resolve => {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = src;
  });
}
/** Horizon's own texture of a control, from the editor's sprite styles. */
function builtinSkin(name) {
  const probe = document.createElement('span');
  probe.dataset.sprite = name;
  probe.style.display = 'none';
  document.body.append(probe);
  const bg = getComputedStyle(probe).backgroundImage;
  probe.remove();
  const m = /url\("?(data:[^")]+)"?\)/.exec(bg || '');
  return m ? loadImage(m[1]) : Promise.resolve(null);
}
function canvas(size = SKIN_PX) {
  const c = document.createElement('canvas');
  c.width = c.height = size;
  const g = c.getContext('2d');
  g.imageSmoothingEnabled = false;
  return [c, g];
}
/** `img` centred in a 96 px square at the largest whole (or halving) scale that fits. */
function fitSquare(img, under) {
  const [c, g] = canvas();
  if (under) g.drawImage(under, 0, 0, SKIN_PX, SKIN_PX);
  const side = Math.max(img.width, img.height);
  let k = side <= SKIN_PX ? Math.floor(SKIN_PX / side) : 1 / Math.ceil(side / SKIN_PX);
  if (under) k = Math.max(k * 0.6, 1 / Math.ceil(side / SKIN_PX));
  const w = Math.round(img.width * k), h = Math.round(img.height * k);
  g.drawImage(img, Math.round((SKIN_PX - w) / 2), Math.round((SKIN_PX - h) / 2), w, h);
  return c.toDataURL('image/png');
}
/** «Серые»: Horizon's tiles lightened to the grey of a stone button, the white icons kept. */
async function greySet() {
  const images = {};
  for (const name of SKIN_NAMES) {
    const img = await builtinSkin(name);
    if (!img) continue;
    const [c, g] = canvas();
    g.drawImage(img, 0, 0, SKIN_PX, SKIN_PX);
    const d = g.getImageData(0, 0, SKIN_PX, SKIN_PX);
    const p = d.data;
    for (let i = 0; i < p.length; i += 4) {
      if (!p[i + 3]) continue;
      const [r, gr, b] = [p[i], p[i + 1], p[i + 2]];
      if (r > 200 && gr > 200 && b > 200) continue;
      const v = (r + gr + b) / 3;
      // Green edges become the button's dark rim; greys move up to stone.
      const green = gr > r + 30 && gr > b + 30;
      const out = green ? 40 : Math.min(235, v * 0.75 + 70);
      p[i] = p[i + 1] = p[i + 2] = out;
    }
    g.putImageData(d, 0, 0);
    images[name] = c.toDataURL('image/png');
  }
  return images;
}
/** Bedrock's touch textures, fetched from Mojang's bedrock-samples onto this device. */
const BEDROCK_BASE = 'https://raw.githubusercontent.com/Mojang/bedrock-samples/main/resource_pack/textures/';
const BEDROCK_MAP = {
  up: ['gui/controls/up.png'], down: ['gui/controls/down.png'], left: ['gui/controls/left.png'],
  right: ['gui/controls/right.png'], jump: ['gui/controls/jump.png'], sneak: ['gui/controls/sneak.png'],
  attack: ['ui/attack.png'], sprint: ['ui/sprint.png'],
  pause: ['ui/pause_icon.png', true], gear: ['ui/gear.png', true], menu: ['ui/menu_threebars.png', true],
  inventory: ['ui/inventory_icon.png', true], chat: ['ui/chat_keyboard.png', true]
};
async function bedrockSet() {
  const under = await loadImage(BEDROCK_BASE + 'gui/controls/large_button.png');
  const images = {};
  let got = 0;
  for (const [name, [path, framed]] of Object.entries(BEDROCK_MAP)) {
    const img = await loadImage(BEDROCK_BASE + path);
    if (!img) continue;
    images[name] = fitSquare(img, framed ? under : null);
    got++;
  }
  if (!got) throw Error(t('нет связи с GitHub', 'GitHub is unreachable'));
  return images;
}
async function imagesOf(id) {
  if (id === 'std') return {};
  if (id === 'grey') return greySet();
  if (id === 'bedrock') {
    const cached = skinSet('bedrock-cache');
    if (cached) return cached.images;
    const images = await bedrockSet();
    skinSets.sets.push({ id: 'bedrock-cache', name: 'Bedrock', hidden: true, images });
    saveSkinSets();
    return images;
  }
  const set = skinSet(id);
  return set ? set.images : {};
}
/** The editor's preview shows the applied set too. */
function skinCss(images) {
  let el = $('skinCss');
  if (!el) { el = document.createElement('style'); el.id = 'skinCss'; document.head.append(el); }
  el.textContent = Object.entries(images).map(([n, url]) =>
    `[data-sprite="${n}"]{background-image:url("${url}")!important}`).join('\n');
}
function renderSkins() {
  const sel = $('skinSet');
  if (!sel) return;
  sel.innerHTML = '';
  const add = (id, name) => { const o = document.createElement('option'); o.value = id; o.textContent = name; sel.append(o); };
  for (const b of SKIN_BUILTIN) add(b.id, b.name());
  for (const s of skinSets.sets) if (!s.hidden) add(s.id, s.name);
  sel.value = skinSets.active;
  if (sel.value !== skinSets.active) sel.value = skinSets.active = 'std';
  const own = !!skinSet(skinSets.active) && !skinSet(skinSets.active).hidden;
  $('skinRename').disabled = $('skinDelete').disabled = !own;
  renderSkinGrid();
}
async function renderSkinGrid() {
  const grid = $('skinGrid');
  grid.innerHTML = '';
  const id = skinSets.active;
  const own = skinSet(id);
  const images = id === 'std' || id === 'grey' || id === 'bedrock' ? null : own && own.images;
  for (const name of SKIN_NAMES) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'skin-cell';
    b.title = name;
    const icon = document.createElement('span');
    icon.dataset.sprite = name;
    if (images && images[name]) icon.style.backgroundImage = `url("${images[name]}")`;
    b.append(icon);
    b.onclick = () => editSkin(name);
    grid.append(b);
  }
}
$('skinSet').onchange = e => { skinSets.active = e.target.value; saveSkinSets(); renderSkins(); };
async function newSkinSet(from, name) {
  if (skinSets.sets.filter(s => !s.hidden).length >= 20) { toast(t('Не больше 20 наборов', 'At most 20 sets')); return null; }
  let images;
  try { images = Object.assign({}, await imagesOf(from)); }
  catch (e) { toast(t('Не удалось скачать: ', 'Download failed: ') + e.message); return null; }
  const set = { id: 'set-' + Date.now().toString(36), name, author: '', images };
  skinSets.sets.push(set);
  skinSets.active = set.id;
  saveSkinSets();
  renderSkins();
  return set;
}
$('skinNew').onclick = async () => {
  const name = prompt(t('Название набора', 'Set name'), t('Мои кнопки', 'My buttons'));
  if (name) await newSkinSet(skinSets.active, name.slice(0, 40));
};
$('skinRename').onclick = () => {
  const set = skinSet(skinSets.active);
  if (!set) return;
  const name = prompt(t('Название набора', 'Set name'), set.name);
  if (name) { set.name = name.slice(0, 40); saveSkinSets(); renderSkins(); }
};
$('skinDelete').onclick = () => {
  const set = skinSet(skinSets.active);
  if (!set || !confirm(t('Удалить набор «', 'Delete set “') + set.name + '»?')) return;
  skinSets.sets = skinSets.sets.filter(s => s !== set);
  skinSets.active = 'std';
  saveSkinSets();
  renderSkins();
};
$('skinApply').onclick = async () => {
  $('skinApply').disabled = true;
  setText('skinStatus', 'Готовлю…', 'Preparing…');
  try {
    const images = await imagesOf(skinSets.active);
    fire('saveTouchSkin', { images });
    skinCss(images);
    setText('skinStatus', 'Набор применён — игра покажет его при запуске', 'Set applied; the game shows it when it starts');
  } catch (e) {
    setText('skinStatus', 'Не удалось: ' + e.message, 'Failed: ' + e.message);
  }
  $('skinApply').disabled = false;
};
function packSkinSet(set) { return { format: 'horizon-buttons-v1', name: set.name, author: set.author || '', images: set.images }; }
$('skinExport').onclick = async () => {
  const set = skinSet(skinSets.active);
  if (!set) { toast(t('Сначала создайте свой набор', 'Create a set of your own first')); return; }
  exportJson(packSkinSet(set), set.name + '.buttons');
};
$('skinShare').onclick = async () => {
  const set = skinSet(skinSets.active);
  if (!set) { toast(t('Сначала создайте свой набор', 'Create a set of your own first')); return; }
  const base64 = btoa(unescape(encodeURIComponent(JSON.stringify(packSkinSet(set)))));
  const r = await nativeCall('shareFile', { name: fileName(set.name) + '.buttons.json', mime: 'application/json', base64 });
  if (r && r.error && r.error !== 'cancelled') toast(t('Не удалось поделиться', 'Could not share'));
};
$('skinImport').onclick = async () => {
  const r = await nativeCall('pick', { kind: 'layout' });
  if (!r || !r.text) return;
  try {
    const raw = JSON.parse(r.text);
    if (!raw || raw.format !== 'horizon-buttons-v1' || typeof raw.images !== 'object') throw Error(t('это не набор кнопок Horizon', 'not a Horizon button set'));
    const images = {};
    for (const [n, url] of Object.entries(raw.images)) {
      // Only a PNG as plain base64: the URL goes into the preview's CSS.
      if (SKIN_NAMES.includes(n) && typeof url === 'string' && url.length < 350000
          && /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(url)) images[n] = url;
    }
    const set = { id: 'set-' + Date.now().toString(36), name: String(raw.name || t('Импорт', 'Import')).slice(0, 40), author: String(raw.author || '').slice(0, 40), images };
    skinSets.sets.push(set);
    skinSets.active = set.id;
    saveSkinSets();
    renderSkins();
    toast(t('Набор импортирован: ', 'Set imported: ') + set.name);
  } catch (e) {
    toast(t('Импорт отклонён: ', 'Import rejected: ') + e.message);
  }
};

/* the pixel editor: 32 x 32 cells, saved at 96 px (3 x 3 screen pixels a cell, as Horizon's) */
let skinTool = 'pen';
let skinPixels = null;
let skinUndo = [];
async function editSkin(name) {
  let set = skinSet(skinSets.active);
  if (!set || set.hidden) {
    if (!confirm(t('Встроенный набор не меняется. Создать свою копию и рисовать в ней?', 'A built-in set stays as it is. Make your own copy to draw in?'))) return;
    set = await newSkinSet(skinSets.active, t('Мои кнопки', 'My buttons'));
    if (!set) return;
  }
  skinEditing = name;
  const src = set.images[name] ? await loadImage(set.images[name]) : await builtinSkin(name);
  const [c, g] = canvas(SKIN_GRID);
  if (src) g.drawImage(src, 0, 0, SKIN_GRID, SKIN_GRID);
  skinPixels = g.getImageData(0, 0, SKIN_GRID, SKIN_GRID);
  skinUndo = [];
  $('skinEditName').textContent = name;
  $('skinEditor').hidden = false;
  drawSkinEditor();
  $('skinEditor').scrollIntoView({ block: 'nearest' });
}
function drawSkinEditor() {
  const view = $('skinCanvas');
  const g = view.getContext('2d');
  g.imageSmoothingEnabled = false;
  g.clearRect(0, 0, view.width, view.height);
  const cell = view.width / SKIN_GRID;
  for (let y = 0; y < SKIN_GRID; y++) for (let x = 0; x < SKIN_GRID; x++) {
    g.fillStyle = (x + y) % 2 ? '#3a3a3a' : '#2e2e2e';
    g.fillRect(x * cell, y * cell, cell, cell);
  }
  const [c, cg] = canvas(SKIN_GRID);
  cg.putImageData(skinPixels, 0, 0);
  g.drawImage(c, 0, 0, view.width, view.height);
}
function hexToRgba(hex, a) { const n = parseInt(hex.slice(1), 16); return [n >> 16 & 255, n >> 8 & 255, n & 255, a]; }
function skinAt(e) {
  const view = $('skinCanvas');
  const r = view.getBoundingClientRect();
  const x = Math.floor((e.clientX - r.left) / r.width * SKIN_GRID);
  const y = Math.floor((e.clientY - r.top) / r.height * SKIN_GRID);
  return x >= 0 && y >= 0 && x < SKIN_GRID && y < SKIN_GRID ? [x, y] : null;
}
function skinPaint(x, y) {
  const p = skinPixels.data, i = (y * SKIN_GRID + x) * 4;
  if (skinTool === 'pick') {
    $('skinColor').value = '#' + [p[i], p[i + 1], p[i + 2]].map(v => v.toString(16).padStart(2, '0')).join('');
    skinTool = 'pen';
    markSkinTool();
    return;
  }
  const rgba = skinTool === 'erase' ? [0, 0, 0, 0] : hexToRgba($('skinColor').value, 255);
  if (skinTool === 'fill') {
    const from = Array.from(p.slice(i, i + 4));
    if (from.every((v, k) => v === rgba[k])) return;
    const stack = [[x, y]];
    while (stack.length) {
      const [cx, cy] = stack.pop();
      if (cx < 0 || cy < 0 || cx >= SKIN_GRID || cy >= SKIN_GRID) continue;
      const j = (cy * SKIN_GRID + cx) * 4;
      if (![0, 1, 2, 3].every(k => p[j + k] === from[k])) continue;
      for (let k = 0; k < 4; k++) p[j + k] = rgba[k];
      stack.push([cx + 1, cy], [cx - 1, cy], [cx, cy + 1], [cx, cy - 1]);
    }
  } else {
    for (let k = 0; k < 4; k++) p[i + k] = rgba[k];
  }
  drawSkinEditor();
}
function markSkinTool() {
  document.querySelectorAll('[data-skin-tool]').forEach(b => b.classList.toggle('active', b.dataset.skinTool === skinTool));
}
document.querySelectorAll('[data-skin-tool]').forEach(b => { b.onclick = () => { skinTool = b.dataset.skinTool; markSkinTool(); }; });
let skinDrawing = false;
$('skinCanvas').addEventListener('pointerdown', e => {
  const at = skinAt(e);
  if (!at) return;
  e.preventDefault();
  skinUndo.push(new ImageData(new Uint8ClampedArray(skinPixels.data), SKIN_GRID, SKIN_GRID));
  if (skinUndo.length > 30) skinUndo.shift();
  skinDrawing = skinTool === 'pen' || skinTool === 'erase';
  $('skinCanvas').setPointerCapture(e.pointerId);
  skinPaint(at[0], at[1]);
});
$('skinCanvas').addEventListener('pointermove', e => {
  if (!skinDrawing) return;
  const at = skinAt(e);
  if (at) skinPaint(at[0], at[1]);
});
$('skinCanvas').addEventListener('pointerup', () => { skinDrawing = false; });
$('skinUndo').onclick = () => { if (skinUndo.length) { skinPixels = skinUndo.pop(); drawSkinEditor(); } };
$('skinReset').onclick = async () => {
  const img = await builtinSkin(skinEditing);
  const [c, g] = canvas(SKIN_GRID);
  if (img) g.drawImage(img, 0, 0, SKIN_GRID, SKIN_GRID);
  skinPixels = g.getImageData(0, 0, SKIN_GRID, SKIN_GRID);
  drawSkinEditor();
};
$('skinLoadPng').onclick = async () => {
  const r = await nativeCall('pick', { kind: 'buttonImage' });
  if (!r || !r.png) { if (r && r.error && r.error !== 'cancelled') toast(r.error); return; }
  const img = await loadImage(r.png);
  if (!img) return;
  const [c, g] = canvas(SKIN_GRID);
  g.drawImage(img, 0, 0, SKIN_GRID, SKIN_GRID);
  skinPixels = g.getImageData(0, 0, SKIN_GRID, SKIN_GRID);
  drawSkinEditor();
};
$('skinDone').onclick = () => {
  const set = skinSet(skinSets.active);
  if (set && skinEditing) {
    const [small, sg] = canvas(SKIN_GRID);
    sg.putImageData(skinPixels, 0, 0);
    const [c, g] = canvas();
    g.drawImage(small, 0, 0, SKIN_PX, SKIN_PX);
    set.images[skinEditing] = c.toDataURL('image/png');
    saveSkinSets();
  }
  $('skinEditor').hidden = true;
  skinEditing = null;
  renderSkinGrid();
};
$('skinCancel').onclick = () => { $('skinEditor').hidden = true; skinEditing = null; };
renderSkins();
(async () => { if (skinSets.active !== 'std') try { skinCss(await imagesOf(skinSets.active)); } catch (e) { /* offline */ } })();
