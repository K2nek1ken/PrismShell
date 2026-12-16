#!/usr/bin/env bash
# install.sh — ставит PrismShell из клона git: компоненты, патченный mango, сам шелл, стартовый конфиг mango и (по желанию)
# экран входа PrismShell вместо нынешнего (sddm, gdm, lightdm, greetd…). Только Arch и производные (EndeavourOS, CachyOS…).
#   bash install.sh             — поставить всё (спросит про экран входа)
#   bash install.sh --update    — git pull и пересобрать (mango — только если поменялся патч)
#   bash install.sh --no-greeter — без экрана входа
#   bash install.sh --greeter-back — вернуть прежний экран входа
#   bash install.sh --uninstall — убрать шелл (mango и конфиги остаются)
# install.sh installs PrismShell from a git clone: the components, the patched mango, the shell, a starter mango config and
# (if you want) the PrismShell login screen instead of the current one (sddm, gdm, lightdm, greetd…). Arch and derivatives only.
#   bash install.sh             — install everything (asks about the login screen)
#   bash install.sh --update    — git pull and rebuild (mango only if its patch changed)
#   bash install.sh --no-greeter — no login screen
#   bash install.sh --greeter-back — bring the previous login screen back
#   bash install.sh --uninstall — remove the shell (mango and configs stay)
[ -z "${BASH_VERSION:-}" ] && exec bash "$0" "$@"
set -uo pipefail

ok()   { printf '\e[35m♡\e[0m %s\n' "$*"; }
warn() { printf '\e[33m!\e[0m %s\n' "$*"; }
die()  { printf '\e[31m✗\e[0m %s\n' "$*"; exit 1; }
ask()  { local a; printf '\e[35m?\e[0m %s [y/N] ' "$1"; read -r a; case "$a" in y|Y|yes|д|Д|да) return 0 ;; *) return 1 ;; esac; }

HERE=$(cd "$(dirname "$0")" && pwd)
[ -f "$HERE/Cargo.toml" ] && [ -f "$HERE/prism.sh" ] || die "запусти из папки клона / run it from the clone's folder"
[ "$(id -u)" -ne 0 ] || die "не от root: sudo скрипт спросит сам / not as root: the script asks for sudo itself"
command -v pacman >/dev/null || die "нужен Arch или производный (pacman) / needs Arch or a derivative (pacman)"
export PRISM_SRC="$HERE"
P() { bash "$HERE/prism.sh" "$@"; }

case "${1:-}" in
    --greeter-back) P --greeter-back; exit $? ;;
    --uninstall)
        pkill -x prismshell 2>/dev/null
        rm -f ~/.local/bin/prismshell ~/.local/bin/nyashell ~/.local/share/applications/prismshell-*.desktop
        ok "шелл убран; конфиги — в ~/.config/prismshell, mango — в /usr/local/bin/mango / the shell is removed"
        [ -f /etc/prismshell/previous-dm ] && warn "экран входа PrismShell ещё стоит — верни прежний: bash install.sh --greeter-back"
        exit 0 ;;
    --update)
        git -C "$HERE" pull --ff-only || die "git pull не прошёл / git pull failed"
        old=$(cat ~/.cache/prismshell/applied.diff 2>/dev/null | md5sum)
        new=$(md5sum < "$HERE/patch/prismpatch.diff")
        if [ "$old" != "$new" ] || ! command -v mango >/dev/null; then P --mango || exit 1; fi
        P || exit 1
        ok "обновлено; перезапустить шелл: prismshell ipc restart (новый mango — после перезахода)"
        exit 0 ;;
esac

cat <<'EOF'
PrismShell поставит / will install:
  • недостающие пакеты (pacman, для mango — пара из AUR) / missing packages (pacman, a couple from the AUR for mango)
  • mango 0.19.14 с патчем PrismShell в /usr/local / mango 0.19.14 with the PrismShell patch into /usr/local
  • шелл в ~/.local/bin/prismshell / the shell into ~/.local/bin/prismshell
  • ~/.config/mango/config.conf, если его ещё нет / ~/.config/mango/config.conf if there's none yet
  • по желанию — экран входа (greetd) / optionally the login screen (greetd)
Первая сборка — 10–20 минут. / The first build takes 10–20 minutes.
EOF
ask "Продолжить? / Continue?" || exit 0

P --deps || exit 1
P --mango || exit 1
P || exit 1

# ─── стартовый конфиг mango: его пример + запуск шелла; свои сочетания шелл допишет сам при первом старте ───
# ─── a starter mango config: mango's example + starting the shell; the shell adds its own shortcuts at the first start ───
CONF=~/.config/mango/config.conf
START='exec-once=sh -c '"'"'[ -x "$HOME/.local/bin/prismshell" ] && [ ! -e "$HOME/.config/prismshell/use-qs" ] && exec "$HOME/.local/bin/prismshell" >>"${XDG_RUNTIME_DIR:-/tmp}/prismshell.log" 2>&1; exec qs -c nyashell'"'"
if [ ! -f "$CONF" ]; then
    mkdir -p ~/.config/mango
    src=""
    for f in /etc/mango/config.conf /usr/local/etc/mango/config.conf ~/mango/assets/config.conf; do [ -f "$f" ] && { src=$f; break; }; done
    term=foot
    for t in kitty foot alacritty wezterm; do command -v "$t" >/dev/null && { term=$t; break; }; done
    command -v "$term" >/dev/null || { sudo pacman -S --needed --noconfirm kitty && term=kitty; }
    {
        [ -n "$src" ] && sed -e "s|^bind=Alt,space,spawn,rofi -show drun|bind=Alt,space,spawn_shell,prismshell ipc launcher|" \
                             -e "s|^bind=Alt,Return,spawn,foot|bind=Alt,Return,spawn,$term|" "$src"
        echo
        echo "# PrismShell"
        echo "$START"
    } > "$CONF"
    ok "конфиг mango: $CONF (терминал — $term) / the mango config"
elif ! grep -q 'prismshell' "$CONF"; then
    cp "$CONF" "$CONF.before-prism"
    printf '\n# PrismShell\n%s\n' "$START" >> "$CONF"
    ok "в $CONF добавлен запуск шелла (копия — config.conf.before-prism) / added the shell's start"
fi

if [ "${1:-}" != "--no-greeter" ]; then
    echo
    warn "экран входа заменит нынешний (sddm, gdm, lightdm…); вернуть: bash install.sh --greeter-back"
    warn "the login screen replaces the current one; to go back: bash install.sh --greeter-back"
    if ask "Поставить экран входа PrismShell? / Install the PrismShell login screen?"; then P --greeter || warn "экран входа не встал — шелл работает и без него"; fi
fi

echo
ok "готово! выйди из сеанса и выбери mango на экране входа / done! log out and pick mango at the login screen"
ok "или прямо из консоли (tty): mango / or straight from a console (tty): mango"
ok "журнал / log: \$XDG_RUNTIME_DIR/prismshell.log · обновить / update: bash install.sh --update"
