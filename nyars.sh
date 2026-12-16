#!/usr/bin/env bash
# nyars.sh теперь называется prism.sh (шелл переименован в PrismShell). Этот файл — прокладка: старые привычки и заметки
# продолжают работать. prism.sh ставит build.sh при сборке
# nyars.sh is now called prism.sh (the shell was renamed to PrismShell). This file is a shim so old habits and notes keep working.
# build.sh installs prism.sh during the build
if [ -f ~/prism.sh ]; then
    exec bash ~/prism.sh "$@"
fi
here=$(dirname "$(readlink -f "$0")")
[ -f "$here/prism.sh" ] && exec bash "$here/prism.sh" "$@"
printf '\e[31m✗\e[0m нет ~/prism.sh — возьми его из архива шелла / no ~/prism.sh: take it from the shell archive\n'
exit 1
