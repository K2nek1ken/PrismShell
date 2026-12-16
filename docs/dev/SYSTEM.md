# prismshell как система / prismshell as a system

Рис отличается от системы не количеством функций. В системе всё на экране — **объекты**: у каждого полный набор
действий, связи с соседями и путь к своим настройкам, и всё это устроено одинаково везде. Этот файл — договор,
по которому живёт каждая часть шелла. Часть «готова», когда прошла договор целиком, а не когда «что-то работает».
A rice differs from a system not in the number of features. In a system everything on screen is an **object**: each has a full
set of actions, links to its neighbours and a way to its settings, all arranged the same way everywhere. This file is the
contract every part of the shell lives by. A part is "done" when it passes the whole contract, not when "something works".

Список того, что добавить, — `docs/dev/TODO-system.md`. Тут — правила, по которым это добавляется.
The list of things to add is `docs/dev/TODO-system.md`. Here are the rules they're added by.

## 1. Договор объекта / The object contract

У каждого объекта (сеть, устройство, окно, приложение, уведомление, трек, запись буфера, день календаря, кнопка панели…):
Every object (a network, a device, a window, an app, a notification, a track, a clipboard entry, a calendar day, a bar button…) has:

1. **ПКМ по стандарту** (раздел 2) — всегда, даже если пунктов пока мало. / **A standard right-click menu** (section 2), always.
2. **Связи** — «открыть / показать в… / скопировать…» туда, куда объект логически ведёт (раздел 3).
   **Links**: "open / show in… / copy…" to wherever the object logically leads (section 3).
3. **Состояние объяснено** — пусто, ошибка, выключено: сказано почему и рядом кнопка, которая чинит.
   **State is explained**: empty, error, off: it says why, with a button that fixes it next to it.
4. **Хоткей виден** — если у действия есть сочетание, оно написано в меню справа серым (из конфига mango).
   **The hotkey is visible**: if an action has a shortcut, it's shown in the menu on the right in grey (from the mango config).
5. **Клавиатура = мышь** — до всего, что кликается, можно дойти клавишами. / **Keyboard = mouse**: everything clickable is reachable by keys.
6. **Необязательное отключается** — подсказки клавиш, подтверждения, двойные нажатия, всё, что видно на экране
   блокировки: у каждого такого «помощника» есть переключатель в настройках. Не всем нужны подсказки и вопросы
   «точно?», и система не должна навязывать их.
   **The optional can be turned off**: key hints, confirmations, double presses, everything the lock screen shows: every
   such "helper" has a switch in the settings. Not everyone wants hints and "are you sure?", and the system mustn't force them.
7. **Окно, а не только всплывашка** — у менеджеров (сеть, Bluetooth, звук, уведомления, батарея…) есть «развернуть
   в окно»: плавающее окно с полным набором функций; всплывашка — быстрый доступ к тому же самому (раздел 4).
   **A window, not just a popup**: managers have "expand into a window": a floating window with the full feature set;
   the popup is quick access to the same thing (section 4).

## 2. Стандарт меню / The menu standard

```
[заголовок: что это и его состояние]          ← header: what this is and its state
действия над этим объектом                    ← actions on this object
  (ползунок / ряд чипов, если у объекта есть величина или выбор из нескольких)
───
связи: открыть в… / скопировать ▸ / показать в…   ← links
───
настроить <это>…                               ← configure this…  (сразу на нужную секцию / straight to its section)
───
скрыть / убрать / забыть / удалить   (красным)  ← hide / dismiss / forget / delete (red)
```

Детали меню (menu.rs): заголовок, подменю ▸ (всплывает сбоку), ряд чипов, ползунок, галочки, хоткей справа,
ширина по содержимому. Всё меню собирается из этих деталей, своих «особых» меню нет.
Menu parts (menu.rs): header, submenu ▸ (flies out to the side), a row of chips, a slider, checkmarks, a hotkey on the right,
width that fits the content. Every menu is assembled from these parts; there are no "special" menus.

## 3. Карта связей / The link map

Объекты перетекают друг в друга — каждая стрелка должна быть пунктом меню или кликом.
Objects flow into each other: every arrow must be a menu item or a click.

```
уведомление ──▶ приложение (открыть/запустить) ──▶ его окна ──▶ их звук
notification     app (open/launch)                  its windows   their sound
уведомление ──▶ буфер (скопировать текст)       трек ──▶ файл (показать в папке) ──▶ буфер
сеть ──▶ IP/пароль/QR (скопировать) ──▶ её настройки     устройство BT ──▶ заряд, его выход звука
запись буфера ──▶ ссылка (открыть) / картинка (сохранить, сделать обоями)
день календаря ──▶ буфер (дата)                 часы ──▶ буфер (дата/время), дашборд, календарь
кнопка панели ──▶ её менеджер (всплывашка) ──▶ окно менеджера
```

## 4. Менеджеры — отдельные приложения / Managers are separate apps

Функции, которым обычно нужно приложение (сеть, Bluetooth, звук, уведомления, питание), не живут только во всплывашках.
Каждый менеджер — **отдельное приложение**: обычное окно со своим app_id (`prismshell-wifi`, `prismshell-bt`…), ярлык в
меню приложений, значок в таскбаре. На него распространяются **все правила окон**: плавающее, размер, страница,
переключение, сворачивание — как у любой программы. Всплывашка — быстрый доступ к тому же самому (тот же код страниц),
окно — шире и с расширенным набором (у сети и Bluetooth список слева, подробности справа).
Functions that usually need an app (network, Bluetooth, sound, notifications, power) don't live only in popups. Every manager is
a **separate app**: a regular window with its own app_id (`prismshell-wifi`, `prismshell-bt`…), a launcher entry, a taskbar icon.
**All window rules** apply to it: floating, size, page, switching, minimising, like any program. The popup is quick access to
the same thing (the same page code); the window is wider and has the extended set (network and Bluetooth: list left, details right).

Любой виджет шелла может стать таким приложением — Аманэ умеет обычные окна, это часть системы, а не скрипт.
Any shell widget can become such an app: Amane does regular windows, so it's part of the system, not a script.

## 5. Где мы сейчас / Where we are now

| объект / object | меню | связи / links | состояние / state | хоткей / hotkey | окно / window |
|---|---|---|---|---|---|
| сеть Wi-Fi (в менеджере и на панели) / Wi-Fi network | ✓ | ✓ IP, пароль, QR, SSID | ✓ | — | ✓ |
| устройство Bluetooth / Bluetooth device | ✓ | ✓ адрес / address | ✓ | — | ✓ |
| звук на панели / sound on the bar | ✓ ползунок, выходы, входы, приложения | ✓ приложение → выход | ✓ | — | ✓ |
| батарея / battery | ✓ профили чипами, яркость | — | ✓ | — | ✓ |
| колокольчик / the bell | ✓ «не беспокоить» на время | — | ✓ | ✓ | ✓ |
| уведомление / notification | ✓ | ✓ текст, приложение, напомнить | ✓ | — | — |
| часы / clock | ✓ | ✓ дата/время в буфер, дашборд | — | ✓ | — |
| значок трея / tray icon | ✓ заголовок + пункты программы | — | — | — | — |
| запись буфера / clipboard entry | ✓ | ✓ ссылка, картинка → обои | ✓ | ✓ | — |
| приложение в меню / app in the menu | ✓ | ✓ команда | — | ✓ | — |
| день календаря / calendar day | ✓ | ✓ дата | — | — | — |
| приложение на панели задач / taskbar app | ✓ окна ▸, новое окно, звук, закрепить | ✓ звук приложения, заголовок/app_id/PID | ✓ свёрнуто/активно | ✓ СКМ | — |
| окно / window | ✓ свернуть, на весь экран, окно ▸ (плавающее, поверх, на все страницы, на страницу) | ✓ скопировать | ✓ галочки; полноэкранное закрывается двойным нажатием с подсказкой | ✓ Alt+Q / Super+Q | — |
| страница / page | ✓ перейти, перенести сюда, окна ▸, закрыть все | — | ✓ сколько окон | — | — |
| раскладка / keyboard layout | ✓ список, следующая | — | ✓ | — | — |
| «не гасить» / keep awake | ✓ на время ▸, «гасить через» чипами, заблокировать | ✓ блокировка | ✓ сколько осталось, когда погаснет, почему выключилось | ✓ | — |
| настройки / settings | — | ✓ сюда ведут все «настроить…», `prismshell ipc settings <раздел>` | ✓ пояснение у каждой строки | ✓ ↑↓, Esc | ✓ prismshell-settings |
| трек (очередь, библиотека, плейлист) / track | ✓ играть, следующим, в плейлист ▸, убрать (с возвратом) | ✓ папка, скопировать ▸ | ✓ играет сейчас | — | ✓ «Музыка» |
| папка музыки / music folder | ✓ играть, следующей, в очередь | ✓ открыть в файлах, путь | — | — | ✓ |
| плейлист / playlist | ✓ играть, вперемешку, в очередь, показать, удалить | ✓ путь к .m3u | ✓ сколько треков | — | ✓ |
| сейчас играет / now playing | ✓ вперемешку, повтор ▸, плавный переход чипами | ✓ папка, скопировать, в плейлист | ✓ режимы словами, MPD не запущен → запустить | ✓ пробел, A/D | ✓ |
| меню питания / power menu | ✓ на каждой кнопке: действие, гибернация / UEFI, подтверждение | ✓ блокировка, «не гасить» | ✓ что закроется, что с музыкой | ✓ буквы L/S/E/R/P, Super+Space | — |
| экран блокировки / lock screen | — | ✓ раскладка (клик — следующая), плеер | ✓ проверяю / неверный пароль / проверь раскладку | ✓ | — |

✓ — сделано по договору, ⏳ — следующим шагом, — — ещё нет. / ✓ done per the contract, ⏳ next step, — not yet.
