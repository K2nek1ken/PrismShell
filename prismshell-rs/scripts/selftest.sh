#!/usr/bin/env bash
# Самопроверка PrismShell: сама открывает части шелла по очереди, после каждой смотрит, жив ли шелл (и mango), не вырос ли
# счёт открытых файлов и память, что нового в журналах, и делает снимок экрана. В конце — отчёт и архив, который можно
# отправить целиком. Запуск: `prismshell selftest [ключи]`
#   --no-shots   без снимков экрана (на них видно всё, что открыто на экране)
#   --no-perf    без замера кадров и процессора (иначе — минутный `prismshell ipc perf 1` параллельно)
#   --stress N   сколько раз открывать-закрывать в проверке на утечки (по умолчанию 20)
#   --lock       ещё и блокировка (разблокировать придётся самому)
#   --record     ещё и запись экрана на 4 секунды (файл ляжет туда же, куда обычно)
#   --quick      без страниц настроек и музыки
# PrismShell self-test: opens the shell's parts one by one, after each checks whether the shell (and mango) is alive, whether
# open files and memory grew, what's new in the logs, and takes a screenshot. At the end a report and an archive to send
# whole. Run: `prismshell selftest [flags]` (flags above)

set -u
SHOTS=1; PERF=1; STRESS=20; LOCK=0; RECORD=0; QUICK=0
while [ $# -gt 0 ]; do
    case "$1" in
        --no-shots) SHOTS=0 ;;
        --no-perf) PERF=0 ;;
        --stress) STRESS=${2:-20}; shift ;;
        --lock) LOCK=1 ;;
        --record) RECORD=1 ;;
        --quick) QUICK=1 ;;
        -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
        *) echo "непонятный ключ / unknown flag: $1" >&2; exit 2 ;;
    esac
    shift
done

PRISM=${PRISM_BIN:-prismshell}
stamp=$(date +%Y%m%d-%H%M%S)
OUT="$HOME/prismshell-selftest/$stamp"
mkdir -p "$OUT/shots"
REPORT="$OUT/report.txt"
RT=${XDG_RUNTIME_DIR:-/tmp}
SLOG="$RT/prismshell.log"
CLOG="${XDG_STATE_HOME:-$HOME/.local/state}/prismshell/crash.log"
[ "$SHOTS" = 1 ] && ! command -v grim >/dev/null && { echo "grim не найден — без снимков / no grim, no screenshots"; SHOTS=0; }

say() { printf '%s\n' "$*" | tee -a "$REPORT"; }
size_of() { [ -f "$1" ] && stat -c %s "$1" || echo 0; }
# ответ шелла с таймаутом; пусто — не ответил / the shell's answer with a timeout; empty means no answer
ipc() { timeout 5 "$PRISM" ipc "$@" 2>/dev/null; }
field() { printf '%s' "$1" | tr ' ' '\n' | sed -n "s/^$2=//p"; }
ms_now() { date +%s%3N; }

OK=0; WARN=0; FAIL=0
step_n=0
slog_off=$(size_of "$SLOG"); clog_off=$(size_of "$CLOG")

h=$(ipc health)
if [ -z "$h" ]; then
    echo "шелл не отвечает на «prismshell ipc health» — он запущен? (нужна сборка не старше 16-й)"
    echo "the shell doesn't answer \"prismshell ipc health\": is it running? (needs build 16 or newer)"
    exit 1
fi
PID0=$(field "$h" pid); FDS0=$(field "$h" fds); RSS0=$(field "$h" rss_kb)
MANGO0=$(pgrep -x mango | head -1)
{
    echo "PrismShell selftest $stamp"
    echo "шелл / shell: $("$PRISM" --version 2>/dev/null || echo '?') · pid $PID0 · fds $FDS0 · rss ${RSS0} kB"
    echo "mango: pid ${MANGO0:-нет / none} · $(command -v mango >/dev/null && mango -v 2>&1 | head -1)"
    echo "ядро / kernel: $(uname -r) · $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
    echo "видеокарта / gpu: $(lspci 2>/dev/null | grep -iE 'vga|3d' | cut -d: -f3- | sed 's/^ //' | head -2 | tr '\n' ';')"
    echo "мониторы / outputs: $(command -v wlr-randr >/dev/null && wlr-randr 2>/dev/null | grep -E '^[^ ]' | cut -d' ' -f1 | tr '\n' ' ')"
    echo
} >> "$REPORT"
cat "$REPORT"

if [ "$PERF" = 1 ]; then
    perf_report=$(ipc perf 1)
    say "замер / profiler: $perf_report"
fi

# новые строки журналов с прошлого шага / the logs' new lines since the last step
new_log_lines() {
    local s c
    s=$(size_of "$SLOG"); c=$(size_of "$CLOG")
    if [ "$s" -gt "$slog_off" ]; then
        tail -c +"$((slog_off + 1))" "$SLOG" | grep -iE 'panic|error|ошибк|wrong|lost|failed|warn|timeout|не удалось' | grep -v 'Only one instance' | head -15 | sed 's/^/      log │ /'
    fi
    if [ "$c" -gt "$clog_off" ]; then
        tail -c +"$((clog_off + 1))" "$CLOG" | head -40 | sed 's/^/    crash │ /'
    fi
    [ "$s" -lt "$slog_off" ] && s=$(size_of "$SLOG")
    slog_off=$s; clog_off=$c
}

# один шаг: имя, команда открытия, ожидание, команда закрытия / one step: name, open command, wait, close command
step() {
    local name=$1 open=$2 wait=${3:-1.2} close=${4:-closeall}
    step_n=$((step_n + 1))
    local tag; tag=$(printf '%02d-%s' "$step_n" "$(printf '%s' "$name" | tr ' /' '__')")
    local t0 t1 res h1 pid fds rss status="ok" notes=""
    t0=$(ms_now)
    # shellcheck disable=SC2086
    res=$(ipc $open)
    t1=$(ms_now)
    [ -z "$res" ] && { status="FAIL"; notes="$notes; команда не ответила / no answer to «$open»"; }
    [ $((t1 - t0)) -gt 800 ] && { [ "$status" = ok ] && status="WARN"; notes="$notes; ответ за $((t1 - t0)) мс / answered in $((t1 - t0)) ms"; }
    sleep "$wait"
    [ "$SHOTS" = 1 ] && grim "$OUT/shots/$tag.png" 2>/dev/null
    # жив ли и отзывчив ли шелл, пока часть открыта / is the shell alive and responsive while the part is open
    t0=$(ms_now); h1=$(ipc health); t1=$(ms_now)
    pid=$(field "$h1" pid); fds=$(field "$h1" fds); rss=$(field "$h1" rss_kb)
    if [ -z "$h1" ]; then
        status="FAIL"; notes="$notes; шелл не отвечает / the shell doesn't answer"
    elif [ "$pid" != "$PID0" ]; then
        status="FAIL"; notes="$notes; шелл перезапустился (pid $PID0 → $pid) / the shell restarted"; PID0=$pid
    elif [ $((t1 - t0)) -gt 500 ]; then
        [ "$status" = ok ] && status="WARN"; notes="$notes; шелл отвечал $((t1 - t0)) мс / the shell took $((t1 - t0)) ms"
    fi
    local m; m=$(pgrep -x mango | head -1)
    [ -n "$MANGO0" ] && [ "$m" != "$MANGO0" ] && { status="FAIL"; notes="$notes; mango перезапустился или упал / mango restarted or died"; MANGO0=$m; }
    if [ "$close" != "-" ]; then
        # shellcheck disable=SC2086
        ipc $close >/dev/null
        sleep 0.7
    fi
    local logs; logs=$(new_log_lines)
    [ -n "$logs" ] && [ "$status" = ok ] && status="WARN"
    case "$status" in ok) OK=$((OK + 1)) ;; WARN) WARN=$((WARN + 1)) ;; *) FAIL=$((FAIL + 1)) ;; esac
    say "$(printf '%-4s %-34s fds %-5s rss %-7s%s' "$status" "$name" "${fds:-?}" "${rss:-?}" "${notes:+  ${notes#; }}")"
    [ -n "$logs" ] && say "$logs"
}

say ""
say "── части шелла / the shell's parts ──"
step "launcher"          "launcher"        1.2
step "dashboard"         "dashboard"       1.2
step "clipboard"         "clipboard"       1.0
for p in qs wifi bt audio battery notifs vpn; do
    step "bar popup: $p" "pop $p" 1.0
done
step "power menu"        "power"           1.0
step "wallpaper picker"  "wallpaper"       1.5
step "system monitor"    "monitor"         1.5
step "window menu"       "window"          0.8
step "desktop editor"    "soon edit"       1.5 "soon edit"
step "settings: home"    "settings"        1.5
if [ "$QUICK" = 0 ]; then
    for s in look text bar windows input screen lock power music notifs system keys about; do
        step "settings: $s" "settings $s" 1.2 -
    done
    ipc closeall >/dev/null; sleep 0.5
    for p in now queue library playlists sound; do
        step "music: $p" "music $p" 1.2 -
    done
    ipc closeall >/dev/null; sleep 0.5
fi
for a in wifi bt audio notifs power vpn; do
    step "manager: $a" "open $a" 1.3
done
step "osd: volume up"    "osd volume_up"   1.0 "osd volume_down"
step "page next"         "pages next"      0.8 "pages prev"
step "desktop widgets off/on" "widgets toggle" 1.0 "widgets toggle"
if command -v notify-send >/dev/null; then
    step "notification"  "ping"            0.1 -
    notify-send -a "PrismShell selftest" "самопроверка / self-test" "уведомление с действием / a notification with an action" -A ok=OK -t 4000 >/dev/null 2>&1 &
    step "notification shown" "ping"       1.5 -
fi
if [ "$LOCK" = 1 ]; then
    step "lock"          "lock"            2.0 -
    printf '%s' "разблокируй и нажми Enter здесь / unlock, then press Enter here: "
    read -r -t 300 _ || true
fi
if [ "$RECORD" = 1 ]; then
    step "record start"      "record full"   4.0 -
    step "record stop"       "record full"   2.0 -
fi

say ""
say "── утечки: открыть-закрыть по $STRESS раз / leaks: open and close $STRESS times each ──"
leak() {
    local name=$1 open=$2 i h0 h1 f0 f1 r0 r1 status=ok
    h0=$(ipc health); f0=$(field "$h0" fds); r0=$(field "$h0" rss_kb)
    for i in $(seq "$STRESS"); do
        # shellcheck disable=SC2086
        ipc $open >/dev/null; sleep 0.35; ipc closeall >/dev/null; sleep 0.35
    done
    sleep 1.5
    h1=$(ipc health); f1=$(field "$h1" fds); r1=$(field "$h1" rss_kb)
    if [ -z "$h1" ] || [ "$(field "$h1" pid)" != "$PID0" ]; then
        status=FAIL
    elif [ $((f1 - f0)) -gt 10 ] || [ $((r1 - r0)) -gt 40000 ]; then
        status=WARN
    fi
    case "$status" in ok) OK=$((OK + 1)) ;; WARN) WARN=$((WARN + 1)) ;; *) FAIL=$((FAIL + 1)) ;; esac
    say "$(printf '%-4s %-34s fds %s → %s · rss %s → %s kB' "$status" "$name" "$f0" "${f1:-?}" "$r0" "${r1:-?}")"
    local logs; logs=$(new_log_lines); [ -n "$logs" ] && say "$logs"
}
leak "launcher"  "launcher"
leak "quick settings" "pop qs"
leak "settings"  "settings"
leak "dashboard" "dashboard"
leak "power menu" "power"

say ""
h=$(ipc health)
say "в конце / at the end: fds $FDS0 → $(field "$h" fds) · rss $RSS0 → $(field "$h" rss_kb) kB · потоков / threads $(field "$h" threads)"
say "итог / total: ok $OK · warn $WARN · fail $FAIL"

# хвосты журналов целиком — на всякий случай / the logs' tails whole, just in case
tail -n 300 "$SLOG" > "$OUT/prismshell.log.tail" 2>/dev/null
tail -n 200 "$CLOG" > "$OUT/crash.log.tail" 2>/dev/null
ls -l "/proc/$PID0/fd" 2>/dev/null | awk '{print $NF}' | sed -E 's/[0-9]+/N/g' | sort | uniq -c | sort -rn | head -30 > "$OUT/fds.txt"
journalctl --user -b --since "-15 min" 2>/dev/null | grep -iE 'prismshell|mango' | tail -n 200 > "$OUT/journal.txt"

if [ "$PERF" = 1 ] && [ -n "${perf_report:-}" ]; then
    # минутный замер дописывается сам; ждём его не дольше 80 с / the one-minute profile finishes by itself; wait up to 80 s
    for _ in $(seq 80); do [ -s "$perf_report" ] && break; sleep 1; done
    sleep 2
    [ -s "$perf_report" ] && cp "$perf_report" "$OUT/perf.txt"
fi

archive="$HOME/prismshell-selftest-$stamp.tar.gz"
tar -czf "$archive" -C "$HOME/prismshell-selftest" "$stamp" 2>/dev/null
say ""
say "отчёт / report: $REPORT"
say "архив / archive: $archive"
command -v notify-send >/dev/null && notify-send -a "PrismShell selftest" "самопроверка готова / self-test done" \
    "ok $OK · warn $WARN · fail $FAIL — $archive" >/dev/null 2>&1
[ "$FAIL" = 0 ]
