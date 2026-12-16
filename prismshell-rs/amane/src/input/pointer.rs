use std::path::PathBuf;

use crate::{Button, Cursor, Scroll};

use super::Target;

thread_local! {
    // prismshell (patch 43): the scroll gesture's spot and its last step
    static LATCH: std::cell::Cell<Option<((f32, f32, f32, f32), std::time::Instant)>> = const { std::cell::Cell::new(None) };
}

#[derive(Default)]
pub struct Pointer {
    // the hit areas of the last drawn frame
    targets: Vec<Target>,

    x: f32,
    y: f32,

    // positions in targets, which stay the same across redraws of an unchanged layout
    hovered: Vec<usize>,
    pressed: Option<usize>,
    dragged: Option<usize>,

    // prismshell (patch 15): where the press landed and what the pressed spot looked like, so a redraw between press and
    // release that shifts positions in targets doesn't lose the click
    press_at: (f32, f32),
    pressed_shape: Option<(f32, f32, f32, f32)>,

    // prismshell (patch 27): the pointer is over this window (between enter/motion and leave)
    inside: bool,

    // prismshell (patch 50): this window's mark for the button feel, so another window redrawing doesn't put out this one's
    // hovered button (it used to: a bar with seconds made a hovered button beat once a second)
    feel_token: usize,
}

impl Pointer {
    /*
     * the hit areas of a new frame replace the last frame's.
     * prismshell (patch 27): positions in targets shift when the layout changes under a still pointer (a card closed, a list
     * scrolled, a window shrank to nothing), and the hovered positions then pointed at other targets or past the end: the
     * widget the pointer had left never heard "left" (a notification drawer stayed "hovered" and its cards never expired, a
     * button stayed lit). Now hover is measured again against the new frame: what isn't under the pointer any more hears
     * "left" through the old frame's handler, what newly is hears "entered". An unchanged spot (same position, same area)
     * hears nothing, so a still layout costs nothing
     */
    pub fn set_targets(&mut self, targets: Vec<Target>) {
        let old = std::mem::replace(&mut self.targets, targets);
        /*
         * prismshell (patch 79): the dragged target is found again by its spot. Its position in targets shifts when the frame
         * adds or drops targets before it (neko's desktop editor: a widget dragged out of the palette grows a ghost and guides
         * on the stage, which sits before the palette), and the drag then went to another target or none and stopped halfway.
         * The same area with a drag handler, nearest the old position, is the same target
         */
        if let Some(i) = self.dragged
            && let Some(was) = old.get(i)
        {
            let a = was.area;
            let found = self.targets.iter().enumerate()
                .filter(|(_, t)| t.handlers.drag.is_some()
                    && t.area.x == a.x && t.area.y == a.y && t.area.width == a.width && t.area.height == a.height)
                .min_by_key(|(j, _)| j.abs_diff(i))
                .map(|(j, _)| j);
            if let Some(j) = found {
                self.dragged = Some(j);
            }
        }
        let inside: Vec<usize> = if self.inside {
            self.targets.iter().enumerate()
                .filter(|(_, t)| t.handlers.hover.is_some() && t.contains(self.x, self.y))
                .map(|(i, _)| i)
                .collect()
        } else {
            Vec::new()
        };
        let same = |i: usize| match (old.get(i), self.targets.get(i)) {
            (Some(a), Some(b)) => a.area.x == b.area.x && a.area.y == b.area.y && a.area.width == b.area.width && a.area.height == b.area.height,
            _ => false,
        };
        let stale: Vec<usize> = self.hovered.iter().copied().filter(|&i| !(inside.contains(&i) && same(i))).collect();
        let fresh: Vec<usize> = inside.iter().copied().filter(|&i| !(self.hovered.contains(&i) && same(i))).collect();
        self.hovered = inside;
        self.feel();
        for i in stale {
            if let Some(hover) = old.get(i).and_then(|t| t.handlers.hover.clone()) {
                hover(false);
            }
        }
        for i in fresh {
            if let Some(hover) = self.targets.get(i).and_then(|t| t.handlers.hover.clone()) {
                hover(true);
            }
        }
    }

    // prismshell (patch 45): which button is under the pointer and whether it's held, for the button feel
    fn feel(&mut self) {
        let hot = if self.inside { self.find_topmost(|t| t.handlers.click.is_some()) } else { None }
            .filter(|&i| matches!(self.targets[i].handlers.cursor, Some(crate::Cursor::Pointer)));
        if self.feel_token == 0 {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
            self.feel_token = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        crate::feel::set_hot(self.feel_token, hot.map(|i| self.targets[i].area), hot.is_some() && self.pressed == hot);
    }

    // the innermost target under the pointer that has the handler asked for
    fn find_topmost(&self, has_handler: fn(&Target) -> bool) -> Option<usize> {
        let mut topmost = None;

        // children are collected after their parents, so the last match is the innermost
        for (index, target) in self.targets.iter().enumerate() {
            if target.contains(self.x, self.y) && has_handler(target) {
                topmost = Some(index);
            }
        }

        topmost
    }

    // hover

    pub fn move_to(&mut self, x: f32, y: f32) -> bool {
        self.x = x;
        self.y = y;
        self.inside = true;

        let mut inside = Vec::new();

        for (index, target) in self.targets.iter().enumerate() {
            if target.handlers.hover.is_some() && target.contains(x, y) {
                inside.push(index);
            }
        }

        self.feel();
        self.update_hovered(inside)
    }

    pub fn leave(&mut self) -> bool {
        self.inside = false;

        // a button let go outside the window is not a click
        self.pressed = None;

        // the release will not reach this window, so the drag ends here
        self.dragged = None;

        self.feel();
        self.update_hovered(Vec::new())
    }

    // tells the targets the pointer entered or left, and returns whether any were told
    fn update_hovered(&mut self, inside: Vec<usize>) -> bool {
        let mut changed = false;

        for &index in &self.hovered {
            if !inside.contains(&index) {
                changed |= self.notify(index, false);
            }
        }

        for &index in &inside {
            if !self.hovered.contains(&index) {
                changed |= self.notify(index, true);
            }
        }

        self.hovered = inside;

        changed
    }

    fn notify(&self, index: usize, inside: bool) -> bool {
        // a redraw since the pointer entered may have removed this target
        let Some(target) = self.targets.get(index) else {
            return false;
        };

        let Some(hover) = &target.handlers.hover else {
            return false;
        };

        hover(inside);

        true
    }

    // motion

    // tells the innermost target under the pointer where the pointer is on it
    pub fn report_motion(&self) -> bool {
        let Some(index) = self.find_topmost(|target| target.handlers.motion.is_some()) else {
            return false;
        };

        let target = &self.targets[index];

        let Some(motion) = &target.handlers.motion else {
            return false;
        };

        let point = target.point(self.x, self.y);

        motion(point);

        true
    }

    // the look asked for by the innermost target under the pointer
    pub fn cursor(&self) -> Cursor {
        let Some(index) = self.find_topmost(|target| target.handlers.cursor.is_some()) else {
            return Cursor::Default;
        };

        self.targets[index]
            .handlers
            .cursor
            .unwrap_or(Cursor::Default)
    }

    // click

    pub fn press(&mut self) {
        self.pressed = self.find_topmost(|target| target.handlers.click.is_some());
        self.press_at = (self.x, self.y);
        self.pressed_shape = self.pressed.map(|index| self.shape(index));
        self.feel();
    }

    // prismshell (patch 15): the size of a target and where the press landed on it: the same widget in the same place
    // gives the same shape, whatever its position in targets
    fn shape(&self, index: usize) -> (f32, f32, f32, f32) {
        let target = &self.targets[index];
        let point = target.point(self.press_at.0, self.press_at.1);
        (target.area.width, target.area.height, point.x, point.y)
    }

    // a click only counts when the button is let go over the widget it was pressed on
    pub fn release(&mut self, button: Button) -> bool {
        let Some(pressed) = self.pressed.take() else {
            return false;
        };
        self.feel();

        let Some(released) = self.find_topmost(|target| target.handlers.click.is_some()) else {
            return false;
        };

        // prismshell (patch 15): not the same position in targets — still the same click if a redraw only moved it in the list
        if released != pressed {
            let (Some(a), b) = (self.pressed_shape.take(), self.shape(released)) else {
                return false;
            };
            let same = (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5 && (a.2 - b.2).abs() < 0.5 && (a.3 - b.3).abs() < 0.5;
            if !same {
                return false;
            }
        }

        let Some(click) = &self.targets[released].handlers.click else {
            return false;
        };

        click(button);

        true
    }

    // drag

    pub fn start_drag(&mut self) -> bool {
        self.dragged = self.find_topmost(|target| target.handlers.drag.is_some());

        self.drag()
    }

    pub fn stop_drag(&mut self) {
        // prismshell (patch 14): the dragged target hears that the drag is over
        if let Some(index) = self.dragged.take()
            && let Some(release) = self.targets.get(index).and_then(|t| t.handlers.release.clone())
        {
            release();
        }
    }

    // keeps reporting to the target pressed on, even after the pointer leaves it
    pub fn drag(&self) -> bool {
        let Some(index) = self.dragged else {
            return false;
        };

        // a redraw since the press may have removed this target
        let Some(target) = self.targets.get(index) else {
            return false;
        };

        let Some(drag) = &target.handlers.drag else {
            return false;
        };

        let point = target.point(self.x, self.y);

        drag(point);

        true
    }

    // scroll

    pub fn scroll(&self, scroll: Scroll) -> bool {
        // prismshell (patch 27): a touchpad's "fingers stopped" frame carries no distance; handed on, it read as a step up and a
        // list jerked back and forth while the fingers rested
        if scroll.x == 0.0 && scroll.y == 0.0 {
            return false;
        }

        let Some(mut topmost) = self.find_topmost(|target| target.handlers.scroll.is_some()) else {
            return false;
        };

        // prismshell (patch 43): one wheel gesture stays with the spot it started on. A list scrolled with the wheel used to stop
        // the moment a slider slid under the pointer, and the slider took the rest of the gesture; now, while the wheel keeps
        // turning (pauses under 350 ms), the same area keeps the scroll as long as it is still drawn where it was
        let now = std::time::Instant::now();
        let key = |t: &Target| (t.area.x, t.area.y, t.area.width, t.area.height);
        if let Some((area, at)) = LATCH.with(std::cell::Cell::get)
            && now.duration_since(at) < std::time::Duration::from_millis(350)
            && let Some(index) = self.targets.iter().rposition(|t| t.handlers.scroll.is_some() && key(t) == area && t.contains(self.x, self.y))
        {
            topmost = index;
        }
        LATCH.with(|l| l.set(Some((key(&self.targets[topmost]), now))));

        let Some(handler) = &self.targets[topmost].handlers.scroll else {
            return false;
        };

        handler(scroll);

        true
    }

    // drop

    // prismshell (patch 60): whether a drop at this point would reach a handler
    pub fn can_drop(&self, x: f32, y: f32) -> bool {
        self.targets
            .iter()
            .any(|target| target.handlers.drop.is_some() && target.contains(x, y))
    }

    // returns whether a handler ran
    pub fn drop_files(&mut self, x: f32, y: f32, files: Vec<PathBuf>) -> bool {
        self.x = x;
        self.y = y;

        let Some(index) = self.find_topmost(|target| target.handlers.drop.is_some()) else {
            return false;
        };

        let Some(drop) = &self.targets[index].handlers.drop else {
            return false;
        };

        drop(files);

        true
    }
}
