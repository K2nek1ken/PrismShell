#!/bin/sh
# скриншоты: screenshot.sh full — весь экран, screenshot.sh area — выделить область
# файл кладётся в «Изображения/Скриншоты» и сразу копируется в буфер обмена
# screenshots: screenshot.sh full for the whole screen, screenshot.sh area to select an area
# the file goes to Pictures/Screenshots and is copied to the clipboard right away
# подписи и путь к шеллу — от шелла (язык и голос), без него — английские / captions and the shell's path come from the shell
# (language and voice), English without it
. "${XDG_RUNTIME_DIR:-/tmp}/prismshell-voice.sh" 2>/dev/null
dir="$(xdg-user-dir PICTURES 2>/dev/null || echo "$HOME/Pictures")/Screenshots"
mkdir -p "$dir"
f="$dir/$(date +%Y-%m-%d_%H-%M-%S).png"
case "$1" in
    area)
        # рамка выделения в цветах палитры (если шелл её сохранил)
        # selection box in the palette colours (if the shell has saved them)
        # область выбирает сам шелл (region.rs), slurp не нужен; потом он зовёт этот скрипт с «geom»
        # the shell picks the area itself (region.rs), no slurp needed; then it calls this script with "geom"
        exec "${NYA_BIN:-prismshell}" ipc shot area ;;
    geom)
        # область уже выделена в mango (Super+Shift+ЛКМ): "X,Y WxH"
        # the area is already selected in mango (Super+Shift+left-drag): "X,Y WxH"
        grim -g "$2" "$f" || exit 1 ;;
    *)
        grim "$f" || exit 1 ;;
esac
wl-copy < "$f"
# редактор сразу (настройка «Сразу открывать редактор») / the editor straight away (the "Open the editor right away" setting)
# щелчок затвора (если звуки включены) / the shutter click (if sounds are on)
"${NYA_BIN:-prismshell}" ipc sound shot >/dev/null 2>&1 &
if [ "$SHOT_EDIT_NOW" = 1 ] && [ -n "$NYA_BIN" ]; then
    exec "$NYA_BIN" ipc shot edit "$f"
fi
act=$(notify-send -a "Screenshot" -i "$f" -A edit="${A_EDIT:-Edit}" -A open="${A_OPEN:-Open}" -A folder="${A_FOLDER:-Folder}" -A delete="${A_DELETE:-Delete}" "${SHOT_TITLE:-Screenshot saved}" "$(basename "$f") — ${SHOT_BODY:-copied to clipboard}")
case "$act" in
    edit) "${NYA_BIN:-prismshell}" ipc shot edit "$f" ;;
    open) xdg-open "$f" ;;
    folder) sh "$HOME/.local/share/prismshell/files/nemo-open.sh" "$dir" ;;
    delete) rm -f "$f"; wl-copy --clear 2>/dev/null ;;
esac
