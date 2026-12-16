// Фигуры по ролям — одно место, где решено, какая фигура M3 где стоит. Неко, 13.11: «главная проблема — часто повторяющиеся
// фигуры… у менеджеров свои фигуры, у настроек другие, у виджетов ещё какие-нибудь, иначе визуальный язык превратится в токипону
// на максималках». Одна фигура — в двух-трёх местах, не больше; у каждой области — своё семейство:
// - мини-менеджеры — печеньки, разные по роли (крупная карточка, строка списка, кнопка ползунка); у «Питания» — свои фигуры
//   заряда (qs.rs), у кнопок-выключателей — свои рисунки (Wi-Fi — веер, Bluetooth — ромб, VPN — пуск/стоп);
// - борд — цветы (и «цветок дня» в календаре, deco.rs);
// - системные окна (пароль polkit) — ракушка, похожая на щит;
// - виджеты стола — четырёхсторонние и таблетки (мини-погода — диагональная таблетка, приложение — мягкий взрыв);
// - настройки — печенька-12 (шестерёнка) у выбранного раздела; сами настройки и полноценные менеджеры — «квадратная» семья
//   (parts::family_radius, переключатель — печенька-4, встающая на угол), остальное — круглая;
// - блокнот — галочки печенька-4 → «солнечно» (note.rs).
// Shapes by role: the one place where it's decided which M3 shape goes where. neko, 13 Nov: "the main problem is shapes repeating
// too often… the managers get their own shapes, the settings others, the widgets others still, or the visual language turns into
// Toki Pona on steroids". One shape in two or three places, no more; each area has its own family:
// - mini-managers: cookies, different per role (the big card, a list row, a slider button); "Power" has its own charge shapes
//   (qs.rs), the toggle buttons their own pictures (Wi-Fi a fan, Bluetooth a diamond, VPN play/stop);
// - the board: flowers (and the calendar's "day flower", deco.rs);
// - system windows (the polkit password): the clamshell, which looks like a shield;
// - desktop widgets: four-sided ones and pills (mini weather a diagonal pill, an app a soft burst);
// - the settings: a 12-cookie (a gear) on the chosen section; the settings themselves and the full managers are the "square"
//   family (parts::family_radius, the switch a 4-cookie standing on its corner), the rest is round;
// - the notepad: checkboxes 4-cookie → "sunny" (note.rs).
use crate::shapes::M3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    // крупная карточка подключения в менеджере (Wi-Fi, Bluetooth, VPN) / a manager's big connection card
    ManagerHero,
    // строка списка в менеджере: текущее и обычное / a manager's list row: the current one and ordinary ones
    ManagerItem,
    // главная карточка борда (погода) / the board's main card (weather)
    BoardHero,
    // значок системного окна (пароль) / a system window's badge (password)
    DialogBadge,
    // подложка виджета-приложения на столе / a desktop app widget's backing
    WidgetPlate,
    // значок выбранного раздела настроек — печенька-12, похожая на шестерёнку / the chosen settings section's icon: a 12-cookie
    // that looks like a gear
    SettingsNav,
}

pub fn of(r: Role) -> M3 {
    match r {
        Role::ManagerHero => M3::Cookie7,
        Role::ManagerItem => M3::Cookie9,
        Role::BoardHero => M3::Flower,
        Role::DialogBadge => M3::ClamShell,
        Role::WidgetPlate => M3::SoftBurst,
        Role::SettingsNav => M3::Cookie12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // у разных ролей — разные фигуры: повтор здесь и есть то, от чего уходили / different roles get different shapes: a repeat
    // here is exactly what we moved away from
    #[test]
    fn roles_dont_repeat() {
        let all = [Role::ManagerHero, Role::ManagerItem, Role::BoardHero, Role::DialogBadge, Role::WidgetPlate, Role::SettingsNav];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(of(*a), of(*b), "{a:?} и {b:?} — одна фигура / the same shape");
            }
        }
    }
}
