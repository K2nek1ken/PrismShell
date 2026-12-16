# PrismShell — шелл на Аманэ (Rust) / a shell on Amane (Rust)

> **11.12 — стабильность.** «wrong configure serial» (шелл падал и поднимался): причина найдена — configure, пришедший в момент
> скрытия окна; теперь он не подтверждается (Аманэ 73, своя копия smithay-client-toolkit). Зависание в vkAcquireNextImage:
> окно, которому композитор не отдаёт буферы, больше не рисуется по кругу, а ждёт его сигнала; ожидание буфера — ≤ 0,25 с
> (Аманэ 74). Свёрнутое окно разворачивается на своё место, а не плавающим по центру (патч mango, нужен `--mango`).
> **11.12 — stability:** stale configures after hiding are no longer acked; a starved window waits for a frame callback;
> minimized windows restore in place (mango patch).

> **11.12 — диалоги.** Патч mango: окно-диалог (у него есть родитель — «заменить файл?», «сохранить изменения?») открывается
> по середине своего окна-родителя, а не экрана, и с собственным размером: правило по app_id (например, портал выбора файлов
> 1100×680) растягивает теперь только главное окно. Диалоги не запоминаются в «плавающие помнят размер» и не сдвигаются
> лесенкой. Нужен `sh ~/prism.sh --mango`.
> **11.12 — dialogs:** a window with a parent opens in its parent's middle at its own size (mango patch).

> **11.12, вечер.** Экран входа: промах — поле ненадолго краснеет и дрожит, без надписи. Полноэкранное с порога (игра, видео)
> уходит на свою пустую страницу (Окна → «Полноэкранное — на свою страницу», нужен свежий `prism.sh --mango`) и всегда лежит
> выше панели. Предел окон на странице не действует в ленте, стопке и плавающем режиме. Предупреждение о разряде уходит через
> 15 с (в центре остаётся) и снимается совсем, когда подключаешь зарядку.
> **11.12, evening:** greeter miss = blush + shake; full-screen newcomers get their own page; no page limit in strip/stack/float;
> the low-battery warning expires and is dismissed on charging.

> **11.12 — свой экран входа.** `sh ~/prism.sh --greeter` ставит экран входа PrismShell вместо nyagreet: greetd запускает
> маленький mango (`/etc/prismshell/greeter-mango.conf`, раскладки — из твоего конфига) с `prismshell greeter`. Вид — как у
> блокировки: обои, часы, аватар, имя (стрелки — другие пользователи), поле пароля с фигурками, раскладка, сеанс (запоминается),
> сон/перезагрузка/выключение. Тему, обои и аватар шелл в сеансе сам выкладывает в `/var/lib/prismshell/greeter/<логин>/`.
> Прежний конфиг greetd — `config.toml.before-prism`, вернуть: `sh ~/prism.sh --greeter-back` (если экран не встанет —
> Ctrl+Alt+F2 и то же из консоли). Ещё: переключатели визуализатора, частиц и носителей живут на своих подстраницах (не
> уезжают из-под пальца); правила окон длиннее 255 байт (mango 0.19 их отбрасывал) шелл режет на несколько.
> **11.12 — own login screen:** `prism.sh --greeter` (back: `--greeter-back`). Visualiser/particles/carriers switches stay on
> their sub-pages; window rules over 255 bytes are split.

> **11.12 — быстрее размытие.** `sh ~/prism.sh --mango` теперь собирает и scenefx 0.5 (ей mango рисует размытие) с
> `patch/scenefx-prism.diff` и вшивает её в mango статически, системный пакет scenefx не трогается. Яркость/контраст/насыщенность/зерно
> размытия считаются в последнем проходе, а не отдельным; «настоящее» размытие (`realBlur`) с 2+ проходами (сила 4 и выше)
> останавливается на половине размера и растягивается при выводе — на llvmpipe каждый пересчёт втрое быстрее, разница с прежним
> видом — до 9/255 у краёв букв в 0.2 % пикселей. Сила 1–3 (один проход) — пиксель в пиксель как раньше. Если scenefx не соберётся,
> mango соберётся со старой (журнал: `~/.cache/prismshell/scenefx-build.log`). На настоящем железе не проверено.
> **11.12 — faster blur.** `prism.sh --mango` also builds scenefx 0.5 with `patch/scenefx-prism.diff`, linked into mango statically.
> Blur effects run in the last pass; real blur with 2+ passes stops at half size. Strength 1–3 is pixel-identical. Untested on hardware.

> PrismShell — новое имя шелла (раньше nyashell, имя было заглушкой). Переименовано всё, что принадлежит шеллу: программа
> `prismshell` (старое имя `~/.local/bin/nyashell` — ссылка на неё), папки `~/.config|.local/state|.local/share|.cache/prismshell`
> и `prismshell-vpn` (при первом запуске старые папки переезжают, на их месте остаются ссылки), слои и app_id `prismshell-*`,
> служба PAM `prismshell-lock`, переменные `PRISM_*` (старые `NYASH_*` тоже читаются), тема курсора `Prism`, установщик
> `~/prism.sh` (`~/nyars.sh` зовёт его). Конфиг mango, kitty, fish и qt6ct шелл переводит на новое имя сам.
> Патч mango перенесён на 0.19.14 (`patch/prismpatch.diff`, собирает `sh ~/prism.sh --mango`): его опции теперь `prism_*`
> (старые `nya_*` mango тоже понимает), файлы `prism-pagedots`/`prism-pagehover`. Старые имена остались там, где их читает
> не шелл: старый шелл на Quickshell (`~/.config/quickshell/nyashell`, `qs -c nyashell`),
> соседние проекты (nyacoins, nyarc, nyagreet, nyash.sh) и их файлы.
> PrismShell is the shell's new name (it was nyashell, a placeholder). Everything the shell owns is renamed: the `prismshell`
> program (the old `~/.local/bin/nyashell` is a link to it), the `prismshell` folders and `prismshell-vpn` (the old folders move
> on the first start and leave links behind), the `prismshell-*` layers and app_ids, the `prismshell-lock` PAM service, the
> `PRISM_*` variables (the old `NYASH_*` are still read), the `Prism` cursor theme, the `~/prism.sh` installer (`~/nyars.sh`
> calls it). The shell moves the mango, kitty, fish and qt6ct configs to the new name itself.
> The mango patch is ported to 0.19.14 (`patch/prismpatch.diff`, built by `sh ~/prism.sh --mango`): its options are now
> `prism_*` (mango still understands the old `nya_*`), its files `prism-pagedots`/`prism-pagehover`. Old names stay where
> something other than the shell reads them: the old Quickshell shell, and the
> neighbouring projects (nyacoins, nyarc, nyagreet, nyash.sh) and their files.

Переезд с Quickshell: новый шелл ещё обкатывается на живом mango, старый держим под рукой. Конфиг, палитра и обои общие со старым шеллом
(`~/.config/quickshell/nyashell`), так что переключаться туда-обратно можно в любой момент. Элементы повторяют старый шелл
1:1, а общий стиль — плотнее и насыщеннее (меньше масштаб, больше полезного). Что ещё не переехало — в `docs/dev/ROADMAP.md`.
The move off Quickshell: the new shell is still being broken in on real mango; keep the old one at hand. The config, palette and wallpaper are shared with the old shell
(`~/.config/quickshell/nyashell`), so you can switch back and forth at any time. The elements repeat the old shell 1:1, while
the overall style is denser and fuller (a smaller scale, more useful things). What hasn't moved over yet is in `docs/dev/ROADMAP.md`.

Старый шелл живёт в своём репозитории `nyashell-qs`, новый выкладывается отдельно.
The old shell lives in its own repository, `nyashell-qs`; the new one is published separately.

## Переход / Switching over

```sh
sh ~/prism.sh --run    # собрать, поставить и запустить новый шелл / build, install and start the new shell
```

При первом запуске шелл сам переводит сочетания в конфиге mango на себя (`prismshell ipc … || qs …` — без него работает
старый), переназначенные клавиши остаются как есть; копия старого конфига — `config.conf.before-rs`. При входе
запускается новый шелл, если он установлен. Вернуться на старый: `touch ~/.config/prismshell/use-qs` (и перезайти),
обратно — удалить этот файл. То же вручную: `prismshell migrate-binds`.
On the first start the shell moves the mango config's shortcuts over to itself (`prismshell ipc … || qs …`: without it the old
one works), reassigned keys stay as they are; a copy of the old config is `config.conf.before-rs`. At login the new shell starts
if it's installed. To go back to the old one: `touch ~/.config/prismshell/use-qs` (and log in again); to return, delete that file.
The same by hand: `prismshell migrate-binds`.

Новое в этом шаге / new in this step:
- **polkit-агент**: окно пароля, когда программе нужны права (pkexec, удаление пакета, крышка, часовой пояс); проверить
  вид — `prismshell ipc polkit-test` / **a polkit agent**: a password window when a program needs privileges; to check the
  look: `prismshell ipc polkit-test`
- **монитор системы** (Super+W, клик по цифрам нагрузки): процессор с историей и ядрами, память и swap, сеть, диски,
  датчики, процессы с текущей нагрузкой (ПКМ — завершить) / **the system monitor** (Super+W, a click on the load numbers):
  CPU with history and cores, memory and swap, network, disks, sensors, processes with their current load (right click ends them)
- **выбор обоев** (Ctrl+Shift+F) — карусель, и **цвета из обоев**: neko / от обоев / монохром, 8 схем, акцент из главных
  цветов обоев (настройки → Вид) / **the wallpaper picker** (Ctrl+Shift+F), a carousel, and **colours from the wallpaper**:
  neko / from wallpaper / mono, 8 schemes, the accent from the wallpaper's main colours (settings → Look)
- скриншоты (Print, Shift+Print) и запись экрана (Ctrl+Print…), клавиши громкости и яркости, страницы, язык шелла
  (Super+G), перезапуск (Super+Ctrl+R) — всё через новый шелл / screenshots, screen recording, volume and brightness keys,
  pages, the shell language, restart: all through the new shell

## Что уже есть / What's there

- обои (картинка; у видео — кадр-постер от старого шелла) / the wallpaper (a picture; video shows the old shell's poster frame)
- рамка с вогнутыми углами над панелью / the frame with concave corners above the bar
- панель: меню, точки страниц mango (клик, колесо), трей (ЛКМ / СКМ / ПКМ-меню / колесо), буфер, батарея, громкость (клик — без звука, колесо ±5), часы
  the bar: menu, mango page dots (click, wheel), tray (left / middle / right-click menu / wheel), clipboard, battery, volume (click mutes, wheel ±5), clock
- **меню приложений** — ящик из левого нижнего угла рамки (стыкуется с рамкой и панелью, как в старом шелле): слева
  категории (избранное, недавние, все, интернет, игры, утилиты, офис, разработка, графика, мультимедиа, система, прочее),
  справа — сетка больших значков (избранное, недавние) или список. Печатать можно сразу — это поиск: нечёткий, по началу
  слов, буквам по порядку («lbcalc» → LibreOffice Calc), ключевым словам и с опечатками; частые выше. ЛКМ — запустить,
  СКМ — в избранное, ПКМ — меню (избранное, закрепить на панели, расположение файлов, скопировать ▸, удалить программу ▸
  с подтверждением). ↑↓←→ — выбор, Tab — категории, Enter, Esc, клик мимо — закрыть. Внизу — замок, настройки, питание
  (`launcherPower`). Избранное и счётчик запусков общие со старым шеллом
  **the app menu**: a drawer out of the frame's bottom-left corner (joining the frame and the bar, as in the old shell): categories
  on the left, a grid of big icons (favourites, recent) or a list on the right. Type right away to search: fuzzy, word starts,
  letters in order ("lbcalc" → LibreOffice Calc), keywords and typos; frequent apps first. Left click launches, middle click
  favourites, right click opens the menu (favourite, pin to the bar, file location, copy ▸, uninstall ▸ with a confirmation).
  ↑↓←→ pick, Tab categories, Enter, Esc, a click outside closes. At the bottom: lock, settings, power (`launcherPower`).
  Favourites and launch counts are shared with the old shell
- буфер обмена (cliphist, Super+V) — сетка карточек, как в клавиатуре Google: «Закреплённое» сверху (живёт и после очистки),
  «Недавнее» ниже; у картинки — миниатюра, у цвета — сам цвет. Поиск, стрелки, Enter или щелчок — скопировать, Ctrl+P —
  закрепить, Delete — удалить, ПКМ — меню записи, Esc
  the clipboard (cliphist, Super+V): a grid of cards like Google's keyboard: "Pinned" on top (it survives a wipe), "Recent"
  below; a picture shows a thumbnail, a colour the colour. Search, arrows, Enter or a click copies, Ctrl+P pins, Delete
  removes, right click opens the entry menu, Esc
- калькулятор (Super+R, `prismshell ipc calc`): табло с живым ответом, клавиатура M3E, история справа (щелчок — подставить
  ответ, ПКМ — скопировать); печатать можно сразу, Enter — посчитать
  the calculator (Super+R, `prismshell ipc calc`): a display with a live answer, an M3E keypad, the history on the right
  (a click puts the answer in, right click copies it); type right away, Enter evaluates
- OSD громкости и яркости — ящик из правой рамки: ползунки тянутся, крутятся колесом, клик по значку — без звука
  the volume and brightness OSD: a drawer out of the right frame; sliders drag and scroll, clicking the icon mutes
- уведомления — ящик в правом верхнем углу: 6 с (пока курсор над ними — время стоит), срочные — пока не закроешь;
  клик — действие, крестик/СКМ — убрать, ПКМ — меню с «не показывать от …» (список общий со старым шеллом)
  notifications: a drawer in the top-right corner: 6 s (the clock stops while hovered), urgent ones until closed;
  click runs the action, the cross/middle click dismisses, right click opens a menu with "don't show from …" (the list is shared with the old shell)
- центр уведомлений — колокольчик на панели (число непрочитанных): история, «не беспокоить», «очистить», заглушённые
  приложения (клик по чипсу — разрешить снова); СКМ по колокольчику — «не беспокоить», ПКМ — меню; `prismshell ipc dnd`
  the notification centre: the bell on the bar (unread count): history, DND, "clear", muted apps (click a chip to allow
  again); middle-click the bell for DND, right-click for a menu; `prismshell ipc dnd`
- быстрые настройки — клик по часам: время и дата, кнопки питания (выход / ребут / выкл), яркость, громкость,
  плитки (уведомления, Wi-Fi, Bluetooth, вывод звука, батарея); «›» на плитке — её менеджер
  quick settings: click the clock: time and date, power buttons (log out / reboot / power off), brightness, volume,
  tiles (notifications, Wi-Fi, Bluetooth, sound output, battery); "›" on a tile opens its manager
- менеджеры — каждый из своей кнопки на панели (ПКМ — быстрое меню):
  managers, each from its own bar button (right click for a quick menu):
  - Wi-Fi (nmcli): сети, пароль, новая/скрытая сеть, провод, настройки сети (по умолчанию, лимитная, случайный MAC,
    свои DNS — поле растёт вместе с текстом) / networks, password, new/hidden network, wired, network settings
    (default, metered, random MAC, custom DNS: the field grows with its text)
  - Bluetooth (bluetoothctl): устройства, поиск и сопряжение, доверие, сведения, перезапуск службы /
    devices, scan and pair, trust, details, restarting the service
  - звук (pactl): выходы, входы, громкость приложений / sound (pactl): outputs, inputs, per-app volume
  - батарея: заряд, сколько осталось, профили питания (power-profiles-daemon или TLP); предупреждение о разряде
    и сон на критическом заряде / battery: charge, time left, power profiles (power-profiles-daemon or TLP);
    a low-battery warning and sleep at the critical level
- дашборд — курсор к верху экрана (по центру) или `prismshell ipc dashboard`: вкладки «Главная» (что играет — MPD или MPRIS,
  кассета, погода, часы, календарь, процессор/память/диск, время работы) и «Погода» (сейчас, по часам, на неделю;
  место — по Wi-Fi/IP или город из настроек); A/D или ←/→ — вкладки, Esc — закрыть
  the dashboard: move the cursor to the top of the screen (middle) or `prismshell ipc dashboard`: the "Home" tab (now playing
  from MPD or MPRIS, the cassette, weather, clock, calendar, CPU/memory/disk, uptime) and "Weather" (now, hourly, weekly; location
  by Wi-Fi/IP or a city from the settings); A/D or ←/→ switch tabs, Esc closes
- **у всего — ПКМ по одному стандарту** (`docs/dev/SYSTEM.md`): заголовок, действия, ползунок/чипы, связи (скопировать,
  открыть в…), «настроить…», опасное внизу; подменю всплывают сбоку, хоткеи — справа серым (из конфига mango).
  Меню есть у кнопок панели (Wi-Fi, Bluetooth, звук, батарея, колокольчик, часы), сетей, устройств, выходов и
  приложений в звуке, уведомлений, записей буфера, приложений в меню, дней календаря, значков трея
  **everything has a right-click menu by one standard** (`docs/dev/SYSTEM.md`): header, actions, slider/chips, links (copy, open
  in…), "configure…", dangerous things at the bottom; submenus fly out to the side, hotkeys on the right in grey (from the
  mango config). Menus exist for the bar buttons, networks, devices, sound outputs and apps, notifications, clipboard
  entries, apps in the menu, calendar days, tray icons
- **менеджеры — отдельные приложения**: «Сеть», «Bluetooth», «Звук», «Уведомления», «Питание» открываются окнами
  (кнопка-окно в заголовке всплывашки, «открыть окном» в меню кнопки панели, ярлыки в меню приложений,
  `prismshell ipc open wifi|bt|audio|notifs|power`). У каждого свой app_id (`prismshell-wifi`…), поэтому на них работают
  правила окон mango, таскбар и всё остальное, что есть у окон. У сети и Bluetooth — список слева, подробности справа
  **managers are separate apps**: "Network", "Bluetooth", "Sound", "Notifications", "Power" open as windows (the window
  button in a popup's header, "open as a window" in a bar button's menu, launcher entries,
  `prismshell ipc open wifi|bt|audio|notifs|power`). Each has its own app_id (`prismshell-wifi`…), so mango window rules,
  the taskbar and everything else windows have works on them. Network and Bluetooth: the list on the left, details on the right
- **панель задач** (окна из mango): закреплённые (pinned.json, общий со старым шеллом) и запущенные; клик — показать /
  свернуть / оставить одно, СКМ — новое окно, колесо — громкость этого приложения, ПКМ — меню приложения и его окон
  (свернуть, на весь экран, плавающее, поверх всех, на все страницы, на страницу 1–9, скопировать заголовок/app_id/PID,
  закрыть, завершить); ПКМ по точке страницы — перейти, перенести сюда активное окно, окна страницы, закрыть все;
  раскладка на панели (клик — следующая, ПКМ — список)
  **the taskbar** (windows from mango): pinned (pinned.json, shared with the old shell) and running apps; click shows /
  minimises / keeps one, middle click opens a new window, the wheel sets this app's volume, right click opens the app and
  window menu; right-click a page dot for its menu; the keyboard layout on the bar (click for the next, right click for the list)
- **экран блокировки** — замок в быстрых настройках, `prismshell ipc lock`, `loginctl lock-session`, сам перед сном
  (крышка, кнопка, сон по таймеру) и после простоя: размытый снимок стола, часы, погода, музыка, нагрузка, уведомления,
  пароль фигурками как на Pixel (глаз — показать), раскладка (клик — следующая). Пароль проверяется по своему файлу PAM
  (`~/.local/share/prismshell/pam.d/prismshell-lock`, шелл кладёт его сам) — без faillock, промахи не запирают учётку
  **the lock screen**: the lock in quick settings, `prismshell ipc lock`, `loginctl lock-session`, by itself before sleep
  (lid, button, idle sleep) and after idling: a blurred desktop snapshot, clock, weather, music, load, notifications,
  the password as shapes like on Pixel (the eye shows it), the keyboard layout (click for the next). The password is checked
  against the shell's own PAM file (`~/.local/share/prismshell/pam.d/prismshell-lock`, the shell puts it there itself): no
  faillock, misses don't lock the account
- **музыка** — отдельное приложение «Музыка» (`prismshell-music`, ярлык в меню, `prismshell ipc music [now|queue|library|playlists]`)
  и вкладка «Плеер» в дашборде — один код страниц. Сейчас играет (кассета с обложкой на наклейке, перемотка мышью и колесом,
  перемешивание-режим и повтор, режимы подписаны словами), очередь (клик — играть, ПКМ — играть следующим, в плейлист,
  показать в папке, скопировать, убрать; убранный трек можно вернуть), библиотека MPD (папки, хлебные крошки, поиск),
  плейлисты (карточки с обложками, открыть, играть, вперемешку, удалить; очередь → новый плейлист). Плавный переход между
  треками, продолжение музыки после выхода. MPD не запущен — кнопка «запустить»; играет не MPD — показываем его через MPRIS.
  Пробел — пауза, A/D — трек, ←/→ — перемотка, 1–4 — страницы. На вкладке «Плеер» сам плеер — без подложки (это главное),
  подложка только у очереди (она побочная). Очередь прячется кнопкой в углу плеера, пунктом ПКМ «показывать очередь» или в
  настройках («Звук и музыка») — тогда плеер на всю вкладку; очередь из одного трека прячется сама (и это отключается)
  **music**: a separate "Music" app (`prismshell-music`, a launcher entry, `prismshell ipc music [now|queue|library|playlists]`) and
  the "Player" tab on the dashboard, the same page code. Now playing (the cassette with the cover on its label, seeking by mouse and wheel,
  shuffle as a mode and repeat, modes written in words), the queue (click plays, right click: play next, to a playlist, show in
  folder, copy, remove; a removed track can be brought back), the MPD library (folders, breadcrumbs, search), playlists (cards
  with covers, open, play, shuffled, delete; queue → new playlist). Crossfade between tracks, resuming music after logout.
  MPD isn't running: a "start" button; something other than MPD plays: it's shown via MPRIS.
  Space pauses, A/D track, ←/→ seek, 1–4 pages. On the "Player" tab the player itself has no backing (it's the main thing),
  only the queue has one (it's secondary). The queue hides with the button in the player's corner, the right-click item "show
  the queue" or in settings ("Sound and music"), and then the player takes the whole tab; a one-track queue hides itself
  (that can be turned off too)
- **движение** — один язык на весь шелл (`motion.rs`): меню раскрывается из точки клика, окошки панели выдавливаются
  из рамки, открытие — пружина с лёгким перелётом, закрытие — быстрее и с разгоном; пункты и кнопки приходят по очереди,
  нажатая кнопка приседает и пружинит обратно; тост падает каплей с верхнего края; кассета при смене трека уезжает и
  въезжает в сторону переключения. «Вид → движение»: скорость и «Меньше движения»
  **motion**: one language for the whole shell (`motion.rs`): menus unfold from the click, bar popups extrude out of the
  frame, opening is a spring with a slight overshoot, closing is faster and accelerating; items and buttons arrive one after
  another, a pressed button squats and springs back; the toast drops like a drop from the top edge; on a track change the
  cassette slides out and in the way it was skipped. "Look → motion": speed and "Reduce motion"
- **дискета вместо значка** — у программы нет своего значка (панель задач, трей, меню приложений, уведомления): дискета с
  подписанным названием, пластик своего цвета из хэша имени
  **a floppy instead of an icon**: a program with no icon of its own gets a floppy with its name written on it, the plastic
  coloured by a hash of the name
- **гашение шторкой**: при блокировке, перед сном и от простоя чёрное с мягким краем опускается сверху, обратно картинка
  выходит из чёрного снизу вверх; тронешь мышь во время гашения от простоя — экран вернётся («Экран и простой → гашение экрана»)
  **a curtain screen-off**: on locking, before sleep and when idle black with a soft edge comes down from the top, and the picture
  comes back up from the bottom; touch the mouse during an idle screen-off and it comes back ("Screen and idle → screen off")
- **один свой стиль** (14.12): наборы вида, выбор шрифта, кассеты и пластинки, палитра «точки», фигуры-ромбы и «простое
  движение» убраны — шелл больше не лаборатория. Шрифт один — PrismFont; обложка музыки плоская; фирменная черта — фигуры
  Material 3 Expressive (печеньки, цветок, клевер). Канон — docs/dev/DESIGN.md
  **one style of our own** (14 Dec): look presets, the font choice, cassettes and records, the "dots" palette, diamond shapes
  and "simple motion" are gone: the shell is no longer a lab. One font, PrismFont; the music cover is flat; the signature is
  the Material 3 Expressive shapes (cookies, flower, clover). The canon is docs/dev/DESIGN.md
- **настройки** — отдельное окно (`prismshell-settings`): шестерёнка в быстрых настройках, ярлык в меню приложений,
  `prismshell ipc settings [раздел]` и пункты «настроить …» в меню объектов — сразу на нужном разделе. Разделы: вид и язык,
  подсказки, экран и простой, блокировка, питание, уведомления, погода, дашборд, о шелле. У каждой строки пояснение, что
  она делает. **Всё необязательное отключается**: подсказки клавиш (буквы на кнопках, строки внизу окошек, сочетания в
  меню), подтверждение выхода / перезагрузки / выключения, двойное нажатие для полноэкранных окон, что видно на экране
  блокировки (уведомления, музыка, погода, снимок стола), блокировка перед сном, «не гасить» на садящейся батарее.
  Настройки общие со старым шеллом (`settings.json`). **Поиск** сверху слева ищет по всем разделам сразу (и по
  сочетаниям: «super+s»). Раздел **«Клавиши»** — все сочетания из конфига mango, сгруппированные по смыслу (шелл, окна,
  страницы, звук и яркость, скриншоты, программы, система) и в продуманном порядке: громче / тише рядом, закрыть /
  свернуть / завершить рядом; одно действие на нескольких сочетаниях — одной строкой. **Набор вида** («Вид», вверху):
  «спокойный», «ретро» или «максимализм» одной кнопкой — дальше любой переключатель как хочешь. **Перенос** («Система»,
  внизу): все настройки, цвета и частицы — в один файл и обратно (zenity или kdialog; без них — в домашнюю папку)
  **the settings**: a separate window (`prismshell-settings`): the gear in quick settings, a launcher entry,
  `prismshell ipc settings [section]` and the "configure …" items in object menus, straight at the right section. Sections: look
  and language, hints, screen and idle, lock screen, power, notifications, weather, dashboard, about. Every row explains what it
  does. **Everything optional can be turned off**: key hints (letters on buttons, lines at the bottom of popups, shortcuts in
  menus), confirming logout / restart / power off, the double press for fullscreen windows, what the lock screen shows
  (notifications, music, weather, the desktop snapshot), locking before sleep, "keep awake" on a low battery.
  Shared with the old shell (`settings.json`). **Search** at the top left looks through every section at once (and the
  shortcuts: "super+s"). The **"Keys"** section lists every shortcut from the mango config grouped by meaning (shell, windows,
  pages, sound and brightness, screenshots, apps, system) in a thought-out order: louder / quieter together, close /
  minimise / kill together; one action on several shortcuts is a single row. **Look presets** ("Look", at the top): "calm",
  "retro" or "maximal" in one press, then any switch as you like. **Moving** ("System", at the bottom): every setting, the
  colours and the particles into one file and back (zenity or kdialog; without them, into the home folder)
- **меню питания** — Super+Space, кнопка питания в быстрых настройках, `prismshell ipc power [действие]`: блокировка,
  сон, выход, перезагрузка, выключение. У каждой кнопки буква (L / S / E / R / P — работает и в русской раскладке),
  ←/→ или A/D и Enter, клик мимо — закрыть. То, что закрывает сеанс, спрашивает подтверждение и говорит, что случится
  («закроются окна: 3», «музыка встанет на паузу»); Enter/Y — да, Esc/N — назад. ПКМ по кнопке: гибернация, перезагрузка
  в UEFI, «не гасить экран», «спрашивать подтверждение». Порядок кнопок — `powerOrder` из настроек старого шелла
  **the power menu**: Super+Space, the power button in quick settings, `prismshell ipc power [action]`: lock, sleep, log out,
  restart, power off. Every button has a letter (L / S / E / R / P, works in the Russian layout too), ←/→ or A/D and Enter,
  a click outside closes it. Whatever ends the session asks for confirmation and says what will happen ("3 windows will
  close", "the music will pause"); Enter/Y is yes, Esc/N goes back. Right-click a button: hibernate, restart into UEFI,
  "keep the screen on", "ask for confirmation". The button order is `powerOrder` from the old shell's settings
- **простой** — экраны гаснут и сеанс блокируется по минутам из настроек старого шелла (`idleDim`, `idleLock`);
  плитка «Не гасить» в быстрых настройках: клик — насовсем, ПКМ — на 30 мин / час / 2 часа и «гасить через» чипами;
  `prismshell ipc caffeine [on|off|минуты]`. Видео и игры, которые сами просят не гасить экран, тоже учитываются
  **idle**: the screens go off and the session locks after the minutes from the old shell's settings (`idleDim`, `idleLock`);
  the "Keep awake" tile in quick settings: click for good, right click for 30 min / an hour / 2 hours and "turn off after"
  as chips; `prismshell ipc caffeine [on|off|minutes]`. Videos and games that ask to keep the screen on are respected too
- **виджеты стола** — Ctrl+Super+F, «виджеты (правка)» в меню панели или `prismshell ipc widgets`: протянуть рамку по
  пустому месту (сначала выбрать вид в палитре сверху) → (часы, дата, плеер, кнопка, картинка, таймер, калькулятор, консоль, погода, обзор,
  эквалайзер, система); тянуть за виджет — перенести, за угол — растянуть, со снапом к сетке (12/16/24/32 колонки);
  ПКМ по виджету — меню: «настроить» (вид, подложка (карточка / стекло / без фона), непрозрачность, передний или задний план
  (задний — под частицами), «гаснуть под окнами», «на всех страницах»), «дублировать», «удалить» (или Delete); Esc, клик мимо или «готово» —
  выйти. Список общий со старым шеллом (`widgets.json`)
  **desktop widgets**: Ctrl+Super+F, "widgets (edit)" in the bar menu or `prismshell ipc widgets`: pick a kind in the
  palette on top, then drag a frame over empty space (clock, date, player, button, image, timer, calculator, console, weather, glance, equaliser,
  system); drag a widget to move it, a corner to resize it, snapping to the grid (12/16/24/32 columns); right click on a widget opens its menu: "configure" (the
  kind's options, backing (card / glass / none), opacity, front or back plane (back is under the particles), "fade under
  windows", "on every page"), "duplicate", "remove" (or Delete); Esc, a click outside or "done" leaves. The list is shared with the
  old shell (`widgets.json`)
- **консоль** — виджет-мини-консоль: пишешь любую команду, вывод (вместе с ошибками) идёт строками снизу вверх, колесо
  листает назад. Вместо приглашения просто `>`, а не в домашней папке — путь: `~/Downloads >`. `cd` и `clear` свои;
  кнопка-корзина стирает всё и возвращает в `~`, крестик (пока команда идёт) её останавливает. Это не терминал:
  интерактивные программы (vim, htop, ssh с паролем) здесь не запустятся — для них kitty
  **the console**: a mini-console widget: type any command, its output (errors included) runs in lines from the bottom up,
  the wheel scrolls back. Instead of a prompt there's just `>`, and outside home the path: `~/Downloads >`. `cd` and `clear`
  are built in; the bin button wipes everything and goes back to `~`, the cross (while a command runs) stops it. It isn't a
  terminal: interactive programs (vim, htop, ssh with a password) won't run here, that's what kitty is for
- язык и палитра подхватываются из настроек старого шелла на лету / language and palette are picked up live from the old shell's settings

## Значки / Icons

Все значки — svg из `assets/icons` (встроены в шелл). Свой значок кладётся в `~/.config/prismshell/icons/<имя>.svg` с тем
же именем и заменяет встроенный (при следующем запуске). Значок одноцветный: шелл красит его сам, важна только форма.
All icons are svgs from `assets/icons` (built into the shell). Your own icon goes into `~/.config/prismshell/icons/<name>.svg`
under the same name and replaces the built-in one (on the next start). An icon is one-coloured: the shell tints it, only the
shape matters.

Значки программ и файлов — из темы GTK. Своя тема — **nyacoins** (`nyacoins/`, на основе Zafiro, без него — Qogir): файлы —
лист с ретро-символом (кассета, кинокамера, дискета), ROM-игры — картридж, а папки и файлы шелл перекрашивает в палитру при
каждой смене обоев («Вид → цвета и обои»).
App and file icons come from the GTK theme. Our own theme is **nyacoins** (on Zafiro, or Qogir without it): files are a sheet with
a retro symbol (cassette, film camera, floppy), ROM games a cartridge, and the shell repaints folders and files with the palette on
every wallpaper change ("Look → colours and wallpaper").

## Шрифт / Font

Шрифт интерфейса по умолчанию — **PrismFont** неко (переменный, прямой и курсив); ниже — моноширинный **Prismspace Type**
(`assets/fonts`): моноширинная печатная машинка (засечки-плиты, прямые
линии, полная кириллица), знаки жирнее букв, без лигатур, внутри ~10 600 значков Nerd Fonts. Символы, которые должны
рисоваться цветными эмодзи, из шрифта убраны — их рисует шрифт эмодзи. Шелл сам ставит шрифт в
`~/.local/share/fonts/prismshell` при запуске. Другой шрифт — Настройки → Текст и язык. Пересобрать — `tools/font/build.sh`.
Для телефона — `assets/fonts/phone`: там нет значков Nerd и всех символов, у которых есть вид эмодзи (Android берёт символ
из первого шрифта, где он есть, и вместо ❤ выходило наше чёрно-белое сердечко); оставлены только те, что есть и в Roboto.
The default font is our own **Prismspace Type** (`assets/fonts`): a monospace typewriter (slab serifs, straight lines, full
Cyrillic), symbols bolder than letters, no ligatures, ~10,600 Nerd Fonts icons inside. Characters meant to be colour emoji are
removed from the font, the emoji font draws them. The shell installs the font into `~/.local/share/fonts/prismshell` at start.
Another font: Settings → Text and language. To rebuild: `tools/font/build.sh`.
For the phone: `assets/fonts/phone`, without the Nerd icons and every character that has an emoji form (Android takes a
character from the first font that has it, and ❤ came out as our black-and-white heart); only the ones Roboto has are kept.

## Запуск / Running

Проще всего — `prism.sh` (лежит и в архиве, и отдельно): один раз положи его в `~`, дальше просто скачивай
`prismshell-rs.zip` в загрузки и запускай скрипт — он сам распакует, соберёт и поставит. Исходники живут в
`~/.local/src/prismshell-rs`, папка сборки сохраняется, поэтому повторные сборки быстрые.
The easiest way is `prism.sh` (in the archive and separately): put it in `~` once, then just download
`prismshell-rs.zip` into Downloads and run the script; it unpacks, builds and installs by itself. The sources live in
`~/.local/src/prismshell-rs`, the build folder is kept, so repeat builds are fast.

```sh
sh ~/prism.sh          # обновить и собрать / update and build
sh ~/prism.sh --run    # + запустить новый шелл вместо старого / + start the new shell instead of the old one
sh ~/prism.sh --back   # вернуть старый шелл / bring the old shell back
```

Вручную, из распакованной папки / by hand, from the unpacked folder:

```sh
sh build.sh          # собрать и поставить в ~/.local/bin/prismshell / build and install
sh build.sh --run    # + остановить Quickshell и запустить новый / + stop Quickshell and start the new one
```

Первая сборка — несколько минут, потом секунды. Журнал: `$XDG_RUNTIME_DIR/prismshell.log`. Что-то лагает —
`AMANE_FRAMES=1 prismshell` пишет в журнал время каждого кадра каждого окна (`view` — сборка вида, `draw` — раскладка,
`gpu` — видеокарта, `gap` — сколько прошло с прошлого кадра): видно, какое окно и на каком шаге тормозит.
The first build takes a few minutes, later ones seconds. Log: `$XDG_RUNTIME_DIR/prismshell.log`. Something lags:
`AMANE_FRAMES=1 prismshell` logs every frame of every window (`view`, `draw`, `gpu`, `gap` since the last frame), which shows
which window stalls and at which step.

Самопроверка / the self-test: `prismshell selftest` сам открывает части шелла по очереди, после каждой смотрит, жив ли шелл и
mango, не растут ли файлы и память, что нового в журналах, и снимает экран; потом гоняет открыть-закрыть на утечки и пишет
минутный замер. Итог — архив `~/prismshell-selftest-<время>.tar.gz`. Ключи: `--no-shots`, `--no-perf`, `--lock`, `--record`,
`--quick`, `--stress N`. / opens the shell's parts one by one, checks after each that the shell and mango are alive, that open
files and memory don't grow, what's new in the logs, and takes a screenshot; then open-close loops for leaks and a one-minute
profile. The result is an archive in `~`.

Файлы / Files: свой файловый менеджер — `prismshell ipc files [путь]`, Super+D (Nemo — если выбран в «Система →
Приложения»). / our own file manager: `prismshell ipc files [path]`, Super+D (Nemo if chosen in the settings).

Вернуть старый шелл / back to the old shell:

```sh
pkill -x prismshell; qs -c nyashell -d
```

## Горячие клавиши mango / mango hotkeys

Все сочетания старого шелла работают и с новым (см. «Переход»). Команды шелла: `prismshell ipc launcher | dashboard |
clipboard | monitor | wallpaper | settings [раздел] | power [действие] | lock | logout | music […] | open wifi|bt|audio|notifs|power |
osd volume_up|volume_down|mute|mic|brightness_up|brightness_down | pages prev|next | shot full|area | record full|area [audio] |
lang | layout | dnd | caffeine […] | close | kill | restart | wave` (`wave` — показать гашение экрана / show the screen-off fade).
Every old-shell shortcut works with the new one too (see "Switching over"). The shell's commands are listed above.

**Полноэкранное окно (игра, видео) закрывается только двойным быстрым нажатием**: первое показывает подсказку
«Alt+Q ещё раз — закрыть …», второе в течение секунды закрывает. Случайный Alt+Q в игре больше не стоит прогресса.
Логика живёт в шелле, а не в клавише, так что работает с любым сочетанием, на которое переназначишь.
**A fullscreen window (a game, a video) closes only on a quick double press**: the first shows a hint
"Alt+Q again to close …", the second within a second closes it. A stray Alt+Q in a game no longer costs progress.
The logic lives in the shell, not the key, so it works with whatever shortcut you remap it to.

Окна менеджеров плавающие по правилу (уже есть в `config.conf` из nyash) / the manager windows float by a rule (already in nyash's `config.conf`):

```
windowrule=appid:^prismshell-(wifi|bt|audio|notifs|power)$,isfloating:1,width:760,height:560
```

## Устройство / Layout

`src/theme.rs` палитра и настройки · `bar.rs` панель · `frame.rs` рамка · `wallpaper.rs` обои · `popup.rs` общая карточка ·
`launcher.rs` / `clipboard.rs` · `tray.rs` SNI + dbusmenu · `menu.rs` детали меню · `objects.rs` меню всех объектов · `binds.rs` хоткеи из mango · `apps.rs` менеджеры-окна · `mango.rs` окна и раскладка · `osd.rs` · `notif.rs` · `state.rs` общее состояние · `ui.rs` значки, кнопки, растущее поле ·
`kit.rs` плотные детали менеджеров · `qs.rs` быстрые настройки и менеджеры · `barpop.rs` окошко из панели · `sysmon.rs` монитор системы · `picker.rs` выбор обоев · `palette.rs` цвета из обоев · `polkit.rs` окно пароля · `mangocfg.rs` настройки в конфиге mango и перевод сочетаний · `motion.rs` кривые анимаций ·
`lock.rs` экран блокировки и сон · `idle.rs` простой и «не гасить» · `toast.rs` подсказки поверх всего · `powermenu.rs` меню питания · `settings.rs` настройки · `keys.rs` сочетания клавиш · `mpd.rs` MPD · `music.rs` «Музыка» и «Плеер» · `scripts/` скрипты MPD, скриншоты, запись, данные приложений (вшиты в бинарник) ·
`desk.rs` виджеты стола и их правка · `desk_w.rs` сами виджеты · `calc.rs` счёт · `particles.rs` частицы · `visualizer.rs` визуализатор ·
`l10n.rs` RU/EN · `amane/` движок с нашими правками (см. `amane/NYAPATCHES.md`).
`src/theme.rs` palette and settings · `bar.rs` the bar · `frame.rs` the frame · `wallpaper.rs` the wallpaper · `popup.rs` the shared card ·
`launcher.rs` / `clipboard.rs` · `tray.rs` SNI + dbusmenu · `menu.rs` menu parts · `objects.rs` every object's menu · `binds.rs` hotkeys from mango · `apps.rs` manager windows · `mango.rs` windows and the layout · `osd.rs` · `notif.rs` · `state.rs` shared state · `ui.rs` icons, buttons, the growing field ·
`desk.rs` desktop widgets and editing them · `desk_w.rs` the widgets themselves · `calc.rs` arithmetic · `particles.rs` particles · `visualizer.rs` the visualiser ·
`l10n.rs` RU/EN · `amane/` the engine with our changes (see `amane/NYAPATCHES.md`).

Кому спасибо — `CREDITS.md`. Договор объекта и карта связей — `docs/dev/SYSTEM.md`; что добавить по нему — `docs/dev/TODO-system.md`; планы переезда — `docs/dev/ROADMAP.md`.
The object contract and the link map: `docs/dev/SYSTEM.md`; what to add by it: `docs/dev/TODO-system.md`; the move plan: `docs/dev/ROADMAP.md`.
