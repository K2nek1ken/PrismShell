// разговор с mango напрямую через его сокет — то же, что делает `mmsg`, но без запуска процесса на каждый вызов
// talking to mango straight through its socket: what `mmsg` does, without starting a process for every call
//
// Протокол mango (src/ipc/ipc.c): сокет в $MANGO_INSTANCE_SIGNATURE ($XDG_RUNTIME_DIR/mango-<pid>.sock), одна строка-команда
// с «\n» на конце. `get …` и `dispatch …` отвечают одной строкой JSON и закрывают соединение, `watch …` шлёт строку JSON на
// каждое изменение, пока соединение открыто. Аргументы склеиваются пробелами — как у mmsg.
// Раньше шелл звал `mmsg` процессом: на каждое действие (переключить страницу, сфокусировать окно, перечитать конфиг) — fork,
// exec и запуск, плюс три вечных `mmsg watch` со своими трубами. Теперь это одно соединение на вызов и три потока чтения.
// mango's protocol (src/ipc/ipc.c): the socket in $MANGO_INSTANCE_SIGNATURE ($XDG_RUNTIME_DIR/mango-<pid>.sock), one command line
// ending in "\n". `get …` and `dispatch …` answer with one JSON line and close the connection, `watch …` sends a JSON line on every
// change while the connection is open. The arguments are joined with spaces, as mmsg does.
// The shell used to call `mmsg` as a process: every action (switching a page, focusing a window, rereading the config) meant a
// fork, an exec and a start-up, plus three everlasting `mmsg watch` with their own pipes. Now it's one connection per call and
// three reader threads.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use crate::sys::Out;

// сколько ждём ответа на один вызов / how long one call waits for its answer
const ANSWER: Duration = Duration::from_secs(2);

fn socket() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MANGO_INSTANCE_SIGNATURE").map(PathBuf::from).filter(|p| p.exists()) {
        return Some(p);
    }
    // шелл запустили не из mango (из терминала после перезапуска) — берём самый свежий сокет mango в рантайм-папке
    // the shell wasn't started by mango (from a terminal after a restart): take the newest mango socket in the runtime folder
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    std::fs::read_dir(dir).ok()?.flatten()
        .filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with("mango-") && n.ends_with(".sock") })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

fn connect(cmd: &str) -> std::io::Result<UnixStream> {
    let path = socket().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no mango socket"))?;
    let mut s = UnixStream::connect(path)?;
    s.set_write_timeout(Some(ANSWER))?;
    s.write_all(format!("{cmd}\n").as_bytes())?;
    Ok(s)
}

// один вызов: аргументы как у mmsg («get», «all-clients» / «dispatch», «view,3») — ответ целиком
// one call: the arguments as for mmsg ("get", "all-clients" / "dispatch", "view,3"), the whole answer
pub fn run(args: &[&str]) -> Out {
    let cmd = args.join(" ");
    let fail = |err: String| Out { ok: false, out: String::new(), err };
    let mut s = match connect(&cmd) {
        Ok(s) => s,
        Err(e) => return fail(format!("mango: {e}")),
    };
    let _ = s.set_read_timeout(Some(ANSWER));
    let mut out = String::new();
    if let Err(e) = s.read_to_string(&mut out) {
        if out.is_empty() {
            return fail(format!("mango: {e}"));
        }
    }
    // ошибки mango приходят тем же JSON: {"error":"…"} / mango's errors come as the same JSON
    let ok = !out.trim_start().starts_with("{\"error\"");
    Out { ok, err: if ok { String::new() } else { out.trim().to_string() }, out }
}

// то же, но ответ не нужен: в фоне, чтобы окно не ждало / the same when the answer isn't needed: in the background, so no window waits
pub fn spawn(args: &[&str]) {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    crate::sys::bg(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run(&refs);
    });
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn dispatch(args: &str) -> Out {
    run(&["dispatch", args])
}

// поток событий: строка JSON на изменение; оборвался — снова через 1,5 с. Читаем сразу и быстро: mango шлёт без ожидания, и
// если наш буфер переполнится, он молча отключит нас (send → EAGAIN → ipc_remove_watch_client)
// the event stream: a JSON line per change; if it breaks, again after 1.5 s. We read at once and fast: mango sends without
// waiting, and if our buffer fills up it silently drops us (send → EAGAIN → ipc_remove_watch_client)
pub fn watch(what: &str, on: fn(&Value)) {
    loop {
        if let Ok(s) = connect(&format!("watch {what}")) {
            let mut lines = BufReader::with_capacity(256 * 1024, s);
            let mut line = String::new();
            loop {
                line.clear();
                match lines.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        // mango иногда отправляет кусок, если буфер был почти полон: такая строка не разберётся — пропускаем
                        // mango sometimes sends a piece when the buffer was nearly full: such a line won't parse, skip it
                        if let Ok(v) = serde_json::from_str::<Value>(&line) {
                            on(&v);
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    // поддельный mango: отвечает на одну команду и закрывает / a fake mango: answers one command and closes
    #[test]
    fn a_call_goes_out_as_one_line_and_reads_the_answer() {
        let dir = std::env::temp_dir().join(format!("prism-ipc-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("mango-1.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap_or_else(|e| panic!("{e}"));
        let server = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap_or_else(|e| panic!("{e}"));
            let mut r = BufReader::new(s.try_clone().unwrap_or_else(|e| panic!("{e}")));
            let mut line = String::new();
            let _ = r.read_line(&mut line);
            let mut s = s;
            let _ = s.write_all(b"{\"success\":true}\n");
            line
        });
        // SAFETY: the test sets the variable before any thread reads it
        unsafe { std::env::set_var("MANGO_INSTANCE_SIGNATURE", &path) };
        let o = dispatch("view,3");
        assert!(o.ok, "{}", o.err);
        assert_eq!(o.out, "{\"success\":true}\n");
        assert_eq!(server.join().unwrap_or_default(), "dispatch view,3\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
