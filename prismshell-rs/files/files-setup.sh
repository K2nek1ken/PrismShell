#!/bin/sh
# настройка Немо под шелл (запускает шелл при старте, повторный запуск ничего не ломает). Перенесено из старого шелла на
# Quickshell; окон архиватора nyarc пока нет — архивы открываются как папки, «распаковать сюда» работает движком:
#  · шаблоны «Создать документ» — один раз, удалённые потом не возвращаются;
#  · действия в меню ПКМ: копировать путь, открыть архив как папку, распаковать сюда (движок nyarc);
#  · архивы по двойному клику открываются как папки (один раз; если сменишь программу сама — не трогаем)
# запуск: files-setup.sh [ru|en]
# setting Nemo up for the shell (the shell runs this at start; running it again breaks nothing). Moved over from the old
# Quickshell shell; there are no nyarc archiver windows yet: archives open as folders, "extract here" works through the engine:
# · "New document" templates, once; deleted ones don't come back;
# · right-click actions: copy path, browse an archive as a folder, extract here (the nyarc engine);
# · archives open as folders on double click (once; if you change the app yourself we leave it alone)
# usage: files-setup.sh [ru|en]
lang=${1:-en}
here=$(cd "$(dirname "$0")" && pwd)
state="${XDG_STATE_HOME:-$HOME/.local/state}/prismshell"; mkdir -p "$state"
data="${XDG_DATA_HOME:-$HOME/.local/share}"

# ─── действия Немо: наши (nyash-*) обновляем всегда ───
# ─── Nemo actions: ours (nyash-*) are always refreshed ───
mkdir -p "$data/nemo/actions"
# наши действия, которых больше нет в шелле, убираем (свойства и терминал «только для боковой панели» Немо 6.6 не умеет,
# и они дублировали его собственные пункты)
# our actions that no longer exist in the shell get removed (Nemo 6.6 can't do "sidebar only" properties and terminal,
# and they duplicated its own items)
for a in "$data"/nemo/actions/nyash-*.nemo_action; do [ -e "$a" ] && [ ! -e "$here/actions/$(basename "$a")" ] && rm -f "$a"; done
cp -f "$here"/actions/nyash-*.nemo_action "$data/nemo/actions/" 2>/dev/null

# ─── шаблоны ───
# ─── templates ───
if [ ! -e "$state/templates-1" ]; then
    t=$(xdg-user-dir TEMPLATES 2>/dev/null)
    if [ -z "$t" ] || [ "$t" = "$HOME" ]; then
        [ "$lang" = ru ] && t="$HOME/Шаблоны" || t="$HOME/Templates"
        command -v xdg-user-dirs-update >/dev/null && xdg-user-dirs-update --set TEMPLATES "$t"
    fi
    mkdir -p "$t"
    put() {  # put <имя ru> <имя en> <содержимое> / put <ru name> <en name> <content>
        if [ "$lang" = ru ]; then n=$1; else n=$2; fi
        [ -e "$t/$n" ] || printf '%b' "$3" > "$t/$n"
    }
    cpy() {  # cpy <имя ru> <имя en> <файл-заготовка> / cpy <ru name> <en name> <template file>
        if [ "$lang" = ru ]; then n=$1; else n=$2; fi
        [ -e "$t/$n" ] || cp "$here/templates/$3" "$t/$n"
    }
    put "Текстовый файл.txt" "Text file.txt" ""
    put "Заметка.md" "Note.md" "# \n"
    put "Скрипт.sh" "Script.sh" "#!/bin/sh\n\n"
    put "Скрипт на Python.py" "Python script.py" "#!/usr/bin/env python3\n\n"
    put "main.rs" "main.rs" "fn main() {\n    println!(\"hello\");\n}\n"
    put "Компонент.qml" "Component.qml" "import QtQuick\n\nItem {\n}\n"
    put "Страница.html" "Page.html" "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title></title>\n</head>\n<body>\n\n</body>\n</html>\n"
    put "Данные.json" "Data.json" "{}\n"
    cpy "Документ.odt" "Document.odt" blank.odt
    cpy "Таблица.ods" "Spreadsheet.ods" blank.ods
    cpy "Презентация.odp" "Presentation.odp" blank.odp
    chmod +x "$t"/*.sh "$t"/*.py 2>/dev/null
    : > "$state/templates-1"
fi

# ─── память Немо ───
# ─── Nemo's memory ───
# Немо 6.6 не помнит, где был: каждый запуск — домашняя папка. Окна и вкладки запоминает наше расширение
# nemo-ext/nyash-memory.py (нужен пакет nemo-python), а открывает их обёртка nemo-open.sh
# Nemo 6.6 doesn't remember where it was: every launch opens the home folder. Our nemo-ext/nyash-memory.py
# extension remembers the windows and tabs (needs the nemo-python package), and the nemo-open.sh wrapper reopens them
apps="$data/applications"; mkdir -p "$apps"
ext="$data/nemo-python/extensions"
# «Немо через XWayland» (Настройки → Другие программы) — запасной вариант: Немо запускается с GDK_BACKEND=x11.
# Раньше это было нужно ради перетаскивания из xarchiver; со своим архиватором (nyarc) — уже нет
# "Nemo via XWayland" (Settings → Other apps), a fallback: Nemo starts with GDK_BACKEND=x11.
# It used to be needed for dragging out of xarchiver; with our own archiver (nyarc) it isn't any more
# переключатель убран: на XWayland перетаскивание из Немо в другие программы отправляло файлы в корзину,
# а на Wayland всё работает. Старую метку стираем — ярлыки и службы D-Bus ниже вернутся к обычному Немо
# the toggle is gone: on XWayland dragging from Nemo into other apps sent the files to the trash,
# while on Wayland everything works. The old marker is wiped, so the shortcuts and D-Bus services below go back to plain Nemo
rm -f "$state/files-x11"
x11=0
new=0; gsettings writable org.nemo.preferences restore-tabs-on-startup >/dev/null 2>&1 && new=1
if [ "$new" = 1 ]; then
    # Немо 6.7+ сам восстанавливает окно со всеми вкладками — наше расширение не нужно
    # Nemo 6.7+ restores its window with all tabs by itself, our extension isn't needed
    gsettings set org.nemo.preferences restore-tabs-on-startup true
    rm -f "$ext/nyash-memory.py"
else
    # ссылка, а не копия — обновления шелла сразу доходят до Немо (после его перезапуска)
    # a link rather than a copy, so shell updates reach Nemo right away (after it restarts)
    mkdir -p "$ext" && ln -sf "$here/nemo-ext/nyash-memory.py" "$ext/nyash-memory.py"
fi
# Немо из меню, с панели и т.п. — через нашу обёртку (память и/или XWayland); свой ярлык в ~/.local важнее системного
# Nemo from the menu, the bar and so on goes through our wrapper (memory and/or XWayland); a ~/.local shortcut wins over the system one
if [ -f /usr/share/applications/nemo.desktop ] && { [ "$new" = 0 ] || [ "$x11" = 1 ]; }; then
    sed -e "s|^Exec=nemo\b|Exec=sh \"$here/nemo-open.sh\"|" /usr/share/applications/nemo.desktop > "$apps/nemo.desktop.tmp" &&
        printf 'X-Prismshell-Nemo=1\n' >> "$apps/nemo.desktop.tmp" && mv -f "$apps/nemo.desktop.tmp" "$apps/nemo.desktop"
else
    grep -q '^X-Prismshell-Nemo=1' "$apps/nemo.desktop" 2>/dev/null && rm -f "$apps/nemo.desktop"
fi
# наш старый ярлык xarchiver (через XWayland) больше не нужен / our old xarchiver shortcut (via XWayland) isn't needed any more
grep -q '^X-Prismshell-X11=1' "$apps/xarchiver.desktop" 2>/dev/null && rm -f "$apps/xarchiver.desktop"
# Немо, запущенный через D-Bus (показать файл в папке, «открыть папку» из других программ), — тоже на XWayland:
# свои копии его служб D-Bus в ~/.local/share/dbus-1/services важнее системных
# Nemo started via D-Bus (show a file in its folder, "open folder" from other apps) goes to XWayland too:
# our copies of its D-Bus services in ~/.local/share/dbus-1/services win over the system ones
dbus="$data/dbus-1/services"
for f in "$dbus"/*.service; do [ -f "$f" ] && grep -q '^# X-Prismshell-X11' "$f" && rm -f "$f"; done
if [ "$x11" = 1 ]; then
    mkdir -p "$dbus"
    for f in /usr/share/dbus-1/services/*.service; do
        grep -q '^Exec=[^ ]*nemo\b' "$f" 2>/dev/null || continue
        { echo '# X-Prismshell-X11'; sed -e 's|^Exec=|Exec=/usr/bin/env GDK_BACKEND=x11 |' "$f"; } > "$dbus/$(basename "$f")"
    done
fi
rm -f "$state/nemo-last.txt"      # от прошлой версии памяти / left over from the previous memory version

# ─── архивы как папки ───
# ─── archives as folders ───
mimes="application/zip;application/x-7z-compressed;application/vnd.rar;application/x-rar;application/x-rar-compressed;application/x-tar;application/x-compressed-tar;application/x-bzip-compressed-tar;application/x-xz-compressed-tar;application/x-zstd-compressed-tar;application/x-lzma-compressed-tar;application/gzip;application/x-gzip;application/x-iso9660-image;application/x-cd-image;application/vnd.ms-cab-compressed;application/x-cpio;application/x-lha;"
if [ "$lang" = ru ]; then nm="Архив как папка"; cm="Открыть архив как обычную папку в Немо"; else nm="Archive as Folder"; cm="Open an archive as a regular folder in Nemo"; fi
cat > "$apps/nyash-archive.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=$nm
Comment=$cm
Icon=folder
Exec=sh "$here/archive-open.sh" %U
MimeType=$mimes
NoDisplay=true
Terminal=false
DESK
# ─── nyarc: окна архиватора пока нет — его ярлык убираем, двойной клик по архиву открывает его как папку ───
# ─── nyarc: no archiver window yet: its shortcut goes, a double click on an archive opens it as a folder ───
amimes="${mimes}application/x-bzip2;application/x-xz;application/zstd;application/java-archive;"
rm -f "$apps/nyarc.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null
# archives-4: двойной клик — «архив как папка» там, где стоял nyarc (его окна больше нет), обычный архиватор или ничего
# archives-4: a double click opens "archive as folder" where nyarc (no window any more), a regular archiver or nothing was set
if [ ! -e "$state/archives-4" ] && command -v xdg-mime >/dev/null; then
    for m in $(printf '%s' "$amimes" | tr ';' ' '); do
        cur=$(xdg-mime query default "$m" 2>/dev/null)
        case "$cur" in ""|nyarc.desktop|xarchiver.desktop|org.gnome.FileRoller.desktop|file-roller.desktop) xdg-mime default nyash-archive.desktop "$m" ;; esac
    done
    : > "$state/archives-4"
fi
exit 0
