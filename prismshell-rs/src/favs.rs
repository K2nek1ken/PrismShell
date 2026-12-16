// избранное меню приложений с папками. favorites.json остаётся плоским списком (его читает и старый шелл, по нему же «в
// избранном ли»), а порядок и папки — в favorites-layout.json: значки и папки вперемешку, у папки — имя, значок и свои
// программы. Расхождения (добавили или убрали через старый шелл) сводятся при чтении: новые — в конец, пропавшие — вон
// the app menu's favourites with folders. favorites.json stays a flat list (the old shell reads it too, and it answers "is it a
// favourite"), while the order and folders live in favorites-layout.json: icons and folders mixed, a folder with its name, icon
// and programs. Differences (added or removed through the old shell) are settled on reading: new ones go last, gone ones go

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    // значок папки из наших (gamepad, music…); пусто — четыре первых значка / the folder's icon from ours; empty means the first four
    pub icon: String,
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fav {
    App(String),
    Folder(Folder),
}

impl Fav {
    // постоянный ключ: для анимаций и перетаскивания / a stable key, for animations and dragging
    pub fn key(&self) -> String {
        match self {
            Fav::App(id) => format!("a:{id}"),
            Fav::Folder(f) => format!("f:{}", f.id),
        }
    }
}

pub fn parse(text: &str) -> Vec<Fav> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    items.into_iter().filter_map(|v| match v {
        Value::String(id) => Some(Fav::App(id)),
        Value::Object(o) => {
            let apps: Vec<String> = o.get("apps")?.as_array()?.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            Some(Fav::Folder(Folder {
                id: o.get("id").and_then(|x| x.as_u64()).unwrap_or(0),
                name: o.get("folder").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                icon: o.get("icon").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                apps,
            }))
        }
        _ => None,
    }).collect()
}

pub fn to_json(layout: &[Fav]) -> String {
    let items: Vec<Value> = layout.iter().map(|f| match f {
        Fav::App(id) => json!(id),
        Fav::Folder(f) => json!({ "folder": f.name, "id": f.id, "icon": f.icon, "apps": f.apps }),
    }).collect();
    serde_json::to_string(&items).unwrap_or_else(|_| String::from("[]"))
}

// все программы по порядку, папки — изнутри / all programs in order, folders from the inside
pub fn flat(layout: &[Fav]) -> Vec<String> {
    let mut out = Vec::new();
    for f in layout {
        match f {
            Fav::App(id) => out.push(id.clone()),
            Fav::Folder(f) => out.extend(f.apps.iter().cloned()),
        }
    }
    out
}

// папка с одной программой становится этой программой, пустая уходит; у папок без номера появляется свой
// a folder with one program becomes that program, an empty one goes; folders without a number get their own
pub fn tidy(layout: Vec<Fav>) -> Vec<Fav> {
    let mut next = layout.iter().filter_map(|f| if let Fav::Folder(f) = f { Some(f.id) } else { None }).max().unwrap_or(0) + 1;
    let mut seen: Vec<u64> = Vec::new();
    layout.into_iter().filter_map(|f| match f {
        Fav::Folder(mut f) => match f.apps.len() {
            0 => None,
            1 => Some(Fav::App(f.apps.remove(0))),
            _ => {
                if f.id == 0 || seen.contains(&f.id) {
                    f.id = next;
                    next += 1;
                }
                seen.push(f.id);
                Some(Fav::Folder(f))
            }
        },
        app => Some(app),
    }).collect()
}

// раскладка, сведённая с плоским списком: лишние программы убраны, недостающие — в конец, повторы — только первый раз
// the layout settled with the flat list: extra programs removed, missing ones last, repeats only the first time
pub fn reconcile(layout: Vec<Fav>, list: &[String]) -> Vec<Fav> {
    let mut used: Vec<String> = Vec::new();
    let keep = |id: &String, used: &mut Vec<String>| {
        if list.contains(id) && !used.contains(id) {
            used.push(id.clone());
            true
        } else {
            false
        }
    };
    let mut out: Vec<Fav> = layout.into_iter().filter_map(|f| match f {
        Fav::App(id) => keep(&id, &mut used).then_some(Fav::App(id)),
        Fav::Folder(mut f) => {
            f.apps.retain(|id| keep(id, &mut used));
            Some(Fav::Folder(f))
        }
    }).collect();
    for id in list {
        if !used.contains(id) {
            used.push(id.clone());
            out.push(Fav::App(id.clone()));
        }
    }
    tidy(out)
}

pub fn add(mut layout: Vec<Fav>, id: &str) -> Vec<Fav> {
    if !flat(&layout).iter().any(|x| x == id) {
        layout.push(Fav::App(id.to_string()));
    }
    layout
}

pub fn remove(layout: Vec<Fav>, id: &str) -> Vec<Fav> {
    let out = layout.into_iter().filter_map(|f| match f {
        Fav::App(a) => (a != id).then_some(Fav::App(a)),
        Fav::Folder(mut f) => {
            f.apps.retain(|a| a != id);
            Some(Fav::Folder(f))
        }
    }).collect();
    tidy(out)
}

// переставить: значок с места from встаёт на место to (в списке без него) / move: the item at from lands at to (in the list without it)
pub fn reorder<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from >= list.len() {
        return;
    }
    let item = list.remove(from);
    let to = to.min(list.len());
    list.insert(to, item);
}

pub fn move_top(mut layout: Vec<Fav>, from: usize, to: usize) -> Vec<Fav> {
    reorder(&mut layout, from, to);
    layout
}

pub fn move_in(mut layout: Vec<Fav>, folder: u64, from: usize, to: usize) -> Vec<Fav> {
    if let Some(Fav::Folder(f)) = layout.iter_mut().find(|f| matches!(f, Fav::Folder(x) if x.id == folder)) {
        reorder(&mut f.apps, from, to);
    }
    layout
}

/*
 * значок с места from бросили на значок onto (номер в списке без from): на программу — получается папка на её месте (она
 * первая), на папку — программа уходит в неё последней. Папку в папку не кладём. Имя новой папки — name(программы)
 * the item at from dropped on the item onto (an index in the list without from): on a program, a folder appears in its place
 * (it goes first); on a folder, the program goes into it last. A folder never goes into a folder. The new folder's name is
 * name(programs)
 */
pub fn merge(layout: Vec<Fav>, from: usize, onto: usize, name: impl Fn(&[String]) -> String) -> Vec<Fav> {
    let mut rest = layout;
    if from >= rest.len() {
        return rest;
    }
    let Fav::App(dragged) = rest[from].clone() else { return rest };
    rest.remove(from);
    if onto >= rest.len() {
        rest.insert(from.min(rest.len()), Fav::App(dragged));
        return rest;
    }
    let next = rest.iter().filter_map(|f| if let Fav::Folder(f) = f { Some(f.id) } else { None }).max().unwrap_or(0) + 1;
    match &mut rest[onto] {
        Fav::Folder(f) => f.apps.push(dragged),
        Fav::App(target) => {
            let apps = vec![target.clone(), dragged];
            let folder = Folder { id: next, name: name(&apps), icon: String::new(), apps };
            rest[onto] = Fav::Folder(folder);
        }
    }
    tidy(rest)
}

// вынуть программу из папки: встаёт сразу за ней / take a program out of a folder: it lands right after it
pub fn take_out(layout: Vec<Fav>, folder: u64, index: usize) -> Vec<Fav> {
    let mut out = layout;
    let Some(at) = out.iter().position(|f| matches!(f, Fav::Folder(x) if x.id == folder)) else { return out };
    let Fav::Folder(f) = &mut out[at] else { return out };
    if index >= f.apps.len() {
        return out;
    }
    let id = f.apps.remove(index);
    out.insert(at + 1, Fav::App(id));
    tidy(out)
}

// разобрать папку: её программы встают на её место по порядку / dissolve a folder: its programs take its place in order
pub fn dissolve(layout: Vec<Fav>, folder: u64) -> Vec<Fav> {
    let mut out = Vec::new();
    for f in layout {
        match f {
            Fav::Folder(x) if x.id == folder => out.extend(x.apps.into_iter().map(Fav::App)),
            other => out.push(other),
        }
    }
    out
}

pub fn edit_folder(mut layout: Vec<Fav>, folder: u64, f: impl FnOnce(&mut Folder)) -> Vec<Fav> {
    if let Some(Fav::Folder(x)) = layout.iter_mut().find(|x| matches!(x, Fav::Folder(y) if y.id == folder)) {
        f(x);
    }
    layout
}

pub fn folder(layout: &[Fav], id: u64) -> Option<&Folder> {
    layout.iter().find_map(|f| match f {
        Fav::Folder(x) if x.id == id => Some(x),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn json_round_trip_with_folders() {
        let l = vec![Fav::App(String::from("fox")), Fav::Folder(Folder { id: 3, name: String::from("Игры"), icon: String::from("gamepad"), apps: s(&["osu", "steam"]) })];
        assert_eq!(parse(&to_json(&l)), l);
        // старый формат — просто список / the old format is just a list
        assert_eq!(parse(r#"["a","b"]"#), vec![Fav::App(String::from("a")), Fav::App(String::from("b"))]);
    }

    #[test]
    fn reconcile_drops_gone_adds_new_and_dissolves_lone_folders() {
        let l = vec![Fav::Folder(Folder { id: 1, name: String::from("x"), icon: String::new(), apps: s(&["a", "gone"]) }), Fav::App(String::from("b"))];
        let r = reconcile(l, &s(&["b", "a", "new"]));
        assert_eq!(r, vec![Fav::App(String::from("a")), Fav::App(String::from("b")), Fav::App(String::from("new"))]);
    }

    #[test]
    fn dropping_on_a_program_makes_a_folder_in_its_place() {
        let l = vec![Fav::App(String::from("a")), Fav::App(String::from("b")), Fav::App(String::from("c"))];
        // c (2) на a (0) / c onto a
        let r = merge(l, 2, 0, |_| String::from("Папка"));
        assert_eq!(flat(&r), s(&["a", "c", "b"]));
        let Fav::Folder(f) = &r[0] else { panic!("a folder") };
        assert_eq!(f.apps, s(&["a", "c"]));
        assert_eq!(f.name, "Папка");
        // b на папку: уходит в неё последней / b onto the folder: goes in last
        let r = merge(r, 1, 0, |_| String::new());
        assert_eq!(r.len(), 1);
        assert_eq!(flat(&r), s(&["a", "c", "b"]));
    }

    #[test]
    fn a_folder_never_goes_into_a_folder() {
        let l = vec![Fav::Folder(Folder { id: 1, name: String::new(), icon: String::new(), apps: s(&["a", "b"]) }), Fav::App(String::from("c"))];
        assert_eq!(merge(l.clone(), 0, 0, |_| String::new()), l);
    }

    #[test]
    fn taking_out_and_removing_dissolve_a_folder_of_one() {
        let l = vec![Fav::Folder(Folder { id: 7, name: String::new(), icon: String::new(), apps: s(&["a", "b"]) }), Fav::App(String::from("c"))];
        let r = take_out(l.clone(), 7, 1);
        assert_eq!(r, vec![Fav::App(String::from("a")), Fav::App(String::from("b")), Fav::App(String::from("c"))]);
        let r = remove(l, "a");
        assert_eq!(r, vec![Fav::App(String::from("b")), Fav::App(String::from("c"))]);
    }

    #[test]
    fn reorder_inside_and_outside() {
        let l = vec![Fav::App(String::from("a")), Fav::Folder(Folder { id: 2, name: String::new(), icon: String::new(), apps: s(&["x", "y", "z"]) }), Fav::App(String::from("b"))];
        let r = move_top(l, 2, 0);
        assert_eq!(r[0], Fav::App(String::from("b")));
        let r = move_in(r, 2, 0, 2);
        assert_eq!(folder(&r, 2).map(|f| f.apps.clone()), Some(s(&["y", "z", "x"])));
    }
}
