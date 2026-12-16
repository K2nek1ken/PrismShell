# Память Немо для prismshell: запоминает все окна и вкладки (по порядку) и где каждая из них стоит.
# Немо вызывает LocationWidgetProvider.get_widget() для каждой вкладки при каждой смене папки — мы отдаём
# ему невидимый «маячок», который живёт внутри вкладки. По маячкам видно, какие вкладки в каких окнах открыты.
# Состояние пишется в ~/.local/state/prismshell/nemo-tabs.json, открывает его files/nemo-open.sh.
# Nemo memory for prismshell: remembers every window and tab (in order) and where each of them is.
# Nemo calls LocationWidgetProvider.get_widget() for every tab on every folder change; we hand it an invisible
# "beacon" that lives inside the tab. The beacons show which tabs are open in which windows.
# State goes to ~/.local/state/prismshell/nemo-tabs.json; files/nemo-open.sh reopens it.
import json
import os

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Nemo", "3.0")
from gi.repository import GLib, GObject, Gtk, Nemo  # noqa: E402

STATE = os.path.join(os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state"),
                     "prismshell", "nemo-tabs.json")


class NyashMemory(GObject.GObject, Nemo.LocationWidgetProvider):
    def __init__(self):
        GObject.GObject.__init__(self)
        self.beacons = []      # живые маячки / live beacons: (widget, uri)
        self.timer = 0

    # ─── маячок во вкладке / a beacon in the tab ───
    # Осторожно с живыми виджетами: Немо сам уничтожает их при смене папки, закрытии вкладки и при
    # перетаскивании файлов (вид перестраивается). Поэтому маячок убираем по сигналу destroy, а при сохранении
    # пропускаем всё, что уже уничтожается или не показано, — трогать такие виджеты из Python опасно
    # Careful with live widgets: Nemo destroys them itself on a folder change, a tab close and while files are
    # dragged (the view is rebuilt). So the beacon is dropped on the destroy signal, and saving skips anything
    # already being destroyed or not shown, touching such widgets from Python is dangerous
    def get_widget(self, uri, window):
        w = Gtk.Box()
        w.set_size_request(0, 0)       # не показываем: занимать место ему незачем / never shown, takes no space
        entry = [w, uri]
        self.beacons.append(entry)
        w.connect("destroy", self.on_gone, entry)
        self.schedule()
        return w

    def on_gone(self, w, entry):
        try:
            self.beacons.remove(entry)
        except ValueError:
            pass
        entry[0] = None                # отпускаем ссылку на виджет / let go of the widget reference
        self.schedule()

    # ─── сохранение / saving ───
    # с задержкой: при закрытии окна (или выходе из Немо) все вкладки пропадают за миллисекунды, и к моменту
    # записи окон уже нет — тогда файл не трогаем и в нём остаётся то, что было до закрытия
    # with a delay: when a window closes (or Nemo quits) all tabs vanish within milliseconds, and by the time we'd
    # write there are no windows left, so the file is left alone and keeps what was there before closing
    def schedule(self):
        if self.timer:
            GLib.source_remove(self.timer)
        self.timer = GLib.timeout_add(1200, self.save)

    def save(self):
        self.timer = 0
        try:
            self.write()
        except Exception:
            pass                       # память — не повод ронять Немо / memory is no reason to crash Nemo
        return False

    def write(self):
        wins = {}
        order = []
        for w, uri in list(self.beacons):
            if w is None or w.in_destruction() or not w.get_realized():
                continue
            top = w.get_toplevel()
            if not isinstance(top, Gtk.Window) or not top.get_visible():
                continue
            # страница блокнота с вкладками, в которой лежит маячок / the notebook page holding the beacon
            child, nb = w, None
            while child is not None:
                p = child.get_parent()
                if isinstance(p, Gtk.Notebook):
                    nb = p
                    break
                child = p
            idx = nb.page_num(child) if nb is not None else 0
            active = nb is None or nb.get_current_page() == idx
            key = id(top)
            if key not in wins:
                wins[key] = []
                order.append(key)
            wins[key].append((id(nb), idx, uri, active))
        if not order:
            return
        out = []
        for key in order:
            tabs = sorted(wins[key], key=lambda t: (t[0], t[1]))
            out.append({"tabs": [t[2] for t in tabs],
                        "active": next((i for i, t in enumerate(tabs) if t[3]), 0)})
        os.makedirs(os.path.dirname(STATE), exist_ok=True)
        tmp = STATE + ".tmp"
        with open(tmp, "w") as f:
            json.dump({"windows": out}, f)
        os.replace(tmp, STATE)
