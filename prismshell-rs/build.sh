#!/bin/sh
# сборка и установка prismshell (Аманэ/Rust) в ~/.local/bin/prismshell
#   sh build.sh          — собрать и поставить
#   sh build.sh --run    — собрать, остановить старый шелл (Quickshell) и запустить новый
# builds and installs prismshell (Amane/Rust) into ~/.local/bin/prismshell
#   sh build.sh          — build and install
#   sh build.sh --run    — build, stop the old shell (Quickshell) and start the new one
set -e
cd "$(dirname "$0")"

ok()   { printf '\033[35m♡\033[0m %s\n' "$*"; }
die()  { printf '\033[31m✗\033[0m %s\n' "$*"; exit 1; }

# Rust и системные библиотеки для сборки / Rust and the system libraries for the build
need=""
command -v cargo >/dev/null || need="$need rust"
pkg-config --exists xkbcommon 2>/dev/null || need="$need libxkbcommon"
pkg-config --exists wayland-client 2>/dev/null || need="$need wayland"
pkg-config --exists libpulse 2>/dev/null || need="$need libpulse"
pkg-config --exists fontconfig 2>/dev/null || need="$need fontconfig"
[ -n "$need" ] && { ok "ставлю:$need"; sudo pacman -S --needed --noconfirm $need base-devel pkgconf || die "не поставились пакеты"; }
# буфер обмена — cliphist (тот же, что у старого шелла) / the clipboard is cliphist (the same as the old shell's)
command -v cliphist >/dev/null || sudo pacman -S --needed --noconfirm cliphist wl-clipboard || true
# QR-код сети для телефона (в настройках сети) / a network QR code for a phone (in the network settings)
command -v qrencode >/dev/null || sudo pacman -S --needed --noconfirm qrencode || true

# первая сборка — несколько минут (собирается Аманэ и всё под ним), дальше — секунды
# the first build takes a few minutes (Amane and everything under it), after that seconds
ok "собираю (первый раз — несколько минут)…"
cargo build --release || die "сборка упала — пришли вывод выше"
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/prismshell "$HOME/.local/bin/prismshell"
# старое имя — ссылка на новое: старые бинды mango, скрипты и привычка набирать nyashell продолжают работать; шелл сам
# переводит конфиг mango на новое имя при запуске
# the old name is a link to the new one: old mango binds, scripts and the habit of typing nyashell keep working; the shell
# moves the mango config to the new name itself at start
ln -sfn prismshell "$HOME/.local/bin/nyashell"
ok "готово: $HOME/.local/bin/prismshell (и ссылка nyashell → prismshell)"
# установщик — рядом с домом, как раньше nyars.sh / the installer next to home, as nyars.sh used to be
# через новый файл и mv: bash дочитывает работающий скрипт по ходу, и перезапись на месте сбила бы его
# through a new file and mv: bash reads a running script as it goes, and overwriting it in place would derail it
put() { cp "$1" "$2.new" && mv -f "$2.new" "$2"; }
[ -f prism.sh ] && ! cmp -s prism.sh "$HOME/prism.sh" && put prism.sh "$HOME/prism.sh" && ok "установщик: ~/prism.sh (nyars.sh теперь зовёт его)"
[ -f nyars.sh ] && ! cmp -s nyars.sh "$HOME/nyars.sh" && put nyars.sh "$HOME/nyars.sh"

# менеджеры — отдельные приложения: ярлыки в меню приложений (и значки в таскбаре по их app_id)
# managers are separate apps: launcher entries (and taskbar icons by their app_id)
apps="$HOME/.local/share/applications"
mkdir -p "$apps"
# ярлыки со старым app_id / launcher entries with the old app_id
rm -f "$apps"/nyashell-*.desktop
entry() { # id, имя RU, имя EN, значок, команда ipc / id, RU name, EN name, icon, the ipc command
    printf '%s\n' "[Desktop Entry]" "Type=Application" "Name=$3" "Name[ru]=$2" \
        "Exec=$HOME/.local/bin/prismshell ipc $5" "Icon=$4" "StartupWMClass=$1" "Categories=Settings;System;" \
        > "$apps/$1.desktop"
}
entry prismshell-wifi "Сеть" "Network" network-wireless "open wifi"
entry prismshell-bt "Bluetooth" "Bluetooth" bluetooth "open bt"
entry prismshell-audio "Звук" "Sound" audio-volume-high "open audio"
entry prismshell-notifs "Уведомления" "Notifications" preferences-system-notifications "open notifs"
entry prismshell-power "Питание" "Power" battery "open power"
entry prismshell-settings "Настройки PrismShell" "PrismShell settings" preferences-system settings
entry prismshell-music "Музыка" "Music" audio-x-generic music
ok "ярлыки менеджеров: $apps/prismshell-*.desktop"

if [ "${1:-}" = "--run" ]; then
    # два шелла сразу — две панели и две рамки; старый останавливаем
    # two shells at once means two bars and two frames, so the old one is stopped
    pkill -x quickshell 2>/dev/null || true
    pkill -x qs 2>/dev/null || true
    pkill -x prismshell 2>/dev/null || true
    pkill -x nyashell 2>/dev/null || true
    # «запускать новый» — снять метку возврата на старый / "start the new one": drop the go-back-to-old marker
    rm -f "$HOME/.config/prismshell/use-qs"
    sleep 0.3
    setsid -f "$HOME/.local/bin/prismshell" >"${XDG_RUNTIME_DIR:-/tmp}/prismshell.log" 2>&1 < /dev/null
    ok "запущен; журнал: ${XDG_RUNTIME_DIR:-/tmp}/prismshell.log"
    ok "вернуть старый шелл: sh ~/prism.sh --back (или / or: touch ~/.config/prismshell/use-qs)"
fi
