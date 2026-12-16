# PrismShell

A Wayland desktop shell written in Rust for the [mango](https://github.com/mangowm/mango) compositor.
It is built on Amane, a small GPU UI toolkit that ships inside this repo.
One visual style throughout (Material 3 Expressive with our own twists), real blur, and settings for almost everything.

Шелл для Wayland на Rust, под композитор mango. Русский — [ниже](#по-русски).

> **Status: early, personal project.** It's developed and tested on one Intel laptop (Arch/EndeavourOS).
> Expect rough edges, and please open an issue with your log (see below) if something breaks.

<!-- screenshots: put images into docs/screenshots/ and link them here -->
<!-- ![desktop](docs/screenshots/desktop.png) -->

![desktop](docs/screenshots/1.png)
![settings](docs/screenshots/2.png)
![player](docs/screenshots/3.png)
![dashboard](docs/screenshots/4.png)
![QS](docs/screenshots/5.png)
![WiFi](docs/screenshots/6.png)
![menu](docs/screenshots/7.png)

## What's inside

- **Frame and bar:** a screen frame with a bottom bar, workspaces, tray, system monitor and clock.
- **Popups from the bar:** quick settings, network, Bluetooth, sound, notifications and power.
- **Board** (Super+S): player, weather, calendar and more.
- **Launcher** (Super) with search, a grid and categories, plus a clipboard history with image and video previews (Super+V).
- **Desktop widgets** with an editor: clock, player, weather, timer, console, notes, equaliser and others.
- **Wallpapers:** a picker with a circular transition, and an accent colour taken from the wallpaper. Theme switching uses the same circle.
- **Lock and login:** a lock screen, and its own login screen (greetd) that replaces sddm/gdm/lightdm if you want.
- **Music:** an MPD player with generated covers and an audio visualiser (cava).
- **Own look:** its own icons, font and cursor.
- **Patched mango:** blur for the shell's glass, animations and window rules (`patch/prismpatch.diff`).

## Requirements

- Arch Linux or a derivative: EndeavourOS, CachyOS, Manjaro…
- A GPU with Vulkan (Intel, AMD; NVIDIA untested).
- About 3 GB of disk for the build and 10–20 minutes for the first build.

## Install

```sh
git clone https://github.com/K2nek1ken/prismshell.git
cd prismshell
bash install.sh
```

The script installs the missing packages, builds the patched mango (into `/usr/local`) and the shell (into `~/.local/bin`).
If you have no mango config yet, it writes one to `~/.config/mango/config.conf`.
At the end it asks whether to replace your login screen. Then log out and choose **mango**.

| Command | What it does |
|---|---|
| `bash install.sh --update` | `git pull` and rebuild |
| `bash install.sh --no-greeter` | install without touching the login screen |
| `bash install.sh --greeter-back` | bring your previous login screen back |
| `bash install.sh --uninstall` | remove the shell (mango and configs stay) |

If the login screen ever fails: press Ctrl+Alt+F2, log in, and run `bash install.sh --greeter-back`.

## Keys (defaults)

| Keys | Action |
|---|---|
| Super | launcher |
| Super+S | board |
| Super+I | settings |
| Super+V | clipboard |
| Super+L | lock |
| Super+Space | power menu |
| Super+M | music |
| Alt+Q | close window |
| Print / Shift+Print | screenshot / area |

All of them can be changed in Settings → Keys.
The shell can be driven from scripts too: `prismshell ipc launcher | dashboard | settings | lock | …`.

## When something goes wrong

- The log is `$XDG_RUNTIME_DIR/prismshell.log`.
- `prismshell selftest` opens the shell's parts one by one and packs logs and screenshots into `~/prismshell-selftest-*.tar.gz`.
  Attach that to an issue.
- `AMANE_FRAMES=1 prismshell` logs the time of every frame, which shows where it lags.

## По-русски

PrismShell — шелл для Wayland на Rust (тулкит Аманэ лежит в репозитории), под композитор mango.

Установка:

```sh
git clone https://github.com/K2nek1ken/prismshell.git && cd prismshell && bash install.sh
```

Скрипт ставит недостающие пакеты, собирает mango с нашим патчем и сам шелл. Если конфига mango ещё нет, он кладёт стартовый.
В конце спросит, менять ли экран входа. Потом выйди из сеанса и выбери **mango**.

- Обновить: `bash install.sh --update`.
- Вернуть прежний экран входа: `bash install.sh --greeter-back`.
- Если экран входа не встал: Ctrl+Alt+F2, войти в консоль и выполнить то же самое.
- Журнал: `$XDG_RUNTIME_DIR/prismshell.log`.

История изменений — в [docs/CHANGELOG.md](docs/CHANGELOG.md), заметки разработки — в [docs/dev/](docs/dev/).

## Credits and license

See [CREDITS.md](CREDITS.md). The shell is MIT, and parts under other licenses are listed in [LICENSE](LICENSE).
