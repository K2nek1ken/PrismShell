#!/usr/bin/env bash
# prism.sh (раньше nyars.sh) — берёт свежий prismshell-rs*.zip (или старый nyashell-rs*.zip) из загрузок, обновляет исходники в ~/.local/src/prismshell-rs,
# собирает, ставит в ~/.local/bin/prismshell и удаляет архив. Папка сборки (target/) между обновлениями сохраняется,
# поэтому долгая только первая сборка — дальше пересобирается лишь то, что поменялось
#   sh ~/prism.sh          — обновить и собрать
#   sh ~/prism.sh --run    — то же + остановить старый шелл (Quickshell) и запустить новый
#   sh ~/prism.sh --back   — вернуть старый шелл (ничего не собирает)
#   sh ~/prism.sh --mango  — собрать патченный mango 0.19.14 (патч — patch/prismpatch.diff из архива; вместо sh ~/nyash.sh --build)
#   sh ~/prism.sh --drop-qs — удалить старый шелл на Quickshell (с вопросом и резервной копией)
#   sh ~/prism.sh --greeter — экран входа PrismShell вместо nyagreet (greetd; старый конфиг — в копию)
#   sh ~/prism.sh --greeter-back — вернуть прежний экран входа
# prism.sh (formerly nyars.sh) takes the newest prismshell-rs*.zip (or an old nyashell-rs*.zip) from Downloads, updates the sources in ~/.local/src/prismshell-rs,
# builds, installs into ~/.local/bin/prismshell and deletes the archive. The build folder (target/) is kept between updates,
# so only the first build is long; after that only what changed is rebuilt
#   sh ~/prism.sh          — update and build
#   sh ~/prism.sh --run    — same + stop the old shell (Quickshell) and start the new one
#   sh ~/prism.sh --back   — bring the old shell back (builds nothing)
#   sh ~/prism.sh --mango  — build the patched mango 0.19.14 (the patch is patch/prismpatch.diff from the archive; instead of nyash.sh --build)
#   sh ~/prism.sh --drop-qs — remove the old Quickshell shell (with a question and a backup)
[ -z "${BASH_VERSION:-}" ] && exec bash "$0" "$@"
set -uo pipefail

ok()   { printf '\e[35m♡\e[0m %s\n' "$*"; }
warn() { printf '\e[33m!\e[0m %s\n' "$*"; }
die()  { printf '\e[31m✗\e[0m %s\n' "$*"; exit 1; }

# PRISM_SRC — папка с исходниками из git (install.sh из клона): тогда архивы из загрузок не нужны
# PRISM_SRC is a source folder from git (install.sh from a clone): then no archives from Downloads are needed
SRC=${PRISM_SRC:-$HOME/.local/src/prismshell-rs}
# исходники лежали под старым именем — переносим вместе с target/ (иначе первая сборка снова на несколько минут)
# the sources lived under the old name: move them along with target/ (or the first build takes minutes again)
[ -z "${PRISM_SRC:-}" ] && [ -d ~/.local/src/nyashell-rs ] && [ ! -e "$SRC" ] && mv ~/.local/src/nyashell-rs "$SRC"
LOG="${XDG_RUNTIME_DIR:-/tmp}/prismshell.log"

if [ "${1:-}" = "--back" ]; then
    [ -d ~/.config/quickshell/nyashell ] && command -v qs >/dev/null || die "старого шелла больше нет (удалён --drop-qs) / the old shell is gone"
    pkill -x prismshell 2>/dev/null
    pkill -x nyashell 2>/dev/null
    # и при следующем входе — тоже старый / and the old one at the next login too
    mkdir -p ~/.config/prismshell && : > ~/.config/prismshell/use-qs
    sleep 0.3
    setsid qs -c nyashell -d >/dev/null 2>&1 < /dev/null &
    ok "старый шелл запущен / the old shell is running"
    exit 0
fi

DL=$(xdg-user-dir DOWNLOAD 2>/dev/null)
for d in "$DL" ~/Загрузки ~/Downloads; do [ -n "$d" ] && [ -d "$d" ] && { DL=$d; break; }; done
[ -d "$DL" ] || [ -n "${PRISM_SRC:-}" ] || die "не нашла папку загрузок / no Downloads folder"
newest() { find "$DL" -maxdepth 1 -type f -iname "$1" -printf '%T@ %p\n' 2>/dev/null | sort -rn | head -1 | cut -d' ' -f2-; }

# ─── пакет из AUR (как в nyash.sh): paru, а если AUR недоступен — тот же PKGBUILD с зеркала AUR на GitHub ───
# ─── an AUR package (as in nyash.sh): paru, and if the AUR is down, the same PKGBUILD from the AUR mirror on GitHub ───
from_mirror() {
    local t r=1
    warn "AUR не ответил — беру $1 с зеркала AUR на GitHub"
    t=$(mktemp -d) || return 1
    if git clone -q --depth 1 -b "$1" https://github.com/archlinux/aur.git "$t/$1" 2>/dev/null && [ -f "$t/$1/PKGBUILD" ]; then
        (cd "$t/$1" && makepkg -si --needed --noconfirm) && r=0
    fi
    rm -rf "$t"; return $r
}
aur() {
    pacman -T "$1" >/dev/null 2>&1 && return 0
    if command -v paru >/dev/null && paru -S --needed --noconfirm --skipreview "$1"; then return 0; fi
    pacman -Qq "$1" >/dev/null 2>&1 && return 0
    from_mirror "$1"
}

# ─── патченный mango: 0.19.14 + patch/prismpatch.diff (старый патч на 0.17 — patch/nyapatch.diff, больше не собирается) ───
# ─── the patched mango: 0.19.14 + patch/prismpatch.diff (the old 0.17 patch, patch/nyapatch.diff, is no longer built) ───
# коммит, на котором проверен патч (тег 0.19.14) / the commit the patch is checked on (tag 0.19.14)
MANGO_PIN=35f232827bffc742786c8e845299112491d5b58e
# scenefx (ей mango рисует размытие и тени) — тег 0.5 + patch/scenefx-prism.diff: эффекты размытия влиты в последний проход,
# настоящее размытие с 2+ проходами останавливается на половине размера. Собирается статически в ~/.cache/prismshell/scenefx и
# вшивается в mango; системный пакет scenefx не трогается
# / scenefx (mango draws blur and shadows with it): tag 0.5 + patch/scenefx-prism.diff, built static into ~/.cache and linked
# into mango; the system scenefx package is left alone
SCENEFX_PIN=37ccd723bef49e6891156ffafce8f549f01446cc
# печатает путь pkg-config патченной scenefx (пусто — не вышло, тогда mango берёт системную)
# prints the patched scenefx's pkg-config dir (empty when it failed: mango then takes the system one)
build_scenefx() {
    local STATE=~/.cache/prismshell P="$SRC/patch/scenefx-prism.diff" S=~/.cache/prismshell/scenefx-src
    local PREFIX="$STATE/scenefx" stamp
    [ -f "$P" ] || return 0
    stamp="$SCENEFX_PIN $(sha256sum "$P" | cut -c1-16)"
    if [ "$(cat "$STATE/scenefx.built" 2>/dev/null)" = "$stamp" ] && [ -f "$PREFIX/lib/pkgconfig/scenefx-0.5.pc" ]; then
        echo "$PREFIX/lib/pkgconfig"; return 0
    fi
    [ -d "$S/.git" ] || git clone --quiet https://github.com/wlrfx/scenefx "$S" >&2 || { warn "не склонировалась scenefx — mango будет со старым размытием" >&2; return 0; }
    (
        cd "$S" || exit 1
        git checkout -- . 2>/dev/null; git clean -fdxq 2>/dev/null
        git fetch --quiet --tags origin 2>/dev/null
        git checkout --quiet "$SCENEFX_PIN" || exit 1
        git apply "$P" || exit 1
        meson setup build --prefix="$PREFIX" --libdir=lib -Ddefault_library=static -Dexamples=false >/dev/null || exit 1
        ninja -C build install >"$STATE/scenefx-build.log" 2>&1 || exit 1
    ) || { warn "патченная scenefx не собралась (журнал: $STATE/scenefx-build.log) — mango будет со старым размытием" >&2; return 0; }
    echo "$stamp" > "$STATE/scenefx.built"
    echo "$PREFIX/lib/pkgconfig"
}
build_mango() {
    local STATE=~/.cache/prismshell P="$SRC/patch/prismpatch.diff"
    mkdir -p "$STATE"
    [ -f "$P" ] || die "в исходниках нет patch/prismpatch.diff / no patch in the sources"
    for p in mangowm mangowm-git mangowc mangowc-git; do
        pacman -Qq "$p" >/dev/null 2>&1 && warn "стоит пакет $p — он не нужен (наш mango в /usr/local). Убрать: sudo pacman -Rns $p"
    done
    local MDEPS="base-devel git meson ninja pkgconf cmake wayland-protocols wayland libinput libxkbcommon libdrm pixman pcre2 cjson pango libxcb xcb-util-wm xorg-xwayland hwdata seatd libdisplay-info libliftoff libglvnd wlroots0.20 scenefx"
    local need="" d repo="" aurl=""
    for d in $MDEPS; do
        [ "$d" = scenefx ] && pacman -T scenefx0.5 >/dev/null 2>&1 && continue
        pacman -T "$d" >/dev/null 2>&1 || need="$need $d"
    done
    if [ -n "$need" ]; then
        for d in $need; do if pacman -Si "$d" >/dev/null 2>&1; then repo="$repo $d"; else aurl="$aurl $d"; fi; done
        # shellcheck disable=SC2086
        [ -n "$repo" ] && { sudo pacman -S --needed --noconfirm $repo || die "не поставились зависимости сборки:$repo"; }
        for d in $aurl; do aur "$d" || die "не поставилась зависимость сборки $d"; done
    fi
    [ -d ~/mango/.git ] || git clone https://github.com/mangowm/mango ~/mango || die "не склонировался mango"
    if [ -n "$(find ~/mango ! -user "$(id -un)" -print -quit 2>/dev/null)" ]; then
        sudo chown -R "$(id -u):$(id -g)" ~/mango || die "не удалось вернуть права на ~/mango"
    fi
    local SFX; SFX=$(build_scenefx)
    [ -n "$SFX" ] && ok "scenefx с быстрым размытием собрана / patched scenefx built"
    local BUILT="$MANGO_PIN${SFX:+ $(cat "$STATE/scenefx.built")}"
    (
        cd ~/mango || exit 1
        git checkout -- . 2>/dev/null
        git clean -fdq -e build 2>/dev/null
        git fetch --quiet --tags origin || warn "git fetch не прошёл, собираю что есть"
        git checkout --quiet "$MANGO_PIN" || die "не нашла коммит mango $MANGO_PIN (0.19.14)"
        git apply --check "$P" 2>/dev/null || die "патч не ложится на mango 0.19.14 — проверь: cd ~/mango && git apply --check $P"
        git apply "$P" || die "патч не наложился"
        # другая версия mango — сборку с нуля, иначе meson путается в старом кэше
        # another mango version: build from scratch, otherwise meson trips over the old cache
        # (и другая scenefx — тоже: meson помнит, какую нашёл / and another scenefx too: meson remembers which one it found)
        [ "$(cat "$STATE/mango.built" 2>/dev/null)" = "$BUILT" ] || rm -rf build
        [ -n "$SFX" ] && export PKG_CONFIG_PATH="$SFX${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
        if [ -d build ]; then meson setup --reconfigure build -Dprefix=/usr/local >/dev/null
        else meson setup build -Dprefix=/usr/local >/dev/null; fi || die "meson упал — пришли вывод: cd ~/mango && meson setup build"
        ninja -C build 2>&1 | tee "$STATE/mango-build.log"; [ "${PIPESTATUS[0]}" = 0 ] || die "mango не собрался — пришли мне файл $STATE/mango-build.log"
        build/mango -v >/dev/null 2>&1 || die "mango собрался, но не запускается — пришли вывод: ~/mango/build/mango -v"
        sudo ninja -C build install >/dev/null || die "установка упала"
        echo "$BUILT" > "$STATE/mango.built"
        sudo chown -R "$(id -u):$(id -g)" ~/mango
    ) || exit 1
    cp "$P" "$STATE/applied.diff"
    ok "mango пересобран: $(command -v mango) / mango rebuilt"
    warn "новый mango заработает после перезахода в сессию / the new mango works after logging in again"
    # конфиг переводить не нужно: шелл сам переведёт его на язык 0.19 при первом запуске с новым mango (копия — *.before-0.19)
    # no need to convert the config: the shell does it for 0.19 itself on the first start with the new mango (a copy: *.before-0.19)
    ok "конфиг mango шелл переведёт сам после перезахода (копия: ~/.config/mango/config.conf.before-0.19)"
}

# ─── удалить старый шелл на Quickshell / remove the old Quickshell shell ───
drop_qs() {
    local OLD=~/.config/quickshell/nyashell NEW=~/.config/prismshell CONF=~/.config/mango/config.conf
    [ -x ~/.local/bin/prismshell ] || die "новый шелл ещё не стоит — сначала: sh ~/prism.sh / the new shell isn't installed yet"
    local greeter_qs=0
    grep -qs nyagreet /etc/greetd/config.toml && greeter_qs=1
    echo
    ok "что будет сделано / what will be done:"
    echo "  1) настройки старого шелла скопируются в $NEW, если их там ещё нет / settings copied over if missing"
    echo "  2) папка $OLD — в архив ~/.cache/prismshell/ и удаляется / archived and removed"
    echo "  3) в конфиге mango убираются запасные вызовы старого шелла (копия — config.conf.bak-qs) / old-shell fallbacks removed"
    if [ "$greeter_qs" = 1 ]; then
        echo "  4) пакет quickshell ОСТАЁТСЯ: на нём твой экран входа (nyagreet) / quickshell STAYS: your login screen runs on it"
    else
        echo "  4) пакет quickshell — удалить спрошу отдельно / I'll ask separately about removing the quickshell package"
    fi
    printf "\nудалить старый шелл? / remove the old shell? [y/N] "
    local a; read -r a
    case "$a" in y|Y|д|Д|yes|да) ;; *) ok "ничего не тронуто / nothing touched"; exit 0 ;; esac

    # 1) данные — тот же список, что у самого шелла (theme.rs, DATA_FILES) / the data: the same list as the shell's own
    mkdir -p "$NEW"
    if [ ! -f "$NEW/settings.json" ] && [ -d "$OLD" ]; then
        for f in settings.json favorites.json favorites-layout.json usage.json pinned.json layouts.json session.json \
                 palette.json accent.txt wallpaper.txt particles.txt widgets.json; do
            [ -f "$OLD/$f" ] && [ ! -e "$NEW/$f" ] && cp "$OLD/$f" "$NEW/$f"
        done
        ok "настройки скопированы в $NEW / settings copied"
    fi
    # 2) старый шелл остановить, папку — в архив и удалить / stop the old shell, archive its folder and remove it
    # только сам процесс qs/quickshell с «-c nyashell» (pkill -f задел бы и всё, где эта строка просто встречается)
    # only the qs/quickshell process itself with "-c nyashell" (pkill -f would also hit anything merely containing that text)
    for p in $(pgrep -x qs; pgrep -x quickshell); do
        tr '\0' ' ' < "/proc/$p/cmdline" 2>/dev/null | grep -q -- "-c nyashell" && kill "$p" 2>/dev/null
    done
    if [ -d "$OLD" ]; then
        mkdir -p ~/.cache/prismshell
        local arc=~/.cache/prismshell/old-qs-shell-$(date +%Y%m%d-%H%M).tar.gz
        tar -czf "$arc" -C ~/.config/quickshell nyashell || die "не удалось сделать архив — ничего не удалено / backup failed, nothing removed"
        rm -rf "$OLD"
        rmdir ~/.config/quickshell 2>/dev/null
        ok "старый шелл удалён, копия: $arc / the old shell removed, backup: $arc"
    fi
    rm -f "$NEW/use-qs"
    # 3) конфиг mango: сочетания — сначала на новый шелл, потом без запасного вызова старого; запуск — только новый
    # 3) the mango config: shortcuts moved to the new shell first, then without the old shell's fallback; start: only the new one
    if [ -f "$CONF" ]; then
        cp "$CONF" "$CONF.bak-qs"
        ~/.local/bin/prismshell migrate-binds 2>/dev/null
        # запасные вызовы старого шелла: в середине строки («… || timeout 3 qs … || mmsg …») и в конце
        # the old shell's fallbacks: mid-line ("… || timeout 3 qs … || mmsg …") and at the end
        sed -i -e 's/ || \(timeout [0-9]* \)\?qs -c nyashell ipc call [^|]* ||/ ||/' \
               -e 's/ || \(timeout [0-9]* \)\?qs -c nyashell ipc call .*$//' \
               -e 's/ || sh \$HOME\/\.config\/quickshell\/prismshell\/.*$//' "$CONF"
        sed -i 's|^exec-once=sh -c .*\.local/bin/prismshell.*exec qs -c nyashell.*$|exec-once=sh -c '"'"'exec "$HOME/.local/bin/prismshell" >"${XDG_RUNTIME_DIR:-/tmp}/prismshell.log" 2>\&1'"'"'|' "$CONF"
        grep -v '^[[:space:]]*#' "$CONF" | grep -q "qs -c nyashell\|quickshell/nyashell" && warn "в $CONF ещё есть упоминания старого шелла — глянь: grep -n 'quickshell/nyashell\|qs -c nyashell' $CONF / old-shell references remain"
        ok "конфиг mango почищен (копия: $CONF.bak-qs) / the mango config cleaned"
    fi
    # 4) пакет / the package
    local pkg=""
    for p in quickshell quickshell-git; do pacman -Qq "$p" >/dev/null 2>&1 && pkg="$p"; done
    if [ -n "$pkg" ] && [ "$greeter_qs" = 0 ]; then
        printf "удалить и пакет %s? / remove the %s package too? [y/N] " "$pkg" "$pkg"
        read -r a
        case "$a" in y|Y|д|Д|yes|да) sudo pacman -Rns --noconfirm "$pkg" && ok "$pkg удалён / removed" ;; *) ok "$pkg оставлен / kept" ;; esac
    elif [ -n "$pkg" ]; then
        warn "$pkg оставлен: на нём экран входа nyagreet / kept: the nyagreet login screen runs on it"
    fi
    ok "готово. ~/nyash.sh ещё нужен для nyamo, экрана входа и дотфайлов (--nyamo, --greeter, --dots); mango теперь: sh ~/prism.sh --mango"
    ok "done. ~/nyash.sh is still needed for nyamo, the login screen and dotfiles; mango is now: sh ~/prism.sh --mango"
}

# удаление старого шелла исходников не требует — сразу / removing the old shell needs no sources: right away
[ "${1:-}" = "--drop-qs" ] && { drop_qs; exit 0; }

# ─── экран входа PrismShell (greetd) / the PrismShell login screen (greetd) ───
# greetd запускает маленький mango с конфигом /etc/prismshell/greeter-mango.conf, в нём — `prismshell greeter`. Программа
# лежит копией в /usr/local/lib/prismshell (до ~/.local/bin пользователю greeter не достать; копия принадлежит root, чтобы
# экран, которому вводят пароль, не мог подменить никто, кроме админа). Тему, обои и аватар шелл в сеансе сам выкладывает в
# /var/lib/prismshell/greeter/<логин>/ (папка — пользователя)
# greetd starts a small mango with /etc/prismshell/greeter-mango.conf running `prismshell greeter`. The program is a copy in
# /usr/local/lib/prismshell (greeter can't reach ~/.local/bin; the copy is root's so nobody but an admin can swap the screen
# people type passwords into). The shell in the session puts the theme, wallpaper and avatar into /var/lib/prismshell/greeter/
GREETER_BIN=/usr/local/lib/prismshell/prismshell-greeter
GREETD_CONF=/etc/greetd/config.toml
# обновить копию программы экрана входа (после сборки) / refresh the login screen's program copy (after a build)
greeter_refresh() {
    [ -x "$GREETER_BIN" ] || return 0
    cmp -s ~/.local/bin/prismshell "$GREETER_BIN" && return 0
    ok "обновляю программу экрана входа (нужен sudo) / updating the login screen program"
    sudo install -m 755 ~/.local/bin/prismshell "$GREETER_BIN" || warn "не обновилась — экран входа остался прежним"
}
install_greeter() {
    [ -x ~/.local/bin/prismshell ] || die "шелл ещё не стоит — сначала: sh ~/prism.sh / the shell isn't installed yet"
    command -v mango >/dev/null || die "нет mango — сначала: sh ~/prism.sh --mango"
    pacman -Qq greetd >/dev/null 2>&1 || { sudo pacman -S --needed --noconfirm greetd || die "не поставился greetd"; }
    local CONF=~/.config/mango/config.conf u; u=$(id -un)
    sudo install -d -m 755 /usr/local/lib/prismshell /etc/prismshell /var/lib/prismshell /var/lib/prismshell/greeter || die "не создались папки"
    sudo install -m 755 ~/.local/bin/prismshell "$GREETER_BIN" || die "не скопировалась программа"
    sudo install -d -m 755 -o "$u" "/var/lib/prismshell/greeter/$u" || die "не создалась /var/lib/prismshell/greeter/$u"
    # запуск: приветствие ушло (сеанс запрошен или оно упало) — гасим и mango, иначе greetd ждёт его вечно
    # the start: the greeter is gone (a session was asked for, or it crashed): stop mango too, or greetd waits for it forever
    # упал дважды подряд — запасной вход текстом (agreety из greetd в kitty), чтобы не остаться без входа совсем
    # crashed twice in a row: a fallback text login (greetd's agreety in kitty) so you're never locked out
    sudo tee /usr/local/lib/prismshell/greeter-run >/dev/null <<EOF2
#!/bin/sh
# prismshell: экран входа внутри mango; ушёл — гасим mango (greetd ждёт его). Упал дважды подряд — запасной вход текстом
# the login screen inside mango; gone: stop mango (greetd waits for it). Crashed twice in a row: a fallback text login
LOG=/tmp/prismshell-greeter.log
CNT=/tmp/prismshell-greeter.crashes
[ -f "\$LOG" ] && [ "\$(wc -c <"\$LOG")" -gt 1000000 ] && : >"\$LOG"
echo "=== \$(date) ===" >>"\$LOG"
# экрану входа скорость не важна: рисуем целиком, без частичной перерисовки (Аманэ 71–72) — меньше нового кода под паролем
# the login screen needs no speed: draw whole frames, no partial redraw (Amane 71–72): less new code under the password
AMANE_FULL=1 RUST_BACKTRACE=1 "$GREETER_BIN" greeter >>"\$LOG" 2>&1
code=\$?
if [ "\$code" -ne 0 ]; then
    n=\$(( \$(cat "\$CNT" 2>/dev/null || echo 0) + 1 )); echo "\$n" >"\$CNT"
    # код больше 128 — убит сигналом (139 — SIGSEGV, 134 — SIGABRT, 143 — SIGTERM) / over 128: killed by a signal
    echo "prismshell greeter вышел с кодом \$code (подряд: \$n)" >>"\$LOG"
    if [ "\$n" -ge 2 ] && command -v agreety >/dev/null && command -v kitty >/dev/null; then
        rm -f "\$CNT"
        kitty --start-as=fullscreen -e agreety --cmd mango
    fi
else
    rm -f "\$CNT"
fi
pkill -TERM -u "\$(id -u)" -x mango
EOF2
    sudo chmod 755 /usr/local/lib/prismshell/greeter-run
    # запуск сеанса: вывод — в ~/.local/state/prismshell/session.log (если сеанс сразу закроется, там будет почему), шина
    # dbus — как у nyagreet / starting the session: output into session.log (if it closes at once, the reason is there), dbus
    # as nyagreet did
    sudo tee /usr/local/lib/prismshell/session.sh >/dev/null <<'EOF3'
#!/bin/sh
# prismshell: сеанс с экрана входа / a session from the login screen
dir="${XDG_STATE_HOME:-$HOME/.local/state}/prismshell"
mkdir -p "$dir"
log="$dir/session.log"
[ -f "$log" ] && mv -f "$log" "$log.old"
echo "=== $(date) · $*" >"$log"
if [ -z "$DBUS_SESSION_BUS_ADDRESS" ]; then
    if [ -n "$XDG_RUNTIME_DIR" ] && [ -S "$XDG_RUNTIME_DIR/bus" ]; then
        export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
    elif command -v dbus-run-session >/dev/null; then
        exec dbus-run-session "$@" >>"$log" 2>&1
    fi
fi
exec "$@" >>"$log" 2>&1
EOF3
    sudo chmod 755 /usr/local/lib/prismshell/session.sh
    # конфиг mango экрана входа: раскладки и мониторы — как у тебя, остальное по умолчанию (язык 0.19: без tagrule и прочего)
    # the login screen's mango config: layouts and monitors as yours, the rest default (0.19 language)
    {
        echo "# prismshell: mango экрана входа (prism.sh --greeter перезаписывает) / the login screen's mango"
        echo "animations=0"
        echo "blur=0"
        echo "shadows=0"
        # чёрный фон до появления экрана входа (неко, 16.12: «видно только акцентный фон») / a black background until the
        # login screen shows (neko, 16 Dec: "only the accent background shows")
        echo "root_color=0x000000ff"
        [ -f "$CONF" ] && grep -E '^[[:space:]]*(xkb_rules_[a-z]+|monitorrule|monitor_rule|repeat_rate|repeat_delay|numlockon|tap_to_click|natural_scrolling|cursor_size)[[:space:]]*=' "$CONF"
        echo "cursor_theme=Prism"
    } | sudo tee /etc/prismshell/greeter-mango.conf >/dev/null
    # mango сам проверяет конфиг (-p); не прошёл — оставляем только раскладки (ошибка конфига висела бы плашкой поверх входа)
    # mango checks the config itself (-p); if it fails, keep only the layouts (a config error would hang as a banner over the login)
    if ! mango -c /etc/prismshell/greeter-mango.conf -p >/dev/null 2>&1; then
        { printf 'animations=0\nblur=0\nshadows=0\nroot_color=0x000000ff\ncursor_theme=Prism\n'; [ -f "$CONF" ] && grep -E '^[[:space:]]*xkb_rules_[a-z]+[[:space:]]*=' "$CONF"; } \
            | sudo tee /etc/prismshell/greeter-mango.conf >/dev/null
        mango -c /etc/prismshell/greeter-mango.conf -p >/dev/null 2>&1 || printf 'animations=0\n' | sudo tee /etc/prismshell/greeter-mango.conf >/dev/null
    fi
    # конфиг greetd: прежний — в копию (один раз), vt — как был / greetd's config: the old one into a copy (once), vt as it was
    local vt=1
    if [ -f "$GREETD_CONF" ]; then
        vt=$(sed -n 's/^[[:space:]]*vt[[:space:]]*=[[:space:]]*\([0-9a-z"]*\).*/\1/p' "$GREETD_CONF" | head -1); [ -n "$vt" ] || vt=1
        [ -f "$GREETD_CONF.before-prism" ] || sudo cp "$GREETD_CONF" "$GREETD_CONF.before-prism"
    fi
    printf '# prismshell: экран входа PrismShell (prism.sh --greeter); прежний конфиг — config.toml.before-prism\n[terminal]\nvt = %s\n\n[default_session]\ncommand = "sh -c \\"export XCURSOR_PATH=/var/lib/prismshell/greeter/'"$u"'/icons:/usr/share/icons; exec mango -c /etc/prismshell/greeter-mango.conf -s /usr/local/lib/prismshell/greeter-run 2>>/tmp/prismshell-greeter-mango.log\\""\nuser = "greeter"\n' "$vt" \
        | sudo tee "$GREETD_CONF" >/dev/null || die "не записался $GREETD_CONF"
    # другой экран входа (sddm, gdm, lightdm, ly…) занимает display-manager.service — выключаем его и запоминаем, чтобы
    # --greeter-back вернул как было / another display manager (sddm, gdm, lightdm, ly…) holds display-manager.service: turn it
    # off and remember it, so --greeter-back brings it back
    local dm; dm=$(basename "$(readlink -f /etc/systemd/system/display-manager.service 2>/dev/null)" .service)
    if [ -n "$dm" ] && [ "$dm" != greetd ] && [ "$dm" != display-manager ]; then
        warn "сейчас экран входа — $dm, переключаю на greetd / the display manager is $dm, switching to greetd"
        echo "$dm" | sudo tee /etc/prismshell/previous-dm >/dev/null
        sudo systemctl disable "$dm" >/dev/null 2>&1 || die "не выключился $dm / couldn't disable $dm"
    fi
    systemctl is-enabled greetd >/dev/null 2>&1 || sudo systemctl enable greetd >/dev/null 2>&1 || die "не включился greetd / couldn't enable greetd"
    # тема для экрана входа появится сразу, если шелл запущен (он выкладывает её раз в 20 с) / the theme shows up right away if
    # the shell is running (it puts it out every 20 s)
    ok "экран входа PrismShell поставлен; увидишь при следующем входе / the PrismShell login screen is installed, see it at the next login"
    ok "вернуть прежний / back to the old one: sh ~/prism.sh --greeter-back"
    ok "если экран входа не встанет: Ctrl+Alt+F2, войти в консоль и sh ~/prism.sh --greeter-back"
}
greeter_back() {
    # до PrismShell был другой экран входа — включаем его обратно / another display manager was there before: turn it back on
    if [ -f /etc/prismshell/previous-dm ]; then
        local dm; dm=$(cat /etc/prismshell/previous-dm)
        sudo systemctl disable greetd >/dev/null 2>&1
        sudo systemctl enable "$dm" >/dev/null 2>&1 || die "не включился $dm / couldn't enable $dm"
        sudo rm -f /etc/prismshell/previous-dm
        ok "вернула $dm, он будет при следующей загрузке / $dm is back from the next boot"
        return 0
    fi
    [ -f "$GREETD_CONF.before-prism" ] || die "копии прежнего конфига нет ($GREETD_CONF.before-prism)"
    sudo cp "$GREETD_CONF.before-prism" "$GREETD_CONF" && ok "прежний экран входа вернётся при следующем входе / the old login screen is back at the next login"
}
[ "${1:-}" = "--greeter" ] && { install_greeter; exit 0; }
[ "${1:-}" = "--greeter-back" ] && { greeter_back; exit 0; }

if [ -z "${PRISM_SRC:-}" ]; then
# ─── 0. свежий prism.sh в загрузках — заменить себя и перезапуститься / a fresh prism.sh in Downloads: replace itself and restart ───
f=$(newest 'prism*.sh')
if [ -n "$f" ]; then
    if ! cmp -s "$f" ~/prism.sh; then cp "$f" ~/prism.sh.new && mv -f ~/prism.sh.new ~/prism.sh; rm -f "$f"; ok "prism.sh обновлён — перезапускаю"; exec bash ~/prism.sh "$@"; fi
    rm -f "$f"
fi

# ─── 1. архив → исходники / the archive → the sources ───
ZIP=$(newest 'prismshell-rs*.zip')
[ -n "$ZIP" ] || ZIP=$(newest 'nyashell-rs*.zip')
if [ -n "$ZIP" ]; then
    command -v unzip >/dev/null || sudo pacman -S --needed --noconfirm unzip || die "нужен unzip"
    TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
    unzip -q "$ZIP" -d "$TMP" || die "архив битый: $ZIP"
    NEW=$(find "$TMP" -maxdepth 2 -name Cargo.toml -printf '%h\n' | head -1)
    [ -n "$NEW" ] || die "в архиве нет Cargo.toml"
    mkdir -p "$SRC" "$TMP/old"
    # старое (кроме папки сборки) — в сторону, для сравнения; удалённые в новой версии файлы не останутся
    # the old files (except the build folder) go aside for comparison; files removed in the new version won't linger
    find "$SRC" -mindepth 1 -maxdepth 1 ! -name target -exec mv {} "$TMP/old/" \;
    cp -r "$NEW"/. "$SRC"/
    # время файлов в zip хранится без часового пояса — после распаковки они могут оказаться «старше» прошлой сборки,
    # и cargo решит, что пересобирать нечего. Поэтому всё, что поменялось, помечаем свежим временем, остальное — как было
    # zip stores file times without a time zone: after unpacking they can look "older" than the last build and cargo
    # decides there's nothing to rebuild. So everything that changed gets a fresh time, the rest keeps the old one
    ( cd "$SRC" && find . -path ./target -prune -o -type f -print ) | while IFS= read -r f; do
        if [ -f "$TMP/old/$f" ] && cmp -s "$TMP/old/$f" "$SRC/$f"; then
            touch -r "$TMP/old/$f" "$SRC/$f"
        else
            touch "$SRC/$f"
        fi
    done
    # сам prism.sh лежит и в архиве — подхватим, если он новее / prism.sh is in the archive too: take it if it's newer
    if [ -f "$SRC/prism.sh" ] && ! cmp -s "$SRC/prism.sh" ~/prism.sh; then
        cp "$SRC/prism.sh" ~/prism.sh.new && mv -f ~/prism.sh.new ~/prism.sh; ok "prism.sh обновлён из архива (сработает со следующего запуска)"
    fi
    # старое имя — прокладка на prism.sh / the old name is a shim onto prism.sh
    [ -f "$SRC/nyars.sh" ] && cp "$SRC/nyars.sh" ~/nyars.sh.new && mv -f ~/nyars.sh.new ~/nyars.sh
    rm -f "$ZIP"
    ok "исходники обновлены: $SRC"
elif [ ! -f "$SRC/Cargo.toml" ]; then
    die "в загрузках нет prismshell-rs*.zip, и исходников ещё нет / no archive and no sources yet"
else
    warn "нового архива нет — пересобираю то, что есть / no new archive, rebuilding what's there"
fi
else
    [ -f "$SRC/Cargo.toml" ] || die "в $SRC нет исходников / no sources in $SRC"
    ok "исходники из git: $SRC / sources from git"
fi

# ─── компоненты, которыми пользуется шелл (неко, 15.11: «автоматическая установка нужных компонентов») ───
# ─── the components the shell uses (neko, 15 Nov: "install the needed components automatically") ───
# ставится только то, чего нет; по одному списку на пакет — что он даёт, видно в выводе / only what's missing gets installed
need_pkgs() {
    local want="
        wl-clipboard:буфер обмена (копировать, история)
        libnotify:уведомления из скриптов (notify-send)
        grim:скриншоты
        ffmpeg:превью видеообоев, аватар, живые обои
        curl:погода, VPN-подписки, тексты песен
        xdg-utils:открывать файлы и ссылки
        xdg-user-dirs:папки «Загрузки», «Картинки»
        zenity:диалоги выбора файла
        wlr-randr:разрешение, частота и масштаб экранов
        wlsunset:ночной свет
        qrencode:QR-коды (Wi-Fi, VPN)
        libpulse:громкость и устройства звука (pactl)
        mpc:управление MPD
        bluez-utils:Bluetooth (bluetoothctl)
        networkmanager:сети (nmcli)
        udisks2:флешки: подключить и извлечь
        sound-theme-freedesktop:звуки системы
        qt6ct:Qt-программы в цветах палитры"
    local miss="" line p
    while IFS= read -r line; do
        line=$(echo "$line" | sed 's/^ *//'); [ -z "$line" ] && continue
        p=${line%%:*}
        pacman -Qq "$p" >/dev/null 2>&1 || pacman -T "$p" >/dev/null 2>&1 || { miss="$miss $p"; warn "нет $p — ${line#*:}"; }
    done <<< "$want"
    if [ -n "$miss" ]; then
        ok "ставлю недостающее / installing what's missing:$miss"
        sudo pacman -S --needed --noconfirm $miss || warn "не всё поставилось — шелл запустится, но часть функций будет недоступна"
    else
        ok "все компоненты на месте / all components present"
    fi
    # по желанию: живые обои (AUR) и визуализатор / optional: live wallpapers (AUR) and the visualiser
    local opt=""
    command -v mpvpaper >/dev/null || opt="$opt mpvpaper"
    command -v cava >/dev/null || opt="$opt cava"
    if [ -n "$opt" ] && [ -t 0 ] && [ -z "${PRISM_NO_OPTIONAL:-}" ]; then
        printf '\e[35m?\e[0m поставить ещё%s (живые обои, визуализатор)? [y/N] ' "$opt"
        read -r a
        case "$a" in
            y|Y|д|Д|yes|да)
                for p in $opt; do
                    if pacman -Si "$p" >/dev/null 2>&1; then sudo pacman -S --needed --noconfirm "$p"; else aur "$p"; fi || warn "$p не поставился"
                done ;;
            *) ok "без них — можно потом: sh ~/prism.sh --deps" ;;
        esac
    fi
}
[ "${1:-}" = "--deps" ] && { need_pkgs; exit 0; }
need_pkgs

# mango — после обновления исходников, чтобы взять патч из свежего архива / mango: after updating the sources, to take the
# patch from the fresh archive
[ "${1:-}" = "--mango" ] && { build_mango; exit 0; }

# ─── 2. сборка / the build ───
cd "$SRC" || die "нет $SRC"
if [ "${1:-}" = "--run" ]; then
    sh build.sh --run || die "сборка упала — пришли вывод выше / the build failed, send the output above"
    greeter_refresh
    ok "журнал / log: $LOG"
    ok "вернуть старый шелл / back to the old shell: sh ~/prism.sh --back"
else
    sh build.sh || die "сборка упала — пришли вывод выше / the build failed, send the output above"
    greeter_refresh
    ok "запустить / start: sh ~/prism.sh --run (или / or: prismshell)"
fi
