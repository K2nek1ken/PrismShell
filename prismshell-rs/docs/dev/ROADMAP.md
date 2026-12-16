# План переезда и задумки / The move plan and ideas

Пока переезд не закончен, новых функций не добавляем — только переносим то, что есть в старом шелле.
Ниже — то, что делаем после переезда (или по ходу, если ложится на переносимый модуль без лишней работы).
Until the move is done, no new features: we only port what the old shell has.
Below is what comes after the move (or along the way, if it fits a module being ported at no extra cost).


**Главное правило переезда:** элементы интерфейса повторяют старый шелл на Quickshell 1:1 — те же формы, размеры,
скругления, анимации и поведение (Tokens.qml, Bar.qml, TagDots.qml…); «лучше» — значит быстрее, надёжнее и с тем,
чего не хватало. Ориентир по общему визуальному стилю (контраст, размер текста, пропорции), виду дашборда и окна
настроек — ChillPill-Shell.
**The main rule of the move:** the interface elements repeat the old Quickshell shell 1:1: the same shapes, sizes,
radii, animations and behaviour (Tokens.qml, Bar.qml, TagDots.qml…); "better" means faster, more reliable and with
what was missing. The reference for the overall visual style (contrast, text size, proportions) and for how the
dashboard and the settings window look is ChillPill-Shell.

- [x] панель 1:1 (кнопка-шестерёнка, точки страниц с анимацией и кольцом сброса окна, значок режима и всплывашка о его
      смене, нагрузка, SysBtn-кнопки, трей со стрелкой, нарисованная батарея, часы, меню панели) / the bar 1:1 (the gear
      button, animated page dots with the window-drop ring, the layout icon and its change popup, the load, SysBtn
      buttons, the tray with its arrow, the drawn battery, the clock, the bar menu)
- [x] значок меню — своя картинка или гифка (путь в launcherIcon; гифка двигается — свой разбор GIF, gifanim.rs)
      / the menu icon as your own picture or GIF (a path in launcherIcon; pictures already work, a GIF shows its first frame)
- [x] меню приложений 1:1 (размеры Launcher.qml, выезд с пружинкой, «лесенка» значков, поиск появляется с первой
      буквой, выход / ребут / выкл снизу, «очистить данные…») / the app menu 1:1 (Launcher.qml sizes, a springy slide-out,
      the icon staircase, the search appears with the first letter, log out / reboot / power off at the bottom, "clear data…")
- [x] быстрые настройки и менеджеры (Wi-Fi, Bluetooth, звук, питание, уведомления) — плотнее и насыщеннее: строки 40
      в карточках, плашки с цифрами (скорость сети, адрес, заряд и здоровье батареи, мощность, нагрузка), заряд
      наушников, микрофон, громкость каждого приложения, действия питания; высота окошка — по содержимому
      / quick settings and the managers (Wi-Fi, Bluetooth, sound, power, notifications): denser and fuller: 40 rows in
      cards, stat boxes (network speed, address, battery charge and health, power draw, load), headphone charge, the
      microphone, per-app volume, power actions; the popup height fits the content
- [x] настройки по-новому: 13 разделов с подписями (как в старом шелле + подсказки и блокировка), группы-карточки
      со значками, плотнее; окна, ввод (клавиатура, мышь, тачпад), форма, прозрачность, размытие, курсор, крышка,
      часовой пояс и NTP, порядок значков панели — применяются сразу в mango и при старте (mangocfg.rs)
      / the settings, reworked: 13 sections with captions (as in the old shell + hints and lock), group cards with icons,
      denser; windows, input (keyboard, mouse, touchpad), shape, transparency, blur, cursor, the lid, the timezone and
      NTP, the bar icon order apply right away in mango and at start (mangocfg.rs)
- [ ] в настройки — то, что переедет вместе со своими частями: цвета и обои (палитра), частицы, визуализатор, гифки,
      шрифты и эмодзи, экраны (разрешение, масштаб), углы экрана, тема значков, сетка (окон на странице, мин. размер —
      TreeGuard), запись экрана, восстановление сеанса, темы для Firefox / Steam / DeltaChat / GTK
      / into the settings, what moves over with its parts: colours and wallpaper (palette), particles, visualiser, GIFs,
      fonts and emoji, displays (resolution, scale), screen corners, icon theme, the grid (windows per page, min size:
      TreeGuard), screen recording, session restore, themes for Firefox / Steam / DeltaChat / GTK
- [x] дашборд: главная плотнее и без плеера, колесо над вкладками листает / the dashboard: a denser home without the player,
      the wheel over the tabs flips pages
- [ ] OSD, всплывающие уведомления, блокировка, меню питания, меню приложений — та же плотность:
      меньше масштаб, больше полезного / OSD, notification popups, the dashboard, lock, the power menu, the app menu:
      the same density: a smaller scale, more useful things
- [x] VPN-кнопка на панели и переключатель VPN на главной борда (к Wi-Fi и Bluetooth — в игре это важно) / the VPN
      button on the bar and a VPN toggle on the dashboard's home (next to Wi-Fi and Bluetooth: it matters in games)
## Сделано / Done

- [x] обои, рамка, панель, трей, меню приложений, буфер обмена / wallpaper, frame, bar, tray, app menu, clipboard
- [x] OSD громкости и яркости, всплывающие уведомления / volume and brightness OSD, notification popups
- [x] центр уведомлений (история, «не беспокоить», заглушённые) / notification centre (history, DND, muted apps)
- [x] быстрые настройки, Wi-Fi, Bluetooth, звук, батарея / quick settings, Wi-Fi, Bluetooth, sound, battery
- [x] дашборд: «Главная» и «Погода» / the dashboard: "Home" and "Weather"
- [x] меню по стандарту для всего перенесённого (`docs/dev/SYSTEM.md`) / standard menus for everything moved so far (`docs/dev/SYSTEM.md`)
- [x] экран блокировки (свой файл PAM, снимок стола, блокировка перед сном и по `loginctl lock-session`), менеджер
      простоя, плитка «не гасить» и кнопка «заблокировать» / the lock screen (its own PAM file, a desktop snapshot, locking
      before sleep and on `loginctl lock-session`), the idle manager, the "keep awake" tile and the "lock" button
- [x] полноэкранное окно закрывается / завершается только двойным быстрым нажатием (`prismshell ipc close|kill`) /
      a fullscreen window closes / gets killed only on a quick double press (`prismshell ipc close|kill`)
- [x] значки приложений как в старом шелле (Аманэ, патч 30): игры Steam и программы со своими значками больше не
      дискеты. Было три причины сразу: гонка (панель рисуется раньше, чем собран список ярлыков, и промах запоминался
      навсегда), поиск по темам терял ~/.local/share/icons/hicolor без своего index.theme (туда Steam кладёт steam_icon_*),
      и тема значков бралась только из GTK. Теперь тема — из настроек (iconTheme, общий с QS), потом GTK, потом dconf;
      ярлык ищется и по StartupWMClass / app icons as in the old shell: Steam games and apps with their own icons are no
      longer floppies (a race, the icon search losing a hicolor folder without index.theme, the icon theme taken only from
      GTK)
- [x] ~~экран блокировки: свернуться обратно в плитку~~ — заменено растворением и окнами из точек (docs/dev/DESIGN.md §30); (Аманэ снимает блокировку сразу после PAM) /
      the lock screen: fold back into the tile on unlock (Amane lifts the lock right after PAM)

## Система (по `docs/dev/SYSTEM.md` и `docs/dev/TODO-system.md`) / The system (per `docs/dev/SYSTEM.md` and `docs/dev/TODO-system.md`)

- [x] панель задач, меню окна, меню страниц, раскладка / the taskbar, the window menu, page menus, the keyboard layout
- [x] превью окон при наведении на панель задач: grim -T по foreign_toplevel_id (живое, раз в 1,2 с), запасной — grim -g по
      месту окна (src/peek.rs) / window previews on taskbar hover: grim -T by foreign_toplevel_id (live, every 1.2 s), the
      fallback grim -g by the window's place (src/peek.rs)
- [x] менеджеры — отдельные приложения (окна со своим app_id, ярлыки, правила окон) / managers as separate apps
      (windows with their own app_id, launcher entries, window rules)
- [ ] у окон менеджеров — ещё больше расширенного: история подключений, скорость, таблица звука по процессам, история
      уведомлений с поиском / even more extended features in the manager windows: connection history, speed, a per-process
      sound table, notification history with search
- [x] «настроить <это>…» → настройки сразу на нужном разделе / "configure this…" → the settings straight at the right section
- [x] настройки — отдельное окно по образцу ChillPill; всё необязательное (подсказки, подтверждения, двойные нажатия,
      содержимое блокировки) отключается / the settings: a separate window after ChillPill; everything optional (hints,
      confirmations, double presses, the lock screen's content) can be turned off
- [x] настройки: поиск по всем разделам, раздел «Клавиши» — сочетания группами и парами / settings: search across all
      sections, the "Keys" section with shortcuts in groups and pairs
- [x] поиск по настройкам — как в меню приложений (нечёткий, по началу слов, с опечатками) и с синонимами: «громкость» найдёт
      звук, «тёмная тема» — цвета, «гасить» — простой; не все помнят точные названия / settings search like the app menu's
      (fuzzy, word starts, typos) plus synonyms: "volume" finds sound, "dark theme" finds colours, "screen off" finds idle;
      not everyone remembers the exact names
- [x] переназначать сочетания прямо в настройках (правка Аманэ 32: клавиши с модификаторами и перехват сочетаний mango на
      время записи): нажал на сочетание — жмёшь новое; «+» — ещё одно; Backspace — убрать; занятое — спросит, заменить ли;
      «↺» — вернуть как было. Сочетания по умолчанию (Super+I — настройки, Super+M — «Музыка», Super+Alt+Space — меню окна и т. д.) дописываются в
      конфиг один раз, если у действия нет никакого и сочетание свободно / reassign shortcuts right in the settings (Amane
      patch 32: keys with modifiers, mango's shortcuts held off while recording): click a shortcut, press the new one; "+"
      adds one more; Backspace removes; a taken one asks whether to replace; "↺" restores the default. Defaults (Super+I for
      the settings, Super+M for "Music", Super+Alt+Space for the window menu and so on) are added to the config once, if the action has none and the keys are free
- [ ] запись одиночного модификатора (Super «на отпускание» для лаунчера) — сейчас только «↺» или правкой конфига: на
      отпускании Super приходит без клавиши / recording a lone modifier (Super "on release" for the launcher): for now only
      via "↺" or the config, since a Super release arrives without a key
- [ ] применять переназначения старого шелла (`binds` в настройках) к конфигу самому новому шеллу / have the new shell itself
      apply the old shell's reassignments (`binds` in the settings) to the config
- [ ] настройки — разделы для того, что ещё переезжает: цвета и обои (вместе с выбором обоев), панель и трей, шрифты,
      значки и курсор, окна (скругления, прозрачность, размытие), стол (виджеты, частицы, визуализатор), поиск по
      настройкам / settings sections for what's still moving over: colours and wallpaper (with the wallpaper picker), the bar
      and tray, fonts, icons and cursor, windows (rounding, opacity, blur), the desktop (widgets, particles, visualiser),
      search across the settings
- [x] меню окна (ПКМ на панели задач и Super+Alt+Space — у самого окна): страницы, плавающее, поверх всех, снимок и запись
      окна, «запомнить для программы» (всегда плавающее / в сетке / на странице N / без прозрачности — своими правилами окон в
      конфиге mango); панель задач и меню приложений: действия из .desktop, недавние файлы (recently-used.xbel), звук
      приложения; «скрыть из меню» со списком скрытых в настройках / the window menu (right-click on the taskbar and
      Super+Alt+Space, at the window): pages, floating, on top, screenshot and record the window, "remember for the program"
      (always floating / tiled / on page N / no transparency, as our own window rules in the mango config); the taskbar and app
      menu: .desktop actions, recent files (recently-used.xbel), app sound; "hide from the menu" with the hidden list in the
      settings
- [ ] из того же списка (docs/dev/TODO-system.md): «показать в мониторе системы» с подсветкой процесса, «изменить запись…» (.desktop
      в ~/.local/share/applications и в редактор) / from the same list: "show in the system monitor" with the process
      highlighted, "edit entry…" (the .desktop into ~/.local/share/applications and an editor)

## Дальше по переезду / Next in the move

- [x] (14.11) прощание со старым шеллом на qs: свои настройки в ~/.config/prismshell (при первом запуске копируются из
      ~/.config/quickshell/nyashell), скрипты svc.sh / kill-app.sh и всё для Немо («Открыть как папку», «Распаковать сюда»,
      шаблоны, память окон) — внутри шелла, ставятся в ~/.local/share/prismshell; `sh ~/nyars.sh --drop-qs` архивирует и
      удаляет старый шелл, чистит конфиг mango, по желанию удаляет quickshell (если экран входа не на нём); `--mango` —
      сборка mango с патчем (раньше было в nyash.sh). Окна архиватора nyarc убраны — вернёмся к ним вместе со своим
      файловым менеджером
      / farewell to the old qs shell: own settings in ~/.config/prismshell (copied from the old folder on the first start),
      svc.sh / kill-app.sh and everything for Nemo built into the shell, installed to ~/.local/share/prismshell;
      `nyars.sh --drop-qs` archives and removes the old shell, cleans the mango config, optionally removes quickshell (unless
      the login screen uses it); `--mango` builds the patched mango. The nyarc archiver windows are gone until our own file
      manager
- [ ] свой файловый менеджер, и тогда — архиватор (окна просмотра/упаковки) / our own file manager, and then the archiver
- [x] (11.12, на железе не проверено: `prism.sh --greeter`, src/greeter.rs) свой экран входа (greeter) на Аманэ вместо nyagreet на qs — последний хвост quickshell (неко, 15.11). Взять оттуда ввод
      пароля: каждая буква появляется случайной фигурой (из 8 форм блокировки) с поворотом −90° → 0 и ростом из нуля,
      через 180 мс тает в кружок 2/3 размера, а ячейка сужается с 1.3 до 1 (Greeter.qml, ListView chars) — неко он нравится
      больше нынешних точек; заодно — тот же ввод на экране блокировки
      / our own login screen (greeter) on Amane instead of nyagreet on qs, the last bit of quickshell (neko, 15 Nov). Take its
      password input from there: each letter appears as a random shape (of the 8 lock forms) turning −90° → 0 and growing from
      nothing, after 180 ms melts into a circle 2/3 the size while its cell narrows from 1.3 to 1 (Greeter.qml, ListView chars);
      neko likes it more than the current dots; the same input on the lock screen too
- [x] (11.12, на железе не проверено) размытие дешевле: патч scenefx (`patch/scenefx-prism.diff`, вшивается в mango) — эффекты
      в последнем проходе, настоящее размытие с 2+ проходами останавливается на половине; сила 1–3 без изменений
      / cheaper blur: scenefx patch, effects in the last pass, real blur with 2+ passes stops at half size
- [x] (11.12, на настоящем железе не проверено) перерисовка только изменившейся области (Аманэ 71–72: damage + incremental
      present; mango дорисовывает только задетые размытые окна) и всплывашки панели шириной с карточку (уже с 15.11)
      / redrawing only the changed area (Amane 71–72; mango re-blurs only touched windows); bar popups card-wide since 15.11
- [x] (14.11, на настоящем mango не проверено) новый вид окон — «стопка»: окна во всю ширину; одно окно — во весь экран, с двумя и больше — по половине высоты,
      листаются вверх-вниз Ctrl+Shift+W/S. Основа есть в mango — vertical_scroller (VS), но его доли
      (scroller_default_proportion / _single) общие с горизонтальной лентой, где у нас 1/3 и «половина для двух»; нужен
      свой патч mango с отдельными долями для вертикальной ленты (1.0 для одного окна, 0.5 для остальных), режим — в
      Super+Tab и в настройки «Окна» (включаемый, как «мастер + стек»)
      / a new window view, the "stack": windows full width; one window fills the screen, with two or more each takes half the
      height, scrolled up and down with Ctrl+Shift+W/S. mango already has the base, vertical_scroller (VS), but its
      proportions (scroller_default_proportion / _single) are shared with the horizontal strip, where we use 1/3 and "half
      for two"; it needs our own mango patch with separate proportions for the vertical strip (1.0 for one window, 0.5 for the
      rest), the mode goes into Super+Tab and the "Windows" settings (switchable, like "master + stack")
      Сделано: патч mango — опция nya_vstack_proportion в patch/nyapatch.diff (поверх прежнего патча, тот же коммит mango
      19d2c4a0), шелл ставит её 0.5, только если mango уже пересобран; режим vertical_scroller в Super+Tab по переключателю
      «Режим «стопка»», Ctrl+Shift+W/S дописываются, если свободны / Done: the mango patch (nya_vstack_proportion in
      patch/nyapatch.diff, on top of the previous patch, the same mango commit), the shell sets 0.5 only once mango is rebuilt;
      vertical_scroller in Super+Tab behind the "Stack layout" switch, Ctrl+Shift+W/S added if free
- [x] Prismspace Type — шрифт по умолчанию: ставится сам, внутри значки Nerd Fonts (кроме эмодзи) / Prismspace Type is the
      default font: installs itself, Nerd Fonts icons inside (except emoji)

- [x] текст с переносами вместо однострочного (менеджеры, меню, уведомления, борд, блокировка, настройки, плеер) /
      wrapping text instead of one-liners (managers, menus, notifications, dashboard, lock screen, settings, player)
- [x] монитор системы — бенто на четверть уже старого, процессы листаются, ПКМ: окна процесса (главное, новое, старое),
      заморозить/разморозить, перезапустить, завершить, убить / the system monitor: a bento a quarter narrower than the old
      one, the processes scroll, right click: the process's windows (main, newest, oldest), freeze/unfreeze, restart, end, kill
- [x] свой шрифт Prismspace Type: Iosevka Slab Extended + жирные знаки, без лигатур (tools/font) / our own font Prismspace
      Type: Iosevka Slab Extended + bold symbols, no ligatures (tools/font)
- [x] толщина текста: жирный по умолчанию (на 1080p тонкие штрихи рассыпаются на пиксели), обычный — в «Текст и язык» /
      text weight: bold by default (thin strokes fall apart into pixels on 1080p), regular in "Text and language"
- [x] Prismspace Type для телефона (`assets/fonts/phone`, `tools/font/phone.py`): без значков Nerd и без символов с эмодзи-видом
      (кроме тех, что есть в Roboto) — на Android ❤ ♥ ☺ ✔ снова эмодзи / Prismspace Type for the phone: without the Nerd icons
      and without characters that have an emoji form (except those Roboto has), so on Android ❤ ♥ ☺ ✔ are emoji again
- [x] цветные эмодзи в самом шелле (Аманэ, патч 29): раньше они были пустым местом — флаги в названиях серверов VPN,
      смайлы в уведомлениях. Теперь флаги, оттенки кожи, семьи через ZWJ и «❤️» собираются шрифтом эмодзи и рисуются в
      цвете; «❤» без FE0F остаётся текстовым. Не собираются только клавиши «1️⃣» / colour emoji in the shell itself
      (Amane patch 29): they used to be empty space (flags in VPN server names, smileys in notifications). Now flags, skin
      tones, ZWJ families and "❤️" are shaped by the emoji font and drawn in colour; "❤" without FE0F stays text. Only keycaps
      "1️⃣" don't combine
- [ ] подкрутить шрифт своей сборкой Iosevka (план в tools/font/iosevka-plan.toml): ширина, высота строчных, отдельные
      буквы / tune the font with a custom Iosevka build (plan in tools/font/iosevka-plan.toml): width, x-height, single letters

- [x] переделать вкладку «Плеер» (и приложение «Музыка»): кнопки — значками в плашках, а не текстом, нормальная
      раскладка (обложка, управление, прогресс, очередь), текст не вылезает за карточки
      / rework the "Player" tab (and the "Music" app): buttons as icons in chips rather than text, a proper layout (cover,
      controls, progress, queue), no text spilling out of the cards
- [x] значки — свои svg вместо шрифта (`assets/icons`, свои — в `~/.config/prismshell/icons`); дальше — анимации значков
      (поворот «обновить», морфинг play/pause, волна громкости) / icons are our own svgs instead of the font; next: icon
      animations (a spinning "refresh", play/pause morphing, a volume wave)

- [x] редактор скриншотов прямо в шелле (идея из glyph-rice): после выбора области — пикселизация/размытие важного,
      стрелки, рамки, текст, карандаш, обрезка; потом «копировать / сохранить». Своё, не swappy
      / a screenshot editor right in the shell (an idea from glyph-rice): after picking the area, pixelate/blur sensitive bits,
      arrows, boxes, text, a pen, crop; then "copy / save". Our own, not swappy

- [x] плеер и музыка: приложение «Музыка» и вкладка «Плеер» (MPD + MPRIS), очередь, библиотека, плейлисты / the player and
      music: the "Music" app and the "Player" tab (MPD + MPRIS), queue, library, playlists
- [x] меню приложений как в старом шелле: ящик из угла рамки, категории, избранное, недавние, нечёткий поиск / the app menu
      as in the old shell: a drawer out of the frame corner, categories, favourites, recent, fuzzy search
- [x] меню приложений: действия .desktop (новое окно, приватное окно) / the app menu: .desktop actions (new window,
      private window)
- [x] избранное в меню приложений: канцелярская кнопка вместо звёздочки, перестановка перетаскиванием, папки (значок на
      значок), как на андроиде — четыре значка, раскрытие кругом из середины в скруглённый квадрат, перестановка внутри,
      вынуть за край, имя и значок папки на выбор; порядок и папки — favorites-layout.json (favorites.json остаётся плоским для
      старого шелла) / favourites in the app menu: a pushpin instead of a star, rearranging by dragging, folders (icon onto
      icon) Android-style: four icons, opening as a circle from the middle into a rounded square, rearranging inside, taking out
      past the edge, a folder name and icon of choice; the order and folders in favorites-layout.json (favorites.json stays flat
      for the old shell)
- [x] меню приложений в общем стиле окон: категории зоной плиток, список плитками со стыками, поиск таблеткой, питание
      связанной группой; клик по значку — квадрат подсветки приседает, значок исчезает, и блеск по раскадровке неко
      (вперёд до конца, без обратной перемотки и без лучей); ←/→ ходят по сетке, пока ничего не напечатано (правка Аманэ 37) /
      the app menu in the windows' style; a click squats the highlight square, the icon vanishes and sparkles after neko's
      storyboard (forward to the end, no rewind, no rays); ←/→ walk the grid until something is typed (Amane patch 37)
- [x] скругление по умолчанию 20 px, стыки групп своими маленькими скруглениями (`parts::joint`); курсор светлее /
      the default rounding is 20 px, group joints keep small roundings of their own; a lighter cursor
- [x] раскрытие папки под форму значков: фигура растёт и одновременно превращается в круг, дальше круг перетекает в
      прямоугольник со скруглениями (неко) / a folder's opening for the icon shape: the shape grows while turning into a circle,
      then the circle flows into a rounded rectangle
- [ ] избранное дальше: прокрутка сетки, когда тащишь значок к краю; перетащить значок из «Все приложения» сразу в
      избранное / favourites next: scrolling the grid while dragging an icon to its edge; dragging an icon from "All apps"
      straight into the favourites
- [ ] плейлисты: переименовать, своя обложка, описание (форма) / playlists: rename, own cover, description (a form)
- [ ] дашборд: поиск (эквалайзер — в «Музыка → Звук» и виджетом) / the dashboard: search (the equaliser lives in "Music →
      Sound" and as a widget)
- [x] кнопка «настройки» в быстрых настройках / the "settings" button in quick settings
- [x] настройки — все поля ввода растущие (`ui::grow_input`) / settings, every text field grows (`ui::grow_input`)
- [x] VPN — поля тоже растущие / VPN, growing fields too
- [ ] **VPN по образцу Exclave** (первый в порядке переезда; неко: «без настраиваемого балансировщика больше не вижу жизни»,
      а добавление серверов отдельной вкладкой в старом шелле — неудобно) / **VPN after Exclave** (first in the move order):
  - балансировщик как отдельный «сервер» в списке: стратегия (случайный / наименьший пинг / наименьшая нагрузка — как
    `random`, `leastPing`, `leastLoad` в ядре Exclave и Xray), участники — выбранные серверы или целая группа, адрес и
    период проверки задержки; с цепочкой не совмещается (как и в Exclave) / a balancer as its own "server" in the list:
    a strategy (random / least ping / least load), members (picked servers or a whole group), the probe URL and interval;
    doesn't combine with a chain (as in Exclave);
  - две кнопки над списком, как в Exclave (неко прислал снимки): / two buttons above the list, as in Exclave:
    - **«+» (файлик с плюсом)** — только нужное неко: из файла, из буфера обмена, своя конфигурация (целый конфиг ядра или
      один выход), балансировщик, прокси-цепочка. Ручные формы по протоколам (Shadowsocks, Trojan, VLESS… и «Другие») — не
      нужны / **"+"**: only what neko needs: from a file, from the clipboard, a custom configuration (a whole core config or a
      single outbound), a balancer, a proxy chain; no per-protocol manual forms;
    - **«⋮»** — сбросить статистику трафика, дедупликация, тест подключения ▸, обновить подписку, сортировать ▸ /
      **"⋮"**: reset traffic stats, deduplicate, connection test ▸, update the subscription, sort ▸;
    - отдельной вкладки «добавить» больше нет / no separate "add" tab any more;
  - группы и подписки: форматы ссылок, Clash/mihomo, JSON v2ray/Xray, sing-box, WireGuard; свой User-Agent; трафик и срок из
    заголовка `Subscription-Userinfo`; обновление по расписанию / groups and subscriptions: share links, Clash/mihomo,
    v2ray/Xray JSON, sing-box, WireGuard; a custom User-Agent; traffic and expiry from `Subscription-Userinfo`; scheduled
    updates;
  - цепочки (входной → выходной узел), маршрутизация правилами, проверка задержки по всему списку, сортировка по пингу /
    chains (entry → exit node), rule routing, latency tests across the list, sorting by ping;
  - плитка VPN в быстрых настройках — большая, разделённая: круг — вкл/выкл, плитка — менеджер / a big split VPN tile in
    quick settings.
  - **шаг 1 — сделано**: ядро (`src/vpn.rs`, `src/vpncfg.rs`) — тот же `~/.config/prismshell-vpn/state.json`, что у старого
    шелла (серверы, подписки, цепочки и правила общие), конфиг sing-box перенесён один в один (сверен с VpnParse.js на
    одинаковых узлах — совпадает до поля), балансировщик «наименьший пинг» через urltest, подключение / отключение, скорость,
    проверка текущего подключения, пинг группы; `prismshell ipc vpn [toggle|on|off|ping|status]` / **step 1, done**: the core,
    the same state.json as the old shell, the sing-box config ported one to one (checked against VpnParse.js field by field),
    a least-ping balancer via urltest, connect / disconnect, the speed, the live check, group ping, IPC;
  - **шаг 2 — сделано**: окно и всплывашка (`src/vpnui.rs`): группы и серверы, «+» (из файла, из буфера, своя конфигурация,
    балансировщик над группой, прокси-цепочка кликами по серверам), «⋮» (сбросить статистику трафика, дедупликация, тест
    подключения ▸ URL test / сбросить результаты / удалить недоступные, обновить подписку, сортировать ▸ по происхождению /
    по имени / по задержке); значок-щит на панели (СКМ — вкл/выкл), большая плитка в быстрых настройках; разбор ссылок
    (`vpnparse.rs`, сверен с VpnParse.js на 13 ссылках — совпадает), статистика трафика по серверу / **step 2, done**: the
    window and popup, "+" and "⋮" as in Exclave, the bar shield (middle click toggles), the quick-settings tile, link parsing
    (checked against VpnParse.js on 13 links), per-server traffic stats;
  - **добито из шага 2**: подписки в JSON Xray (Happ, v2rayNG) и YAML Clash — разбор сверен со старым шеллом на 22 узлах
    четырёх форматов, совпадает до поля; обновление подписки как в старом шелле (тот же User-Agent и заголовки, повтор через
    сам VPN, понятные ошибки: пустой ответ, веб-страница, happ://crypt), трафик и срок подписки из subscription-userinfo
    тихой строкой под группой; правка балансировщика (серверы из какой группы, как часто проверять); журнал ядра в окне;
    `prismshell ipc vpn update [группа]` / **finished from step 2**: Xray JSON and Clash YAML subscriptions (checked against the
    old shell on 22 nodes in four formats), subscription updates as in the old shell, traffic and expiry, balancer editing,
    the core log in the window, IPC update;
  - **шаг 3 — почти весь**: подключение восстанавливается после перезагрузки и перезапуска шелла (как в старом: был
    включён — включится, «Восстанавливать после перезагрузки» в настройках); ядро гасится аккуратно (SIGINT, через 1,5 с —
    kill), иначе TUN оставлял маршруты в никуда; при запуске прибирается ядро от прошлого запуска; подписки обновляются
    сами раз в свой интервал (молча — неудача в журнал); ошибки ядра первых 8 секунд — в строку состояния. Переименование
    сервера и группы на месте строки, удаление группы, подписка — ссылкой из буфера («+» → «из буфера обмена»). Новый
    раздел **Настройки → VPN**: VPN в шелле (выключатель целиком), восстановление, TUN, системный прокси (только пока VPN
    включён — в старом шелле прокси оставался и без ядра), порт, режим, маршруты (куда — щелчком, вкл/выкл, правка, выше /
    ниже, приложения из открытых окон), DNS, FakeDNS, тонкая настройка; кнопка-шестерёнка в окне VPN ведёт туда. Меню по
    ПКМ в обычных окнах шелла встают у курсора (место окна берётся у mango) / **step 3, mostly**: the connection comes back
    after a reboot and a shell restart, a gentle core stop (SIGINT, kill after 1.5 s: otherwise TUN left routes to nowhere),
    leftover cores cleaned up at start, subscriptions auto-update on their interval (quietly), core errors in the first 8 s
    go to the status line; renaming servers and groups in place, removing a group, a subscription as a link from the
    clipboard; a new **Settings → VPN** section (the whole VPN switch, restore, TUN, the system proxy only while the VPN is
    on, port, mode, routes, DNS, fine-tuning), the gear in the VPN window leads there; right-click menus in regular shell
    windows open at the pointer (the window's position comes from mango);
  - сделано 14.11: random, roundRobin и leastLoad через Xray (меню балансировщика → «стратегия»): выходы sing-box
    переводятся в формат Xray, тесты гоняют перевод туда-обратно; на настоящем Xray НЕ проверено (в песочнице его нет) —
    ждёт проверки у неко. ~~поля User-Agent и заголовков подписки~~ — сделано: вкладка «Подписки» в окне VPN /
    done 14 Nov: random, roundRobin and leastLoad via Xray (the balancer's menu → "strategy"): sing-box outbounds are
    converted to Xray's format, tests round-trip the conversion; NOT checked on a real Xray (none in the sandbox): awaits
    neko's check.
- [x] меню питания (Super+Space): буквы-хоткеи, подтверждение с последствиями, кнопка в быстрых настройках ведёт
      туда же / the power menu (Super+Space): hotkey letters, a confirmation with consequences, the quick settings button
      leads there too
- [x] сохранение сеанса перед выходом / перезагрузкой и восстановление после входа (Session.qml старого шелла) /
      saving the session before logout / restart and restoring it after login (the old shell's Session.qml)
- [x] polkit — своё окно пароля / polkit: our own password window
- [x] монитор системы, выбор обоев, цвета из обоев, скриншоты и запись, все сочетания через новый шелл / the system
      monitor, the wallpaper picker, colours from the wallpaper, screenshots and recording, every shortcut through the new shell
- [x] калькулятор (Super+R) — своё окно с 15.12 (src/calcapp.rs) / the calculator: its own window since 15 Dec
- [ ] гифки на экране (Ctrl+Alt+G) — пока честно говорят «ещё не переехало» / on-screen GIFs: for now "not moved over yet"
- [x] живые обои: само видео — mpvpaper под окном обоев, пауза по окнам и блокировке (src/videowall.rs) / live wallpapers:
      the video itself, mpvpaper under the wallpaper window, paused by windows and the lock (src/videowall.rs)
- [x] виджеты стола и их правка: часы, дата, плеер, кнопка, картинка, таймер, калькулятор, **консоль**, погода, обзор,
      система; рисование рамки → выбор вида, перенос, углы, сетка, подложка, передний/задний план, «гаснуть под
      окнами», страницы; общий `widgets.json` со старым шеллом / desktop widgets and editing them: clock, date, player,
      button, image, timer, calculator, **console**, weather, glance, system; draw a frame → pick a kind, move, corners,
      grid, backing, front/back plane, "fade under windows", pages; `widgets.json` shared with the old shell
- [x] виджет «эквалайзер» — полосы тянутся прямо на столе (eq.rs) / the "equaliser" widget: the bands drag right on the desktop
- [ ] виджет-«окошки» (названия у неко пока нет; пример — `assets/concepts/reveal.png`): рамка с картинкой, которой обычно
      не видно. В правке картинка полупрозрачная, и поверх неё рисуются прямоугольники — в обычном виде картинка видна
      только в них, как сквозь окошки в стене (часть персонажа, кусок неба). Прямоугольники двигаются, тянутся за углы и
      удаляются, как рамки виджетов; у окошек общий радиус и, по желанию, подложка и тень — чтобы читались вырезами
      / a "peepholes" widget (neko hasn't named it yet; example in `assets/concepts/reveal.png`): a frame with a picture you
      normally can't see. While editing the picture is translucent and rectangles are drawn over it; in the normal view the
      picture only shows inside them, as through holes in a wall (part of a character, a piece of sky). The rectangles move,
      stretch by the corners and get deleted like widget frames; the holes share a radius and optionally a backing and shadow,
      so they read as cut-outs
- [ ] текстуры стекла (иней, стекло, призма) — сейчас стекло = полупрозрачная подложка + размытие mango / glass textures
      (frost, pane, prism): for now glass is a translucent backing plus mango's blur
- [x] гифки в виджете «картинка» двигаются (gifanim.rs); видео — пока кадр-постер / gifs and videos in the "image" widget: a poster frame for now
- [ ] редактор стола целиком (см. ниже): панель задач, увод окон на время правки / the full desktop editor (see below):
      the taskbar, moving windows away while editing
- [x] скругления интерфейса следуют за скруглением окон (вплоть до прямых углов), переключатель в «Вид → форма» /
      the interface's rounding follows the windows' rounding (down to square corners), a switch in "Look → shape"
- [x] частицы (лепестки, звёзды, снег, пузырьки) и визуализатор (cava, волна или столбики, снизу/сверху) — настройки в
      «Вид» / particles (petals, stars, snow, bubbles) and the visualiser (cava, wave or bars, bottom/top), settings in "Look"
- [x] живые обои (видео) — см. выше / live wallpapers (video): see above

## Голос шелла / The shell's voice

- [x] первый проход по строкам шелла по `docs/dev/VOICE.md` (пустые состояния, ошибки, подтверждения, батарея, консоль, поиск,
      серые подписи в настройках) и переключатель «Шелл говорит с характером» / the first pass over the shell's strings per
      `docs/dev/VOICE.md` and the "The shell talks with character" switch
- [ ] правки неко по списку «на проверку» в `docs/dev/VOICE.md`, второй проход по их итогам / neko's edits to the "pending review"
      list in `docs/dev/VOICE.md`, a second pass based on them
- [ ] «Настройки → О шелле → как тут всё устроено»: вопросы-ответы по частям интерфейса — на что можно кликнуть и что это
      даст, как работает эквалайзер, как сделать хороший пресет, что можно убрать и добавить / "Settings → About → how it
      all works": Q&A on each part of the interface: what can be clicked and what it does, how the equaliser works, how to
      make a good preset, what can be removed and added

## Цельность (docs/dev/DESIGN.md) / Cohesion (docs/dev/DESIGN.md)

- [x] детали, первый проход (docs/dev/DESIGN.md, раздел 8): общие мелочи `src/deco.rs` (надстрочник, волна прогресса Material 3
      Expressive, форма дня, график-подложка, число с маленькой единицей, точки недели); фигуры Material 3 Expressive —
      `src/shapes.rs` (перенос androidx, 18 фигур); виджеты «дата» (форма дня — печенька, веер, солнышко, клевер, взрыв или
      цветок; цветочные — в углу четвертью, на краю половиной, «восходом» или целиком, остальные целиком; медленно крутится),
      «система» (с графиком или кольцом), «плеер»; волна в «Музыке» и борде; «сегодня» в календаре — формой дня / details,
      the first pass (Material 3 Expressive shapes ported from androidx; the day's form)
- [x] основа дизайна — Material 3 (docs/dev/DESIGN.md, раздел 0): максимализм убран — нет проигрывателя, реалистичной кассеты и набора
      «максимализм» (вместо него — «Material», обычный вид); носители плоские, в тонах системы, времени не показывают —
      кассета по рисунку неко, пластинка тёмным тоном акцента / the design's base is Material 3: maximalism is gone (no
      turntable, no realistic cassette, no "maximal" preset; "Material" instead); the carriers are flat, in the system's
      tones, and don't show the time
- [x] шрифт по умолчанию — Prism Round: Google Sans Flex + Nunito (вместо Comfortaa), обычный и жирный, подогнаны по высоте и
      толщине ствола; обычный текст — обычной жирности; машинка Prismspace — на выбор и в мини-консоли / the default font is
      Prism Round: Google Sans Flex + Nunito (instead of Comfortaa), regular and bold
- [x] пластинка по рисунку неко: почти чёрный диск, дуги дорожек, плоская наклейка с каймой, прозрачная дырка; блики — окна в
      цветовую карту (низ светлее, верх темнее, граница 1/6) / the record after neko's drawing: glares as windows onto a
      colour map, a transparent hole
- [x] кнопки плеера — одной группой фигур (`deco::media_group`): «назад» и «вперёд» с круглой внешней стороной, «пуск» —
      крупный скруглённый прямоугольник; на столе, в «Музыке», борде и на блокировке; широкий виджет «плеер» — по рисунку
      неко; у носителей больше воздуха со всех сторон / the player buttons as one group of shapes everywhere; the wide player
      widget after neko's drawing; more air around the carriers
- [x] наклейка пластинки (неко: «что будем делать, если у пластинки не будет обложки?»): есть обложка — она на наклейке со
      сквозной дыркой (патч Аманэ 31: у картинки бывает круглая дырка); нет — наклейка своего акцента у каждой песни, название
      над дыркой и исполнитель под ней; наклейка крутится вместе с пластинкой (оборот за 12 с) / the record's label: the
      cover with a see-through hole (Amane patch 31), or each song's own accent with the title and artist; it turns with the
      record
- [x] развёрнутый плеер по второму рисунку неко: носитель ~0.7 высоты, справа колонка во всю ширину — крупное название
      (длинное мельчает, потом многоточие), исполнитель, кнопки во всю колонку (`deco::media_group_w`) и толстая волна; всё —
      долями высоты карточки / the expanded player after neko's second drawing: the carrier at ~0.7 of the height, a full
      column on the right with a big title, the artist, full-width buttons and a thick wave, all in shares of the card height
- [x] обложка из папки обновляется: копия в кэше делается заново, если трек или картинка рядом новее неё (раньше старая
      оставалась навсегда) / a folder cover refreshes: the cached copy is remade when the track or the picture is newer
- [x] свой курсор Nya (`src/cursor.rs`): точная стрелка Material 3 Expressive, повёрнутая по диагонали, над кнопками — тоном
      акцента, «ждите» и «работает» — крутящийся цветок (у «работает» — у правой ноги стрелки, по рисунку неко), текст, перекрестье, «нельзя», «двигать», стрелки размера; в цветах палитры, пересобирается при её
      смене, по умолчанию (другая тема — «Вид → курсор») / our own Nya cursor from Material 3 shapes, in the palette's colours
- [x] свой значок настроек: шестерёнка из фигуры Sunny — значок шелла и цветной значок с ярлыком `prismshell-settings.desktop`
      (настройки находятся в лаунчере) / our own settings icon: a gear from the Sunny shape, and a colour icon with a shortcut
- [x] перемешивание и повтор в плеере — переключателями по краям группы (`deco::Toggles`): на столе, в «Музыке» / shuffle and
      repeat as toggles at the group's edges, on the desktop and in "Music"
- [ ] кнопка «что это делает» под настройками (неко): превью на своём столе — гифка визуализатора, частиц, волны гашения,
      наборов вида / a "what does it do" button under settings: a preview on your own desktop
- [x] настройки по макету неко: колонка разделов — своя зона, заголовок плашкой, крупные плитки разделов, огромный
      заголовок раздела, строки плитками, переключатель Material 3 с пружиной, выпадающий список вместо длинного ряда чипов,
      «− число +» квадратами; размеры от высоты окна, узкое окно — разделы значками / the settings after neko's mockup
- [x] общие части окон — `src/parts.rs`: зона, плашка, плитки разделов, заголовок страницы, плитки строк, переключатель,
      сросшиеся группы («− число +», «выше / ниже»), плавающая подсказка с крестиком, тихий цвет; «Музыка» — по тому же
      макету (огромный заголовок страниц, треки и папки плитками, действия таблетками) / the shared window parts in
      `src/parts.rs`; "Music" after the same mockup
- [x] «Музыка» по рисункам неко: во всё окно — три колонки (носитель, название с кнопками и перемоткой, очередь крупными
      плитками), узкое окно — носитель сверху; переход между ними по его сценарию: носитель уезжает за край с наклоном в
      перспективе, очередь гаснет, середина перетекает, носитель въезжает с другой стороны, очередь появляется по одному треку
      / "Music" after neko's drawings: three columns full-window, the carrier on top when narrow; the change between them
      after his script (the carrier leaves tilting in perspective, the queue fades, the middle flows, the carrier comes in from
      the other side, the queue appears a track at a time)
- [ ] дальше в этом стиле: лаунчер, мини-менеджеры, борд, уведомления, блокировка, меню / next in this style: the launcher,
      the mini-managers, the dashboard, notifications, the lock screen, menus
- [ ] значки шелла под минимализм (125 штук) — следом за шестерёнкой, из тех же фигур / the shell's icons, minimalist
- [x] фигуры в мини-менеджерах: заряд батареи — в фигуре Material 3 (печенька; на зарядке — мягкий взрыв; мало — тревожным
      цветом) / shapes in the mini-managers: the battery charge sits in a Material 3 shape
- [x] «Питание» по макету неко: слева — печенька с зарядом (число, «%», что происходит; без батареи — вилка «от сети»),
      справа — профили столбиком таблетками (выбранный шире, выше и светлым); ниже «Гасить экран» и «Блокировать» —
      таблетка-заголовок и связанная группа M3E из трёх кнопок (пресеты; своё значение из настроек встаёт посередине);
      «не гасить сейчас» — глаз в печеньке справа от заголовка; яркость — ползунком на ноутбуке; подробности — тихой строкой /
      "Power" after neko's mock-up: a charge cookie on the left, the profiles as a column of pills on the right, below "Dim the
      screen" and "Lock" as a heading pill plus an M3E connected group of three buttons; "keep awake now" as an eye in a cookie
- [x] символы пароля Wi-Fi (мини-менеджер, новая сеть, быстрые настройки) — случайными фигурами M3E, как на блокировке;
      общий код `src/pwshapes.rs` / Wi-Fi password characters as random M3E shapes, as on the lock screen; shared code
- [x] то же в окнах с запросом пароля (polkit и т. п.) — через `pwshapes::field` / the same in password prompts (polkit etc.)
- [x] (11.12, патч mango, на железе не проверено: диалог — по центру родителя, свой размер, без памяти и каскада) новые окна-диалоги — по центру, а не в стороне (неко: «заменить файл?» вылезает за окно выбора файла). Проверить на
      mango, когда неко будет тестировать: правило `appid:^(xdg-desktop-portal-gtk|…)$,isfloating:1,width:1100,height:680`
      растягивает на 1100×680 и маленькие подтверждения портала, а не только окно выбора; у mango плавающие окна по
      умолчанию по центру (`no_force_center` выключает), про дочерние окна в документации ничего — если дело в них, нужен
      патч mango «дочернее — по центру родителя» / new dialog windows centred, not off to the side; check on mango when neko
      tests: the portal rule stretches small confirmations to 1100×680 too; mango centres floating windows by default, child
      windows aren't documented — if they're the cause, a mango patch "a child goes to its parent's centre"
- [x] мини-менеджеры по правилу неко (точки — неактивное и неважное, печеньки — важное, главное — в фигуре акцентом), одним
      местом — строкой списка `kit::Line`: текущее (подключённая сеть, устройство вывода, подключённый Bluetooth) — печенька
      акцентом, обычное и сохранённое — тональная печенька, чужие сети, найденные устройства, неактивные выходы и выключенный
      кабель — точка; кнопки у ползунков — печенька акцентом (без звука — тихая) / the mini-managers by neko's rule, in one
      place, the `kit::Line` list row: the current item an accent cookie, normal and saved ones a tonal cookie, strangers'
      networks, found devices, inactive outputs and an unplugged cable a dot; slider buttons an accent cookie
- [x] мини-менеджеры дальше (Bluetooth, Wi-Fi, звук, VPN — docs/dev/DESIGN.md, раздел 15): главное крупно в фигуре и у звука / Wi-Fi / Bluetooth (как заряд в «Питании») — по рисункам
      неко, когда будут / the mini-managers next: the main thing big in a shape for sound / Wi-Fi / Bluetooth too (like the
      charge in "Power"), after neko's drawings when they come
- [x] цвет, первый проход (docs/dev/DESIGN.md, раздел 9): третий акцент и коробки акцентов (выводятся из палитры), зоны — рамка,
      панель, трей и мини-менеджеры темнее, виджеты светлее; плеер — первым акцентом, система — вторым, дата — третьим /
      colour, the first pass: a third accent and accent boxes, zones (the backdrop darker, the widgets lighter)
- [ ] цвет дальше: зоны и акценты в борде (плитки главной), уведомлениях, OSD и на экране блокировки (светлая тема — в самом
      конце, см. последний раздел) / colour next: zones and accents in the dashboard, notifications, OSD and lock screen (the
      light theme is at the very end, see the last section)
- [x] формы значков (неко): в меню приложений подложка фигурой Material 3 (квадрат, круг, печенька, клевер, цветок, взрыв,
      солнышко; по умолчанию без формы, «Вид → форма»), значок вписан в сплошную середину; папки — той же фигурой
      (`src/iconshape.rs`) / icon shapes: a Material 3 shape backing in the app menu (none by default, "Look → shape"), the
      icon fitted into the solid middle; folders in the same shape
- [x] форма значков и на панели задач, и в уведомлениях (одно место — `iconshape::shaped`) / the icon shape on the taskbar
      and in notifications too (one place: `iconshape::shaped`)
- [ ] формы значков дальше: котик — голова с ушками (`docs/ideas/icon-shape-cat.png`), тем же способом, многоугольником со
      скруглениями / icon shapes next: the cat (a head with ears), drawn the same way
- [x] минималистичные значки: 123 значка перерисованы плоскими простыми формами (вариант A — заливка, выбран неко 14.11),
      генератор `tools/icons`; рисунки неко не тронуты. Попутно: просветы — выбивкой контуров, а не масками, так что при
      наведении значок не меняется; патч Аманэ 49 — круглые линии на увеличении без граней; у шестерёнки start_gear
      поправлен обход дыр (при наведении проступали) / minimalist icons: 123 icons redrawn as flat simple forms (variant A,
      filled, picked by neko on 14 Nov), the generator in `tools/icons`; neko's drawings untouched. Along the way: gaps are
      knocked out of the outlines rather than masked, so an icon doesn't change on hover; Amane patch 49: curved lines without
      facets when scaled; start_gear's hole winding fixed (holes showed through on hover)
- [x] кнопка VPN на панели — повёрнутая стрелка Material 3 (неко), акцентом, когда подключено; точки страниц — своим
      скруглением, а не «равным» (при малом радиусе окон кружки становились квадратиками) / the bar's VPN button is a turned
      Material 3 arrow, in the accent while connected; the page dots keep their own rounding, not the "equal" one
- [x] точки страниц как символы пароля (неко): у каждой страницы своя фигура по убыванию углов — очень солнечное, печенька-12,
      мягкий взрыв, печенька-9, солнышко, печенька-7, печенька-6, пилюля, круг (больше страниц — обратно); фигуру видно у
      текущей (крупно, акцентом) и у страниц с окнами, остальные сжимаются в точку и обратно плавно; можно одну фигуру на
      все (`pageShape`) / page dots like password characters: each page has its own shape by falling corner count; the shape
      shows on the current page and on pages with windows, the rest shrink into dots; or one shape for all
- [x] значки панели по рисункам неко: батарея без рамки (уровень заливкой, полная — мордочка ^w^, мало — красная с
      молнией, «не гасить» — глаз со звёздочкой, от сети — «полная» с вилкой-вырезом), градусник в два тона, шестерёнка на ~84 % кнопки
      пуска / the bar's glyphs after neko's drawings: a borderless battery, a two-tone thermometer, the gear at ~84 % of the
      start button
- [ ] части интерфейса — фигурами Material 3 дальше: переключатели / interface parts as Material 3 shapes, next: toggles / interface parts as Material 3
      shapes: the VPN button as a turned arrow, the bar's page dots, toggles
- [ ] детали, второй проход: панель (точки страниц разной формы), главная борда (плитки системы с графиком), экран
      блокировки, OSD / details, the second pass: the bar, the dashboard home, the lock screen, the OSD

- [x] воздух, первый проход (docs/dev/DESIGN.md, раздел 7): шкала кеглей и «Размер текста», настройки колонкой по центру, спокойный
      борд и блокировка, нагрузка на панели «по делу», подсказки клавиш по умолчанию выключены / air, the first pass: the
      type scale and "Text size", the settings as a centred column, a calm dashboard and lock, the bar's load "when needed",
      key hints off by default
- [x] воздух, второй проход: мини-менеджеры (питание без кнопок выключения — они в ПКМ по батарее, быстрые настройки с
      настраиваемыми плитками, звук, Wi-Fi, Bluetooth) / air, the second pass: the mini-managers (power without the
      power-off buttons, now in the battery's right-click menu; quick settings with configurable tiles; sound, Wi-Fi, Bluetooth)
- [ ] воздух дальше: «Музыка», центр уведомлений, меню приложений, монитор системы, OSD, виджеты стола / air next: "Music",
      the notification centre, the launcher, the system monitor, the OSD, the desk widgets
- [ ] токены: шкала отступов, три высоты тени (кегли — уже `ui::fs`) / tokens: a spacing scale, three shadow heights (type
      sizes are `ui::fs` now)
- [x] наборы вида: «Material», «спокойный», «ретро» (`src/look.rs`; «ретро» ставит Departure Mono + Unifont, если они
      есть) / look presets: "Material", "calm", "retro" ("retro" sets Departure Mono + Unifont if they're installed)
- [x] перенос настроек: все настройки, цвета и частицы — один файл / moving the settings: every setting, the colours and the
      particles in one file
- [ ] системные звуки предметов: кассета, дисковод, ЭЛТ, гашение — тихо и отключаемо / object sounds, quiet and switchable
- [ ] тематические значки программ (из старого шелла) / themed app icons (from the old shell)
- [x] одно «сейчас играет» (`src/now.rs`): MPD или MPRIS, мост MPD → MPRIS не дублирует; блокировка видит MPD и без моста,
      кнопки управляют тем, кого показываем / one "now playing" (`src/now.rs`): MPD or MPRIS, an MPD → MPRIS bridge isn't
      doubled; the lock sees MPD without a bridge, the buttons control whoever is shown
- [x] иконпак nyacoins на основе Qogir (`nyacoins/`): файлы-носители (кассета, ЭЛТ, дискета, картридж), папки в
      цвет акцента — шелл перекрашивает их при смене палитры / the nyacoins icon pack on Qogir: carrier file icons (cassette,
      CRT, floppy, cartridge), folders in the accent colour, repainted by the shell when the palette changes
- [x] nyacoins на основе Zafiro и в минимализме: файлы — лист Zafiro с ретро-символом (кассета, кинокамера, дискета) и
      форматом, ROM — плоский картридж; файлы и папки в цветах палитры (три акцента), шелл перекрашивает их при смене обоев,
      Qogir — запасная основа / nyacoins on Zafiro and minimalist: files are a Zafiro sheet with a retro symbol (cassette, film
      camera, floppy) and the format, ROMs a flat cartridge; files and folders in the palette's colours (three accents),
      repainted by the shell on a wallpaper change, Qogir as the fallback base
- [ ] nyacoins дальше: плейлист — стопка кассет, пакеты — коробка (открытая / запакованная), значки программ без своего —
      дискета с названием и в файловом менеджере / nyacoins next: a playlist as a stack of cassettes, packages as a box (open /
      packed), programs without an icon as a named floppy in the file manager too
- [x] значки трея ищутся в выбранной теме GTK и её родителях (раньше — только Papirus/breeze/Adwaita) / tray icons are looked
      up in the chosen GTK theme and its parents (before: only Papirus/breeze/Adwaita)

## Носители — около-3D / Carriers, near-3D

Визуальный язык неко: носитель привязан к функции — музыка — плёнка (кассета), видео — ЭЛТ-телевизор, система — пластик
картриджей и дискет. Пластинка — второй носитель музыки на выбор (неко: «многие её любят, было бы тупо обделять людей»).
На одном экране — один тип носителя. Необычные значки там, где их обычно не ставят
(коробка открытая и запакованная, гаечный ключ, ✨) — узнаваемость и тяга вернуться.
neko's visual language: the carrier is tied to the function: music is tape (a cassette), video a CRT TV, the system cartridge
and floppy plastic. The record is a second music carrier to choose (neko: "many love it, it'd be dumb to leave them out").
One carrier type per screen. Unusual icons where they usually aren't (an open and a packed box,
a wrench, ✨) for recognisability and a pull to come back.

- [x] кассета по зарисовке неко: плеер, вкладка «Плеер», виджет стола, блокировка; прогресс плёнкой, крутящиеся ступицы,
      надпись по месту; переключатель «Объёмные носители» / the cassette from neko's sketch: the player, the "Player" tab,
      the desktop widget, the lock; progress as tape, turning hubs, writing that fits; the "Volumetric carriers" switch
- [x] вторая зарисовка: верхняя грань в наклоне, реализм (плёнка, ступицы, винты, шов, язычки, шкала), наклейки-стикеры
      по хэшу трека / the second sketch: the tilted top face, realism (tape, hubs, screws, seam, tabs, scale), stickers by
      the track's hash
- [x] пластинка (`src/vinyl.rs`): проигрыватель сверху — диск с точками стробоскопа и лампой, винил с дорожками и паузами
      между треками (по хэшу), неподвижные блики, наклейка-обложка крутится на 33⅓, тонарм с противовесом: игла идёт от края
      к середине вместе с треком, без трека — на подставке; огонёк, «старт·стоп», 33/45, ползунок тона со шкалой, петли
      крышки. Выбор «Вид → носители → Носитель музыки: кассета / пластинка / обложка» (`src/carrier.rs`), у пластинки —
      «только пластинка» (классика) или проигрыватель (максимализм) — проигрыватель потом убран вместе с максимализмом
      (раздел 0 в docs/dev/DESIGN.md); блики покачиваются; у виджета «плеер» — свой выбор;
      кассета стала меньше — вокруг воздух, в борде не прилипает к вкладкам и кнопке очереди, на столе ещё на ~18 % меньше / the record: a turntable from above, the needle follows the track;
      "Look → carriers → Music carrier: cassette / record / cover", the player widget has its own; the cassette got a bit
      smaller, with air around it
- [x] наклейки-картинки по зарисовкам неко: блок травы, шестерня, диск, карта памяти, НЛО, смайлик — свои цвета, рядом с
      фигурами / picture stickers from neko's sketches: a grass block, a gear, a disc, a memory card, a UFO, a smiley, in their
      own colours, next to the figures
- [ ] шероховатость: предметы с историей — наклейка любимого трека стирается и отходит по краю, кассета встаёт с крошечным
      наклоном по моменту, дискета ежедневной программы затёрта / roughness: objects with a history: a favourite track's sticker
      wears and peels at the edge, a cassette lands with a tiny tilt of the moment, a daily program's floppy gets scuffed
- [ ] наклейка без обложки — узор по треку (детерминированный хэш: цвет, наклейки), как задумывалось для дискет / a label
      with no cover: a pattern per track (a deterministic hash: colour, stickers), as planned for the floppies
- [ ] очередь — стопка кассет, смена трека — кассета выезжает / the queue as a stack of cassettes, a track change slides
      the cassette out
- [ ] ЭЛТ-телевизор для видео (MPRIS из браузера и mpv) / a CRT TV for video (MPRIS from browsers and mpv)
- [x] дискеты вместо значков программ без своего: панель задач, трей, меню приложений, уведомления; на наклейке буквы или
      название целиком (и в qs-шелле — Floppy.qml). Теперь плоские, в тонах системы: один из трёх акцентов по хэшу названия
      вместо своего пластика с фаской и тенью / floppies instead of icons for programs without one: the taskbar, tray, app
      menu, notifications; letters or the whole name on the label (in the qs shell too: Floppy.qml). Now flat, in the system's
      tones: one of the three accents by the name's hash instead of their own bevelled, shadowed plastic
- [ ] необычные значки: схема «действие → предмет» (удалить программу — запакованная коробка, данные — открытая,
      расширенное — ключ, «само» — ✨), на согласование / unusual icons: an "action → object" map (uninstall is a packed box,
      data an open one, advanced a wrench, "automatic" ✨), for approval
- [x] Аманэ: наклон в настоящей перспективе (`.tilt`, правка 33) и группы на холсте своего размера (правка 34) / Amane: a
      tilt in real perspective (`.tilt`, patch 33) and groups on a canvas their own size (patch 34)
- [ ] Аманэ: режимы смешивания, процедурные текстуры (пластик, шум) — для настоящего объёма / Amane: blend modes, procedural
      textures (plastic, noise) for real depth

## Широкий экран / Ultrawide mode

- [x] сделано (14.11): `wideMode` auto/on/off, `wideBarWidth`; панель-отросток с ушами, рамка до низа, окошки и меню приложений — у отростка; борд и так фиксированной ширины / done (14 Nov)

Для мегашироких мониторов (21:9, 32:9) — режим широкого экрана, отдельным переключателем (или сам при соотношении шире ~2:1):
- борд фиксированной ширины, по центру — не растягивается на весь экран;
- нижняя панель — плавающая: не во всю ширину, а длинный «отросток» от нижней границы рамки по центру (со скруглёнными
  «ушами», как у борда), чтобы меню приложений и лоток были рядом с рабочей областью, а не в углах за метр от глаз;
- то же для окошек из панели: выезжают от отростка, а не от краёв экрана.
For ultrawide monitors (21:9, 32:9): an ultrawide mode, its own switch (or by itself past ~2:1):
- the dashboard keeps a fixed width, centred: it doesn't stretch across the screen;
- the bottom bar floats: not full width but a long "outgrowth" from the frame's bottom edge in the middle (with rounded
  "ears", like the dashboard), so the launcher and the tray sit near the working area, not in corners a metre from your eyes;
- the same for the bar's popups: they slide out from the outgrowth, not from the screen's edges.

## Движение / Motion

Неко: базовые fade-in/fade-out почти везде — скучно и бедно. Предложение (ждёт согласия неко), одним модулем `motion.rs`:
neko: basic fade-ins and fade-outs almost everywhere are dull and poor. A proposal (waiting for neko's go-ahead), in one
`motion.rs` module:
- [x] гашение волной при блокировке, сне и простое, обратная волна после / the screen-off wave on lock, sleep and idle, the
      reverse wave after
- [x] всё растёт оттуда, откуда вызвано: меню раскрывается из точки клика (подменю — со стороны пункта), быстрые настройки —
      от плитки, окошки панели выдавливаются из рамки пружиной; закрывается быстрее, с разгоном / everything grows from where
      it was called; closing is faster and accelerating
- [x] пружины (патч Аманэ 24): открытие с лёгким перелётом, прерванная пружина продолжает со своей скоростью; ящик
      уведомлений и OSD растут пружиной, вкладки борда листаются пружиной / springs (Amane patch 24)
- [x] по очереди: пункты меню, кнопки меню питания / one after another: menu items, power menu buttons
- [x] смена трека: старая кассета уезжает с наклоном, новая въезжает — в сторону переключения / a track change slides the
      old cassette out with a tilt and the new one in, the way it was skipped
- [x] нажатие: круглые кнопки, таблетки, чипсы, кнопки плеера и виджетов приседают и пружинят обратно / a press squashes
      buttons and they spring back
- [x] тост падает каплей с верхнего края и растекается в таблетку; карточки уведомлений выезжают из-под правой рамки /
      the toast drops like a drop and spreads into a pill; notification cards slide out from under the right frame
- [x] «Вид → движение»: скорость анимаций и «Меньше движения» / animation speed and "Reduce motion"
- [ ] карточки борда по очереди, сетка приложений по очереди, ползунок подрастает под пальцем, уведомления смахиваются /
      dashboard cards and the app grid one after another, a slider thumb grows, notifications swipe away
- [ ] разблокировка — плитка сворачивается и уносится (Аманэ снимает блокировку сразу после PAM — нужен патч) / unlocking
      folds the tile and spins it away (Amane lifts the lock right after PAM: needs a patch)
- [ ] часы движения — от первого кадра на экране, а не от просьбы (как у волны): новому окну нужно время появиться, и
      начало анимации на медленной видеокарте теряется / motion clocks from the first frame on screen, like the wave

## Обои — задумки на будущее / Wallpapers: ideas for later

Неко подсмотрел у [pctrade/end4-pC](https://github.com/pctrade/end4-pC) (форк end-4 dots на Quickshell). Как там устроены
несколько обоев, README не описывает — там только снимок «Online Wallpapers» и благодарность за шейдерные переходы, так
что механику придумываем сами, когда дойдём. / neko spotted it in pctrade/end4-pC (a fork of the end-4 dots on Quickshell).
The README doesn't describe how its several wallpapers work: there's only an "Online Wallpapers" screenshot and thanks for
shader transitions, so we design the mechanics ourselves when we get there.
- [ ] несколько обоев одновременно: свои на каждом мониторе (уже можно руками) и, как задумка, свои на каждом теге mango
      со сменой при переключении; набор обоев — одна «подборка», которую можно сохранить и вернуть. Цвета шелла берутся с
      обоев того экрана, где курсор, или с главного — выбор в настройках / several wallpapers at once: one per monitor
      (already possible by hand) and, as an idea, one per mango tag, swapping when the tag changes; a set of wallpapers is
      one "collection" you can save and bring back. The shell's colours come from the wallpaper of the screen with the
      cursor, or from the main one: a choice in the settings
- [ ] переход между обоями — круг из центра: новые обои раскрываются расширяющимся кругом (мягкий край, пружина
      `motion.rs`), старые остаются под ним до конца. Центр — середина экрана; по желанию — точка клика в выборе обоев,
      как у меню. «Меньше движения» → обычное растворение / a wallpaper transition as a circle from the centre: the new
      wallpaper opens up in a growing circle (a soft edge, a `motion.rs` spring), the old one stays underneath until it's done.
      The centre is the middle of the screen, or optionally the click point in the picker, like menus. "Reduce motion" →
      a plain cross-fade

## Дашборд по-новому / The dashboard, reworked

- плитка переключателей: при добавлении — все пять (Wi-Fi, Bluetooth, VPN, «не беспокоить», «не гасить»), лишние
  отключаются, можно оставить хоть одну; ПКМ — мини-менеджер только с быстрым (переключить сеть, устройство, сервер VPN),
  без доп-функций полных менеджеров — это для игры. Мини-панельки Wi-Fi и Bluetooth уже есть (ПКМ по переключателю, в стиле менеджеров, с вводом пароля)
  / the toggles tile: all five when added (Wi-Fi, Bluetooth, VPN, DND, keep awake), extra ones can be turned off, even
  down to a single one; right click opens a mini-manager with only the quick part (switch network, device, VPN server),
  without the full managers' extras: it's for games. The Wi-Fi and Bluetooth mini-managers already exist (right-click a toggle)
- на главную можно поставить почти любой виджет стола / almost any desktop widget can go on the home tab
- вкладки добавляются и убираются; новая вкладка «Консоль» — своя, на основе kitty, без отдельных окон. Полноценного
  Firefox в борде не будет — он лишний / tabs can be added and removed; a new "Console" tab, our own, based on kitty, with no
  separate windows. There will be no full Firefox in the dashboard: it's unnecessary
- **размер борда не меняется от вкладки** — ни одна вкладка не раздувает его (в старом шелле браузер увеличивал борд
  вдвое, и это ломало ощущение целого) / **the dashboard's size never changes per tab**: no tab blows it up (in the old
  shell the browser doubled the dashboard, and that broke the feel of the whole)

~~Вид — по образцу ChillPill-Shell (плотный, заполненный, контрастный)~~ — передумано: плотность оказалась «пультом
самолёта» (docs/dev/DESIGN.md, раздел 7). Теперь главная спокойная — приветствие, переключатели, календарь, уведомления; плитки Android
остаются идеей для того, кто захочет добавить своё, но по умолчанию — воздух.
~~The look follows ChillPill-Shell (dense, filled, high-contrast)~~: changed our mind, density turned out to be "a plane's
cockpit" (docs/dev/DESIGN.md, section 7). Home is calm now: a greeting, toggles, the calendar, notifications; Android-like tiles stay
an idea for whoever wants to add their own, but the default is air.

- плеер с главной убрать (у него своя вкладка и экран блокировки) / take the player off the home page (it has its own tab
  and the lock screen)
- страницы листаются (колесо, свайп, A/D), на них помещается больше / pages scroll sideways (wheel, swipe, A/D), more fits
- всё настраивается: какие плитки, какого размера (1×1, 2×1, 2×2…), где лежат, порядок страниц — сетка, как у
  плиток Android / everything is configurable: which tiles, what size (1×1, 2×1, 2×2…), where they sit, the page order:
  a grid, like Android tiles

## Редактор стола и панели / The desktop and bar editor

Это не «редактор виджетов», а редактор всего стола и панели задач.
This isn't a "widget editor": it edits the whole desktop and the taskbar.

- Открыли редактор на странице с окнами — окна на время редактирования уезжают (и возвращаются после).
  Opening the editor on a page with windows moves the windows away while editing (and brings them back after).
- Над значками в трее — крестики (спрятать значок); значки можно таскать, порядок запоминается.
  Crosses over tray icons (hide the icon); icons can be dragged, the order is remembered.
- Любой элемент панели — кнопку меню приложений, монитор системы, менеджер страниц, часы, трей… —
  можно перетащить куда угодно на панели.
  Any bar element (the app menu button, the system monitor, the page manager, the clock, the tray…)
  can be dragged anywhere on the bar.
- Размер панели меняется прямо в редакторе; панель можно поставить на любой край экрана.
  The bar's size changes right in the editor; the bar can go on any screen edge.
- Разделённая панель: часть элементов снизу, часть сбоку, или две панели по бокам.
  A split bar: some elements at the bottom, some on a side, or two bars on both sides.
- Сложное место — менеджер страниц: в него перетаскивают окна (Ctrl+Super+ЛКМ, бросить над точкой), и mango должен
  знать, где точки. Сейчас шелл пишет их координаты в `$XDG_RUNTIME_DIR/nyash-pagedots`. Если менеджер можно
  ставить на любой край / разрезать на две панели, координаты должны считаться от реального места каждой точки
  (а не от «панель снизу»), и файл должен поддерживать несколько групп точек на одном экране.
  The tricky part is the page manager: windows get dropped onto it (Ctrl+Super+left-drag, drop over a dot), and mango has to
  know where the dots are. Right now the shell writes their coordinates to `$XDG_RUNTIME_DIR/nyash-pagedots`. If the manager can
  go on any edge or be split across two bars, the coordinates must come from each dot's real position
  (not from "the bar is at the bottom"), and the file must support several groups of dots on one screen.
- Менеджеры (быстрые настройки, Wi-Fi, Bluetooth, звук, питание, уведомления, монитор системы) тоже правятся в
  редакторе: Ctrl+Super+F → ПКМ по менеджеру → «изменить». На каждом элементе крестик (убрать), элементы
  перетаскиваются, справа сверху плюсик — добавить необязательные плюшки (их набор для каждого менеджера будет расти,
  чтобы пустое место было чем заполнить). Форму менеджера можно менять: шире, уже, выше, ниже — центр остаётся над
  его значком на панели. Каждый сам решает, что оставить. Архитектурно: менеджер = список блоков (вид, порядок,
  настройки) в settings.json, а не жёсткий код — как ячейки панели.
  The managers (quick settings, Wi-Fi, Bluetooth, sound, power, notifications, the system monitor) are edited in the
  editor too: Ctrl+Super+F → right-click a manager → "edit". Every element gets a cross (remove), elements can be
  dragged, a plus at the top right adds optional extras (each manager's set will grow, so empty space has something to
  fill it). The manager's shape can change: wider, narrower, taller, shorter, with its centre staying above its bar
  icon. Everyone decides what to keep. Architecturally: a manager is a list of blocks (kind, order, settings) in
  settings.json, not hard-coded, just like the bar's slots.
- Архитектурно: панель = список «ячеек» (край, порядок, элемент), а не жёсткий код. Тогда редактор просто меняет
  этот список, а разделённая панель — это две группы ячеек на разных краях.
  Architecturally: the bar is a list of "slots" (edge, order, element), not hard-coded layout. Then the editor just edits
  that list, and a split bar is two groups of slots on different edges.

## Выравнивание громкости треков / Track loudness levelling

Сейчас (старый шелл): rsgain считает ReplayGain и **дописывает метки в сами файлы**, только когда настройка включена.
Это плохо: если что-то пойдёт не так при записи, человек остаётся без трека.
Now (the old shell): rsgain computes ReplayGain and **writes tags into the files themselves**, only while the setting is on.
That's bad: if something goes wrong while writing, the person is left without the track.

Как надо / How it should be:

- работает только когда выравнивание включено / runs only while levelling is on;
- файлы музыки никогда не трогаем: громкость считается анализом (`ffmpeg -af ebur128` или `rsgain` в режиме
  «только вывести»), результат — в отдельной папке шелла, `~/.local/share/prismshell/loudness/` (ключ — путь + размер + дата
  изменения, чтобы заменённый файл пересчитался);
  music files are never touched: loudness comes from analysis (`ffmpeg -af ebur128` or `rsgain` in "print only" mode),
  the result goes into a separate shell folder, `~/.local/share/prismshell/loudness/` (keyed by path + size + mtime, so a
  replaced file is recomputed);
- применяем при воспроизведении: на смену трека шелл ставит громкость **потока MPD** в PipeWire (не общую громкость!)
  по сохранённому значению. Общий ползунок громкости остаётся как был;
  applied at playback: on a track change the shell sets the **MPD stream's** volume in PipeWire (not the master volume!)
  from the stored value. The master volume slider stays as it was;
- выключили — поток MPD обратно на 100 %, файлы как были (их и не трогали).
  Turned off: the MPD stream goes back to 100 %, the files are as they were (they were never touched).

## Отложено со старого шелла / Deferred from the old shell

- настройки последнего виджета — по умолчанию для следующего; запоминать под-настройки стекла (например, текстура «призма»)
  the last widget's settings become the defaults for the next one; remember glass sub-options (e.g. the "prism" texture)
- интерфейс виджетов выглядит размытым («ореол» текста) / the widget UI looks blurry (the text "halo")
- окно выбора файла иногда не появляется / the file picker sometimes doesn't appear
- шершавое стекло — бесшовная плитка в родном масштабе, без сжатия / rough glass: a seamless tile at native scale, no compression
- виджет «модель» (3D) / a "model" widget (3D)

## Живучесть: сторож, журнал падений, сочетания / Staying alive: the guard, the crash log, shortcuts

Сделано (см. `src/guard.rs`, патч Аманэ 38) / done (see `src/guard.rs`, Amane patch 38):
- сочетания зовут шелл полным путём (`~/.local/bin/prismshell ipc …`): mango запускает их без `~/.local/bin` в PATH, и голое
  `prismshell` не находилось — работали только сочетания на программы из `/usr/bin`. Строки конфига переписываются при запуске;
  shortcuts call the shell by its full path: mango runs them without `~/.local/bin` in PATH, so a bare `prismshell` wasn't found
  and only shortcuts to `/usr/bin` programs worked. The config lines are rewritten at start;
- `prismshell` — сторож: шелл живёт его ребёнком; упал — поднимается снова (тост об этом), завис на 20 с — снимаются потоки
  (gdb, если есть) и перезапуск; 5 падений за 2 минуты — стоп. `prismshell ipc …` без шелла сам его запускает;
  `prismshell` is the guard: the shell lives as its child; a crash brings it back (with a toast), a 20 s hang dumps the threads
  (gdb if present) and restarts; 5 crashes in 2 minutes stop it. `prismshell ipc …` with no shell starts it;
- журнал падений `~/.local/state/prismshell/crash.log`: паники с цепочкой вызовов, зависания, причины перезапусков;
  the crash log `~/.local/state/prismshell/crash.log`: panics with the call chain, hangs, restart reasons;
- упал под блокировкой — поднятый шелл блокирует заново (метка в `$XDG_RUNTIME_DIR`); зомби от `sys::spawn` больше не копятся.
  a crash while locked: the revived shell locks again (a marker in `$XDG_RUNTIME_DIR`); `sys::spawn` no longer leaves zombies.

Не проверено на mango / not verified on mango: сами сочетания (в песочнице sway), причина падений у неко — её покажет журнал.
the shortcuts themselves (the sandbox runs sway), and the cause of neko's crashes: the log will show it.

## Очередь после этого захода / The queue after this round

Порядок (неко, 12.11): мини-менеджеры → окна пароля → виджеты → тема kitty → хвосты блокнота → точки страниц → «абсолютное
ничего» / the order (neko, 12 Nov): mini-managers → password prompts → widgets → the kitty theme → notepad leftovers → page dots →
"absolutely nothing".

- мини-менеджеры: сейчас только каркас (шире — 460, постоянная высота — 400, список прокручивается); вид строк и кнопок
  «с характером» — следующим заходом; the mini-managers: only the frame so far (wider, 460; a constant 400 height; the list
  scrolls); the rows' and buttons' look "with character" comes next;
- 3D-виджет (неко, 13.11): каркасная фигура на столе — по умолчанию тетраэдр, куб и сферический многогранник (только рёбра);
  тянешь мышью — крутится, отпустил — крутится сам со своей скоростью по X и Y (задаются в настройках виджета, 0 — стоит);
  a 3D widget (neko, 13 Nov): a wireframe shape on the desktop, by default a tetrahedron, a cube and a spherical polyhedron (edges
  only); drag it to turn it, let go and it keeps turning on its own at its X and Y speeds (set in the widget's options, 0 stops it);
- [x] виджеты: приложение (docs/dev/DESIGN.md, раздел 19), мини-погода (раздел 18), блокнот (разделы 12–14);
  widgets: an app (docs/dev/DESIGN.md, section 19), mini weather (section 18), the notepad (sections 12–14);
- [x] окна запроса пароля с фигурами M3E (polkit — по языку менеджеров, docs/dev/DESIGN.md, раздел 17); центрирование от композитора не
  зависит: окно — полноэкранный слой с карточкой посередине / password prompts with M3E shapes (polkit in the managers'
  language, docs/dev/DESIGN.md, section 17); the centring doesn't depend on the compositor: the window is a full-screen layer with the card
  in the middle.

## После 12.11 (вечер) / After 12 Nov (evening)

- тема kitty под стиль шелла (неко, 12.11: имелась в виду она, а не мини-консоль — та «именно такая, какой и должна быть») /
  a kitty theme in the shell's style (neko, 12 Nov: that's what was meant, not the mini console, which is "exactly as it should be");
- ~~блокнот: правка одной строкой за раз~~ — сделано: многострочный редактор (docs/dev/DESIGN.md, раздел 13);
  ~~the notepad edits one line at a time~~: done, a multi-line editor (docs/dev/DESIGN.md, section 13);
- проверка кода: clippy с линтами на панику (unwrap/expect/срезы/индексы) — unwrap и expect в коде шелла нет; срезы строк из
  /proc переведены на get; потеря видеокарты (Аманэ выходила с кодом 1 — «пустой фон и курсор») теперь поднимается сторожем.
  Прогон в песочнице: 30 минут музыки + гашение + блокировка — без падений, то есть причину падений у неко покажет только его
  crash.log; the code check: clippy with panic lints (unwrap/expect/slices/indexing): the shell's code has no unwrap or expect;
  string slices from /proc moved to get; a lost GPU (Amane exited with code 1: "an empty background and a cursor") is now
  brought back by the guard. A sandbox run of 30 minutes of music + dimming + locking had no crashes, so only neko's crash.log
  will show the cause of his.

## 12.11, третий заход / 12 Nov, third round

Сделано / done: первая фигура страниц — мягкий взрыв (10 лучей); колокольчик без уведомлений — тон выключенных VPN и
Bluetooth, непрочитанные — кружок на колокольчике (число убрано); стрелки вверх-вниз ходят по строкам блокнота; верхний край
не открывает борд поверх полноэкранного окна (только Super+S).
the pages' first shape is the soft burst (10 rays); the bell with no notifications takes the tone of VPN and Bluetooth when off,
unread ones put a dot on the bell (the number is gone); the up and down arrows walk the notepad's lines; the top edge doesn't open
the board over a fullscreen window (only Super+S).

Потом / later (рисунок неко «разные точки») — виды точек страниц на выбор: скруглённые квадраты (пустые страницы — маленькие),
квадраты с залитым сердечком на страницах с окнами, простые кружки (текущая — кольцо с точкой).
(neko's "different dots" drawing) page-dot kinds to choose from: rounded squares (empty pages small), squares with a filled
heart on pages with windows, plain circles (the current one a ring with a dot).

## Блокнот, дальше / the notepad, next

- выключатели сочетаний блокнота в настройках (неко: «все сочетания можно будет в настройках выключить, если надо будет»);
  switches for the notepad's shortcuts in the settings (neko: "all shortcuts can be turned off in the settings later if needed");
- двойной щелчок — слово, тройной — строка; Shift+щелчок — продлить выделение; double click a word, triple a line; Shift+click
  extends the selection;

## Загрузка / loading

- [x] сделано (docs/dev/DESIGN.md §26, `loading.rs`); набор фигур сверен с androidx. Было: индикатор «загружается» — по M3 Expressive LoadingIndicator (неко: «готовый вариант»,
  https://joebirch.co/android/material-3-expressive-for-compose-loading-indicator/): фигура M3 перетекает в следующую по кругу,
  есть вариант на подложке (ContainedLoadingIndicator) — для поиска сетей и устройств, загрузки обложек и т. п. Набор фигур по
  умолчанию в статье не назван — сверить с исходниками androidx перед работой; перетекание у нас уже есть (галочки, заряд)
  / a "loading" indicator after M3 Expressive's LoadingIndicator (neko: "a ready-made option"): an M3 shape morphs into the next
  one in a loop, with a contained variant: for scanning networks and devices, loading covers and so on. The article doesn't
  name the default shape set, so check androidx's sources before starting; we already have morphing (checkboxes, the charge).

## Темы / themes

- тема «абсолютное ничего» — тот же монохром, но часть элементов красная (вдохновлено Nothing: красная точка записи, красный
  акцент на важном); что именно красить — решить с неко по рисунку / the "absolutely nothing" theme: the same monochrome with some
  elements red (inspired by Nothing: the red recording dot, red accent on what matters); which parts go red is to be settled with
  neko from a drawing.

## Полноценные менеджеры — свои окна, не вытянутые мини / full managers: their own windows, not stretched minis

- [x] VPN — окно с разделами, как NekoBox по функциям (docs/dev/DESIGN.md §23) / VPN: a window with sections, NekoBox-like in function
- [x] Wi-Fi и Bluetooth — по образцу KDE (docs/dev/DESIGN.md §24) / Wi-Fi and Bluetooth after KDE (docs/dev/DESIGN.md §24)
- [~] было: Wi-Fi — по образцу сетевых настроек KDE: список подключений слева, редактор подключения вкладками (Wi-Fi, защита, IPv4,
      IPv6) справа / Wi-Fi after KDE's network settings: connections on the left, the connection editor in tabs (Wi-Fi,
      security, IPv4, IPv6) on the right
- [ ] звук, питание, уведомления — разобрать, что у каждого «функционал», а не быстрые действия / sound,
      power, notifications: work out what each one's "functionality" is, as opposed to quick actions

## Порядок дальше (неко, 13.11) / the order from here (neko, 13 Nov)

«берём в приоритет крупные патчи, чтобы потом по мелочёвке быстро пробежаться» / "big patches first, then run through the small
stuff quickly".
- [x] «Музыка → Звук»: вывод, громкость, баланс, ReplayGain, плавный переход, таймер сна, формат потока; карточка справа от
      плеера; эквалайзер на PipeWire (docs/dev/DESIGN.md §25) / "Music → Sound": output, volume, balance, ReplayGain, crossfade, a sleep
      timer, the stream format; a card next to the player; a PipeWire equaliser (docs/dev/DESIGN.md §25)
- [x] середина плеера: текст трека (кэш, .lrc, теги, LRCLIB со сверкой без регистра и без скобок), толстая перемотка, полоса
      таблеток с меню; индикатор загрузки M3E (docs/dev/DESIGN.md §26) / the player's middle: lyrics (cache, .lrc, tags, LRCLIB matching
      without case and brackets), a thick seek bar, a pill strip with menus; the M3E loading indicator (docs/dev/DESIGN.md §26)
- [x] текст: Genius запасным (ключ неко по умолчанию, свой — в настройках); Musixmatch без платного ключа — нет / lyrics:
      Genius as the fallback (neko's key by default, your own in the settings); no Musixmatch without a paid key

## Заход 14.11 / the 14 Nov round

- [x] волна плеера плавно гаснет и загорается; VPN-мини без лагов (40 строк + виртуальная таблица в окне); колёсико держится за
      место, где начался жест (Аманэ 43) / the player wave fades out and in; the VPN mini without lag (40 rows + a virtual table in
      the window); the wheel keeps to the spot the gesture began (Amane 43)
- [x] таблетки «Музыки»: панель растёт из копии кнопки, мягкая пружина, сама сворачивается через 2.5 с без указателя, текст по
      центру, громкость не прячется / the "Music" pills: the panel grows out of a copy of the button, a soft spring, folds itself
      after 2.5 s without the pointer, centred text, the volume never hides
- [x] «Музыка» на ½ экрана: та же середина без колонки очереди; колонка уезжает и возвращается анимацией / "Music" at ½ screen:
      the same middle without the queue column; the column slides out and back
- [x] питание: профили — в самый низ; панель: 60 px, без скорости сети, Wi-Fi меньше / power: profiles at the very bottom; the
      bar: 60 px, no network speed, a smaller Wi-Fi
- [x] поля ввода — шрифтом интерфейса (Аманэ 44); выпадающие списки растут из поля, не прыгая; фон темнее / inputs in the UI font
      (Amane 44); dropdowns grow out of the field without jumping; a darker fill
- [x] Super+I — настройки плавающим окном по центру (правило mango, выключается) / Super+I: the settings as a floating window,
      centred (a mango rule, switchable)
- [x] отзывчивые кнопки: подрастают под указателем, приседают от нажатия — у всех сразу (Аманэ 45) / responsive buttons: grow under
      the pointer, squat when pressed, all at once (Amane 45)
- [x] размер интерфейса (настройки, менеджеры, мини-менеджеры) и мини-менеджеры вслед за высотой панели / the interface size (the
      settings, managers, mini-managers) and mini-managers following the bar height
- [x] уведомления: «не беспокоить» — плавающая кнопка; заглушённые — свёрнутой строкой с «разрешить» / notifications: "do not
      disturb" is the floating button; muted apps fold into one row with "allow"
- [x] быстрые настройки в духе KDE по фото неко: заголовок с карандашом/настройками/питанием, ползунки M3E, крупные Wi-Fi и
      Bluetooth, круглые переключатели, средние плитки (питание, VPN, звук), скриншот и запись / quick settings in the KDE spirit
      after neko's photo: a heading with pencil/settings/power, M3E sliders, big Wi-Fi and Bluetooth, round toggles, medium tiles
      (power, VPN, sound), a screenshot and a recording
- [x] меню питания: пробел нажимает, по умолчанию — левая кнопка / the power menu: Space presses, the left button by default
- [x] один масштаб для окон любого размера (от экрана, не от окна) / one scale for windows of any size (from the screen, not the
      window)
- [x] выход из блокировки: растворение и снятие размытия (Аманэ 46); сон: экран гаснет, блокировка — при пробуждении; точки
      пароля крупнее / leaving the lock: dissolve and unblur (Amane 46); sleep: the screen goes dark, the lock shows on waking;
      bigger password dots
- [x] выход из блокировки — на живой стол: группа растворяется на блокировке, поверх стола встаёт накладка с тем же размытым
      снимком, блокировка снимается под ней (Аманэ 46, `set_hold`), накладка тает в стол как он есть сейчас / leaving the lock
      onto the live desktop: the group dissolves on the lock, a cover with the same blurred snapshot goes over the desktop, the
      lock is lifted under it (Amane 46, `set_hold`) and the cover melts into the desktop as it is now
- [x] 3D-виджет: тетраэдр, куб, шар из треугольников; тянешь — крутится, бросок по инерции, своя скорость по X и Y / the 3D
      widget: a tetrahedron, a cube, a sphere of triangles; drag to turn, a fling with momentum, its own X and Y speed
- [x] блокировка без снимков стола: размытые обои (или чёрный), окна плашками сжимаются в точки и вырастают из них при выходе
      / the lock without desktop snapshots: the blurred wallpaper (or black), windows as plates shrink into dots and grow back out
      on leaving
- [x] 3D-виджет открывает цветные модели: .obj (+.mtl), .gltf/.glb, .bbmodel (текстура по текселям) / the 3D widget opens colour
      models: .obj (+.mtl), .gltf/.glb, .bbmodel (the texture texel by texel)
- [x] тема kitty из палитры шелла (prismshell.conf + include, перекраска по SIGUSR1) / a kitty theme from the shell's palette
      (prismshell.conf + include, recolouring on SIGUSR1)
- [ ] погода на борде подлагивает — не нашла причину в кадре, нужен замер на живой машине / the board's weather lags a bit: no
      cause found in the frame, needs a measurement on the real machine

## В самом конце / at the very end

- [x] светлая тема (неко: «это не что-то, чем я пользуюсь, да и 90% людей используют тёмную тему… это QoL, и мы это добавим,
      но в самом конце»); в ней «виджет светлее» — белый на сероватой рамке / the light theme (neko: "it's not something I use,
      and 90% of people use the dark theme… it's QoL and we'll add it, but at the very end"); in it "the widget is lighter"
      means white on a greyish frame


## Сверка с настройками KDE (15.11) / compared with KDE's settings

Чего у нас нет, по важности (неко решит порядок) / what we lack, by importance (neko picks the order):
- [x] (15.11) **Экраны**: разрешение, частота, масштаб, поворот, расположение мониторов, основной — правила monitorrule у mango;
      сейчас только яркость / **Displays**: resolution, refresh, scale, rotation, arrangement, primary (mango monitorrule)
- [x] (15.11) **Ночной свет**: тёплый экран по расписанию или по закату (wlsunset/gammastep или свой gamma через wlr-gamma-control)
      / **Night light** on a schedule or by sunset
- [x] (15.11) **Приложения по умолчанию**: браузер, почта, файлы, терминал, картинки, видео, музыка (xdg-mime) и ассоциации файлов
      / **Default apps** and file associations (xdg-mime)
- [x] (15.11) **Автозапуск**: список ~/.config/autostart и exec-once mango — включить/выключить/добавить / **Autostart**
- [x] (15.11) **Правила окон** списком: то, что сейчас запоминается из меню окна (плавающее, страница, прозрачность), — посмотреть и
      поправить / **Window rules** as a list (what the window menu remembers now)
- [x] (15.11) **Тема приложений**: GTK/Qt и тема значков в цвет палитры (gtk.css, qt6ct, kdeglobals), шрифт приложений
      / **App theming**: GTK/Qt and the icon theme following the palette, the apps' font
- [x] (15.11) **Региональное**: формат даты, чисел, первый день недели, единицы (°C/°F, км) — часть уже есть (часы, погода)
      / **Regional**: date/number formats, first weekday, units
- [x] (15.11) **Съёмные носители**: что делать при подключении флешки/телефона, автомонтирование (udisks) / **Removable storage**
- [x] (15.11) **Звуки системы**: вход, уведомление, ошибка, громкость — тема звуков и выключатель / **System sounds**
- [ ] **Углы и края экрана**: действие в углу (обзор, борд, заблокировать) / **Screen corners and edges**
- [ ] **Специальные возможности**: крупный курсор, высокий контраст, залипание клавиш, экранная лупа — частично (без анимаций)
      / **Accessibility**: large cursor, high contrast, sticky keys, magnifier
- [ ] **Принтеры** (CUPS: список, по умолчанию, очередь) / **Printers**
- [ ] **Обновления системы**: проверка pacman/AUR и значок на панели / **System updates**
- [x] **Экран входа**: свой greeter (выше) с теми же обоями/аватаром / **Login screen**: our own greeter (above)
- [ ] KDE Connect / телефон, учётные записи в сети, брандмауэр — по желанию / optional
Уже есть и в KDE тоже: вид, шрифты, обои, курсор, панель, окна, ввод, раскладки, клавиши, звук, Bluetooth, сеть, питание,
блокировка, уведомления, часовой пояс/NTP, сеанс, а теперь и пользователь (аватар, форма, пароль).

## Заход 19.11: «какого хуя всё так лагает» / the 19 Nov round: "why the hell is everything so laggy"

- [x] замер `prismshell ipc perf [минуты]`: процессы и потоки, видеокарта (Intel rc6), ватты, температура, память, кадры окон и
      кто их будит — отчёт в `~/prismshell-perf-*.txt` / the profiler: processes and threads, GPU (Intel rc6), watts, temperature,
      memory, window frames and who wakes them, a report in `~/prismshell-perf-*.txt`
- [x] частицы — своё окно с «тикалкой» на 24 кадра (partFps), на паузе прячутся; окно обоев больше не перерисовывается 60 раз
      в секунду / particles are their own window on a 24 fps ticker (partFps), hidden while paused; the wallpaper window no longer
      repaints 60 times a second
- [x] визуализатор без слоя прозрачности, спрятанная полоса не подписана на уровни / the visualiser without an opacity layer, the
      hidden strip isn't subscribed to the levels
- [x] предел кадров от батареи и от сети (Аманэ 54) / a frame cap on battery and on mains (Amane 54)
- [x] сторож следит за памятью шелла: след роста в журнале падений, перезапуск выше предела / the guard watches the shell's
      memory: a growth trail in the crash log, a restart above the limit
- [x] пустое место стола: ПКМ — меню, перетаскивание — рамка выделения; виджеты заднего плана снова нажимаются / the empty
      desktop: right-click for the menu, drag for a selection frame; background widgets take clicks again
- [x] своя рамка выбора области для скриншота и записи (без slurp) / our own area picker for shots and recordings (no slurp)
- [x] уведомление о батарее заменяет прежнее (Аманэ 55); заменённое показывается снова / the battery notification replaces the
      previous one (Amane 55); a replaced one shows again
- [x] mpd «играет», а время стоит — пинок (mpdUnstall) / mpd "plays" but its time stands: a kick (mpdUnstall)
- [x] плавающие окна без размера не на всё свободное место (патч mango) / floating windows without a size don't fill all the free
      space (mango patch)
- [x] запись экрана — в буфер файлом (recClip); последний раздел настроек помнится; фигуры страниц цвета точек; сочетания с
      `prismshell ipc` названы по-человечески; Exec из .desktop с кавычками / the recording onto the clipboard as a file (recClip);
      the last settings section is remembered; page shapes in the dots' colour; `prismshell ipc` bindings named properly; .desktop
      Exec with quotes
- [ ] окно копирования файлов с прогрессом; плейлисты, поиск треков и эквалайзер в борде; перетаскивание вместо стрелок в
      настройках; переход окна «маленькое → полное» как в veshell; блеск при открытии приложений; анимация входа в сеанс /
      a file copy window with progress; playlists, track search and the equaliser in the board; drag-and-drop instead of arrows
      in settings; a veshell-like small → full window transition; the app-open shine; the session login animation

### 19.11, вечер / the evening
- [x] замер — отдельный процесс, переживает смерть шелла и записывает её (перезапуски, память перед ними, журнал падений) /
      the profiler is its own process, outlives the shell's death and records it (restarts, the memory before them, the crash log)
- [x] предел окон на странице (pageLimit, 6): лишнее новое окно уезжает на следующую свободную страницу / a window limit per
      page (pageLimit, 6): an extra new window moves to the next page with room
- [x] плавающие окна помнят размер и (по желанию) место по приложению — в самом mango, без прыжка после открытия /
      floating windows remember their size and (optionally) place per app, in mango itself, with no jump after opening
- [x] окно настроек не гасит виджеты и не останавливает частицы; Esc его не закрывает / the settings window doesn't fade the
      widgets or stop the particles; Esc doesn't close it
- [x] рамка выделения на столе — со свечением, проявляется и гаснет / the desktop selection frame glows, fades in and out
- [x] виджеты заднего плана — своё окно размером с их рамку (кассета больше не перерисовывает весь экран); запас текстур
      ограничен (Аманэ 57) / background widgets are their own window the size of their box (the cassette no longer repaints the
      whole screen); the texture spares are bounded (Amane 57)
- [x] предел окон: вместо 20 секунд — окна, которых ждёт восстановление сеанса, не трогаются / the window limit: instead of 20
      seconds, windows the session restore is waiting for are left alone
- [x] трей: имя наблюдателя забирается снова, вызовы не дольше 2 с, молчащий значок не пропадает, «не нашли» не запоминается,
      значки прямо в папке программы / the tray: the watcher name is taken again, calls no longer than 2 s, a silent icon doesn't
      vanish, "not found" isn't remembered, icons right in the program's folder
- [x] выход из сеанса по шагам с журналом leave.log / logging out step by step with the leave.log journal

### 19.11, ночь / the night
- [x] вид плеера «полоски»: тонкая линия прогресса и квадратики под музыку (playerBars, cava) — в плеере, борде и виджете /
      the "bars" player look: a thin progress line and squares to the music (playerBars, cava), in the player, board and widget
- [x] порядок в настройках — перетаскиванием строк вместо стрелок / order in settings by dragging rows instead of arrows
- [x] блеск при запуске и с клавиатуры (Enter) / the launch sparkle from the keyboard too (Enter)
- [x] анимация входа в сеанс: темнота и свет волной, один раз за сеанс (loginAnim) / the session login animation: dark, then
      light as a wave, once per session (loginAnim)
- [ ] окно копирования файлов с прогрессом; переход окна «маленькое → полное» как в veshell; вылеты с потерей видеокарты /
      a file copy window with progress; a veshell-like small → full window transition; lost-GPU crashes
- [x] mango: после перестройки окон фокус курсора проверяется заново, когда окна доехали до своих мест (раньше mango считал,
      что курсор над окном, которое там было до анимации) / mango: after windows rearrange, the pointer focus is checked again
      once they reach their places (mango used to think the cursor was over the window that was there before the animation)
- [x] амолед-тема: тёмная, но рамка и подложка чисто чёрные, плашки почти чёрные с оттенком палитры; GTK/Qt/kitty/fish — следом /
      the amoled theme: dark, with a pure black frame and backdrop, nearly black cards tinted by the palette; GTK/Qt/kitty/fish follow
- [x] подложка значков — в акценте; «Значки в цвет акцента» (iconTint) — рисунок в тонах акцента на тёмной подложке; фигура
      «кошка»; подпись на дискете подбирает кегль под наклейку, иначе буквы / the icon backing in the accent; "Icons in the accent
      colour" (iconTint): the drawing in accent tones on a dark backing; the "cat" shape; the floppy writing fits its size to the
      label, otherwise letters

## Переезд на имя PrismShell / the move to the PrismShell name

Сделано: шрифты (Prism Round, Prism Round Clock, Prismspace Type, Nunito/Onest/Rubik Prism; сохранённые старые имена читаются как новые),
видимое имя («О шелле», ярлык настроек, имя в уведомлениях), лого в `assets/logo/`.
Done: the fonts (Prism Round, Prism Round Clock, Prismspace Type, Nunito/Onest/Rubik Prism; saved old names read as the new ones), the
visible name (the About page, the settings shortcut, the name in notifications), the logo in `assets/logo/`.

Сделано (11.12): полный переезд — программа `prismshell` со ссылкой `nyashell`, папки с переносом и ссылками на старых местах
(`src/rename.rs`), конфиг mango (бинды, автозапуск, слои, app_id, пометки правил — `mangocfg::rename_old_names`), kitty, fish,
qt6ct, тема курсора `Prism` (выбранная «Nya» читается как она), служба PAM `prismshell-lock`, `PRISM_*` (старые `NYASH_*`
читаются), установщик `prism.sh` (`nyars.sh` — прокладка).
Done (11 Dec): the full move. The `prismshell` program with a `nyashell` link, folders moved with links left at the old places
(`src/rename.rs`), the mango config (binds, autostart, layers, app_ids, rule notes: `mangocfg::rename_old_names`), kitty, fish,
qt6ct, the `Prism` cursor theme (a chosen "Nya" reads as it), the `prismshell-lock` PAM service, `PRISM_*` (the old `NYASH_*` are
read), the `prism.sh` installer (`nyars.sh` is a shim).

Осталось со старым именем, нарочно / left with the old name on purpose:
- со старым mango (патч на 0.17) — опции `nya_*` и файлы `nyash-page*`; с новым (0.19.14) — `prism_*`, `prism-page*`, шелл
  выбирает сам / with the old mango (the 0.17 patch) the `nya_*` options and `nyash-page*` files; with the new one (0.19.14)
  `prism_*` and `prism-page*`, the shell picks by itself;
- действия Nemo (`nyash-*.nemo_action`, `nyash-memory.py`), `50-nyash-lid.conf` в logind, правило `nyash-browser` — из дотфайлов nyash;
  the Nemo actions, logind's `50-nyash-lid.conf`, the `nyash-browser` rule: from the nyash dotfiles;
- ссылки на старых местах (`~/.config/nyashell` → `prismshell` и т. д.) можно удалить, когда ничего внешнего на них не смотрит.
  the links at the old places can be removed once nothing outside looks at them.

## Заход 10–11.12 (Сайя) / the 10–11 Dec round

- [x] падения по crash.log: таймаут внешних программ (45 с, с внуками) и «один опрос за раз» — утечка дескрипторов от зависшего
      `bluetoothctl`; выход по ошибке протокола вместо бесконечного спама в лог (код 71, сторож поднимает); журнал через сторожа —
      повторы схлопываются, не больше 4 МБ; поверхность, которую не вышло настроить, пропускает кадр вместо паники; предел
      открытых файлов поднят, сторож пишет в crash.log, чем заняты дескрипторы (от 600) / crashes from crash.log: a timeout for
      outside programs and one poll at a time (the fd leak from a stuck `bluetoothctl`); leaving on a protocol error instead of
      endless log spam (code 71, the guard restarts); the log through the guard, repeats folded, capped at 4 MB; an unconfigurable
      surface skips its frame instead of panicking; a raised open-file limit, and the guard logs what the fds are (from 600)
- [x] полный переезд на имя PrismShell (см. выше) / the full move to the PrismShell name (see above)
- [x] настройки в духе Project-InfinityX-Desktop: главная с приветствием, поиском и аватаром; разделы — цветные круги с подписью
      в карточках-группах; от 900 px два столбца, уже — одна панель с «назад»; поиск «Страница › Группа», Enter открывает первое;
      Esc / Alt+← — назад, Ctrl+PgUp/PgDn — соседний раздел; заголовок страницы спокойнее / the settings after
      Project-InfinityX-Desktop: the home with a greeting, search and avatar; sections as coloured circles with captions in grouped
      cards; two columns from 900 px, one pane with "back" below; search "Page › Group", Enter opens the first; Esc / Alt+← back,
      Ctrl+PgUp/PgDn the next section; a calmer page heading
- [x] mango через его сокет напрямую (`mangoipc.rs`) вместо запуска `mmsg` на каждый вызов; Bluetooth по сигналам BlueZ
      (`btbus.rs`): найденные устройства появляются сразу, без опроса `bluetoothctl` / mango through its socket directly instead
      of spawning `mmsg` per call; Bluetooth from BlueZ signals: found devices show up at once, no `bluetoothctl` polling
- [x] патч mango перенесён на 0.19.14 (`patch/prismpatch.diff`, старый `nyapatch.diff` — для истории). Конфиг 0.19 переименовал
      77 ключей: шелл переводит конфиг сам (`mangodialect.rs`) на язык *запущенного* mango и просит его перечитать; копия —
      `*.before-0.19`. Лаг и падения при перетаскивании файла между окнами: в 0.19 фокус больше не скачет за курсором во время
      перетаскивания. В патче новое: `prism_radius_focused=N` — своё скругление у активного окна (плавно, вместе с анимацией
      фокуса; −1 — как у всех); рассылки состояния подписчикам склеиваются в одну за проход цикла событий; скриншот области
      (super+shift+ЛКМ) идёт через `prismshell ipc shot geom` / the mango patch ported to 0.19.14. 0.19 renamed 77 keys: the shell
      converts the config itself into the *running* mango's language and asks it to re-read; a copy: `*.before-0.19`. The lag and
      crashes when dragging a file between windows: in 0.19 focus no longer follows the cursor during a drag. New in the patch:
      `prism_radius_focused=N`, the focused window's own corner radius (smooth, with the focus animation; −1 = like the rest);
      status broadcasts are merged into one per event-loop pass; the area screenshot goes through `prismshell ipc shot geom`
- [ ] mango 0.19.14 с патчем собран и проверен разбор конфига (`mango -p`), но не запускался вживую — в песочнице нет GPU /
      mango 0.19.14 with the patch is built and its config parsing checked, but not run live (no GPU in the sandbox)
- [x] подстраницы как на Android: большой раздел (от 3 групп и 12 строк) — оглавление: строки вне групп и группы из одной строки
      сверху, остальные группы — ссылками с первыми пунктами в подписи; подстраница с «назад», Esc / Alt+← — в оглавление на то же
      место. Enter в поиске открывает сразу подстраницу с найденным, строка вспыхивает акцентом и прокручивается в поле зрения
      (`Rows::index` / `only` в settings.rs — сами разделы не переписаны) / sub-pages as on Android: a big section (3+ groups, 12+
      rows) is an index: rows outside groups and one-row groups on top, other groups as links with their first items; a sub-page
      with "back", Esc / Alt+← to the index at the same place. Enter in the search opens the sub-page with the hit, the row flashes
      and scrolls into view
- [x] «Своё скругление у активного окна» в «Вид › Форма» (с mango 0.19 + патч) / "The focused window's own rounding"
- [x] найдено замером: после разблокировки с проявлением «волной» накладка `prismshell-unlock` крутила холостые кадры с частотой
      экрана до перезапуска шелла — исправлено / found by measuring: after an unlock with the "wave" reveal the cover kept spinning
      idle frames at the screen rate until the shell restarted: fixed
- [x] частицы рисует сам mango (патч: `src/prism/particles.c`): каждая частица — маленький узел сцены, спрайт нарисован cairo
      один раз в точном размере (цвет × шаг поворота), кадр только двигает узлы — композитор перерисовывает ~86 клеточек
      вместо всего экрана, 0,01–0,06 мс процессора на кадр. Над размытием (оно больше не пересчитывается 24 раза в секунду),
      под виджетами; у краёв мониторов обрезаются; пауза под окнами и в полноэкранном — в самом mango. Шелл только передаёт
      изменившиеся настройки (`prism_particles*`, коротким путём, без перечитывания всего конфига); со старым mango — по-старому
      своим окном. Стенд без mango: `patch/stand/run.sh` / the particles are drawn by mango itself: each a small scene node,
      the sprite drawn once by cairo at its exact size, a frame just moves nodes: ~86 small cells redrawn instead of the whole
      screen, 0.01–0.06 ms CPU a frame; above the blur (no longer redone 24 times a second), below the widgets; cropped at
      monitor edges; paused under windows and in full screen by mango itself
- [x] визуализатор не полноэкранный (полоса 140 px), в mango его не переносила — волну всё равно пришлось бы растрировать
      каждый кадр. Теперь он молчит, пока полосу целиком закрывают окна / the visualiser isn't full-screen (a 140 px strip);
      not moved into mango, since the wave would still need rasterising every frame. Now it stays quiet while windows cover it
- [x] частицы и размытие: под окнами с (быстрым) размытием частицы уходят в фоновый слой и размываются вместе с обоями (кэш
      размытия обновляется с каждым кадром частиц — только пока такие окна на экране); «Частицы поверх окон» — над окнами, под
      панелью, щелчки проходят насквозь, в полноэкранном прячутся / particles and blur: under (optimized-)blurred windows the
      particles move into the background layer and are blurred with the wallpaper (the blur cache is redrawn with each particle
      frame, only while such windows are on screen); "Particles over windows": above the windows, under the panel, clicks pass
      through, hidden in full screen
- [x] визуализатор: «Молчит, когда есть окна» (по умолчанию выкл. — с полупрозрачными окнами его видно); сам молчит только под
      непрозрачными окнами, целиком закрывающими полосу / the visualiser: "Quiet with windows" (off by default); on its own it's
      quiet only under opaque windows that wholly cover the strip
- [x] витрина (настройки → «Витрина»): наборы вида, схемы цветов из обоев (посчитаны по нынешним обоям), тема, частицы, форма
      значков — карточками с превью-макетом стола в настоящих цветах, щелчок применяет; находится поиском / the showcase
- [x] мини-консоль: история (общая, ~/.cache/prismshell/console-history), подсказка из истории серым (→/End — принять), ↑/↓,
      Tab — команды из PATH и пути (несколько вариантов — списком), Ctrl+C, Ctrl+L, Esc, `cd -`; команды идут через $SHELL
      (fish/bash/zsh — с функциями и алиасами), вывод и ошибки по порядку, «стоп» гасит и потомков / the mini console
- [ ] частицы в mango не запускались вживую: в песочнице нет GPU, проверено стендом (позиции, обрезка, пауза, кадры)
      / the mango particles weren't run live: no GPU in the sandbox, checked on the stand
- [x] настройки дальше: витрина-хаб кастомизации с превью (см. выше) / the settings next: a customisation hub with previews
- [x] (11.12, Аманэ 74, на железе не проверено: окно без свободного буфера ждёт frame callback, ожидание ≤ 0,25 с) шелл иногда висит в vkAcquireNextImage (Intel, явная синхронизация) — сторож снимает за 20 с / not found:
      the shell sometimes hangs in vkAcquireNextImage (Intel, explicit sync); the guard takes it down after 20 s
- [x] (11.12, Аманэ 73: причина — configure в пути при скрытии окна, теперь не подтверждается) «wrong configure serial» от mango на слоях — после правки выше это перезапуск, а не обвал; первопричина не найдена /
      mango's "wrong configure serial" on layers: after the fix above it's a restart, not a meltdown; the root cause isn't found

## Заход 12–14.12 (Сайя) / the 12–14 Dec round

- [x] свой экран входа (`prismshell greeter`, `prism.sh --greeter`): greetd + маленький mango, карточка как у блокировки, свои
      обои, палитра, аватар, курсор; Tab — сеанс; промах — поле краснеет и трясётся; сеанс, закрывшийся сразу, — подсказка. 14.12:
      «проверяю…» висело — поток проверки не будил цикл (теперь служба-будильник), сеанс идёт через `session.sh` с журналом
      (`~/.local/state/prismshell/session.log`) и своей шиной dbus / our own login screen; 14 Dec: "checking…" hung, the auth
      thread didn't wake the loop; the session goes through `session.sh` with a log and its own dbus
- [x] диалоги по центру родителя, свёрнутое окно возвращается на место, полноэкранное — на свою страницу (переключатель),
      Ctrl+Shift+A/D и перенос по страницам не снимают полный экран (патч mango) / dialogs centred on the parent, a minimised window
      comes back in place, a full-screen one gets its own page (a switch); moving between pages keeps full screen (mango patch)
- [x] Alt+Q в полноэкранном: запасной `killclient` больше не срабатывает, пока шелл жив — двойное нажатие снова нужно / Alt+Q in
      full screen: the `killclient` fallback no longer fires while the shell lives
- [x] скрытые окна отдают буферы (Аманэ 75) — против «lost the gpu (Out of memory)»; сторож группирует случайные имена файлов
      и подписывает файлы wlroots (раскладка / таблица форматов) — утечку `/dev/shm/wlroots-*` из crash.log ещё ищем / hidden
      windows give their buffers back; the guard groups random file names and labels wlroots files; the `/dev/shm/wlroots-*` leak
      from crash.log is still being hunted
- [x] запись экрана: тост до начала записи (в видео не попадает), явная пометка диапазона цветов, «Кодировать процессором» —
      если с видеокарты блекло / screen recording: the toast comes before the recording, an explicit colour-range tag, "encode on
      the CPU" if the GPU's video is washed out
- [x] Wi‑Fi подключён — значок акцентом, как Bluetooth; без мордочки на батарее / Wi‑Fi connected: the icon in the accent; no battery face
- [x] PrismFont (шрифт неко) — по умолчанию; набор и цвета «точки» по мотивам Nothing: чёрное, белое, красный, точечные часы
      NDOT 47, круглые значки; «Шрифт часов» в «Текст и язык» / PrismFont is the default; the "dots" preset and colours after
      Nothing; a "Clock font" setting
- [ ] на железе не проверено: экран входа после правки, Аманэ 75, блеклость записи / not checked on hardware

## Перед первой выкладкой (14.12) / Before the first release (14 Dec)

- [x] `prismshell selftest` — самопроверка на железе неко (части по очереди, живость, файлы, память, журналы, снимки, утечки,
      замер); `ipc pop/closeall/health`, `--version` / the self-test on neko's hardware
- [x] переходы: волна выбора в связанных группах (набор Material), плавные чипы, подсветка плиток настроек, плавная смена фокуса
      в mango / transitions: the picking wave, smooth chips, lit settings tiles, a smooth focus change in mango
- [x] меню приложений: плавная прокрутка, видно продолжение списка, кнопки питания в колонке категорий / the launcher
- [x] быстрые настройки в стиле настроек, без Wi‑Fi и Bluetooth / quick settings in the settings' style
- [x] редактор стола: палитра с живыми превью, сцена, лист настроек снизу / the desktop editor
- [x] консоль-виджет как маленький терминал / the console widget as a small terminal
- [x] «Файлы» (`src/fm.rs`), первая часть: места, закладки, диски с извлечением, корзина, вкладки, путь кнопками и вводом,
      поиск (и по подпапкам), список с сортировкой и сетка с миниатюрами, выделение мышью и клавишами, копировать/вырезать/
      вставить (в своём потоке, с прогрессом), переименовать, новая папка, в корзину/насовсем, восстановить, сжать/распаковать,
      свойства с правами, терминал здесь, перетаскивание файлов внутрь / "Files", part one
- [ ] «Файлы», дальше: две панели, перетаскивание наружу и между вкладками (нужен источник перетаскивания в Аманэ), сеть
      (sftp/smb через gio), миниатюры видео и PDF, архив как папка, «открыть с помощью» списком программ, отмена действий,
      шаблоны «создать документ» / "Files", next: dual pane, dragging out, network places, video/PDF thumbnails, archives as
      folders, an "open with" list, undo, templates
- [ ] сон без анимации ухода: затухание вешается на PrepareForSleep от logind (любой путь — меню, крышка, клавиша); проверить на
      железе / sleep without a leaving animation: the fade hangs on logind's PrepareForSleep (any path); check on hardware
- [x] утечка дескрипторов в mango (таблицы форматов dmabuf на каждую поверхность) — опция `prism_dmabuf_feedback`, по умолчанию
      выключена; нужна пересборка `--mango` / the fd leak in mango (dmabuf format tables per surface): off by default
- [x] один свой стиль: убраны наборы вида, выбор шрифта (только PrismFont), «точки», ромбы, «простое движение», кассеты и
      пластинки, волна (теперь плавное затухание); канон — в начале docs/dev/DESIGN.md / one style of our own; the canon opens docs/dev/DESIGN.md
- [x] 15.12: буфер — сетка карточек как в клавиатуре Google, с закреплёнными; калькулятор — окно с клавиатурой M3E и
      историей; правка стола — меню виджета по ПКМ (настроить / дублировать / удалить) вместо крестика и шестерёнки, рамку
      рисуют только с выбранным видом / the clipboard as a Gboard-like card grid with pins; the calculator window; the
      widget menu on right click instead of the cross and gear, a frame is drawn only with a kind picked
- [ ] привести к канону: панель, меню приложений, быстрые настройки, уведомления,
      меню питания, OSD, меню окна, монитор; потом блокировка, вход, «Файлы»; потом удалить код кассеты и пластинки / bring the
      parts to the canon
- [ ] «Файлы»: лёгкая прокрутка, видимая полоса вкладок с «+», настройки, всё с клавиатуры, перетаскивание внутри и наружу /
      "Files": light scrolling, a visible tab strip with "+", settings, keyboard-first, drag and drop
- [x] 15.12: свои обложки трекам без картинки (gencover.rs) — готика серебром на чёрном (розетки, арки, кресты, кинжалы,
      медальоны, колючие лозы, гирлянды, почерк фоном) или огоньки из фигур M3E; блик проходит по большой обложке, пока играет /
      our own covers for tracks without a picture: gothic in silver on black or M3E glows; a glint crosses the big cover while it plays
- [ ] готика дальше: больше предметов и узоров (свечи, черепа-маски, крылья, витражные лучи, ажурные рамки), может — рисунки
      неко как наборы частей / gothic further: more objects and patterns, maybe neko's own drawings as part sets
- [x] 15.12: VPN по образцу Exclave — вкладки групп с полоской, «⋮» у открытой (настроить группу: имя, порядок, подписка),
      серверы карточками, быстрый журнал над строкой состояния (как в NekoBox); раздела «Подписки» больше нет / the VPN after
      Exclave: group tabs, a "⋮" with the group's settings, server cards, a quick log above the status bar
- [ ] VPN дальше, к Exclave: правка сервера полями (а не только ссылкой), поделиться ссылкой/QR, перетаскивание порядка, правила
      маршрутов списком с переключателями / the VPN further: editing a server field by field, sharing as link/QR, drag to reorder
- [ ] выключатель «полупрозрачность с размытием» (неко, 15.12: «мне очень нравится размытие»): мини-менеджеры, меню
      приложений, по желанию — нижняя панель; размытие того, что под окном (mango blur / ext-background-effect, иначе —
      размытые обои как в правке стола) / a "translucent with blur" switch: the mini-managers, the app menu, optionally the bar
- [x] 15.12: прототип стекла (glass.rs, «Стекло (прототип)» в Вид): окошки панели и уведомления — у рамки однотонные, дальше
      полупрозрачные с размытием обоев; плитки уведомлений полупрозрачные / a glass prototype
- [ ] стекло дальше: настоящее размытие того, что под окном — blur/blur_layer у mango; его размытие слоёв не смотрит на
      прозрачность (размоется и прозрачный край окна) — нужна правка mango (размывать по форме/непрозрачным пикселям) или
      окна точно по форме; меню приложений, мини-менеджеры, по желанию панель; режим «размытые виджеты» стола (вид тот же,
      плюс размытие и полупрозрачность) / glass further: real blur via mango, which ignores opacity, so a mango patch is needed
- [x] 15.12: окошки панели, открытые командой (ipc pop, сочетания), — над своей кнопкой, а не в 160 px слева над меню /
      bar popups opened by command sit over their button, not 160 px from the left over the menu
- [ ] файловый менеджер зовётся просто **Prism** («просто и сердито», неко, 15.12) — переименовать окно, .desktop и подписи
      / the file manager is called just **Prism**: rename the window, the .desktop and the captions
- [ ] домашняя страница Prism (выключаемая в настройках): группы по виду файлов со всего диска («Фото», «Видео», «Музыка»,
      «Документы», «Архивы»…), закреплённые папки, заполненность дисков полосой / Prism's home page (can be turned off):
      groups by file kind from the whole disk ("Photos", "Videos", "Music", "Documents", "Archives"…), pinned folders, disk
      fill as a bar
- [ ] довести PrismFont / polish PrismFont
- [x] 15.12: правка стола поверх окон — окна разъезжаются плашками, выход — та же анимация наоборот, своя рамка тянется за
      панелью (и у обычной рамки тоже), Ctrl+S — «готово»; гашение шторкой и блокировка поднимается из темноты ею же;
      «завершить» на окне самого шелла (настройки, музыка) больше не убивает шелл / desk editing above the windows, the way out
      mirrors the way in, the frame stretches after the bar, Ctrl+S is "done"; the curtain also reveals the lock; "kill" on the
      shell's own window no longer kills the shell
- [x] 15.12: простая блокировка — одна карточка (аватар, часы, дата, пароль с раскладкой), темнота раскрывается зрачком из
      центра; вход (greeter) — такая же карточка, шире, раскладка и сеанс слева внизу, питание справа; Аманэ 77 — скрытое окно
      сжимает поверхность вместо новой (утечка таблиц форматов) / a simple lock card with an iris reveal; the greeter as the same
      wider card; Amane 77 against the format table leak
- [x] 15.12: «прятаться под окнами» — дырка по форме окна вместо исчезновения виджета; значки в цвет акцента светлее; шелл сам
      отдаёт окружение сеанса в systemd и D-Bus (строку exec_once в конфиге mango можно убрать) / "hide under windows" cuts a
      window-shaped hole; lighter tinted icons; the shell exports the session environment itself
- [x] 15.12: яркость пробует все пути (Аманэ 78); из быстрых настроек убраны питание, вывод звука, скриншот и VPN; клик по
      другой кнопке панели сразу открывает её окошко; список уведомлений во всю высоту; один ползунок M3E везде (быстрые
      настройки, мини-менеджеры, меню, экранная подсказка); длинные строки конфига mango шелл чинит сам / brightness tries every
      way; leaner quick settings; switching bar popups; the full-height notification list; one M3E slider everywhere; the shell
      fixes long mango config lines itself
- [x] яркость работает (неко, 15.12) / the brightness works
- [x] 15.12 ночь: символы пароля по центру; курсор шелла на экране входа (папка icons не создавалась); частицы — только снег;
      формы аватара и значков без цветка, у аватара есть кошка; сочетания — подгруппой «Ввода»; списки «по умолчанию» одной
      ширины с подписью по центру, сочетания ровным столбиком; поиск в настройках не строит лишних строк; имя в системе меняется
      из настроек; группы выбора и «− число +» по рисункам M3E; частые переключения треков больше не роняют громкость в ноль;
      боковые колонки окон (музыка, «Файлы», VPN) и их заголовки — как в настройках / the night of 15 Dec: see the list above
- [ ] на батарее ~24 кадра при пределе 144: проверить VRR/DRRS панели (vrr:1 в monitor_rule) / ~24 fps on battery: check the
      panel's VRR/DRRS
- [x] код кассеты и пластинки удалён (cassette.rs, vinyl.rs); общие часы вращения — в carrier.rs / the cassette and record code
      is gone; the shared spin clocks live in carrier.rs
- [ ] музыка: страница «Сейчас играет» и очередь — под канон (нужна проверка с живым MPD) / music: the now-playing page and the
      queue to the canon (needs checking with a live MPD)

## Следующее (идеи неко) / Next (neko's ideas)

- **PrismFont векторами** (неко, 15.12): буквы как контуры — для красивых анимаций текста и удобных кнопок; варианты букв под
  разные случаи (запечь текст в кнопки — много места: кнопок много, плюс английский) / PrismFont as vectors: letters as outlines
  for nicer text animations and handier buttons; letter variants for different cases
- **Смена темы «слоёным пирогом»** (неко, 15.12): светлее — новая тема наползает поверх старой той же волной, что у выбора в
  группе; темнее — текущая сползает к кнопке, обнажая более тёмную. Нужен снимок старого кадра окна в Аманэ / a theme change as
  a layered cake: lighter, the new theme spreads over the old with the picking wave; darker, the current one slides back to the
  button, baring the darker one. Needs a snapshot of the window's old frame in Amane
- **Свои форки программ под шелл** (неко, 15.12) / **our own forks of apps for the shell**:
  - **DeltaChat**: удобное управление с клавиатуры; моментальная подстройка под тему шелла; быстрая работа; проверка новых
    сообщений раз в ~3 секунды; интерфейс в нашем стиле, осовремененный / keyboard-first control; following the shell's theme
    instantly; fast; checking for new messages every ~3 s; an interface in our style, modernised
  - **Firefox**: форк под шелл (тема, размеры окон) / a fork for the shell (theme, window sizes)
  - **Steam**: тема с нуля, которая живёт с нашей системой и с изменением размеров окон / a theme from scratch that works with
    our system and with window resizing

- **Рабочий стол как в DE** — переключателем (неко он не нужен, но для других — да): ярлыки, которые видят границы виджетов,
  файлы, брошенные на стол прямо из окна файлового менеджера. Когда появится — убрать виджет «запуск приложения» (его заменят
  ярлыки). A desktop like a DE, as a switch: shortcuts that respect the widgets' bounds, files dropped on the desktop straight from
  the file manager window. Once it's in, drop the "launch an app" widget (shortcuts replace it).

- **Рабочий стол** с файлами: ПКМ по столу — наполовину стандартное меню (создать файл, папку, сортировка…) плюс наши пункты; перетаскивание файла
  или папки из проводника на стол «как будто так и задумано»; виджеты занимают место, поэтому файлы не накладываются на них и на них не падают.
  A desktop with files: a right click on it gives a half-standard menu (new file, folder, sorting…) plus our own items; a file or folder dragged from
  the file manager lands on the desktop as if it were meant to; widgets take room, so files never overlap them and can't be dropped on them.
- **Файловый менеджер на Rust по мотивам nemo**, на превью папки — наклейки (жёлтые бумажки с рисунками): видео, аудио, фото, приложения, файлы.
  Образец — `assets/concepts/folder-stickers.png` (второй вариант: тёмная полоса клея сверху, загнутый угол).
  A file manager in Rust after nemo, with stickers on the folder preview (yellow notes with drawings): video, audio, photos, apps, files.
  The sample is `assets/concepts/folder-stickers.png` (the second version: a darker glue strip on top, a curled corner).
- **Настройки ближе к Project-InfinityX-Desktop** (https://github.com/Necta14/Project-InfinityX-Desktop): главная — приветствие, поиск и круглая картинка, строки с
  цветным круглым значком и подписью, сгруппированные карточками; при ширине от 900 px два столбца, уже — один с кнопкой «назад»; подстраницы вместо
  длинной прокрутки; в поиске «Страница > Раздел»; Esc или Alt+Left — назад; витрина-хаб кастомизации с превью; изменения сохраняются сразу.
  Settings closer to Project-InfinityX-Desktop: the home is a greeting, a search and a round picture, rows with a coloured round icon and a subtitle,
  grouped in cards; from 900 px wide two columns, narrower one with a back button; sub-pages instead of a long scroll; search shows "Page > Section";
  Esc or Alt+Left goes back; a customisation hub with previews; changes are saved at once.
- **Идеи из shiori-shell** (https://github.com/7azu/shiori-shell): анимация блокировки и её скорость, пара решений по настройкам.
  Ideas from shiori-shell: the lock animation and its speed, a few settings solutions.
- **Падение при потере GPU** остаётся (код 70, сторож теперь поднимает шелл без конца); настоящее лечение — пересоздавать ресурсы GPU на месте.
  The crash on a lost GPU stays (code 70; the guard now brings the shell up without end); the real cure is to rebuild the gpu's resources in place.


### стекло: настоящее размытие (сделано)
- Свечение — мягкий круг прозрачности: у окошка над панелью в середине верха, у прижатого к углу — в дальнем углу; к рамкам однотонно.
- Виджеты — фон цвета темы, плотнее (без «liquid glass»).
- mango: правило слоя `prismshell-(barpop|notifs|widgets)` с размытием + `blur_layer` при включённом «Общем размытии»; scenefx не размывает почти прозрачные пиксели (< 0.08), чтобы не было ореола у сглаженных краёв. Без патча — свои размытые обои.
- Заглушки иконок вместо дискет: скруглённый квадрат приглушённого тона, одна буква.
- Стекло на всех окошках у рамок: окошки панели, уведомления, монитор, peek, меню приложений, борд (glass::dress). Основа черноватая (70 % в середине свечения), не «жидкое стекло».
- Свечение — эллипс: в углу — оси до дальних краёв у рамки; посередине панели и у борда — шире окошка, заходит за бока, центр сдвинут внутрь от свободного края (идея неко).
- Ручки в настройках (при включённом общем размытии): радиус по горизонтали и вертикали, плотность, сдвиг — неко подберёт числа, потом станут значениями по умолчанию.
- Стекло: середина — цвет окон шелла (рамка) с их непрозрачностью (winOpacity), ползунок плотности убран. Эллипсы по рисункам неко: в углу — 0,86w × 0,75h с центром в углу; посередине панели и у борда — приплюснутый, 0,36w+0,55h × 0,45h+0,055w, центр на 20 % высоты от свободного края.
- mango: правила слоёв применяются заново при перезагрузке конфига (окошки шелла живут постоянно, и включённое стекло до них не доходило); правило стекла повторяет noanim/noshadow — в mango каждое правило задаёт все свойства.
- Звук: ползунки приложений, микрофона и выходов ведут значение сами и шлют в pactl только последнее (раньше — pactl и полное перечитывание на каждый пиксель); опрос звука — раз в 30 с вместо 5; ползунки приложений той же высоты, что главный. Эквалайзер — так же.
- `prismshell brightness-test` — проверка всех способов сменить яркость с ошибками, отчёт в ~/prismshell-brightness.txt.
- Исправлено (16.12): строка стекла в конфиге mango писалась с «prism_blur», а читалась как «nya_blur» — шелл не узнавал свою строку и при каждом запуске дописывал новую выше старой; побеждала старая, без noanim/noshadow, и с переприменением правил окошки получили анимацию mango «из центра» и тень. Теперь строка во внутренних именах, старые варианты и дубли вычищаются (тест).
- Карточки и плитки в окошках со стеклом полупрозрачные (glass::themed): мини-менеджеры, меню приложений, борд, монитор, peek. Ползунки радиуса и сдвига убраны — формулы по рисункам.
- Аманэ: яркость и громкость — свои «полосы» (worker::latest): отдельная нить, только последнее значение; раньше стояли в общей очереди за подключением к сети, командами плееру и звуком. Ползунок яркости показывает значение сразу.
- 16.12: виджет «картинка» — на время выбора файла редактор уходит под окна; лист настроек виджета уезжает так же, как выехал; стекло — основа = цвет шелла +12, плотность 80 %, к рамке — в чистый цвет рамки; виджеты на стекле — той же основой; частицы (патч mango) ждут первую панель шелла, при включении падают сверху, при выключении долетают; экран входа — чёрный фон mango до появления; сторож держит хвост вывода шелла в памяти, автозапуск дописывает журнал (>>), а не стирает его.
- Редактор виджетов (16.12, ночь): рамка больше не чертится — виджет тянется из палитры прямо на стол (призрак в натуральную величину), клик ставит в свободное место; прилипание к краям экрана с отступом, его середине и к соседям (края, середины, края + отступ) с направляющими, как у Noctalia; Shift — без прилипания; сетка осталась выбором. Аманэ (патч 79): цель перетаскивания находится заново по месту, когда кадр сдвигает номера зон.
- Редактор: выделение — клик, Shift+клик, рамка по пустому месту; выделенные двигаются вместе (группа не уходит за экран); стрелки — сдвиг на 1 px (Shift — 10), Ctrl+D — копии, Ctrl+A — все, Delete — удалить, Esc — снять. У выбранного — ручки на сторонах (тянуть одну сторону). ПКМ по выделенной группе: выровнять по краям, центру, верху, середине, низу; распределить по ширине и высоте; копии и удаление всей группой.
