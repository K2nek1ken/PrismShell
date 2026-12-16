# Правки prismshell поверх Аманэ / prismshell's changes on top of Amane

Аманэ лежит тут целиком (vendored) — апстрим на паузе, а нам нужны мелкие правки. Исходный коммит — в `UPSTREAM_COMMIT`.
Amane is vendored here in full: upstream is on hiatus and we need small changes. The original commit is in `UPSTREAM_COMMIT`.

Убрано / removed: `cli/`, `examples/`, `flake.*`, `install.sh`, `Cargo.lock`, секция `[workspace]`, dev-зависимость chrono.
Removed: `cli/`, `examples/`, `flake.*`, `install.sh`, `Cargo.lock`, the `[workspace]` section, the chrono dev-dependency.

## 1. `TextInput::text(id)` — `src/widgets/text_input.rs`

Что сейчас лежит в поле. Нужно для полей, которые растут вместе с текстом (настройки, VPN).
What the field holds right now. Needed for fields that grow with their text (settings, VPN).

```rust
pub fn text(id: &'static str) -> String { fields::get(id).text }
```

## 2. `Write::quiet()` открыт — `src/services/write.rs` / `Write::quiet()` made public

Наши сервисы (сеть, Bluetooth, звук) пишут из своих потоков. Если прочитали то же самое, что уже было, — `quiet()`,
чтобы окна зря не перерисовывались.
Our services (network, Bluetooth, sound) write from their own threads. If they read the same thing that was already there,
they call `quiet()` so windows don't redraw for nothing.

```rust
pub fn quiet(&mut self) { … }   // было / was: pub(crate)
```

## 3. `Window::app_id()` — `src/window.rs`, `src/wayland/normal.rs`

Обычные окна (менеджеры сети, Bluetooth, звука…) — отдельные «приложения»: у каждого своё имя для композитора,
поэтому на них работают правила окон mango, значки и таскбар. Было — у всех окон «amane».
Normal windows (the network, Bluetooth, sound… managers) are separate "apps": each has its own name for the compositor,
so mango window rules, icons and the taskbar work on them. Before, every window was "amane".

```rust
Window::new().app_id("prismshell-wifi")   // по умолчанию / by default: "amane"
```

## 4. `Lock::unlock_with()` и `Lock::unlocked()` — `src/services/lock.rs`

Своя политика PAM для экрана блокировки: у `login` в Arch есть `pam_faillock`, и три промаха на блокировке запирали
учётку на 10 минут — и для TTY тоже. Шелл кладёт свой файл (только `pam_unix` и пауза после ошибки) в
`~/.local/share/prismshell/pam.d` и проверяет пароль по нему. `unlocked()` открыт, чтобы шелл знал, что блокировку сняли.
The lock screen's own PAM policy: Arch's `login` has `pam_faillock`, and three misses on the lock screen locked the account
for 10 minutes, on TTY too. The shell puts its own file (only `pam_unix` and a delay after a failure) into
`~/.local/share/prismshell/pam.d` and checks the password against it. `unlocked()` is public so the shell knows the lock was lifted.

```rust
Lock::unlock_with(PamConfig::new("prismshell-lock").config_directory(dir), &password)?;  // Result: PAM мог не запуститься / PAM may fail to start
Lock::read().unlocked()   // было / was: pub(crate)
```

## 5. `DesktopApp`: id, категории, ключевые слова, общее имя, перевод — `src/services/apps/*`

Меню приложений делит программы по категориям (как KDE Kickoff), хранит избранное и счётчик запусков по id файла
(общие со старым шеллом) и ищет по ключевым словам и общему имени. Название и описание берутся в переводе по `LANG`
(`Name[ru]`), если он есть.
The app menu groups programs by category (like KDE Kickoff), keeps favourites and launch counts by the file id (shared with the
old shell) and searches keywords and the generic name. The name and description come translated by `LANG` (`Name[ru]`) when
the entry has it.

```rust
app.id()          // "org.mozilla.firefox"
app.categories()  // ["Network", "WebBrowser"]
app.keywords()    // ["Internet", "WWW", …]
app.generic()     // Some("Web Browser")
app.path()        // /usr/share/applications/org.mozilla.firefox.desktop
```

## 6. `Easing::Bezier` и `Easing::Emphasized` — `src/animation.rs`

Анимации старого шелла — кривые Material 3 Expressive (из caelestia): «пружинные» с перелётом (`fastSpatial` и т. п.)
и `emphasized` из двух кусков. Без них движения выглядят «дёшево», поэтому кривые теперь те же.
The old shell's animations use Material 3 Expressive curves (from caelestia): "springy" ones with overshoot (`fastSpatial` etc.)
and two-piece `emphasized`. Without them motion looks "cheap", so the curves are now the same.

```rust
Easing::Bezier(0.42, 1.67, 0.21, 0.9)   // fastSpatial
Easing::Emphasized
```

`Easing::apply` стал публичным: шелл сам считает «лесенку» появления значков (StaggerIn старого шелла).
`Easing::apply` is now public: the shell computes the staggered icon entrance (the old shell's StaggerIn) itself.

## 7. `amane::sample_image(path, w, h)` — `src/graphics/image.rs`

Маленькая копия картинки (rgba, «обрезать края» до w×h) — шелл считает по ней цвета обоев (адаптивная палитра).
A small copy of an image (rgba, "cover" cropped to w×h): the shell counts the wallpaper's colours from it (the adaptive palette).

## 8. `Key::Delete` — `src/input.rs`, `src/wayland/keyboard.rs`

Клавиша Delete (и Delete на цифровом блоке) — например, убрать обои в корзину в карусели.
The Delete key (and keypad Delete): e.g. moving a wallpaper to the trash in the carousel.

## 9. `LayerWindow::raise(token)` — `src/layer_window.rs`, `src/wayland/{layer,surface,update,windows}.rs`, `src/wayland.rs`

Композиторы складывают окна одного слоя по порядку создания поверхностей, и меню могло оказаться под дашбордом, открытым
позже. Новая метка — и окно получает свежую поверхность (между раундами событий, не посреди отрисовки), которая ложится
поверх всех окон своего слоя. Шелл даёт новую метку при каждом появлении меню, окна пароля и выбора обоев.
Compositors stack windows of one layer in the order their surfaces were made, so a menu could end up under a dashboard
opened later. A new token gives the window a fresh surface (between rounds of events, never mid-draw), which lands above
every window of its layer. The shell gives a new token every time a menu, the password window or the wallpaper picker appears.

Проверено по исходникам mango (`src/manage/layer.c`): новый слой ложится через `wlr_scene_layer_surface_v1_create`, то есть
наверх своего слоя — так и задумано. Старый sway 1.9 (без сцены, wlroots 0.17) рисует наоборот, самые новые снизу, поэтому
в нём меню над дашбордом всё равно не видно: это особенность sway 1.9, в mango и sway 1.10+ работает.
Заодно `set_layer` шлётся только при настоящей смене слоя: некоторые композиторы считают любой `set_layer` переездом.
Checked against mango's source (`src/manage/layer.c`): a new layer surface goes in with `wlr_scene_layer_surface_v1_create`,
on top of its layer, as intended. The old sway 1.9 (no scene graph, wlroots 0.17) draws the other way round, newest at the
bottom, so there the menu still hides under the dashboard: a sway 1.9 quirk; mango and sway 1.10+ are fine.
Also `set_layer` is only sent when the layer really changes: some compositors treat any `set_layer` as a move.

## 10. Маленькие сцены vello — в текстуру своего размера / small vello scenes on a texture their size — `src/graphics/gpu/{bounds,flush,painted,pool,pass,paint}.rs`, `passes.wgsl`, `gpu.rs`

Всё, что не прямоугольник и не буква (кольца, линии, значки-контуры), рисует vello, и раньше каждая такая сцена шла в
текстуру размером со всё окно, а «тот же кадр» узнавался только если сцена не сдвинулась ни на пиксель. При
перелистывании вкладок борда каждое кольцо на главной перерисовывалось целиком в текстуру 948×392 каждый кадр — отсюда
лаги. Теперь сцена меряется (`bounds.rs`), рисуется в текстуру своего размера в своих координатах и кладётся на место
(`lay_at`: шейдер `composite` сдвигает чтение на settings.zw, проход ограничен scissor). Сдвинутая на целые пиксели
сцена совпадает с прошлой (сравнение смещений с допуском 1/64 px) и просто кладётся заново. Запасных текстур не больше 24.
Everything that isn't a rectangle or a letter (rings, lines, outline icons) is drawn by vello, and every such scene used to
go to a texture the size of the whole window, recognised as "the same as last frame" only if it hadn't moved a pixel.
Flipping the dashboard's tabs redrew every ring of the home page into a 948×392 texture every frame: the lag. Now the scene
is measured (`bounds.rs`), drawn on a texture its own size in its own coordinates and laid at its place (`lay_at`: the
`composite` shader shifts its read by settings.zw, the pass is limited by a scissor). A scene moved by whole pixels matches
the last one (offsets compared within 1/64 px) and is simply laid again. At most 24 spare textures are kept.

## 11. Svg-значки как буквы / svg icons drawn like letters — `src/graphics/icon.rs`, `src/widgets/svg_icon.rs`, `src/graphics/renderer/{command,shape}.rs`, `src/graphics/gpu/{atlas,paint,dispatch}.rs`, `quads/batch.rs`, `src/lib.rs`

`amane::parse_icon(bytes)` разбирает одноцветный svg, `SvgIcon::new(icon, size).color(c)` рисует его. Прямой значок
растеризуется один раз на каждый размер в атлас букв и красится как буква (одна отрисовка на все значки, любой цвет,
плавная смена цвета при наведении); повёрнутый или растянутый — рисуется контуром (`Fill`), так что вращение и прочие
анимации работают. Цвета внутри svg не важны — важна форма.
`amane::parse_icon(bytes)` reads a one-colour svg, `SvgIcon::new(icon, size).color(c)` draws it. A straight icon is
rasterised once per size into the letter atlas and tinted like a letter (one draw for all icons, any colour, smooth hover
fades); a turned or stretched one is drawn from its outline (`Fill`), so rotation and other animations work. The colours
inside the svg don't matter, only the shape.

## 12. Переносы текста / text wrapping — `src/widgets/text.rs`, `src/widgets/text/lines.rs`

Слово шире всей строки (путь, длинное имя) теперь переносится по буквам, а не вылезает за свою область; новое
`Text::center()` ставит каждую строку по центру. Шелл пишет текст в известной ширине через `ui::para*` (переносы,
предел строк с «…», высота ровно по строкам), однострочный `label` — только для коротких подписей и чисел.
A word wider than the whole line (a path, a long name) now wraps between letters instead of running out of its area; the new
`Text::center()` centres each line. The shell writes text in a known width through `ui::para*` (wrapping, a line limit with
a "…", the height exactly as many lines as it takes); the one-line `label` is only for short captions and numbers.

## 13. Градиентная заливка фигур / gradient fill for shapes — `src/widgets/shape.rs`, `src/widgets/canvas.rs`, `src/graphics/renderer/shape.rs`

`Shape::fill_gradient(Gradient)` заливает фигуру холста градиентом на весь холст (волна визуализатора: от акцента у края
к прозрачному). `Renderer::gradient_path` — то же для любого контура.
`Shape::fill_gradient(Gradient)` fills a canvas shape with a gradient spread over the whole canvas (the visualiser's wave:
from the accent at the edge to transparent). `Renderer::gradient_path` does the same for any outline.

## 14. Конец перетаскивания / the end of a drag — `src/input/target.rs`, `src/input/pointer.rs`, `src/widgets/rectangle/targets.rs`

`Rectangle::on_release(f)` зовётся, когда отпустили кнопку после перетаскивания, начатого на этом прямоугольнике, — где
бы ни был указатель. Виджеты стола так сохраняют новое место и размер один раз в конце, а не на каждом шаге.
`Rectangle::on_release(f)` is called when the button is let go after a drag that started on this rectangle, wherever the
pointer is. The desktop widgets save their new place and size this way once at the end, not on every step.

## 15. Клик переживает перерисовку / a click survives a redraw — `src/input/pointer.rs`

Клик считался, только если номер цели при отпускании совпадал с номером при нажатии. Но целью становится каждый
прямоугольник, и стоит между нажатием и отпусканием появиться чему-то выше по дереву (рамка нового виджета, часы
перерисовались другим числом строк), номера сдвигаются — и клик терялся. Теперь при нажатии запоминается «форма» цели
(размер и где на ней нажали); другой номер при отпускании — всё равно тот же клик, если форма совпала до полпикселя.
A click only counted when the target's position in the list at release matched the one at the press. But every rectangle
is a target, and if something higher in the tree appears between press and release (a new widget's frame, a clock redrawn
with a different number of lines), the positions shift and the click was lost. Now the press remembers the target's
"shape" (its size and where on it the press landed); a different position at release is still the same click if the shape
matches within half a pixel.

## 16. Обрезка не режет сдвинутых детей / clipping doesn't cut moved children — `src/input/target.rs`

`clip()` сравнивал прямоугольник обрезки (в координатах обрезающего виджета) с областью цели в её собственных
координатах — без учёта сдвигов между ними. Ряд страниц борда сдвигается на текущую страницу внутри обрезки, и у всех
страниц, кроме первой, области целей оказывались «за краем»: на вкладке плеера не нажималась ни одна кнопка. Теперь углы
обрезки сначала переводятся в координаты цели (через её обратное преобразование, по описанному прямоугольнику).
`clip()` compared the clip rectangle (in the clipping widget's coordinates) with the target's area in its own coordinates,
ignoring the moves in between. The dashboard's strip of pages is shifted to the current page inside a clip, so for every
page but the first the targets' areas ended up "past the edge": not a single button on the player tab could be pressed.
Now the clip's corners are first taken into the target's coordinates (through its inverse, as a bounding box).

## 17. Общий масштаб скруглений и настоящие круги / one rounding scale and true circles — `src/style/radius.rs`, `src/style.rs`, `src/full.rs`, `src/lib.rs`

`amane::set_radius_scale(k)` умножает каждое скругление прямоугольников на `k` в одном месте (`Radius::resolve`), так
что весь интерфейс следует одной настройке; шелл привязывает её к скруглению окон (`windowRadius / 12`), вплоть до прямых
углов. `Full` (пилюли) при `k < 1` тоже сжимается, но больше половины стороны не растёт. Новый `amane::Round` — настоящий
круг, масштаб его не трогает (точки, аватар, цвета).
`amane::set_radius_scale(k)` multiplies every rectangle's rounding by `k` in one place (`Radius::resolve`), so the whole
interface follows one setting; the shell ties it to the windows' rounding (`windowRadius / 12`), down to square corners.
`Full` (pills) shrinks too below `k = 1` but never grows past half a side. The new `amane::Round` is a true circle the
scale leaves alone (dots, the avatar, colours).

## 18. Нажатие в окне / a press in the window — `src/layer_window.rs`, `src/wayland/{pointer,surface,windows,redraw}.rs`, `src/input.rs`

`LayerWindow::on_press(f)` зовётся на каждом нажатии кнопки мыши в окне — до того, как его услышат виджеты. Шелл так
закрывает меню и быстрые панельки, когда клик приходится на панель слоя Overlay (борд, окошки панели, меню приложений):
она лежит выше невидимой «ловушки» кликов мимо, и раньше меню, открытое из неё, было не убрать.
`LayerWindow::on_press(f)` runs on every mouse button press in the window, before the widgets hear it. The shell closes
menus and quick panels this way when a click lands on an Overlay panel (the dashboard, bar popups, the app menu): it sits
above the invisible "click outside" catcher, and a menu opened from it used to be impossible to dismiss.

### 17 (переделан) — равный радиус вместо пропорции / reworked: an equal radius instead of a ratio
Пропорция путала: рамка и карточки получали разные числа. Теперь `amane::set_radius_equal(Some(r))`: каждое ненулевое
скругление (и `Full`) становится ровно `r`, прямые углы остаются прямыми, `Round` — кругом. Углы, которые не влезают,
ужимаются вместе по правилу CSS (два соседних — не длиннее стороны), так что маленькая кнопка становится кругом, а не
ломаной фигурой. `set_radius_scale` убран.
The ratio was confusing: the frame and cards got different numbers. Now `amane::set_radius_equal(Some(r))`: every non-zero
rounding (and `Full`) becomes exactly `r`, square corners stay square, `Round` stays a circle. Corners that don't fit shrink
together the CSS way (two neighbours never longer than their side), so a small button becomes a circle, not a broken shape.
`set_radius_scale` is gone.
`amane::Own(r)` — собственный радиус предмета (углы кассеты, её окошка и наклейки): равный радиус его не трогает, как
`Round`, иначе «равное скругление» превращало бы кассету в пилюлю.
`amane::Own(r)` is an object's own radius (the corners of a cassette, its window and label): the equal radius leaves it alone,
like `Round`, or "equal rounding" would turn the cassette into a pill.

## 19. Кадры — между кругами событий / frames between rounds of events — `src/wayland/{compositor,surface,windows}.rs`, `src/wayland.rs`

Окно рисовалось прямо в обработчике `wl_callback.done`, внутри разбора событий Wayland. Показ кадра видеокартой (Vulkan
WSI) сам читает сокет и приносит следующий `done`; если кадр рисуется дольше обновления экрана, разбор событий не
кончался всё время, пока шла бесконечная анимация, — сокет IPC (все сочетания клавиш шелла) и таймеры не получали
очереди. Теперь `done` только помечает окно (`due`), а рисует `redraw_due()` после каждого круга `dispatch`.
A window was drawn right in the `wl_callback.done` handler, inside Wayland event dispatch. Presenting a frame on the GPU
(Vulkan WSI) reads the socket itself and brings the next `done`; with a frame that takes longer than the refresh, dispatch
never ended for as long as an endless animation ran, and the IPC socket (every shell key binding) and timers never got a
turn. Now `done` only marks the window (`due`), and `redraw_due()` draws it after each `dispatch` round.

## 20. Круглые концы — круглые и углы / round ends mean round corners — `src/graphics/gpu/shape.rs`

Обводка фигур всегда шла с острыми стыками (`Join::Miter`). Теперь `Cap::Round` скругляет и стыки, как пара
`stroke-linecap` + `stroke-linejoin` в SVG: белая высечка у наклеек кассеты идёт ровно вокруг фигуры, а не выпускает шипы
на острых концах звезды и месяца; линии графиков с круглыми концами тоже без шипов на изломах.
Shape strokes always had sharp joins (`Join::Miter`). Now `Cap::Round` rounds the joins too, like `stroke-linecap` +
`stroke-linejoin` paired in SVG: the cassette stickers' white die-cut border runs evenly around the figure instead of
sprouting spikes at the sharp tips of a star or a moon; graph lines with round ends lose the spikes at their bends too.

## 21. Бюджет для уменьшенных копий / a budget for small copies — `src/graphics/image.rs`, `src/graphics/gpu/forget.rs`

Полноразмерные картинки Аманэ и раньше отпускала, когда их никто не показывает, а уменьшенные копии (`thumbnail`) держала
вечно: шелл, который показал много обложек или заблокировался сто раз (каждый раз новый размытый снимок), только рос. Теперь
у каждой записи — когда её просили в последний раз, и после кадра, в котором что-то перестало показываться, `image::trim()`
держит непоказываемые копии в 48 МБ, выбрасывая самые давние. Показываемые где угодно не трогаются.
Amane always let go of full-size pictures nobody shows, but kept small copies (`thumbnail`) forever: a shell that showed many
covers or locked a hundred times (a new blurred snapshot each time) only grew. Now every entry knows when it was last asked
for, and after a frame where something stopped showing, `image::trim()` keeps the unshown copies within 48 MB, dropping the
stalest. Copies shown anywhere are never touched.

## 22. Насколько прокручено / how far it's scrolled — `src/widgets/scroll_area.rs`

`ScrollArea::offset(id)` — сколько прокручена область с этим именем. Так длинный список строит только видимые строки:
прокрутка и так запускает вид заново (`kit::virtual_list` в шелле).
`ScrollArea::offset(id)` tells how far the area with this name is scrolled. That lets a long list build only the visible rows:
scrolling runs the view again anyway (`kit::virtual_list` in the shell).

## 23. Точка поворота и растяжение по осям / the transform origin and per-axis stretch — `src/widgets/rectangle.rs`, `src/widgets/rectangle/transform.rs`

`Rectangle::origin(x, y)` — точка (в долях размера), вокруг которой работают масштаб, растяжение и поворот (по умолчанию
центр); `Rectangle::stretch(sx, sy)` — масштаб по осям поверх `scale`. Меню раскрывается из точки клика, окошко
выдавливается из края.
`Rectangle::origin(x, y)` is the point (in fractions of the size) scale, stretch and rotation work around (the centre by
default); `Rectangle::stretch(sx, sy)` is a per-axis scale on top of `scale`. A menu unfolds from the click, a popup extrudes
out of an edge.

## 24. Пружины / springs — `src/animation.rs`

`Easing::Spring(bounce)` — настоящая затухающая пружина, успокаивается к концу длительности (0 — без перелёта, 0.5 —
качается). `Animation::to()` переносит текущую скорость в новый отрезок (`Blend::span`, для чисел), так что прерванная
пружина не останавливается намертво, а разворачивается плавно. `Animation::target()` — куда сейчас едет.
`Easing::Spring(bounce)` is a real damped spring that settles by the end of the duration. `Animation::to()` carries the current
speed into the new leg (`Blend::span`, for numbers), so an interrupted spring turns smoothly instead of stopping dead.
`Animation::target()` tells where it's heading.

## 25. Коробка с виджетом — тоже виджет / a boxed widget is a widget — `src/widgets.rs`

`impl Widget for Box<dyn Widget>`: обёртка (пункт списка, приходящий по очереди) принимает то, что лежит в списке.
`impl Widget for Box<dyn Widget>`: a wrapper (a list item arriving in turn) takes what the list holds.

## 26. Свои запасные шрифты / own fallback fonts — `src/graphics/font.rs`, `src/lib.rs`

`amane::set_fallback_fonts(&[...])` — семейства, которые спрашиваются раньше Noto для букв, которых нет в шрифте текста.
С пиксельным шрифтом интерфейса и Unifont здесь недостающие буквы тоже остаются пиксельными.
`amane::set_fallback_fonts(&[...])` sets families asked before Noto for letters the text's font lacks. With a pixel interface
font and Unifont here, the missing letters stay pixelated too.

## 27. Наведение после смены кадра и пустые прокрутки / hover after a frame change and empty scrolls — `src/input/pointer.rs`

Зоны клика нового кадра заменяют старые по номерам, и когда раскладка менялась под неподвижным курсором (закрыли карточку,
окно сжалось), номера «наведённых» указывали на чужие зоны или за конец списка: виджет так и не слышал «курсор ушёл»
(уведомления переставали исчезать, кнопки оставались подсвеченными). Теперь после каждого кадра наведение меряется
заново: что больше не под курсором — слышит «ушёл» через обработчик старого кадра, что стало — «пришёл»; неизменная зона
(тот же номер и размер) не слышит ничего. И тачпадное «пальцы остановились» (нулевой сдвиг) больше не передаётся как
прокрутка.
A new frame's hit areas replace the old ones by position, and when the layout changed under a still pointer the hovered
positions pointed at other areas or past the end: a widget never heard "left" (notifications stopped expiring, buttons stayed
lit). Now hover is measured again after every frame: what isn't under the pointer hears "left" through the old frame's handler,
what newly is hears "entered", an unchanged spot hears nothing. And a touchpad's "fingers stopped" (zero distance) is no longer
handed on as a scroll.

## 28. Композитор ушёл — тихий выход / the compositor left: a quiet exit — `src/wayland.rs`

Когда композитор закрывает соединение (выход из сеанса, mango закрылся), цикл событий заканчивается с сообщением в журнале,
а не паникой: раньше выход из сеанса выглядел в журнале и в дампах как падение шелла.
When the compositor closes the connection (logging out, mango quitting), the event loop ends with a line in the log instead of
a panic: logging out used to look like a shell crash in the log and in core dumps.

## 29. Цветные эмодзи / colour emoji — `src/graphics/font.rs`, `src/graphics/letter.rs`, `src/graphics/gpu/emoji.rs`, `paint.rs`, `glyph.rs`, `renderer/text.rs`, `widgets/text/lines.rs`

Буквы рисовались только контурами, а у шрифтов эмодзи контуров нет — картинки (CBDT у Noto Color Emoji, sbix у Apple)
или цветные слои (COLR у Twemoji), и эмодзи были пустым местом: флаги в названиях серверов VPN, смайлы в уведомлениях.
Теперь `font::measure_text` делит текст на кусочки: обычные буквы — по одной, как раньше (и обычный текст идёт старым быстрым
путём), а эмодзи-последовательность (флаг из двух региональных букв, оттенок кожи, семья через ZWJ, «❤️» с FE0F, флаг
региона на тегах) собирается шрифтом эмодзи через шейпер swash и становится одной буквой. Шрифт эмодзи — то, что fontconfig
отдаёт за `emoji`, если в нём есть цвет; знаки, которые по Unicode и так картинки (😀), тоже идут к нему, мимо запасных
шрифтов приложения (Unifont нарисовал бы их одноцветными). Цветная буква рисуется не через атлас покрытия, а картинкой RGBA
своими цветами (`gpu/emoji.rs`, кэш по шрифту, букве и размеру); «❤» без FE0F остаётся текстовым, как и должно.
Известное: клавиши «1️⃣» swash собирает не в один знак — цифра и рамка отдельно.
Letters were drawn as outlines only, and emoji fonts have none: they hold pictures (CBDT in Noto Color Emoji, sbix in Apple's)
or colour layers (COLR in Twemoji), so emoji were empty space: flags in VPN server names, smileys in notifications. Now
`font::measure_text` splits text into pieces: plain letters one by one as before (plain text keeps the old fast path), and an
emoji sequence (a flag of two regional letters, a skin tone, a ZWJ family, "❤️" with FE0F, a tag-based region flag) is shaped
by the emoji font through swash's shaper and becomes one letter. The emoji font is what fontconfig gives for `emoji` if it has
colour; characters that Unicode shows as pictures anyway (😀) go to it too, past the app's fallback fonts (Unifont would draw
them in one colour). A colour letter isn't drawn through the coverage atlas but as an RGBA picture in its own colours
(`gpu/emoji.rs`, cached by font, letter and size); "❤" without FE0F stays text, as it should.
Known: swash doesn't combine keycaps "1️⃣" into one glyph: the digit and the frame come out separately.

## 30. Значки приложений: тема и папки по спецификации / app icons: the theme and folders per the spec — `src/services/apps/icons.rs`, `parse.rs`, `desktop_app.rs`, `src/lib.rs`

Список папок темы читался из index.theme отдельно в каждой базовой папке, и базовая папка без своего index.theme
пропускалась — а в `~/.local/share/icons/hicolor` его обычно нет, хотя именно туда Steam кладёт значки игр
(`steam_icon_<номер>`). По спецификации index.theme лежит хотя бы в одной базовой папке, а его список действует во всех;
теперь так. `amane::set_icon_theme(name)` — тема, которую выбрало приложение (раньше той, что у GTK и dconf). У ярлыка —
`wm_class()` (StartupWMClass): окно «TelegramDesktop» находит ярлык `org.telegram.desktop`.
A theme's folder list was read from index.theme separately in each base folder, and a base folder without its own index.theme
was skipped, while `~/.local/share/icons/hicolor` usually has none even though that's where Steam puts its game icons
(`steam_icon_<id>`). Per the spec index.theme lies in at least one base folder and its list holds in all of them; now it does.
`amane::set_icon_theme(name)` sets the theme the app chose (asked before GTK's and dconf's). A shortcut has `wm_class()`
(StartupWMClass): the "TelegramDesktop" window finds the `org.telegram.desktop` shortcut.

## 31. Картинка с круглой дыркой / a picture with a round hole — `src/widgets/rectangle.rs`, `rectangle/draw.rs`, `src/graphics/renderer/shape.rs`, `command.rs`, `src/graphics/gpu/image.rs`, `dispatch.rs`, `paint.rs`

Картинку Аманэ рисовал только внутри скруглённого прямоугольника, поэтому обложку на наклейке пластинки нельзя было
показать с настоящей дыркой посередине — сквозь неё было бы видно обложку, а не то, что под пластинкой. Теперь у
прямоугольника есть `.hole(r)`: у картинки-заливки посередине круглая дырка радиуса r. Дырка едет в `Command::Image`
(`hole`, 0 — нет), такая картинка всегда идёт через vello (квады умеют резать только скруглённым прямоугольником), а в
`draw_image` к контуру обрезки добавляется круг и обрезка идёт по правилу «чёт-нечет» — круг становится дыркой. Поворот,
масштаб и прочее работают как у обычной картинки.
Amane drew a picture only inside a rounded rectangle, so a cover on a record's label couldn't have a real hole in the middle:
the cover would show through it instead of what's under the record. Now a rectangle has `.hole(r)`: an image fill gets a
round hole of radius r in its middle. The hole travels in `Command::Image` (`hole`, 0 is none), such a picture always goes
through vello (the quads can only clip to a rounded rectangle), and `draw_image` adds a circle to the clip outline and clips
by the even-odd rule, so the circle becomes a hole. Rotation, scale and the rest work as for any picture.

## 32. Сочетания с модификаторами и перехват сочетаний композитора / shortcuts with modifiers and holding off the compositor's shortcuts — `src/chord.rs`, `src/wayland.rs`, `src/wayland/keyboard.rs`, `src/wayland/grab.rs`, `src/wayland/wake.rs`, `src/lib.rs`, `Cargo.toml`

Чтобы переназначать сочетания прямо в настройках, шеллу нужно знать, какое сочетание нажали целиком, а Аманэ отдавал
клавишу без модификаторов, да и mango перехватывал свои сочетания раньше окна. Теперь:
- `amane::Chord {ctrl, alt, shift, logo, key}` и `last_chord()` — последнее нажатие с модификаторами. Модификаторы
  запоминаются в `update_modifiers`, имя клавиши — keysym первого уровня первой раскладки из своей xkb-раскладки
  (`xkbcommon` 0.8, собирается в `update_keymap` из того же файла, что и у SCTK). Так «Super+Ы» в русской раскладке
  остаётся «Super+s», как его и сравнивает mango (`xkb_keysym_to_lower`). Сочетание запоминается в `press_key` до
  передачи клавиши полю ввода или `on_key`;
- `grab_keys(имя_окна, вкл)` — на время записи окно просит у композитора `zwp_keyboard_shortcuts_inhibit_manager_v1`
  не перехватывать сочетания (mango это умеет, `allow_shortcuts_inhibit` по умолчанию включён). Просьбы применяются в
  обработчике пробуждения (`apply_grabs` в `wayland/grab.rs`): для каждого окна, которое показывает этот вид, создаётся
  или удаляется ингибитор; ингибиторы закрытых окон чистятся;
- `unfocus_text()` — снять фокус с поля ввода, чтобы нажатия не уходили в поиск во время записи.
To reassign shortcuts right in the settings the shell must know the whole combination pressed, but Amane passed the key
without modifiers, and mango grabbed its shortcuts before the window anyway. Now:
- `amane::Chord {ctrl, alt, shift, logo, key}` and `last_chord()`: the last press with its modifiers. Modifiers are kept
  in `update_modifiers`; the key's name is the level-one keysym of the first layout from an own xkb keymap (`xkbcommon`
  0.8, compiled in `update_keymap` from the same file SCTK gets). So "Super+Ы" on a Russian layout stays "Super+s", the way
  mango compares it (`xkb_keysym_to_lower`). The chord is stored in `press_key` before the key goes to a text field or
  `on_key`;
- `grab_keys(window_name, on)`: while recording, the window asks the compositor through
  `zwp_keyboard_shortcuts_inhibit_manager_v1` not to grab shortcuts (mango supports it, `allow_shortcuts_inhibit` is on by
  default). Requests are applied in the wake handler (`apply_grabs` in `wayland/grab.rs`): an inhibitor is created or
  destroyed for every window showing that view; closed windows' inhibitors are pruned;
- `unfocus_text()`: drop the text field's focus so key presses don't land in the search while recording.

## 33. Наклон в перспективе / a tilt in perspective — `src/widgets/rectangle.rs`, `rectangle/transform.rs`, `rectangle/draw.rs`, `src/graphics/perspective.rs` (новый / new), `renderer.rs`, `renderer/command.rs`, `gpu.rs`, `gpu/pass.rs`, `gpu/flush.rs`, `gpu/paint.rs`, `gpu/dispatch.rs`, `gpu/warp.wgsl` (новый / new)

Неко захотел, чтобы кассета при смене раскладки «Музыки» уезжала и въезжала с наклонами, «псевдо-3д». Аффинные
преобразования (поворот, растяжение, сдвиг) параллельные края оставляют параллельными, и наклон из них не выходит —
выходит перекос. Теперь у прямоугольника есть `.tilt(pitch, yaw)`: поворот в градусах вокруг горизонтальной оси (больше —
верхний край уходит вглубь) и вертикальной (больше — правый край уходит вглубь), вокруг `origin`, глаз — в двух размерах
прямоугольника перед ним. Как устроено:
- `perspective::tilted` считает, куда попадают углы прямоугольника после поворота и проекции, а `perspective::back` —
  матрицу 3×3 (гомографию), которая ведёт пиксель картинки обратно к точке плоского рисунка (по Хекберту: квадрат →
  четырёхугольник, обратная — через присоединённую матрицу);
- `Renderer::warp` кладёт группу с этой матрицей (`Command::Group` получил поле `warp`), обе четвёрки углов — уже в
  пикселях экрана;
- группа рисуется на своём холсте плоской и целиком, а потом проход `warp.wgsl` кладёт её на холст окна: для каждого
  пикселя матрица даёт точку холста группы, цвет — смесью четырёх соседей (цвета там уже с альфой, так что смесь точная).
  Отрезки остаются прямыми, дальний край короче — настоящая перспектива;
- клипы вокруг наклонённой группы обрезают её по своей рамке (скругление пропускается), внутри повёрнутого клипа (его
  рисует vello целиком) наклон теряется — группа ложится плоской;
- `Pass` научился брать шейдер не только из `passes.wgsl` и любое число настроек (`run_with`).
Пока наклона нет, ничего не меняется; наклонённый прямоугольник стоит своего холста (с правкой 34 — размером с себя), поэтому
он для движения, а не для покоя. Область нажатий остаётся плоской.
Neko wanted the cassette to leave and come in tilting when the "Music" layout changes, "pseudo-3D". Affine transforms keep
parallel edges parallel, so they make a skew, not a tilt. Now a rectangle has `.tilt(pitch, yaw)`: degrees around the
horizontal axis (more: the top edge goes away) and the vertical one (more: the right edge goes away), around `origin`, with
the eye two sizes in front. How: `perspective::tilted` finds where the corners land after the turn and the projection;
`perspective::back` builds the 3×3 matrix (a homography) taking a pixel of the picture back to the flat drawing (Heckbert's
square-to-quad, inverted through the adjugate); `Renderer::warp` lays the group with it (`Command::Group` got a `warp`
field), both corner sets in screen pixels; the group is drawn flat and whole on its own canvas, then `warp.wgsl` lays it on
the window: for each pixel the matrix gives a spot of the group's canvas, the colour a mix of four neighbours (premultiplied,
so exact). Lines stay straight and the far edge gets shorter: real perspective. Clips around a tilted group cut it at their
box (rounding skipped); inside a turned clip (vello draws it whole) the tilt is lost and it lies flat. `Pass` can take a
shader from another file and any number of settings (`run_with`). Nothing changes without a tilt; a tilted rectangle costs a
canvas of its own (its own size since patch 34), so it's for motion, not for rest. The hit area stays flat.

## 34. Группа на холсте своего размера / a group on a canvas its own size — `src/graphics/gpu/part.rs` (новый / new), `gpu/paint.rs`, `gpu/bounds.rs`, `gpu/flush.rs`, `gpu/warp.wgsl`, `gpu.rs`, `src/graphics/perspective.rs`

Полупрозрачная или наклонённая группа брала холст размером с окно на каждый кадр, даже если сама была с кнопку: из-за этого
когда-то и дёргалась смена кассеты. Теперь `part::extent` меряет, где группа рисует (прямоугольники, контуры, тени, картинки,
буквы и значки — с запасом, вложенные клипы — не больше своей рамки), `part::snap` округляет рамку до целых пикселей с
запасом под мягкие края и стороны — вверх до 32 (двигающаяся группа берёт тот же холст из запаса снова), `part::shift`
сдвигает все её команды так, чтобы рамка начиналась в 0, 0 (вложенный наклон — со сдвигом матрицы, `perspective::moved`), и
результат кладётся обратно на место: обычная группа — `lay_part` (только своя рамка), наклонённая — проходом `warp.wgsl` со
сдвигом холста в настройках и только там, куда она падает после поворота (`perspective::landing`), с учётом клипов вокруг.
Группа, которую не измерить (внутри размытие или шейдер — они читают холст вокруг), рисуется по-старому, на холсте во всё
окно; пустая группа не рисуется вовсе.
A faded or tilted group took a window-sized canvas every frame, even when it was button-sized (which is what once made the
cassette change stutter). Now `part::extent` measures where the group draws (rectangles, outlines, shadows, pictures, letters
and icons with room to spare, nested clips no bigger than their box), `part::snap` rounds the box to whole pixels with room
for soft edges and sides rounded up to 32 (a moving group takes the same canvas from the spares again), `part::shift` moves
all its commands so the box starts at 0, 0 (a nested tilt with its matrix moved, `perspective::moved`), and the result goes
back to its place: a plain group with `lay_part` (its own box only), a tilted one through `warp.wgsl` with the canvas offset
in the settings and only where it lands after the turn (`perspective::landing`), clips around included. A group that can't be
measured (a blur or shader inside reads the canvas around it) is drawn the old way on a window-sized canvas; an empty group
isn't drawn at all.

## 35. Действия из .desktop / .desktop actions — `src/services/apps/desktop_app.rs`, `parse.rs`, `apps.rs`, `services.rs`, `lib.rs`

Программы описывают в .desktop не только запуск, но и действия: «новое приватное окно», «новый документ» (`Actions=` и
разделы `[Desktop Action id]`). Аманэ их пропускал. Теперь у `DesktopApp` есть `actions()` — список `DesktopAction` (имя с
переводом по LANG, как у названия, и команда без %-кодов, `launch()`), в том порядке, в каком их перечисляет `Actions=`;
действие без имени или команды пропускается, неперечисленные разделы не берутся.
Programs describe actions in their .desktop besides plain launching ("new private window", "new document": `Actions=` and
`[Desktop Action id]` sections). Amane skipped them. Now `DesktopApp` has `actions()`, a list of `DesktopAction` (the name
translated by LANG like the title, the command without %-codes, `launch()`), in the order `Actions=` lists them; an action
without a name or command is skipped, unlisted sections aren't taken.

## 36. Запись в службу не встаёт в очередь / a service write never queues — `src/services.rs`

`RwLock` из std, как только писатель встал в очередь, не пускает новых читателей. А вид, который читает службу второй раз
(вспомогательная функция внутри `view()` снова берёт тему, пока внешнее чтение ещё держится), тогда ждёт писателя, а
писатель ждёт вид: шелл намертво зависал, если настройка менялась в неудачный момент (в песочнице — правка settings.json, пока
открыты настройки). Теперь `Service::write` не встаёт в очередь: пробует `try_write` и, пока кто-то читает, коротко спит
(200 мкс), так что повторное чтение на том же потоке всегда проходит. Тест `a_nested_read_survives_a_waiting_writer`.
std's `RwLock` turns away new readers as soon as a writer queues. A view that reads a service a second time (a helper inside
`view()` taking the theme again while the outer read is still held) then waits for the writer, which waits for the view: the
shell froze for good if a setting changed at the wrong moment (in the sandbox, editing settings.json with the settings open).
Now `Service::write` never queues: it tries `try_write` and naps briefly (200 µs) while someone reads, so a repeated read on
the same thread always goes through. Test: `a_nested_read_survives_a_waiting_writer`.

## 37. Пустое поле не держит стрелки вбок / an empty field lets the sideways arrows go — `src/input/focus.rs`

Поле ввода в фокусе забирало все клавиши, кроме ↑↓, Tab и прочих, поэтому в меню приложений (поиск печатается сразу, поле
всегда в фокусе) ←/→ двигали курсор в пустом поле, а по сетке не ходили. Теперь, пока поле пустое, ←/→, Home и End идут
окну: двигать в пустом поле нечего. Стоит что-то напечатать — стрелки снова двигают курсор в тексте.
A focused text input took every key except ↑↓, Tab and the like, so in the app menu (search types right away, the field is always
focused) ←/→ moved the cursor in an empty field instead of walking the grid. Now, while the field is empty, ←/→, Home and End go to
the window: there's nothing to move through. Once something is typed, the arrows move the cursor in the text again.

## 38. Сбой не роняет шелл / a failure doesn't bring the shell down — `src/safe.rs` (новый / new), `src/ipc.rs`, `src/services.rs`, `src/wayland/redraw.rs`, `windows.rs`, `pointer.rs`, `keyboard.rs`, `seat.rs`, `lock.rs`, `src/graphics/gpu/flush.rs`, `src/process.rs`

Паника в одном виде, обработчике нажатия или клавиши, в ipc-вызове раньше завершала весь шелл. Теперь она ловится на месте
(`safe::guarded`): вид оставляет на экране прошлый кадр, нажатие или клавиша теряются, ipc отвечает словами; чтения служб,
которые держал упавший код, отпускаются при раскрутке. `expect` там, где сбой возможен на ходу (vello не нарисовал сцену,
сиденье не отдало указатель или клавиатуру, не запустилась программа, не ушла разблокировка), заменены на сообщение в журнал.
Запись в службу, прождавшая 3 с на рисующем потоке, — это чтение той же службы выше по тому же потоку, то есть вечное
ожидание (шелл замирал: курсор на месте, сочетания мертвы): теперь она паникует, раскрутка отпускает чтение, шелл живёт
дальше, а журнал называет службу; на других потоках — одно предупреждение. Тест `a_panic_becomes_none`.
A panic in one view, one press or key handler, or one ipc call used to end the whole shell. Now it's caught in place
(`safe::guarded`): the view keeps the last frame on screen, the press or key is lost, ipc answers in words; service reads the
failed code held are released while unwinding. `expect`s where a failure can happen at run time (vello couldn't draw a scene,
the seat wouldn't give a pointer or keyboard, a program didn't start, the unlock didn't go out) became log messages. A service
write that has waited 3 s on the drawing thread is waiting for a read of the same service further up that same thread, i.e.
forever (the shell froze: the cursor in place, shortcuts dead): now it panics, unwinding releases the read, the shell lives on
and the log names the service; other threads warn once. Test: `a_panic_becomes_none`.

## 39. Курсив, фокус поля, код выхода при потере видеокарты / italic, a field's focus, an exit code for a lost GPU — `src/widgets/text.rs`, `src/graphics/font.rs`, `src/chord.rs`, `src/graphics/gpu/shared.rs`

`Text::italic()` — курсивное начертание семейства (у шрифта без курсива текст остаётся прямым); стиль, которого у шрифта нет,
больше не паника, а обычное начертание. `text_focused(id)` — у этого ли поля сейчас клавиатура (блокнот правит строку, пока её
поле в фокусе). Потеря видеокарты завершает шелл кодом 70, а не 1: сторож prismshell по коду пишет причину и поднимает шелл.
`Text::italic()` is the family's italic face (a font without one stays upright); a style the font lacks is no longer a panic but
the plain face. `text_focused(id)` tells whether this field has the keyboard now (the notepad edits a line while its field is
focused). A lost GPU ends the shell with code 70 instead of 1: prismshell's guard reads the reason from the code and brings it up.

## 40. Курсор поля, «упор» и Delete / a field's cursor, the "bounce" and Delete — `src/widgets/text_input.rs`, `text_input/field.rs`, `text_input/targets.rs`

`TextInput::cursor(id)` и `TextInput::set_text_at(id, text, cursor)` — где курсор и поставить его (в буквах). `on_bounce(f)` —
Backspace в начале или Delete в конце ничего не поменяли (блокнот склеивает строки, снимает галочку). Delete стирает букву
справа от курсора.
`TextInput::cursor(id)` and `TextInput::set_text_at(id, text, cursor)` read and place the cursor (in letters). `on_bounce(f)`:
Backspace at the start or Delete at the end changed nothing (the notepad joins lines, takes a checkbox off). Delete erases the
letter right of the cursor.

## 41. Автоповтор клавиш и «у какого окна клавиатура» / key repeat and "which window has the keyboard" — `src/wayland.rs`, `src/wayland/seat.rs`, `src/wayland/keyboard.rs`, `src/chord.rs`

Клавиатура создаётся с автоповтором (частота и задержка — от композитора): зажатый Backspace стирает дальше, стрелка идёт
дальше — во всех полях и окнах. Клавиатура, объявленная до цикла событий, ждёт его. `keyboard_window()` — пространство имён
нашего слоя, у которого сейчас клавиатура (блокнот заканчивает правку, когда клавиатура ушла со стола).
The keyboard is made with key repeat (the rate and delay come from the compositor): a held Backspace erases on, an arrow walks
on, in every field and window. A keyboard announced before the event loop waits for it. `keyboard_window()` is the namespace of
our layer that has the keyboard now (the notepad ends editing when the keyboard leaves the desktop).

## 42. Радиус семейства окна / a window's family radius — `src/style/radius.rs`, `src/style.rs`, `src/lib.rs`, `src/wayland/redraw.rs`

`radius_family()` — радиус семьи окна, которое сейчас строится (свои «собственные» скругления prismshell ужимает до него).
`set_radius_family(Some(r))` из вида окна: на этот кадр этого окна `r` встаёт на место равного скругления (все скругления, таблетки
тоже, и `radius_equal()` отдаёт его). Каждая перерисовка начинается без него, так что другие окна не задеты. prismshell так даёт
настройкам и полноценным менеджерам своё «квадратное» семейство, не трогая мини-менеджеры, меню и борд.
`radius_family()` is the family radius of the window being built (prismshell shrinks its "own" roundings to it).
`set_radius_family(Some(r))` from a window's view: for this frame of this window `r` takes the equal radius's place (every rounding,
pills included, and `radius_equal()` returns it). Every redraw starts without it, so other windows are untouched. prismshell uses it
to give the settings and the full managers their own "square" family without touching the mini-managers, the menu and the board.

## 43. Жест колёсика держится за своё место / a wheel gesture keeps to its spot — `src/input/pointer.rs`

Пока колёсико крутится без пауз дольше 350 мс, прокрутка остаётся у той области, где жест начался (если она всё там же): список,
который листают, больше не останавливается, когда под курсор въезжает ползунок, и ползунок не забирает остаток жеста.
While the wheel keeps turning with no pause over 350 ms, the scroll stays with the area where the gesture began (if it's still
there): a list being scrolled no longer stops when a slider slides under the pointer, and the slider doesn't take the rest of
the gesture.


## 44. Шрифт полей ввода / the inputs' font — `src/widgets/text_input.rs`, `src/widgets.rs`, `src/lib.rs`

Поле ввода рисовало текст семейством по умолчанию, мимо шрифта интерфейса. Теперь у `TextInput` есть `.font()` и `.weight()`,
а без них берётся общее значение `set_input_font(семейство, начертание)` — шелл ставит его при каждом чтении настроек.
An input drew its text in the default family, past the interface font. `TextInput` now has `.font()` and `.weight()`; without
them it takes the shared `set_input_font(family, weight)`, which the shell sets on every settings read.

## 45. Отзывчивые кнопки / button feel — `src/feel.rs`, `src/input/pointer.rs`, `src/widgets/rectangle/draw.rs`, `src/widgets/rectangle/transform.rs`, `src/lib.rs`

Любой прямоугольник с нажатием и курсором-рукой чуть подрастает под указателем (на ~3 px) и приседает от нажатия (на ~6 px).
Указатель запоминает место кнопки под собой и нажата ли она; прямоугольник при рисовании узнаёт себя по месту. Только рисунок —
область нажатия не меняется. Свой scale, поворот или наклон — не трогаем. Выключается `set_feel(false)`.
Any rectangle with a click and a hand cursor grows a little under the pointer (~3 px) and squats when pressed (~6 px). The
pointer remembers the spot of the button under it and whether it's held; a rectangle recognises itself by that spot while
drawing. Only the drawing: the hit area stays. Its own scale, turn or tilt is left alone. Off with `set_feel(false)`.

## 46. Выход из блокировки с анимацией / a lock screen's way out — `src/services/lock.rs`, `src/wayland/lock.rs`

После верного пароля экраны блокировки живут ещё `Lock::set_exit_ms(мс)` — шелл успевает растворить блокировку и убрать
размытие, и только потом композитор снимает её. `leaving_ms()` — сколько прошло с верного пароля; `Lock::refresh()` —
перерисовать всё из любого потока. `Lock::set_hold(true)` держит блокировку и после `exit_ms`, пока шелл не отпустит
(`set_hold(false)`): так шелл успевает нарисовать свою накладку поверх стола.
After a good password the lock screens stay up for `Lock::set_exit_ms(ms)` more, so the shell can dissolve the lock and take the
blur away before the compositor lifts it. `leaving_ms()` is the time since the good password; `Lock::refresh()` redraws
everything from any thread. `Lock::set_hold(true)` keeps the lock up past `exit_ms` until the shell lets go (`set_hold(false)`),
so the shell can draw its cover over the desktop first.

## 47. Строка текста как контур SVG / a line of text as an SVG outline — `src/graphics/renderer/text.rs`, `src/graphics.rs`, `src/lib.rs`

`text_svg_path(текст, размер, семейство, начертание, x, y)` — контуры букв строки как данные пути SVG (и ширина строки):
шелл рисует ими подписи в файлах, которые собирает без видеокарты (вывод редактора скриншотов через resvg).
`text_svg_path(text, size, family, weight, x, y)`: the letters' outlines of a line as SVG path data (and the line's width): the
shell draws captions with them in files it builds without the GPU (the screenshot editor's export via resvg).

## 48. Картинка как пиксели RGBA / a picture as RGBA pixels — `src/graphics/image.rs`, `src/lib.rs`

`read_image_rgba(путь)` — файл картинки (PNG, JPEG, SVG — всё, что умеет Аманэ) как ширина, высота и обычные пиксели RGBA:
шелл накладывает ими наклейки в редакторе скриншотов.
`read_image_rgba(path)`: a picture file (PNG, JPEG, SVG: whatever Amane reads) as width, height and plain RGBA pixels: the shell
lays stickers with them in the screenshot editor.

## 49. Обводки значков точнее / finer icon strokes — `src/graphics/icon.rs`

Линия в svg-значке превращается в контур обводки для отрисовки с поворотом или увеличением (наведение, «отклик»). Раньше
обводка раскладывалась с точностью для размера 1:1, и круглые линии на увеличении шли гранями; теперь — с запасом в 4 раза.
A line in an svg icon becomes its stroke's outline for drawing turned or scaled (hover, "feel"). The stroke used to be laid
out for 1:1, so curved lines went faceted when scaled up; now it's laid out 4 times finer.


## 50. Отклик кнопок по окнам, кегль ступеньками / button feel per window, the text size in steps — `src/feel.rs`, `src/input/pointer.rs`, `src/graphics/renderer/text.rs`

Подсветку «отклика» (кнопка подрастает под указателем) гасит только то окно, которое её зажгло: раньше любая перерисовка
другого окна (панель с секундами — раз в секунду) гасила её, кнопка сжималась и снова росла — «сердцебиение». Кегль текста на
экране округляется до четверти пикселя: под анимацией масштаба буквы больше не растрируются заново каждый кадр.
Only the window that lit the "feel" highlight may put it out: any other window's redraw (a bar with seconds, once a second)
used to put it out, so the button shrank and grew again, a "heartbeat". The on-screen text size is rounded to a quarter pixel,
so letters aren't rasterised anew every frame under a scale animation.

## 51. Одинаковый кадр не рисуется / an identical frame isn't drawn — `src/graphics/renderer/fingerprint.rs`, `src/graphics/gpu/present.rs`

Отпечаток списка команд кадра; совпал с тем, что на экране, — видеокарта не трогается (`AMANE_NOSKIP=1` выключает). В
`AMANE_FRAMES=1` такие кадры помечены `same`, а у нарисованных — сколько сцен vello нарисовано заново и сколько взято готовыми.
A fingerprint of the frame's commands; when it matches what's on screen the GPU isn't touched (`AMANE_NOSKIP=1` turns it off).
`AMANE_FRAMES=1` marks such frames `same`, and drawn ones show how many vello scenes were drawn anew and how many reused.

## 52. Скрытое за обрезкой не рисуется / what the clips hide isn't drawn — `src/graphics/gpu/paint.rs`

Команда целиком за пределами обрезки (строки длинного списка вне прокрутки) пропускается до отрисовки. Раньше рисовался весь
список, и фигура в каждой строке открывала новую сцену vello: VPN с большой подпиской — ~44 сцены на кадр вместо 6.
A command wholly outside the clips (a long list's rows outside the scroll) is skipped before drawing. The whole list used to be
drawn, and each row's shape opened another vello scene: the VPN with a big subscription went through ~44 scenes a frame, not 6.

## 53. Замер кадров на ходу и имена потоков / frame summary at runtime and thread names — `src/timing.rs`, `src/services/store.rs`

`timing::summary_to(path)` раз в секунду пишет по строке на окно (кадры, сколько пропущено как одинаковые, шаги, худший кадр,
vello) и кто будил окна; включается без перезапуска (`prismshell ipc perf`). Потоки служб названы по типу службы — их видно в
/proc и в отчёте замера.
`timing::summary_to(path)` writes a line per window once a second (frames, how many skipped as identical, the steps, the worst
frame, vello) and who woke the windows; it turns on without a restart (`prismshell ipc perf`). Service threads are named after the
service type, so /proc and the profile report show them.

## 54. Предел кадров / a frame cap — `src/frame_cap.rs`, `src/wayland/windows.rs`, `src/wayland.rs`

`set_max_fps(n)`: окно, чей прошлый кадр был слишком недавно, остаётся «должным» и рисуется на следующем круге; цикл спит ровно
до ближайшего такого окна. Анимации идут по часам, так что просто делают меньше шагов. Шелл ставит свой предел от сети и от
батареи (fpsAc, fpsBattery).
`set_max_fps(n)`: a window whose last frame was too recent stays due and is drawn on a later round; the loop sleeps exactly until
the earliest such window. Animations run by the clock, so they just take fewer steps. The shell sets one cap on mains and one on
battery (fpsAc, fpsBattery).

## 55. Метка стопки уведомлений / notification stack tags — `src/services/notifications*`

`x-canonical-private-synchronous` или `x-dunst-stack-tag`: новое уведомление того же приложения с той же меткой занимает место
старого, как с replaces_id (батарея, громкость из скриптов).
`x-canonical-private-synchronous` or `x-dunst-stack-tag`: a new notification from the same app with the same tag takes the old
one's place, as with replaces_id (the battery, volume from scripts).

## 56. Второй экземпляр — не паника / a second instance isn't a panic — `src/wayland/socket.rs`

Перезапуск поднимает новый шелл, пока старый ещё закрывается: новый ждёт до 3 с, а если старый правда работает — тихо выходит.
A restart starts the new shell while the old one is still closing: the new one waits up to 3 s, and if the old one really runs,
it leaves quietly.

## 57. Запас текстур ограничен байтами / the texture spares are bounded by bytes — `src/graphics/gpu/pool.rs`

Не больше 24 запасных текстур и не больше 40 МБ на окно; лишние уничтожаются сразу. 24 запаса полноэкранного окна — это ~190 МБ:
по замеру неко шелл вырос на ~230 МБ за минуту, когда окно обоев начало перерисовываться.
No more than 24 spare textures and no more than 40 MB per window; extra ones are destroyed at once. 24 spares of a full-screen
window are ~190 MB: by neko's profile the shell grew by ~230 MB in a minute once the wallpaper window began repainting.

## 58. Соединение со звуком закрывается в правильном порядке / the sound connection closes in the right order — `src/services/audio/pulse.rs`

В `Connection` поле `mainloop` стояло раньше `context`, а поля роняются сверху вниз: контекст освобождался уже после своего
mainloop, и pulse будил закрытый цикл («pa_write() failed … Bad file descriptor», «Assertion '!e->dead' failed … mainloop_defer_free»).
Это обрывало шелл (SIGABRT) или портило память («corrupted double-linked list», «free(): chunks in smallbin corrupted») каждый раз,
когда соединение со звуком кончалось — при перезапуске pipewire-pulse, смене устройства и при выходе шелла. Теперь `context` стоит
первым, плюс `Drop` отключает контекст, пока цикл жив. Проверено: до правки тестовый стенд (20 открыть-закрыть подряд, живой
pulseaudio) падал с этой самой строкой, после — 6 прогонов чисто.
In `Connection` the `mainloop` field came before `context`, and fields drop top to bottom: the context was freed after its
mainloop, and pulse woke a closed loop. That aborted the shell or corrupted its memory every time a sound connection ended (a
pipewire-pulse restart, a device change, the shell closing). Now `context` is first, plus a `Drop` that disconnects the context
while the loop still exists. Checked: before the fix a test bench (20 open-and-close in a row against a live pulseaudio) died with
this very line, after it 6 runs were clean.

## 59. Выход без обработчиков выхода / leaving without exit handlers — `src/exit.rs`, `src/graphics/gpu/shared.rs`, `src/wayland/socket.rs`

`std::process::exit` запускает обработчики выхода, пока другие потоки (драйвер видеокарты, цикл звука, d-bus) ещё работают;
поток, тронувший то, что обработчики уже убрали, роняет шелл при выходе (SIGSEGV, SIGABRT, порча кучи). Так падал и выход «уже
запущен второй шелл», и потеря GPU (код 70), и перезапуск по просьбе (код 75), а сторож писал обычный выход как падение. Теперь
`amane::exit_now(code)` сбрасывает журнал и выходит через `_exit`. Им выходят: потеря GPU, второй экземпляр, перезапуск, конец
`main` и паника главного потока (101).
`std::process::exit` runs the exit handlers while other threads (the gpu driver, the sound loop, d-bus) are still going; a thread
that touches what the handlers just removed crashes the shell on its way out (SIGSEGV, SIGABRT, a damaged heap). That is how the
"another shell is running" exit, a lost gpu (code 70) and a restart on request (code 75) crashed, and the guard logged an ordinary
exit as a crash. Now `amane::exit_now(code)` flushes the log and leaves through `_exit`. It is used by: a lost gpu, a second
instance, a restart, the end of `main` and a panic in the main thread (101).

## 60. Перенос файлов: шелл берёт только то, что может использовать / drag and drop: the shell takes only what it can use — `src/wayland/dropped.rs`, `src/input/pointer.rs`

1) Шелл принимал любой перенос файлов над любым своим окном, хотя ни у одного окна нет приёмника: читал данные, слал `finish`,
и всё впустую. Теперь он принимает, только если под указателем есть `on_drop` (`Pointer::can_drop`), и пересматривает ответ на
каждом движении; иначе — отказ, и указатель показывает «нельзя».
2) Чтение списка шло до закрытия канала без предела: источник, который медленный, завис или ничего не пишет, замораживал весь
шелл. Теперь ждёт до 1,5 с и берёт не больше 1 МБ.
3) `finish` по протоколу можно слать только после принятого типа и выбранного действия, иначе композитор разрывает соединение
(для шелла это конец). Теперь без принятия и действия offer просто уничтожается.
1) The shell accepted any file drag over any of its windows although no window has a drop target: it read the data and sent
`finish` for nothing. Now it accepts only if a `on_drop` sits under the pointer (`Pointer::can_drop`) and rechecks on every
motion; otherwise it turns the drag down and the pointer shows "not allowed".
2) The list was read until the pipe closed, with no limit: a source that was slow, stuck or silent froze the whole shell. Now it
waits up to 1.5 s and takes at most 1 MB.
3) By the protocol `finish` may only be sent after a mime type was accepted and an action chosen, or the compositor drops the
connection (the end of the shell). Now without both the offer is just destroyed.

## 61. Вставка из буфера и многострочное поле / paste and a multiline input — `src/widgets/text_input.rs`, `text_input/field.rs`, `text_input/targets.rs`, `src/input/focus.rs`

Вставки в полях не было совсем: с зажатым Ctrl `character()` отбрасывает управляющий символ, и Ctrl+V приходил как `Key::Other`, который
поле молча игнорировало (в поле ссылки подписки нельзя было вставить адрес). Теперь Ctrl+V, Ctrl+Shift+V и Shift+Insert вставляют текст из
буфера (`wl-paste`, до 1 с); в однострочном поле переводы строк становятся пробелами. Новый режим `TextInput::multiline().rows(n)`:
Enter — новая строка, Ctrl+Enter — отправить, Вверх/Вниз ходят по строкам с сохранением столбца, Home/End — к краям строки; высота растёт
с числом строк. В настройках подписки «Заголовки» — такое поле, по заголовку на строку («Имя: значение»), вместо строки через «;».
There was no paste at all: with Ctrl held `character()` drops the control character, and Ctrl+V arrived as `Key::Other`, which the input
silently ignored (a subscription's link could not be pasted). Now Ctrl+V, Ctrl+Shift+V and Shift+Insert paste the clipboard's text
(`wl-paste`, up to 1 s); in a one-line input line breaks become spaces. A new mode `TextInput::multiline().rows(n)`: Enter breaks a line,
Ctrl+Enter submits, Up/Down move between lines keeping the column, Home/End go to the line's edges; the height grows with the lines. In a
subscription's settings "Headers" is such a field, one header per line ("Name: value"), instead of a line separated by ";".

## 62. Значки в цвет акцента: рисунок — акцент, подложка — тёмный акцент у цвета рамки / icons in the accent: the drawing is the accent, the backing a dark accent near the frame — `src/tint.rs`, `src/iconshape.rs`

Лесенка тонов на тёмной теме шла от светлоты 0,42 до 0,95 — блики почти белые, значки выглядели блёклыми. Теперь она идёт вокруг светлоты
самого акцента (низ 0,30–0,50, верх 0,62–0,82), насыщенность не ниже 0,45: рисунок — акцентного цвета (`tint::ladder`, одна на настройки и
на `prismshell tint-test`). Подложка под формой при окрашивании — оттенок акцента со светлотой пилюль панели и трея (`frame_hi`) и насыщенностью
рамки плюс 35 % акцента (на светлой теме чуть темнее рамки). Кэш готовых значков пересчитается сам (ключ `v2`).
The dark theme's ladder ran from lightness 0.42 to 0.95, so highlights were nearly white and icons looked pale. Now it runs around the
accent's own lightness (bottom 0.30–0.50, top 0.62–0.82) with saturation at least 0.45: the drawing is accent-coloured (`tint::ladder`,
shared by the settings and `prismshell tint-test`). The backing under a shape, when tinted, has the accent's hue, the lightness of the bar's
and tray's pills (`frame_hi`) and the frame's saturation plus 35 % of the accent's (a bit darker than the frame on the light theme). The
cache of finished icons rebuilds itself (key `v2`).

Проверено в headless sway с постоянной виртуальной клавиатурой: Ctrl+V, Ctrl+Shift+V и Shift+Insert вставляют; ссылка с переводом строки
в буфере сохраняется одной строкой; Enter/Up/Home/Ctrl+Enter в «Заголовках» работают, высота поля и строки растёт. `focus::send` раньше не
пускал к полю ни `Key::Other` (так приходит Ctrl+V), ни Up/Down — теперь пускает вставку и, у многострочного поля, стрелки.
Checked in headless sway with a persistent virtual keyboard: Ctrl+V, Ctrl+Shift+V and Shift+Insert paste; a link with a line break in
the clipboard is saved as one line; Enter/Up/Home/Ctrl+Enter work in "Headers", and the field and its row grow. `focus::send` used to
keep both `Key::Other` (how Ctrl+V arrives) and Up/Down from the input; now it lets a paste through and, for a multiline input, the arrows.

Серый акцент остаётся серым (насыщенность поднимается только у цветного, иначе оттенок 0 красил бы значки в красный). Проверено в живом
меню приложений при фиолетовом акценте: значки фиолетовые, подложка (33,22,46) при пилюлях панели (30,30,30) и трея (28,28,28).
A grey accent stays grey (saturation is only raised for a coloured one, or hue 0 would paint the icons red). Checked in the live app
menu with a violet accent: the icons are violet, the backing is (33,22,46) against the bar's pills (30,30,30) and the tray's (28,28,28).

## 63. Набор вида «минимализм» и его настройки; виджет берёт вид предыдущего / the "minimalism" preset and its settings; a widget takes the previous one's look — `src/look.rs`, `src/shapes.rs`, `src/motion.rs`, `src/sparkle.rs`, `src/desk.rs`, `src/parts.rs`, `src/settings.rs`

Новый набор (рисунок неко): украшающие фигуры — один скруглённый ромб-квадрат, а точки страниц — скруглённые квадраты; прямоугольники с малым
скруглением (6 px, «равное скругление»; у настроек и музыки семья не круглее окон); окна непрозрачные, кроме окна в фокусе (90 % / 100 %); простое
и быстрое движение; ничего не вертится и не блестит. Каждое — своя настройка, так что без набора можно собрать то же самое: `shapeStyle`
(«Стиль фигур»: Material 3 Expressive или ромб; в формах значков тоже есть «ромб»), `simpleMotion` («Простое движение»: прямой ход без
пружин и отскоков, раскрытие без сплющивания — не то же, что «Меньше движения», там остаются только проявления), `spinAnimations`
(«Вращение»: ступицы кассеты и пластинки, цветок дня, индикатор загрузки), `launchSparkle` («Блеск при открытии приложения»). Другой набор после
«минимализма» возвращает скругление, прозрачность и форму значков, только если ты не крутил их сам. Отдельного скругления для окна в фокусе нет:
mango рисует один `border_radius` на все окна (это можно только патчем самого композитора).
Новое: настройка `widgetInherit` («Новый виджет — как предыдущий», по умолчанию включена): фон, прозрачность и «гаснуть под окнами» переходят на
новый виджет, а от виджета того же вида — ещё настройки вида (выбор и переключатели; никогда текст, файлы, команды и приложения).
The new preset (neko's drawing): decorative shapes are one rounded diamond-square and the page dots rounded squares; rectangles with a small
rounding (6 px, "equal rounding"; in settings and music the family is no rounder than the windows); windows opaque except the focused one
(90 % / 100 %); simple, quicker motion; nothing turns or sparkles. Each is a setting of its own, so the same can be built without the preset:
`shapeStyle`, `simpleMotion` (a straight run without springs or bounces, an unfold without squashing; not the same as "Less motion", which
keeps only fades), `spinAnimations` (the cassette's and record's hubs, the day's flower, the loading indicator) and `launchSparkle`. Another
preset after "minimalism" brings back the rounding, opacity and icon shape unless you set them yourself. There is no separate rounding for the
focused window: mango draws one `border_radius` for all windows (only a patch of the compositor itself can change that).
New: the `widgetInherit` setting ("A new widget like the previous one", on by default): the backing, its opacity and "fade under windows" move to a
new widget, and from a widget of the same kind the look options too (choices and switches; never a text, files, commands or apps).

## 64. Кэш конвейеров GPU между запусками / the gpu's pipeline cache between runs — `src/graphics/gpu/pipeline_cache.rs`, `shared.rs`

vello строит около шестидесяти вычислительных конвейеров на первом кадре, и каждый запуск шелла собирал их заново: в замере (релиз) первый кадр панели
тратит 330–500 мс на фазу `gpu` при 0,4 мс работы шелла (`view` + `draw`), а при холодном кэше шейдеров mesa — около 3 с. Теперь кэш wgpu хранится в
`~/.cache/amane/pipelines-<хэш видеокарты и драйвера>.bin` и пишется один раз через 8 с после старта (временный файл и переименование); драйвер сам
отвергает чужие данные. Проверено: файл создаётся и читается без ошибок; выигрыш на программном GPU (lavapipe) не измерить — он не сериализует
шейдеры (файл 96 байт), так что на Intel/Mesa эффект надо мерить самому (см. патч 65).
vello builds about sixty compute pipelines on the first frame, and every start of the shell built them again: in the (release) measurement the
bar's first frame spends 330–500 ms on the `gpu` phase against 0.4 ms of the shell's own work (`view` + `draw`), and about 3 s with a cold mesa
shader cache. Now wgpu's cache is kept in `~/.cache/amane/pipelines-<hash of the gpu and its driver>.bin` and written once 8 s after the start (a
temporary file and a rename); the driver rejects foreign data itself. Checked: the file is made and read without errors; the gain can't be measured on a
software gpu (lavapipe), which doesn't serialise shaders (a 96-byte file), so on Intel/Mesa it has to be measured for real (see patch 65).

## 65. Замер старта (`PRISM_STARTUP=1`) и имя PrismShell / the start-up timing (`PRISM_STARTUP=1`) and the PrismShell name — `src/main.rs`, `src/fonts.rs`, `src/theme.rs`

С `PRISM_STARTUP=1` каждый синхронный шаг `main()` до первого окна пишет в журнал, сколько он длился (в песочнице все 25 шагов — 19 мс). С `AMANE_FRAMES=1` журнал
кадров показывает `view` / `draw` / `gpu` по каждому окну. Запуск шелла как `PRISM_STARTUP=1 AMANE_FRAMES=1 prismshell 2> start.log` — и в `start.log`
видно, что держит старт. Шрифты переименованы: Prism Round, Prism Round Clock, Prismspace Type, Nunito/Onest/Rubik Prism; сохранённые в настройках
старые имена («Nya Round», «Nyaspace Type», «… Nya») читаются как новые (`theme::renamed_font`). Установщик шрифтов убирает из своей папки файлы со старыми именами.
Видимое имя — PrismShell («О шелле», ярлык настроек, имя в уведомлениях); лого — `assets/logo/` (главное — `b-stereo`). Имя программы, папки, PAM,
пространства слоёв и `PRISM_*` пока прежние (docs/dev/ROADMAP.md).
With `PRISM_STARTUP=1` every synchronous step of `main()` before the first window logs how long it took (in the sandbox all 25 steps take 19 ms).
With `AMANE_FRAMES=1` the frame log shows `view` / `draw` / `gpu` per window. Start the shell as `PRISM_STARTUP=1 AMANE_FRAMES=1 prismshell 2> start.log` and
`start.log` shows what holds the start-up. The fonts are renamed: Prism Round, Prism Round Clock, Prismspace Type, Nunito/Onest/Rubik Prism; old names saved in
the settings ("Nya Round", "Nyaspace Type", "… Nya") are read as the new ones (`theme::renamed_font`). The font installer removes files with the old names from its
folder. The visible name is PrismShell (the About page, the settings shortcut, the name in notifications); the logo is in `assets/logo/` (the main one is `b-stereo`).
The program name, the folders, PAM, the layer namespaces and `PRISM_*` stay as they were for now (docs/dev/ROADMAP.md).

## 66. «Не гасить» не слетает; сторож не сдаётся; геймпад — это ввод / "keep awake" doesn't drop; the guard doesn't give up; a gamepad is input — `src/idle.rs`, `src/gamepad.rs`, `src/guard.rs`

Три причины одной жалобы («после сна или зарядки "не гасить" выключается, а шелл падает и не поднимается»):
1) «не гасить» жило только в памяти, и любой перезапуск шелла (после сна видеокарта пропадает, шелл падает с кодом 70 и сторож поднимает новый)
   его сбрасывал. Теперь оно лежит в `$XDG_RUNTIME_DIR/prismshell-caffeine` («forever» или «until <секунды Unix>») и возвращается при запуске;
2) автовыключение на садящейся батарее срабатывало от одного показания датчика, а после сна и при подключении зарядки датчик на миг отдаёт
   0 % и «не заряжается». Теперь «садится» — это держится 20 с подряд, а 0 % считается «не знаю». Каждое выключение пишет причину в журнал;
3) сторож после 5 падений за 2 минуты писал «больше не поднимаю» и уходил, а после падения ждал композитор всего 1,5 с. Теперь с 4-го падения
   подряд пауза растёт (2, 4, 8, 16, 30 с) и не кончается, пока жив композитор, а композитор он ждёт до 10 с.
Новое: `gamepadKeepsAwake` («Геймпад не даёт экрану гаснуть», по умолчанию включена): игра на геймпаде считается вводом, пока играешь и ещё
столько минут, сколько стоит до блокировки, экран не гаснет и не блокируется. Композитор геймпад не видит (игры читают `/dev/input` сами), поэтому
шелл следит за `/dev/input/js*` (нужен модуль ядра joydev). Нажатия и сильный ход стика считаются, дрейф и начальные события — нет.
Проверено в headless sway: 8 настоящих падений (SIGABRT) за 84 с — сторож поднимал шелл каждый раз (паузы 2, 4, 8, 16, 30 с) и держится после;
«не гасить» (`forever`) вернулось после каждого подъёма. Не проверено на живом железе: геймпад (юнит-тесты на файле событий и разборе) и разряд батареи.
Three causes of one complaint ("after sleep or charging "keep awake" turns off, and the shell crashes and doesn't come back"):
1) "keep awake" lived in memory only, and any restart of the shell (after sleep the gpu is gone, the shell crashes with code 70 and the guard
   starts a new one) reset it. Now it is kept in `$XDG_RUNTIME_DIR/prismshell-caffeine` ("forever" or "until <Unix seconds>") and comes back at start;
2) the auto-off on a low battery fired on one sensor reading, and after sleep and when the charger is plugged in the sensor gives 0 % and "not
   charging" for a moment. Now "low" has to hold for 20 s in a row, and 0 % means "unknown". Every turning off logs its reason;
3) after 5 crashes in 2 minutes the guard wrote "not bringing it up again" and left, and after a crash it waited for the compositor just 1.5 s. Now
   from the 4th crash in a row the pause grows (2, 4, 8, 16, 30 s) and never ends while the compositor is alive, and it waits for the compositor up to 10 s.
New: `gamepadKeepsAwake` ("A gamepad keeps the screen on", on by default): playing on a gamepad counts as input; while you play and for as many
minutes after as the lock is set to, the screen neither dims nor locks. The compositor can't see a gamepad (games read `/dev/input` themselves), so
the shell watches `/dev/input/js*` (needs the joydev kernel module). Presses and strong stick moves count; drift and the initial events don't.
Checked in headless sway: 8 real crashes (SIGABRT) in 84 s: the guard brought the shell up each time (pauses 2, 4, 8, 16, 30 s) and stays up after;
"keep awake" (`forever`) came back after every start. Not checked on real hardware: a gamepad (unit tests on an event file and the parsing) and a draining battery.

## 67. Поверхность, которую не вышло настроить, пропускает кадр / a surface that couldn't be configured skips its frame — `src/graphics/gpu.rs`, `src/graphics/gpu/present.rs`
`configure` поверхности теперь идёт внутри области ошибок wgpu (`ErrorFilter::Validation`); если настройка не прошла (композитор уже
бросил поверхность) или размер нулевой, кадр пропускается, а не роняет шелл паникой wgpu на следующем `get_current_texture`.
Surface `configure` now runs inside a wgpu error scope; if it fails (the compositor has already dropped the surface) or the size is zero,
the frame is skipped instead of a wgpu panic on the next `get_current_texture`.

## 68. Ошибка протокола — выход, а не бесконечный цикл / a protocol error ends the loop, not an endless one — `src/wayland.rs`, `src/exit.rs`
wayland-client и calloop-wayland-source проглатывают ошибку протокола: соединение мертво, а цикл крутится и пишет «Protocol error» в журнал
без конца (забивал tmpfs, шелл падал на `eprintln`). После каждого `dispatch` проверяется `connection.protocol_error()`, цикл выходит,
`connection_broke()` говорит шеллу выйти с кодом 71 — сторож поднимает новый.
wayland-client and calloop-wayland-source swallow a protocol error: the connection is dead while the loop spins and logs "Protocol error"
forever (it filled tmpfs, the shell died on `eprintln`). After each `dispatch` `connection.protocol_error()` is checked, the loop leaves, and
`connection_broke()` tells the shell to exit with code 71; the guard starts a new one.

## 69. `ScrollArea::set_offset`; пустой `AMANE_FRAMES=` — выключено / `ScrollArea::set_offset`; an empty `AMANE_FRAMES=` is off — `src/widgets/scroll_area.rs`, `src/timing.rs`
Прокрутку области с именем можно выставить: подстраница настроек открывается сверху, «назад» возвращает к тому месту оглавления, где был.
Журнал кадров включался и от пустой переменной (`var_os().is_some()`), теперь — только от непустой и не «0».
A named area's scroll can be set: a settings sub-page opens at the top, "back" returns to where the index was. The frame log was switched on
even by an empty variable, now only by a non-empty one that isn't "0".

## 70. `TextInput::on_key` — фильтр клавиш перед полем / a key filter in front of the input — `src/widgets/text_input.rs`, `text_input/targets.rs`
Обработчик видит каждую клавишу первым; вернул true — поле с ней ничего не делает. Для мини-консоли: история на стрелках, дополнение
на Tab, принять подсказку на → и End, Ctrl+C и Ctrl+L, Esc стирает строку вместо того, чтобы отпустить фокус.
The handler sees every key first; true means the input does nothing with it. For the mini console: history on the arrows, completion on
Tab, accepting the suggestion on → and End, Ctrl+C and Ctrl+L, Esc clearing the line instead of letting go of the focus.

## 71. Перерисовка только изменившегося / redrawing only what changed — `src/graphics/gpu/damage.rs`, `present.rs`, `texture.rs`, `timing.rs`
Кадр раскладывается в плоский список: что нарисовано (с клипами, в которых лежит) и где — в пикселях устройства. Сравнение со
списком прошлого кадра даёт прямоугольники, где что-то появилось, ушло или изменилось (до 32, дальше сливаются ближайшие). Окно хранит
холст прошлого кадра; для прямоугольников на чистом холсте рисуются только задевающие их команды (остальные отбрасываются целиком —
без обрезки, так вложенные скруглённые клипы остаются точными), и ровно эти прямоугольники копируются на хранимый холст. Внутри —
те же пиксели, что дала бы полная перерисовка, снаружи ничего не трогается. Кадр с размытием или своим шейдером (они
читают холст), неизмеримое и изменения больше 60 % окна — целиком, как раньше. У частичных кадров свой кэш результатов vello;
картинки и результаты вне прямоугольников не забываются до полного кадра. `AMANE_FULL=1` — всегда целиком (сравнить),
`AMANE_DAMAGE_CHECK=1` — после каждого частичного кадра тот же кадр рисуется целиком и сравнивается по пикселям (в журнал).
Проверено: 63 частичных кадра в разных окнах (консоль, панель, настройки, поиск) — ни одного отличающегося пикселя; панель при
наведении перерисовывает ~5 % себя. Цена — хранимый холст на окно (полноэкранное — 8 МБ).
Позже: вырезание (Cut — «ушки» карточек и всплывашек) — обычный измеряемый элемент, а не повод рисовать целиком; на свежем
холсте стираются только прямоугольники (`erase_boxes`, `take_canvas_dirty`), а не весь. Самопроверка — 634 частичных кадра
(меню, дашборд, всплывашки панели), 0 отличий. Доля перерисованного (`AMANE_FRAMES`): панель ~4 %, дашборд ~8 %, частицы ~6 %,
настройки ~12 %; целиком — окна с размытием/шейдером и анимации открытия лаунчера и меню питания (больше 60 %).
A frame is laid out flat: what is drawn (with its clips) and where, in device pixels. Comparing with last frame's list gives the boxes
where something appeared, went or changed (up to 32, then the closest merge). The window keeps last frame's canvas; for the boxes only the
commands touching them are drawn on a fresh canvas (the rest dropped whole, nothing clipped, so nested rounded clips stay exact) and
exactly those boxes are copied over the kept canvas. A frame with a blur or custom shader, anything unmeasurable and changes over
60 % of the window are drawn whole as before. `AMANE_FULL=1` always draws whole; `AMANE_DAMAGE_CHECK=1` redraws each partial frame
whole too and compares the pixels (into the log). Checked: 63 partial frames across windows, not one pixel off.
Later: a cut (cards' and popups' "ears") is a measured item, not a reason to draw whole; only the boxes are erased on the fresh canvas.
Self-check: 634 partial frames, 0 differ. Redrawn share: bar ~4 %, dashboard ~8 %, particles ~6 %, settings ~12 %.

## 72. Изменившиеся части кадра — композитору / the changed parts of a frame to the compositor — `vendor/wgpu-hal` (30.0.1), `present.rs`
wgpu не умеет передавать повреждённые области: Vulkan-драйвер шлёт композитору «изменилось всё», и mango перерисовывает (и заново
размывает) всю поверхность на любой кадр. Своя копия wgpu-hal включает `VK_KHR_incremental_present`, если драйвер его умеет (Mesa:
Intel, AMD, lavapipe), и прикладывает к `vkQueuePresentKHR` прямоугольники из патча 71 — Mesa превращает их в
`wl_surface.damage_buffer`. Проверено в песочнице (WAYLAND_DEBUG): панель шлёт `damage_buffer(321, 12, 54, 34)` вместо всей
поверхности. Подключено через `[patch.crates-io]` в Cargo.toml шелла; при обновлении wgpu правку надо перенести (три места, помечены
«prismshell»).
wgpu can't pass damaged areas: the Vulkan driver tells the compositor "everything changed" and mango redraws (and re-blurs) the whole
surface on any frame. Our copy of wgpu-hal enables `VK_KHR_incremental_present` when the driver has it and attaches patch 71's boxes to
`vkQueuePresentKHR`; Mesa turns them into `wl_surface.damage_buffer`. Checked with WAYLAND_DEBUG: the bar sends a 54×34 box instead of
the whole surface. Пара в mango (prismpatch): при «настоящем» размытии
(blur_optimized=0) вместо всего вывода дорисовываются целиком только размытые окна/слои, которых коснулось изменение (+ радиус
размытия) — иначе узкие прямоугольники от шелла всё равно превращались в весь экран. / In mango: with real blur only the blurred
windows/layers a change touches are redrawn whole (plus the blur's reach), not the whole output. Wired through `[patch.crates-io]`; on a wgpu update the edit must be carried over (three places, marked "prismshell").

## 73. Устаревшие configure после скрытия / stale configures after hiding — `vendor/smithay-client-toolkit` (0.21.1), `wayland/update.rs`
Скрытие окна — коммит без буфера; wlroots при этом сбрасывает слой и забывает уже отправленные configure. Configure, который
был в пути, SCTK подтверждал сам — и mango рвал соединение ошибкой «wrong configure serial» (шелл падал и поднимался сторожем).
Теперь после скрывающего коммита шелл шлёт `wl_display.sync`, и пока он не вернулся, configure слоя не подтверждаются и не
передаются (`LayerSurface::begin_reset/end_reset` в своей копии SCTK). Только для окна, у которого был показан кадр: скрытие
ни разу не показанного слой не сбрасывает, и его configure нужен.
Hiding commits without a buffer; wlroots resets the layer and forgets configures already sent. One in flight was acked by SCTK
and mango ended the connection with "wrong configure serial". After the hiding commit the shell sends `wl_display.sync`; until
it returns, layer configures are neither acked nor passed on (our SCTK copy). Only for a window that has shown a frame.

## 74. Голодное окно / a starved window — `wayland/redraw.rs`, `graphics/gpu/present.rs`, `vendor/wgpu-hal`
Шелл иногда висел в vkAcquireNextImage (Intel, явная синхронизация): окно, которое композитор не показывает (погашенный
экран, скрытый вывод), держит все буферы, а configure и таймеры всё рисовали его снова — каждая попытка ждала свободный
буфер, и главный цикл (все окна, клавиши, IPC) стоял, пока сторож не снимал шелл. Теперь: ожидание буфера — не дольше 0,25 с
(своя копия wgpu-hal; wgpu-core просит секунду), а окно, не дождавшееся буфера, «голодает»: не рисуется, пока композитор не
пришлёт frame callback (значит, снова показывает его, и буферы возвращаются).
The shell sometimes hung in vkAcquireNextImage (Intel, explicit sync): a surface the compositor isn't showing holds every buffer
while configures and timers kept drawing it, each attempt waiting. Now the wait is at most 0.25 s and a window that got no
buffer waits for a frame callback before drawing again.

## 75. Скрытое окно отдаёт буферы / a hidden window gives its buffers back — `graphics/gpu/present.rs`, `wayland/update.rs`
В логе краша неко (11.12) шелл держал 120 dmabuf и 240 syncobj: у каждого скрытого меню оставалась своя цепочка из трёх
буферов, а потом «lost the gpu (Out of memory)». Теперь `hide()` после пустого коммита зовёт `Gpu::release()`: кадр забыт,
поверхность wgpu создаётся заново (старая цепочка уходит вместе с буферами), `configured=false`. Следующий показ
настраивает цепочку с нуля — это доли миллисекунды.
neko's crash log (11 Dec) showed 120 dmabufs and 240 syncobjs held: every hidden menu kept its three-buffer swapchain, then
"lost the gpu (Out of memory)". Now `hide()` calls `Gpu::release()` after the null commit: the frame is forgotten, the wgpu
surface is recreated (the old swapchain drops with its buffers). The next show configures from scratch.

## 76. Зажатые модификаторы / held modifiers — `chord.rs`, `wayland/keyboard.rs`
`amane::held()` — Ctrl, Shift и Alt, зажатые сейчас (по последнему `modifiers` композитора окну с фокусом). Нужно для щелчков
с модификаторами: выделение в «Файлах» (Ctrl — добавить, Shift — диапазон).
`amane::held()`: Ctrl, Shift and Alt held right now (from the compositor's last `modifiers` to the focused window), for clicks
with modifiers: selection in "Files" (Ctrl adds, Shift takes a range).


## 77. Скрытое окно сжимает поверхность, а не пересоздаёт её / a hidden window shrinks its surface instead of making a new one — `graphics/gpu/present.rs`

Патч 75 на каждое скрытие делал новую VkSurface. Mesa на каждую новую поверхность заново спрашивает у композитора dmabuf
feedback, и каждый ответ приносит файл таблицы форматов, который так и оставался открытым в шелле: сотни в минуту, пока
появляются и прячутся всплывашки (crash.log 14–15.12, «dmabuf formats»), даже с выключенной раздачей в mango. Теперь
поверхность остаётся, а цепочка кадров сжимается до 1×1: памяти почти не держит, показ окна снова настраивает настоящий размер.
Patch 75 made a new VkSurface on every hide. Mesa asks the compositor for dmabuf feedback for every new surface, and each answer
brings a format table fd that stayed open in the shell: hundreds a minute while popups came and went, even with mango's feedback
off. Now the surface stays and the swapchain shrinks to 1×1: next to no memory, and showing the window configures the real size.

## 78. Яркость пробует все пути / brightness tries every way — `services/brightness.rs`

У неко яркость не двигалась вовсе (15.12: «стоит на 30% и не тянется»). Молча мешать могли двое: сеанс logind «auto» — не
сеанс шелла, если шелл живёт вне его области, и первая в списке подсветка, которую прошивка не слушает (acpi_video0 рядом с
intel_backlight). Теперь каждый путь пробуется и проверяется: logind для сеанса из XDG_SESSION_ID, logind «auto», brightnessctl,
запись файла — на каждой подсветке, начиная с текущей; сработавшая остаётся.
The brightness didn't move at all on neko's laptop. logind's "auto" session may not be the shell's, and the first backlight may
be one the firmware ignores. Now every way is tried and checked on every backlight, the one in use first; the one that worked
stays.
