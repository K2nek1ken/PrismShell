#!/usr/bin/env python3
# nyarc — архиватор шелла, «двигатель» без окна. Окно — Archiver.qml, оно зовёт этот скрипт.
# Всё тяжёлое делают 7z (zip, 7z, rar, iso, cab, …) и tar (tar, tar.gz/xz/bz2/zst) — здесь только склейка.
# Каждая строка вывода — один JSON: {"progress": 42}, {"ok": true, …} или {"error": "…", "password": true}
#
# nyarc: the shell's archiver, the "engine" without a window. The window is Archiver.qml, it calls this script.
# The heavy lifting is done by 7z (zip, 7z, rar, iso, cab, …) and tar (tar, tar.gz/xz/bz2/zst); this is only glue.
# Every output line is one JSON: {"progress": 42}, {"ok": true, …} or {"error": "…", "password": true}
#
#   nyarc.py list    <архив> [-p пароль]
#   nyarc.py extract <архив> <куда> [-p пароль] [путь в архиве…]      (без путей — всё / no paths: everything)
#   nyarc.py smart   <архив> [папка] [-p пароль]                       («распаковать сюда» / "extract here")
#   nyarc.py pick    <архив> <папка> [-p пароль] <путь в архиве…>      (выбранное — прямо в папку / the selection straight into a folder)
#   nyarc.py add     <архив> <папка в архиве> <файл…>                  (папка "" — корень / folder "" is the root)
#   nyarc.py delete  <архив> <путь в архиве…>
#   nyarc.py create  <архив> [-p пароль] <файл…>                       (формат — по расширению / format by extension)
import json, os, re, shutil, signal, subprocess, sys, tarfile, tempfile, time

# отмена (окно закрыли или нажали «отмена»): гасим 7z/tar и убираем недоделанный файл
# cancelling (the window was closed or "cancel" pressed): stop 7z/tar and remove the half-made file
CHILD = None
PARTIAL = []


def on_term(*_):
    if CHILD and CHILD.poll() is None:
        CHILD.terminate()
        try:
            CHILD.wait(3)
        except subprocess.TimeoutExpired:
            CHILD.kill()
    for f in PARTIAL:
        try:
            if os.path.isdir(f):
                shutil.rmtree(f, ignore_errors=True)
            else:
                os.remove(f)
        except OSError:
            pass
    sys.exit(130)


signal.signal(signal.SIGTERM, on_term)
signal.signal(signal.SIGINT, on_term)

TAR_EXT = (".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz", ".tbz2", ".tar.zst", ".tzst", ".tar.lzma", ".tlz")
SEVENZ_RW = (".zip", ".7z", ".jar")          # 7z умеет дописывать и удалять / 7z can append and delete in these


def say(**kw):
    print(json.dumps(kw, ensure_ascii=False), flush=True)


def fail(msg, **kw):
    say(error=msg, **kw)
    sys.exit(1)


def seven():
    # в Arch пакет 7zip даёт «7z», официальная сборка — «7zz», старый p7zip — «7za»
    # in Arch the 7zip package gives "7z", the official build "7zz", the old p7zip "7za"
    for b in (os.environ.get("NYARC_7Z"), "7z", "7zz", "7za"):
        if b and shutil.which(b):
            return b
    fail("7z не найден — поставь пакет 7zip / 7z not found, install the 7zip package")


def is_tar(path):
    low = path.lower()
    return low.endswith(TAR_EXT)


def tar_comp(path):
    # флаг сжатия для GNU tar по расширению / the compression flag for GNU tar by extension
    low = path.lower()
    for ext, flag in ((".tar.gz", "-z"), (".tgz", "-z"), (".tar.xz", "-J"), (".txz", "-J"), (".tar.bz2", "-j"),
                      (".tbz", "-j"), (".tbz2", "-j"), (".tar.zst", "--zstd"), (".tzst", "--zstd"),
                      (".tar.lzma", "--lzma"), (".tlz", "--lzma")):
        if low.endswith(ext):
            return [flag]
    return []


def pw_args(pw):
    # пароль всегда передаём явно: без -p 7z спросил бы его в терминале и повис
    # the password is always passed explicitly: without -p 7z would ask in the terminal and hang
    return ["-p" + (pw if pw else "\x01nyarc-no-password")]


def wrong_password(text):
    t = text.lower()
    return "wrong password" in t or "can not open encrypted" in t or "cannot open encrypted" in t or "data error in encrypted" in t


def run7(args, progress=False):
    # 7z с процентами: -bsp1 печатает «  42% …» в stdout, отделяя строки возвратом каретки / backspace
    # 7z with percentages: -bsp1 prints "  42% …" to stdout, separating lines with carriage returns / backspaces
    cmd = [seven()] + args + ["-bso0", "-bse1", "-y"] + (["-bsp1"] if progress else ["-bsp0"])
    global CHILD
    p = CHILD = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    buf, out, last = b"", [], -1
    while True:
        ch = p.stdout.read(256)
        if not ch:
            break
        buf += ch
        parts = re.split(rb"[\r\n\b]+", buf)
        buf = parts.pop()
        for line in parts:
            s = line.decode("utf-8", "replace").strip()
            if not s:
                continue
            m = re.match(r"^(\d{1,3})%", s)
            if m:
                v = int(m.group(1))
                if progress and v != last:
                    last = v
                    say(progress=v)
            else:
                out.append(s)
    if buf.strip():
        out.append(buf.decode("utf-8", "replace").strip())
    return p.wait(), "\n".join(out)


# ─── список / list ───
def list_7z(path, pw):
    cmd = [seven(), "l", "-slt", "-ba", "-sccUTF-8"] + pw_args(pw) + [path]
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True)
    text = r.stdout.decode("utf-8", "replace")
    err = r.stderr.decode("utf-8", "replace")
    if r.returncode != 0:
        if wrong_password(err + text):
            fail("нужен пароль / password needed", password=True)
        fail((err or text).strip().splitlines()[-1] if (err or text).strip() else "не открылся / didn't open")
    entries, cur, enc = [], {}, False

    def flush():
        nonlocal enc
        if "Path" in cur:
            folder = cur.get("Folder") == "+" or "D" in cur.get("Attributes", "")[:1]
            e = {"p": cur["Path"].replace("\\", "/").strip("/"), "d": folder,
                 "s": int(cur.get("Size") or 0), "m": cur.get("Modified", "")[:16]}
            if cur.get("Encrypted") == "+":
                enc = True
            entries.append(e)
        cur.clear()

    for line in text.splitlines():
        if not line.strip():
            flush()
            continue
        k, _, v = line.partition(" = ")
        cur[k.strip()] = v
    flush()
    return entries, enc


def list_tar(path):
    entries = []
    comp = tar_comp(path)
    if comp == ["--zstd"] or comp == ["--lzma"]:
        # zstd/lzma стандартная библиотека Python не читает — распаковываем потоком внешней программой
        # Python's standard library can't read zstd/lzma, so we decompress as a stream with an external tool
        dec = ["zstd", "-dc", "--", path] if comp == ["--zstd"] else ["xz", "--format=lzma", "-dc", "--", path]
        p = subprocess.Popen(dec, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        tf = tarfile.open(fileobj=p.stdout, mode="r|")
    else:
        p = None
        tf = tarfile.open(path, mode="r:*")
    try:
        for m in tf:
            entries.append({"p": m.name.strip("/").removeprefix("./"), "d": m.isdir(), "s": m.size,
                            "m": time.strftime("%Y-%m-%d %H:%M", time.localtime(m.mtime))})
    finally:
        tf.close()
        if p:
            p.wait()
    return [e for e in entries if e["p"] and e["p"] != "."], False


def complete(entries):
    # в архивах часто нет записей для папок — достраиваем их из путей файлов
    # archives often have no entries for folders: rebuild them from file paths
    have = {e["p"] for e in entries}
    extra = []
    for e in entries:
        parts = e["p"].split("/")
        for i in range(1, len(parts)):
            d = "/".join(parts[:i])
            if d not in have:
                have.add(d)
                extra.append({"p": d, "d": True, "s": 0, "m": ""})
    return entries + extra


def cmd_list(path, pw):
    try:
        entries, enc = list_tar(path) if is_tar(path) else list_7z(path, pw)
    except (tarfile.TarError, OSError) as e:
        fail(str(e))
    entries = complete(entries)
    low = path.lower()
    writable = low.endswith(SEVENZ_RW) or is_tar(path)
    say(ok=True, entries=entries, encrypted=enc, writable=writable,
        size=sum(e["s"] for e in entries if not e["d"]))


# ─── распаковка / extracting ───
def extract(path, dest, pw, paths):
    os.makedirs(dest, exist_ok=True)
    if is_tar(path):
        say(progress=-1)                       # tar процентов не даёт / tar gives no percentages
        # папка в списке — tar берёт и всё, что внутри / a folder in the list: tar takes everything inside too
        cmd = ["tar", "-x", "-f", path, "-C", dest] + tar_comp(path) + (["--"] + paths if paths else [])
        r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True)
        if r.returncode != 0:
            # архив мог хранить пути с «./» впереди — пробуем так / the archive may store paths with "./": try that
            if paths:
                r2 = subprocess.run(["tar", "-x", "-f", path, "-C", dest] + tar_comp(path) + ["--"] + ["./" + p for p in paths],
                                    stdin=subprocess.DEVNULL, capture_output=True)
                if r2.returncode == 0:
                    return
            fail(r.stderr.decode("utf-8", "replace").strip().splitlines()[-1] if r.stderr.strip() else "tar: ошибка / error")
        return
    args = ["x", path, "-o" + dest, "-sccUTF-8"] + pw_args(pw)
    if paths:
        # пути внутри архива; папка берётся вместе со всем содержимым. Без -r: с ним «a.txt» поймал бы и «b/a.txt»
        # paths inside the archive; a folder comes with all its contents. No -r: with it "a.txt" would also catch "b/a.txt"
        args += ["--"] + paths
    code, out = run7(args, progress=True)
    if code != 0:
        if wrong_password(out):
            fail("неверный пароль / wrong password", password=True)
        fail(out.strip().splitlines()[-1] if out.strip() else "7z: ошибка / error")


def unique(path, is_file=False):
    # «имя (2)», «имя (3)»…; у файла номер встаёт перед расширением, у папки — в конец («v1.2 (2)»)
    # "name (2)", "name (3)"…; for a file the number goes before the extension, for a folder at the end ("v1.2 (2)")
    if not os.path.lexists(path):
        return path
    base, ext = path, ""
    if is_file:
        base, ext = os.path.splitext(path)
    i = 2
    while os.path.lexists(f"{base} ({i}){ext}"):
        i += 1
    return f"{base} ({i}){ext}"


def stem(path):
    n = os.path.basename(path)
    low = n.lower()
    for ext in sorted(TAR_EXT + (".zip", ".7z", ".rar", ".iso", ".cab", ".jar", ".gz", ".xz", ".bz2", ".zst", ".cpio", ".lzh", ".lha"),
                      key=len, reverse=True):
        if low.endswith(ext):
            return n[: -len(ext)] or n
    return os.path.splitext(n)[0] or n


def cmd_smart(path, pw, dest=None):
    # «распаковать сюда» по-умному: внутри одна папка (или один файл) — кладём как есть,
    # иначе — в новую папку с именем архива. Ничего существующего не перезаписываем
    # a smart "extract here": one folder (or one file) inside goes as is,
    # otherwise into a new folder named after the archive. Nothing existing is overwritten
    try:
        entries, _ = list_tar(path) if is_tar(path) else list_7z(path, pw)
    except (tarfile.TarError, OSError) as e:
        fail(str(e))
    tops = {e["p"].split("/")[0] for e in entries if e["p"]}
    here = os.path.abspath(dest) if dest else os.path.dirname(os.path.abspath(path))
    os.makedirs(here, exist_ok=True)
    tmp = tempfile.mkdtemp(prefix=".nyarc-", dir=here)
    try:
        extract(path, tmp, pw, [])
        got = os.listdir(tmp)
        if len(got) == 1 and len(tops) <= 1:
            src = os.path.join(tmp, got[0])
            dst = unique(os.path.join(here, got[0]), os.path.isfile(src))
        else:
            src = tmp
            dst = unique(os.path.join(here, stem(path)))
        os.rename(src, dst)
        say(ok=True, dest=dst)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def cmd_pick(path, dest, pw, paths):
    # выбранные файлы и папки — прямо в папку, без пути, по которому они лежали в архиве
    # the chosen files and folders go straight into the folder, without the path they had inside the archive
    dest = os.path.abspath(dest)
    os.makedirs(dest, exist_ok=True)
    tmp = tempfile.mkdtemp(prefix=".nyarc-", dir=dest)
    try:
        extract(path, tmp, pw, paths)
        out = []
        for p in paths:
            src = os.path.join(tmp, p)
            if not os.path.lexists(src):
                continue
            dst = unique(os.path.join(dest, os.path.basename(p)), not os.path.isdir(src))
            os.rename(src, dst)
            out.append(dst)
        say(ok=True, dest=dest, items=out)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def cmd_extract(path, dest, pw, paths):
    extract(path, dest, pw, paths)
    say(ok=True, dest=dest)


# ─── запись / writing ───
def stage(files, sub):
    # «примерочная»: ссылки на файлы внутри нужной папки архива — так 7z/tar кладут их сразу туда
    # a "fitting room": links to the files inside the right archive folder, so 7z/tar put them straight there
    root = tempfile.mkdtemp(prefix="nyarc-stage-")
    d = os.path.join(root, sub) if sub else root
    os.makedirs(d, exist_ok=True)
    for f in files:
        os.symlink(os.path.abspath(f), os.path.join(d, os.path.basename(f.rstrip("/"))))
    top = sub.split("/")[0] if sub else None
    names = [top] if top else [os.path.basename(f.rstrip("/")) for f in files]
    return root, names


def make_tar(out, root, names):
    # -h: идём по ссылкам «примерочной» (кладём сами файлы) / -h: follow the "fitting room" links (store the files themselves)
    global CHILD
    tmp = out + ".nyarc-part"
    PARTIAL.append(tmp)
    cmd = ["tar", "-c", "-h", "-f", tmp] + tar_comp(out) + ["-C", root, "--"] + names
    say(progress=-1)
    CHILD = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    _, err = CHILD.communicate()
    r = subprocess.CompletedProcess(cmd, CHILD.returncode, b"", err)
    if r.returncode != 0:
        try:
            os.remove(tmp)
        except OSError:
            pass
        # у tar первая строка — причина, последняя — «Error is not recoverable» / tar's first line is the cause, the last one is "Error is not recoverable"
        fail(r.stderr.decode("utf-8", "replace").strip().splitlines()[0] if r.stderr.strip() else "tar: ошибка / error")
    os.replace(tmp, out)


def make_7z(out, root, names, pw, update=False):
    # новый архив пишем во временный файл рядом и переименовываем в конце: отмена не оставит обрывок
    # a new archive is written to a temp file next to it and renamed at the end: cancelling leaves no fragment
    final = out
    if not update:
        kind = "7z" if out.lower().endswith(".7z") else "zip"
        out = os.path.join(os.path.dirname(out), "." + os.path.basename(out) + ".nyarc-part")
        PARTIAL.append(out)
    # ссылки «примерочной» 7z по умолчанию проходит насквозь и кладёт сами файлы (-snl включил бы хранение ссылок)
    # 7z follows the "fitting room" links by default and stores the files themselves (-snl would store the links)
    args = ["a", out, "-sccUTF-8"] + ([] if update else ["-t" + kind]) + names
    if pw:
        args += ["-p" + pw] + (["-mhe=on"] if final.lower().endswith(".7z") else ["-mem=AES256"] if final.lower().endswith(".zip") else [])
    cwd = os.getcwd()
    os.chdir(root)
    try:
        code, text = run7(args, progress=True)
    finally:
        os.chdir(cwd)
    if code != 0:
        try:
            if not update:
                os.remove(out)
        except OSError:
            pass
        fail(text.strip().splitlines()[-1] if text.strip() else "7z: ошибка / error")
    if not update:
        os.replace(out, final)


def rebuild(path, change):
    # tar.* нельзя дописать на месте: распаковываем во временную папку, меняем, пакуем заново
    # tar.* can't be changed in place: unpack into a temp folder, change it, pack it again
    tmp = tempfile.mkdtemp(prefix="nyarc-rebuild-")
    try:
        extract(path, tmp, None, [])
        change(tmp)
        names = sorted(os.listdir(tmp))
        make_tar(os.path.abspath(path), tmp, names)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def cmd_add(path, sub, files):
    sub = sub.strip("/")
    path = os.path.abspath(path)
    if is_tar(path):
        def change(tmp):
            d = os.path.join(tmp, sub)
            os.makedirs(d, exist_ok=True)
            for f in files:
                dst = os.path.join(d, os.path.basename(f.rstrip("/")))
                if os.path.isdir(dst) and not os.path.islink(dst):
                    shutil.rmtree(dst)
                if os.path.isdir(f):
                    shutil.copytree(f, dst, symlinks=True)
                else:
                    shutil.copy2(f, dst)
        rebuild(path, change)
    elif path.lower().endswith(SEVENZ_RW):
        root, names = stage(files, sub)
        try:
            make_7z(path, root, names, None, update=True)
        finally:
            shutil.rmtree(root, ignore_errors=True)
    else:
        fail("в этот формат дописывать нельзя — только распаковать / this format can't be changed, only extracted")
    say(ok=True)


def cmd_delete(path, paths):
    path = os.path.abspath(path)
    if is_tar(path):
        def change(tmp):
            for p in paths:
                t = os.path.join(tmp, p)
                if os.path.isdir(t) and not os.path.islink(t):
                    shutil.rmtree(t)
                elif os.path.lexists(t):
                    os.remove(t)
        rebuild(path, change)
    elif path.lower().endswith(SEVENZ_RW):
        code, text = run7(["d", path, "-sccUTF-8", "-r-", "--"] + paths)
        if code != 0:
            fail(text.strip().splitlines()[-1] if text.strip() else "7z: ошибка / error")
    else:
        fail("в этом формате удалять нельзя / this format can't be changed")
    say(ok=True)


def unique_archive(out):
    # «фото.tar.gz» → «фото (2).tar.gz»: номер — перед всем расширением, а не внутри него
    # "photos.tar.gz" → "photos (2).tar.gz": the number goes before the whole extension, not inside it
    if not os.path.lexists(out):
        return out
    d, n = os.path.split(out)
    st = stem(n)
    ext = n[len(st):]
    i = 2
    while os.path.lexists(os.path.join(d, f"{st} ({i}){ext}")):
        i += 1
    return os.path.join(d, f"{st} ({i}){ext}")


def cmd_create(out, pw, files):
    out = unique_archive(os.path.abspath(out))
    root, names = stage(files, "")
    try:
        if is_tar(out):
            make_tar(out, root, names)
        else:
            make_7z(out, root, names, pw)
    finally:
        shutil.rmtree(root, ignore_errors=True)
    say(ok=True, dest=out)


def main():
    a = sys.argv[1:]
    if not a:
        fail("нет команды / no command")
    cmd, rest = a[0], a[1:]
    pw = None
    if "-p" in rest:
        i = rest.index("-p")
        pw = rest[i + 1] if i + 1 < len(rest) else ""
        rest = rest[:i] + rest[i + 2:]
    try:
        if cmd == "list":
            cmd_list(rest[0], pw)
        elif cmd == "extract":
            cmd_extract(rest[0], rest[1], pw, rest[2:])
        elif cmd == "smart":
            cmd_smart(rest[0], pw, rest[1] if len(rest) > 1 else None)
        elif cmd == "pick":
            cmd_pick(rest[0], rest[1], pw, rest[2:])
        elif cmd == "add":
            cmd_add(rest[0], rest[1], rest[2:])
        elif cmd == "delete":
            cmd_delete(rest[0], rest[1:])
        elif cmd == "create":
            cmd_create(rest[0], pw, rest[1:])
        else:
            fail("неизвестная команда / unknown command: " + cmd)
    except IndexError:
        fail("не хватает аргументов / missing arguments")


if __name__ == "__main__":
    main()
