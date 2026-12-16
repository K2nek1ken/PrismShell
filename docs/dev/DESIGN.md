# Дизайн PrismShell / PrismShell's design

## Канон (14.12) / the canon (14 Dec)

С 14.12 у шелла один стиль, и этот раздел — его правила; всё ниже — дневник того, как к нему шли. Если часть шелла спорит с
каноном, права канон. Опора — «Настройки»: это самая цельная часть, остальное подтягивается к ней. Ориентиры неко — Material 3
Expressive и Infinity X: большие спокойные плитки, крупные заголовки, связанные группы, фигуры-печеньки.
Since 14 Dec the shell has one style and this section is its rules; everything below is a diary of getting there. If a part
of the shell argues with the canon, the canon wins. The anchor is "Settings": the most whole part, the rest is pulled up to
it. neko's references are Material 3 Expressive and Infinity X: big calm tiles, large headings, connected groups, cookie shapes.

**Чего больше нет / what's gone.** Наборы вида, выбор шрифта, палитра «точки», фигуры-ромбы, «простое движение», кассеты и
пластинки, гашение волной. Новые переключатели стиля не добавляем: вместо выбора — одно хорошее решение.
Look presets, the font choice, the "dots" palette, diamond shapes, "simple motion", cassettes and records, the screen-off wave.
No new style switches: one good decision instead of a choice.

**Текст / text.** Один шрифт — PrismFont (`theme::font()`); моноширинный Prismspace Type — только консоль и kitty. Три роли,
все через `parts::Sz`: заголовок (`heading`, жирный, крупно — окна, разделы, часы), название (`title`, строка, кнопка, плитка),
подпись (`sub`/`hint`, приглушённый `text_dim`). Часы — заголовок с цифрами в ячейках (`ui::clock_tab`). Размер подстраивается
только настройками «Размер текста» и «Размер интерфейса».
One font, PrismFont; the monospace Prismspace Type only for the console and kitty. Three roles, all via `parts::Sz`: heading
(bold, big: windows, sections, clocks), title (a row, a button, a tile), caption (`sub`/`hint`, dimmed). Clocks are a heading
with digits in equal cells. Size changes only through "Text size" and "Interface size".

**Скругления — две семьи / rounding, two families.** Круглая: всё, что нажимают и что выбирают, — таблетки и круги (радиус =
половина высоты). Плиточная: списки и карточки — внешние углы `tile_r` (16–24), внутренние `TILE_R_IN` (6), зазор `TILE_GAP`
(3); большие зоны — `zone_r`. Третьей семьи нет.
Round: everything you press or pick is a pill or a circle (radius = half the height). Tiles: lists and cards, outer corners
`tile_r`, inner `TILE_R_IN`, gap `TILE_GAP`; big zones `zone_r`. There's no third family.

**Поверхности и цвет / surfaces and colour.** Три уровня: рамка (`frame`) → плитка (`card`) → приподнятое (`card_hi`, под
указателем — `tonal_hi`). Акцент один и значит «выбрано / включено»: заливка `accent`, текст `on_accent`. `danger` — только для
необратимого (удалить, стереть). Цвета — от обоев или монохром; тема — тёмная, амолед или светлая.
Three levels: frame → tile → raised (hover: `tonal_hi`). One accent meaning "chosen / on": `accent` fill, `on_accent` text.
`danger` only for the irreversible. Colours from the wallpaper or mono; the theme dark, amoled or light.

**Движение / motion** (`motion.rs`). Открыть — `enter` (пружина, ~520 мс, лёгкий перелёт); закрыть — `exit` (~210 мс, с
разгоном); смена состояния — `morph` (быстрая пружина); раскрытие панели — `morph_soft`; прокрутка — `glide` (260 мс, без
перелёта); гашение экрана — шторка: чёрное опускается сверху, картинка возвращается снизу вверх. «Меньше движения» превращает всё в короткие проявления. Новых кривых не
заводим.
Open: `enter`; close: `exit`; a state change: `morph`; a panel unfolding: `morph_soft`; scrolling: `glide`; screen-off: a curtain
(black comes down from the top, the picture returns from the bottom up). "Reduce motion" turns everything into short fades. No new curves.

**Набор элементов / the control kit.** Новые части собираются только из них:
New parts are built only from these:
- плитка-строка (`parts::tiles_lit`, строки настроек): название + подпись слева, управление справа / the row tile;
- связанная группа выбора (`parts::seg_button`): до четырёх вариантов, больше — выпадающий список / the connected picking group,
  up to four options, more become a dropdown;
- переключатель M3E (круг ↔ скруглённый квадрат) / the M3E switch;
- ползунок M3E 48 px для больших диапазонов, степпер — для точных чисел / the 48 px M3E slider for big ranges, the stepper for
  exact numbers;
- плитка перехода: круг со значком, название, подпись, шеврон / the nav tile: an icon circle, title, caption, chevron;
- плитка быстрых настроек (`qs_tile`): две в ряд, круг-значок, название и состояние / the quick-settings tile.

**Фирменная черта / the signature.** Фигуры Material 3 Expressive — печеньки, цветок, клевер, «взрыв» — подложки значков,
индикатор загрузки, цветок дня. Частицы и визуализатор остаются, в цветах акцента.
The Material 3 Expressive shapes (cookies, flower, clover, burst): icon backings, the loader, the day's flower. Particles and
the visualiser stay, in the accent's colours.

**Порядок приведения / the order of bringing parts in.** Сначала ежедневное: панель, меню приложений, быстрые настройки,
уведомления, буфер обмена и калькулятор (менее минималистично), меню питания, OSD, меню окна, системный монитор; затем
блокировка, вход (greeter), «Файлы»; последним — код кассеты и пластинки удаляется вместе с переездом плеера на плоскую обложку.
Everyday things first: the bar, the launcher, quick settings, notifications, the clipboard and calculator (less minimal), the
power menu, OSD, the window menu, the system monitor; then the lock, the greeter, "Files"; last, the cassette and record code
is deleted as the player moves to the flat cover.

---

# Дневник / the diary

Неко просил посмотреть на шелл глазами другого человека: что делает его цельным, чего не хватает, где UX спотыкается.
Это не правила, а предложения: что принять — решает неко, принятое переезжает в ROADMAP.
neko asked for a look at the shell through someone else's eyes: what makes it whole, what's missing, where the UX trips.
These are proposals, not rules: neko decides what to take, and what's taken moves into the ROADMAP.

## 0. Основа — Material 3 / the base is Material 3

Решение неко (ноябрь 2026): «убираем максимализм, он убивает целостность системы. Будем как основу дизайна брать
Material 3 и только некоторые моменты менять под себя. Всё же Material 3 мне нравится больше, так как он целостный и
полноценный». Это главнее разделов 1–2 ниже (там — история, как к этому пришли): предметы больше не «свой материал,
который не перекрашивается палитрой», а плоские фигуры в цветах системы.
neko's decision (November 2026): "we drop maximalism, it kills the system's wholeness. We take Material 3 as the design's base
and only change some things our own way. I like Material 3 more after all, it's whole and complete". This outranks sections
1–2 below (they're the history of how we got here): objects are no longer "their own material the palette doesn't recolour"
but flat shapes in the system's colours.

- **цвет** — тональная палитра из обоев, роли как у Material 3: три акцента, их «коробки» (контейнеры) и зоны поверхностей
  (раздел 9); у носителей и мелочей — тона акцента, без своих «материалов» / **colour**: the tonal palette from the
  wallpaper with Material 3's roles; carriers and small things use accent tones, no materials of their own;
- **формы** — фигуры Material 3 Expressive (`src/shapes.rs`, перенос androidx): формы дня, выделения в мини-менеджерах
  (заряд батареи), части интерфейса; своих фигур не выдумываем / **shapes**: Material 3 Expressive's shapes;
- **шрифт** — Prism Round (Google Sans Flex и Nunito), обычный текст обычной жирности (раздел 7) / **type**: Prism Round;
- **предметы** — плоские и минималистичные: кассета (по рисунку неко) и пластинка в тонах системы, без бликов-градиентов,
  теней и реализма; времени не показывают — просто крутятся, пока играет. Проигрывателя, реалистичной кассеты и набора
  «максимализм» больше нет. Дискета программы без значка — тоже плоская: корпус со срезанным углом, шторка, окошко и
  наклейка, всё одним из трёх акцентов системы (какой — по хэшу названия), без фаски, бликов и тени (`src/floppy.rs`) /
  **objects**: flat and minimalist, the cassette and the record in the system's tones; they don't show the time, they just turn
  while playing. The turntable, the realistic cassette and the "maximal" preset are gone. The floppy of a program without an
  icon is flat too: a body with a cut corner, a shutter, a window and a label, all in one of the system's three accents (picked
  by the name's hash), no bevel, gloss or shadow;
- **побочные элементы** — тоже фигурами (неко: «как могут выглядеть побочные элементы на примере кнопок вперёд и назад»,
  `docs/ideas/player-minimal.png`): у плеера «назад» и «вперёд» — с круглой внешней стороной и почти прямыми углами к
  середине, «пуск» — крупный скруглённый прямоугольник между ними (`deco::media_group`, одна группа на стол, «Музыку», борд
  и экран блокировки). Цвета — по ролям Material 3 для тёмной темы: главное действие самое заметное (заливка акцентом,
  тёмный значок, ~9:1), второстепенные — тёмная тональная подложка со светлым значком (~8:1); у значков контраст не меньше
  3:1; ярких пятен на карточке — не больше двух (носитель и «пуск»), название — светлое с лёгким оттенком, исполнитель —
  тихий. Широкий виджет «плеер» — по рисунку неко с развёрнутым плеером («плохо, когда есть один огромный элемент,
  остальные части маленькие, а вокруг куча свободного пространства»): носитель слева (~0.7 высоты карточки), справа колонка
  во всю оставшуюся ширину — крупное название в две строки (~0.107 высоты, обычной жирности, длинное сначала мельчает до
  ~3/4, потом многоточие), исполнитель, кнопки во всю колонку (`deco::media_group_w`: «пуск» чуть больше половины, боковые
  по ~пятой части) и толстая волна прогресса (её толщина растёт с высотой; остаток — коробкой акцента, как неактивная
  дорожка слайдера Material 3). Все размеры — доли высоты карточки, поэтому на любом размере пропорции одни и те же
  / **secondary elements** as shapes too: the player's previous and next with a round outer side, play a big rounded
  rectangle between them, one group everywhere; colours by Material 3's dark-theme roles: the main action the most visible
  (accent fill, dark icon), the secondary ones a dark tonal backing with a light icon; icons at least 3:1; no more than two
  bright spots per card. The wide "player" widget follows neko's expanded-player drawing ("it's bad when there's one huge
  element, the other parts small and loads of empty space around"): the carrier on the left (~0.7 of the card's height), a
  column the whole remaining width on the right: a big two-line title (regular weight; a long one shrinks to ~3/4 before the
  ellipsis), the artist, the buttons across the whole column (`deco::media_group_w`) and a thick progress wave; every size is
  a share of the card's height, so the proportions hold at any size;
- **переключатели** (перемешивание, повтор) — третий вид кнопок, не копия соседей (неко: «нет динамики, нет разных стилей
  в кнопках, это тупое ctrl+C & ctrl+V»): размеры растут к середине (переключатель → «назад/вперёд» → «пуск»), выключенный
  — прозрачный круг с тихим значком, включённый — пружиной перетекает в скруглённый квадрат коробкой третьего акцента
  (`deco::Toggles`, `media_group_t`); ярких пятен по-прежнему не больше двух / **toggles** (shuffle, repeat) are a third kind
  of button: sizes grow towards the middle, off is a clear circle, on springs into a rounded square in the third accent's box;
- **курсор и системные значки — тоже наши**: курсор Nya — точная стрелка Material 3 (Arrow), просто повёрнутая по
  диагонали (неко: «у тебя же есть исходники фигур, просто перевернуть надо»), над кнопками — средним тоном акцента вместо
  руки, «ждите» — крутящийся цветок, «работает» — цветок у правой ноги стрелки, темнее её (по рисунку неко), остальное — из
  той же стрелки и простых форм (`src/cursor.rs`, собирается в цветах палитры); значок настроек — шестерёнка из фигуры Sunny
  (`assets/icons/settings.svg`, цветной — `src/appicon.rs`) / **the cursor and system icons are ours too**: the Nya cursor
  is Material 3's exact Arrow, just turned diagonally, a mid accent tone over buttons instead of a hand, "wait"
  is a spinning flower in the third accent; the settings icon is a gear from the Sunny shape;
- **окна-приложения (настройки) — по макету неко**: колонка разделов — своя зона, скруглённая справа; заголовок —
  плашкой; разделы — крупными плитками; заголовок раздела — огромный; строки — плитками, сгруппированными как списки
  Material 3 Expressive (крайние скруглены сильнее); элементы крупные: переключатель Material 3 (бегунок пружиной растёт при
  включении), чипы — только для двух-четырёх вариантов, больше — выпадающий список. Кнопки одного действия срастаются в
  группу, как кнопки плеера: «− число +», «выше / ниже» (неко: «закруглёнными, так как являются частью одного действия»).
  Заголовок окна и выбранное в списке — тихим цветом (`th.quiet()`: оттенок акцента ближе к серому и чуть светлее коробки
  акцента; неко: «менее выделяющийся и режущий глаза»). Подсказка клавиш плавает над низом колонки и закрывается крестиком.
  Общие части — `src/parts.rs` (настройки, «Музыка», дальше остальные окна). Все размеры — от высоты окна; скругления
  подчиняются «Равному скруглению» / **app windows (the settings, "Music") after neko's
  mockup**: the sections column is its own zone, the heading a pill, big section tiles, a huge section heading, rows as
  grouped tiles, big controls (a Material 3 switch, chips only for two to four options, a dropdown for more); buttons of one
  action grow together like the player's ("− number +", "up / down"); the window heading and the chosen list item in a quiet
  colour; the key hint floats and closes with a cross; shared parts in `src/parts.rs`; every size follows the window height;
  the roundings obey "equal rounding";
- **раскладка по форме окна, а не по ширине экрана**: «Музыка» во всё окно — по рисунку неко в три колонки: носитель слева,
  посередине крупное название акцентом, автор, кнопки (переключатели у краёв) и перемотка, справа очередь крупными плитками
  во всю высоту носителя; тесно — сначала мельчает носитель, потом уходит очередь. Узкое и высокое окно ставит носитель
  сверху, всё остальное — под ним. Переход разыгран по сценарию неко: носитель уезжает за край (из широкой — влево, из узкой —
  вверх) с наклоном в настоящей перспективе (правка Аманэ 33), очередь гаснет, название и кнопки перетекают на новое место и
  под новую ширину, носитель въезжает с другой стороны (в узкую — сверху, в широкую — слева) и садится с лёгким перелётом,
  очередь появляется по одному треку. Ушли на другую страницу — раскладка забывается. Так же делать и другие окна, которым
  тесно / **the layout follows the window's shape, not the screen**: full-window "Music" after neko's drawing in three
  columns (the carrier, the title/artist/buttons/seek in the middle, the queue as big tiles the carrier's height); a tall
  narrow window puts the carrier on top. The change follows neko's script: the carrier leaves past an edge tilting in real
  perspective (Amane patch 33), the queue fades, the title and buttons flow to their new place and width, the carrier comes
  in from the other side and lands with a slight overshoot, the queue appears a track at a time;
- **избранное — канцелярская кнопка под наклоном** (`pushpin`, неко), а не звёздочка; «закрепить на панели» — прямая
  кнопка (`pin`). Избранное в меню приложений переставляется руками: значок едет за курсором (без подписи, как на
  телефоне), остальные расступаются пружиной, но только если над местом задержались (проскочить мимо — ничего не двигает);
  подержать на середине чужого значка — подложка будущей папки, отпустить — папка (имя — общая категория программ, иначе
  «Папка»). Папка как на андроиде: четыре первых значка 2×2 или выбранный значок из наших (не пиксельные, как в Nothing
  OS); по нажатию сетка гаснет, из середины папки растёт круг и перетекает в скруглённый квадрат (своё скругление, не
  «равное»), внутри — имя (правится на месте), кнопка значка и свои значки, которые тоже переставляются; вытащенный за край
  выходит из папки / **favourites are a tilted pushpin** (`pushpin`), not a star; "pin to the bar" is the upright pin. The app
  menu's favourites rearrange by hand: the icon follows the cursor (no label, as on a phone), the others make way on a spring
  only if you linger over a place; hold on another icon's middle for a folder's backing, let go for a folder. A folder is
  Android-like: the first four icons 2×2 or a chosen icon of ours; a press fades the grid while a circle grows from the folder's
  middle and flows into a rounded square with the name (editable in place), the icon button and its own rearrangeable icons;
  one dragged past the edge leaves the folder;
- **клик по значку в меню приложений — блеск** (раскадровка неко): под пальцем приседает квадрат подсветки вокруг значка
  (тактильность; у строки списка — чуть-чуть, она широкая), сам значок исчезает целиком, и только потом из его середины точка
  растёт в круг, вспухает четырьмя лепестками и заостряется в четырёхлучевую звезду. Обратно блеск не проигрывается: звезда,
  не прекращая крутиться в ту же сторону, сворачивается в точку (оставаясь звездой) и исчезает, а значок тем временем
  возвращается. Без лучей на концах (неко: «только портят вид»), одним светлым тоном акцента; меню закрывается, когда блеск
  доиграет (`src/sparkle.rs`). Меню приложений — в общем стиле окон: категории своей зоной плитками разделов, список —
  плитками со стыками, выбранное — тихим цветом, поиск таблеткой, выход / ребут / выкл — одной связанной группой /
  **a click on an icon in the app menu sparkles** (neko's storyboard): the highlight square around the icon squats under the
  finger (a list row only a little, it's wide), the icon itself vanishes entirely, and only then a dot grows from its middle into
  a circle, swells into four petals and sharpens into a four-pointed star. It never plays backwards: the star, still spinning the
  same way, folds into a dot (staying a star) and vanishes while the icon comes back. No rays at the tips, one light accent tone;
  the menu closes once it has played. The app menu follows the windows' style: categories as a zone of section tiles, the list
  as joined tiles, the chosen row in the quiet colour, a search pill, log out / reboot / power off as one connected group;
- **формы значков** (неко, как темы значков на Pixel): в меню приложений под значком — подложка фигурой Material 3
  светлым тоном акцента, значок вписан в её сплошную середину; папка избранного — той же фигурой (её мини-значки — без
  подложек) и раскрывается так: фигура растёт, превращаясь в круг, а круг перетекает в скруглённый квадрат. По умолчанию
  формы нет; та же форма — у значков на панели задач и в уведомлениях (`src/iconshape.rs`). Кнопка VPN на панели — стрелка
  Material 3, повёрнутая вверх-вправо (неко: «если повернуть стрелочку, получится кнопка для впна») / **icon shapes** (neko,
  like Pixel's icon themes; also on the taskbar and in notifications; the bar's VPN button is a Material 3 arrow turned up and
  to the right): in the app menu an icon gets a Material 3
  shape backing in a light accent tone, the icon fitted into its solid middle; a favourites folder is the same shape (its mini
  icons without backings) and opens like this: the shape grows while turning into a circle, and the circle flows into a rounded
  square. No shape by default;
- **панель по рисункам неко** (svg — `assets/icons/bat_*`, `thermo_*`, `start_gear`, координаты его): батарея без рамки —
  уровень заливкой видным тоном по приглушённому, полная — вся видная с мордочкой ^w^, мало — красная с тёмной молнией,
  «не гасить» — глаз со звёздочкой-зрачком, без батареи — вилка, зарядка — уровень и тёмная молния; градусник в два тона;
  шестерёнка — ~84 % кнопки пуска; от сети батарея «полная», а вилка — цветом подложки, вырезом: спокойно, без тревоги.
  Точки страниц — как символы пароля на блокировке: у каждой страницы своя фигура по убыванию углов (очень солнечное →
  … → пилюля → круг, дальше обратно), видна у текущей (крупно, акцентом) и у страниц с окнами, остальные сжимаются в точку.
  Мини-менеджеры (неко): точки — для неактивного и неважного, печеньки — для важного, главное — в фигуре акцентом; первым —
  «Питание» целиком по макету неко: печенька с зарядом и профили таблетками столбиком (выбранный крупнее и светлым), под
  ними заголовки-таблетки и связанные группы M3E из трёх кнопок. Таблетки и группы — своими скруглениями, как фигуры
  M3E, «равному скруглению» не подчиняются. Символы пароля — случайными точными фигурами M3E (все 18), а не своими приближениями, и везде, где
  вводят пароль: блокировка, Wi-Fi, дальше окна с паролем (`src/pwshapes.rs`). Не текущие страницы с окнами — ~0.56 высоты
  ряда (неко: «70 %, если нынешний масштаб — 90 %»), фигуры выровнены по площади: круг чуть меньше, звезда чуть больше / **the bar after neko's drawings**: a borderless battery
  (the level as a fill, full with a ^w^ face, low red with a dark bolt, "keep awake" an eye with a star pupil, no battery a
  plug), a two-tone thermometer, the gear at ~84 % of the start button; page dots: a page with windows gets its own simple
  Material 3 shape by number, the current one big in the accent, the rest smaller and quieter, empty ones dots;
- **скругление по умолчанию — 20 px** (неко: «чтобы с самого начала система выглядела так, как я её представляю людям» — и
  в версии для выкладки). Стыки внутри групп (между плитками списка, между кнопками одного действия) — свои маленькие и
  «равному скруглению» не подчиняются, иначе группа разваливается на отдельные кнопки, но и больше равного не бывают: при 0
  все углы прямые (`parts::joint`) / **the default rounding is 20 px**; joints inside groups stay small and don't follow "equal
  rounding" (or the group falls apart into separate buttons), yet never exceed it: at 0 every corner is square;
- **курсор** — оттенок акцента, но ближе к белому: у «руки» тоже светлый тон, курсор не спорит с окнами / **the cursor**: the
  accent's tint but closer to white, the "hand" in a light tone too;
- **под настройкой — кнопка «что это делает»** (неко: «стоит под настройками держать кнопку, которая покажет, что эта
  функция делает — например, гифка визуализатора так, как он будет выглядеть на конкретно его рабочем столе»): показ на
  своих обоях, своей палитрой и своём столе, а не картинка из чужой системы / **under a setting, a "what does it do"
  button**: a preview on your own wallpaper, palette and desktop, not a picture from someone else's system;
- **своё** — то, чем шелл отличается от телефона: рамка с мини-менеджерами, наклейки на кассетах, волна гашения, голос
  подписей, частицы / **our own**: the frame with its mini-managers, the cassette stickers, the screen-off wave, the voice, the
  particles.

## 1. Диагноз: три языка без договора / the diagnosis: three languages with no agreement

Каждая сильная вещь шелла по отдельности хороша, но они пришли из трёх разных визуальных языков:
1. **Material 3 Expressive** — тональная палитра из обоев, таблетки, круглые кнопки, кривые движения (наследство caelestia);
2. **ретро-предметы** — кассета, дискеты, наклейки, ЭЛТ, волна гашения как у Nothing;
3. **машинопись** — Prismspace Type и сухой голос в духе Buckshot Roulette.

Смешивать — можно и нужно, но тогда у каждого языка должна быть своя роль, иначе ощущение «каждая штука сама по себе».
Each strong thing in the shell is good on its own, but they came from three visual languages (Material 3 Expressive,
retro objects, typewriting). Mixing them is fine, as long as each has its own role.

## 2. Предложение: «стол, предметы, машинопись» / the proposal: "a desk, objects, typewriting"

| роль / role | что это / what it is | как выглядит / how it looks |
|---|---|---|
| **стол** (хром) / the desk (chrome) | рамка, панель, борд, меню, окошки, настройки | плоский, спокойный, тональный цвет из обоев; общий радиус; тени — одна-две, одинаковые |
| **предметы** / objects | носители (кассета, дискета, картридж, ЭЛТ), наклейки, плитка блокировки | объёмные, свой материал и цвет (пластик, металл, бумага — **не** перекрашиваются палитрой), отбрасывают тень, двигаются с весом (пружины) |
| **машинопись** / typewriting | все слова: подписи, реплики, надписи на наклейках | один шрифт интерфейса (машинка или пиксельный), сухой голос |

Отсюда несколько простых правил, которые снимают большую часть «разнобоя»:
- **хром не притворяется предметом**: никаких фасок и бликов у кнопок и меню — объём только у предметов;
- **предмет не притворяется хромом**: кассета не перекрашивается в акцент, у дискеты свой пластик; палитра обоев — для стола;
- **слова — всегда «напечатаны»**: надпись на наклейке кассеты — тем же шрифтом, что и интерфейс, как будто подписана той же машинкой;
- **движение по роли**: хром — быстро и коротко (раскрылся из точки, закрылся быстрее); предметы — с весом (пружина, перелёт, кассета въезжает с поворотом).

## 3. Что сделать, чтобы это стало системой / making it a system

1. **Токены** вместо чисел по месту. Сейчас отступы в коде — 14, 16, 18, 20, 28 вперемешку, тени — у каждого окна свои.
   Нужны: шкала отступов (4 · 8 · 12 · 16 · 24), три высоты тени (стол — 0, предмет — 1, всплывающее — 2), три кегля
   (подпись · текст · заголовок). Это незаметно по отдельности и сразу заметно вместе.
2. **Пресеты вида** — одна кнопка, которая ставит согласованный набор, а не 40 переключателей по одному:
   - «спокойный» — плоские обложки, без наклеек, без волны, меньше движения;
   - «ретро» — кассеты, наклейки, волна, пиксельный шрифт + Unifont для недостающих букв;
   - «Material» — обычный вид шелла по Material 3 (был «максимализм» — всё включено; убран ради целостности).
   После пресета отдельные переключатели остаются — пресет только отправная точка.
   **Сделано**: «Вид → набор вида» (`src/look.rs`). / **Done**: "Look → look preset".
3. **Носители по функции — и в файлах**: если делать свой иконпак (см. 5), то и значки файлов — те же предметы: аудио — кассета,
   видео — ЭЛТ, исполняемые и неизвестные программы — дискета, игры — картридж. Тогда язык шелла продолжается в файловом
   менеджере, а не обрывается на панели.
4. **Звук** — второй канал «физичности», которого сейчас нет совсем (в аудите — ❌): щелчок кассеты на паузе и пуске,
   шорох дисковода при запуске программы, гудение ЭЛТ на видео, короткий «тук» при гашении. Тихо, коротко и отключаемо —
   но именно звук делает предметы предметами.
5. **Пустые состояния с предметами**: пустая очередь — пустой футляр от кассеты, пустые уведомления — чистая наклейка.
   Реплика + картинка-предмет = характер, который уже есть в голосе, только ещё и видимый.
6. **«Как тут всё устроено»** (уже в ROADMAP) — короткое первое знакомство: стол, предметы, машинопись. Человеку со стороны
   концепт объясняет, почему у программы без значка дискета, а музыка — кассета.

## 4. UX: что заметно со стороны / UX: what stands out from outside

- **Одни данные — один источник**: блокировка берёт «что играет» только через MPRIS, а борд — напрямую из MPD. Без моста
  MPD → MPRIS блокировка покажет «тишину», хотя музыка играет. Нужен один сервис «сейчас играет» для всех мест.
  **Сделано** (`src/now.rs`). / **Done**.
- **Узкие окна**: «Музыка» и «Настройки» теперь сжимаются до значков, но строки настроек уже ~320 px переносят не везде.
- **Значки программ рядом со значками шелла**: цветные значки программ (каждый в своём стиле) стоят рядом с монохромными
  значками шелла. В старом шелле были «тематические значки» (перекрашенные в акцент) — их стоит перенести в Rust: это самый
  дешёвый рычаг цельности на панели.
- **Режим игры**: полноэкранная игра → «не беспокоить», без частиц, без волны при простое, сочетания шелла не перехватываются
  игрой (1.6 в аудите). Одна галочка вместо четырёх мест.
- **Перенос настроек**: один файл «экспорт/импорт» — чтобы переставить систему или поделиться видом (и пресеты из пункта 3
  можно хранить так же).
  **Сделано**: «Система → перенос настроек». / **Done**: "System → moving the settings".
- **Чего не хватает из привычного** (по аудиту): мониторы, ночной свет, расписание «не беспокоить», лимит заряда, приложения
  по умолчанию — это не про вид, но именно их человек со стороны ищет в первые пять минут.

## 5. Иконпак «nyacoins» / the "nyacoins" icon pack

Название отличное: «insert coin» (в «incert» — опечатка: insert) и nya + icons. Из готовых основ:

| основа / base | лицензия / license | за / for | против / against |
|---|---|---|---|
| **Papirus** | GPL-3.0 | самое большое покрытие программ (меньше всего дискет), есть монохромные -symbolic (шелл ими красит значки в акцент), есть скрипты перекраски папок | плоский — объём придётся добавлять только предметам (папки, носители, файлы) |
| **Oxygen** (KDE 4) | LGPL-3+ | объёмный, «около-3D», ближе всего к кассетам | новых программ в нём почти нет — будет много дискет; выглядит как 2010 год |
| **Chicago95** | GPL-3.0+/MIT (что к чему — смотреть в репозитории) | ярчайший ретро-характер, пиксели | это целый Windows 95: с тональным хромом шелла спорит, подходит только если весь шелл уходит в 95-й |
| **Qogir** (выбор неко / neko's pick) | GPL-3.0 | самый красивый по стилю (на вкус неко): плоский, аккуратный, с бумажными файлами; есть -symbolic, есть варианты цвета (Manjaro, Ubuntu) — папки перекрашиваются заменой двух цветов | покрытие меньше: 1264 своих рисунка программ (~6,4 тыс. имён со ссылками) против 3782 у Papirus (~8,3 тыс. имён) — дискет будет больше |

Совет: **основа — Papirus**. Покрытие важнее стиля: каждая пропущенная программа — это дискета, и при Oxygen их будет
много. Стиль nyacoins задаётся не перерисовкой тысяч значков, а слоем поверх: папки в палитре, файлы-носители (пункт 3.3),
`application-x-executable` — дискета (статичная; живую дискету с названием рисует сам шелл). Лицензия GPL-3.0 разрешает
изменять и распространять под тем же GPL.

**Решение неко: основа — Qogir** (стиль важнее покрытия; недостающее закрывает живая дискета шелла). Сделано
(`nyacoins/`): тема наследует Qogir, файлы — носители (кассета, ЭЛТ, дискета, картридж; надписи — Prismspace Type в
контурах), папки — Qogir, перекрашенные акцентом; шелл перекрашивает их при каждой смене палитры (`src/nyacoins.rs`).
**neko's decision: Qogir as the base** (style over coverage; the shell's live floppy covers the gaps). Done: the theme inherits
Qogir, files are carriers, folders are Qogir's repainted with the accent, and the shell repaints them on every palette change.

**Решение неко (ноябрь 2026): основа — [Zafiro](https://github.com/zayronxio/Zafiro-icons)** (минималистичный, плоский —
в духе раздела 0; «рисовать для популярных приложений не надо, для этого существуют другие иконпаки»). Предметы-носители в
максимализме ушли: файлы теперь — лист в языке Zafiro (прямоугольник с треугольным бликом в углу) с нашим ретро-символом
(аудио — кассета, видео — старая кинокамера, программы — дискета) и форматом внизу, а ROM-игры — сам картридж, плоский. Всё
в цветах палитры: файлы нарисованы цветами-заглушками трёх акцентов, шелл меняет их на тона палитры вместе с папками Zafiro
(`src/nyacoins.rs`, без шелла — `nyacoins/tools/paint.py`). Qogir остался запасной основой, если Zafiro не установлен.
**neko's decision (November 2026): Zafiro as the base** (minimalist, flat, in the spirit of section 0; "no need to draw for
popular apps, other icon packs exist for that"). The maximal carrier objects are gone: files are now a sheet in Zafiro's language
(a rectangle with a triangular corner glint) with our retro symbol (audio a cassette, video an old film camera, programs a floppy)
and the format at the bottom, and ROM games are the cartridge itself, flat. Everything is in the palette's colours: the files are
drawn in stand-in colours for three accents, and the shell swaps them for the palette's tones together with Zafiro's folders.
Qogir stays as the fallback base when Zafiro isn't installed.

## 6. Шрифты / fonts

Пиксельный шрифт хорош, только если в нём нет «дыр»: недостающая буква подставится из другого, гладкого шрифта и будет
торчать. Поэтому — пара «основной + запасной пиксельный»:
- **основной — Departure Mono**: пиксельный моноширинный, с версии 1.420 — кириллица, включая расширенную; SIL OFL; в AUR —
  `otf-departure-mono` и вариант со значками Nerd Fonts `otf-departure-mono-nerd` (как у Prismspace Type);
- **запасной — GNU Unifont**: весь BMP Юникода, глифы 8×16 и 16×16; GPL-2.0+ с исключением для шрифтов и SIL OFL; есть TTF и
  OTF; в AUR — `ttf-unifont`. Всё, чего нет в основном, берётся отсюда — и остаётся пиксельным.
- запасной вариант основного — **Terminus**: латиница, кириллица, греческий, размеры от 6×12 до 16×32, SIL OFL — но выглядит
  как терминал.
Шелл теперь умеет такую пару: «Текст и язык → Для недостающих букв» (патч Аманэ 26). Проверены и не подошли: Cozette —
кириллица только в планах; у Fusion Pixel и Galmuri кириллица не заявлена; у Monocraft в версии 3.0 1455 знаков, но про
кириллицу в описании ничего — нужно проверить руками.

## 7. Воздух: приятная красота вместо пульта / air: pleasant beauty instead of a control panel

Неко: «шелл старается показать как можно больше, и этот масштаб выглядит как управление самолётом. Шрифт маленький, в
каждый угол записано как можно больше». Диагноз верный, и это мои раскладки: 145 подписей были кеглем 9–11 px на экране
1080p без масштаба, на борде — семь плиток в 900×320, в каждой строке настроек — один и тот же значок группы.
neko: "the shell tries to show as much as it can, and the scale looks like flying a plane. The font is small, every corner
is crammed". The diagnosis is right, and those are my layouts: 145 labels were 9–11 px on an unscaled 1080p screen, the
dashboard had seven tiles in 900×320, every settings row carried the same group icon.

Правила / rules:
1. **Кегль** — числа в коде остались «компактными», на экран они идут через `ui::fs`: «обычный» прибавляет 2 и не даёт
   тексту стать мельче 12, «крупный» — 4 и не мельче 14, «компактный» — как было («Текст и язык → Размер текста»). Мелкие
   значки растут вместе с текстом. / **Type size**: the numbers in the code stay "compact", they reach the screen through
   `ui::fs`: "regular" adds 2 and never goes below 12, "large" adds 4 and no smaller than 14, "compact" is the old look.
2. **Мера** — строка не шире, чем глаз охватывает: настройки — колонка до 880 px, менеджеры (звук, батарея, уведомления) —
   до 820, остальное место поровну по бокам. Развёрнутое окно не уносит название на метр от его переключателя. / **Measure**:
   a row no wider than the eye takes in; the spare room goes evenly to the sides.
3. **Один герой на экран** — у экрана одна главная вещь: блокировка — часы и пароль, борд — приветствие и календарь;
   остальное тише или за щелчком. / **One hero per screen**: the rest is quieter or a click away.
4. **Тишина, пока всё в порядке** — числа, которые обычно скучны (нагрузка, температура, скорость сети), не висят всё время,
   а появляются, когда стали важны: таблетка нагрузки «по делу». / **Quiet while all is well**: usually-boring numbers show
   up only when they matter.
5. **Не повторяться** — одно и то же не показывается дважды: часы на борде при часах на панели, «в сети N мин» в трёх
   местах, значок группы в каждой строке. / **No repeats**: the same thing isn't shown twice.
6. **Подсказки — по желанию** — строки клавиш внизу окошек и буквы на кнопках по умолчанию выключены («Система → Подсказки
   клавиш»). / **Hints on request**: off by default.
7. **Спрятанное не читается** — шкала, которой не видно, не подписывает окно на обновления процессора: спокойный экран ещё
   и не перерисовывается зря. / **What's hidden isn't read**: a calm screen also doesn't redraw for nothing.

Сделано (первый проход) / done (the first pass):
- шкала кеглей и «Размер текста»; поля ввода, абзацы и замеры ширины — через неё / the type scale and "Text size";
- настройки: колонка по центру, текст 13/11 → 15/13, без значка в каждой строке, группы без капса / the settings: a centred
  column, bigger text, no icon on every row, group headings without caps;
- борд: приветствие, дата и погода одной строкой, переключатели-таблетки, календарь и уведомления; часы, «кто сидит» и
  шкалы ушли (шкалы — переключатель «Система на главной борда») / the dashboard: a greeting, the date and weather in one
  line, pill toggles, the calendar and notifications; the clock, "who's here" and the gauges left (the gauges are a switch);
- блокировка: «о системе» и шкалы по умолчанию спрятаны («О системе и нагрузка»), пустые уведомления — тихая надпись
  посередине / the lock: "about the system" and the gauges hidden by default, empty notifications as a quiet line;
- панель: нагрузка «по делу» / всегда / нет; менеджеры не шире 820 / the bar: the load "when needed" / always / off.

Второй проход — мини-менеджеры с панели / the second pass, the bar's mini-managers:
- **питание**: кнопки выключения ушли в ПКМ по значку батареи — это меню питания, а не «питание батареи» / **power**: the
  power-off buttons moved to the battery icon's right-click menu: that's the power menu, not "battery power";
- **быстрые настройки** (часы) — переделаны по Android и NothingOS 3: шторка и есть место для скопления переключателей,
  важна иерархия, а не пустота. Два размера плиток: главное крупно («не беспокоить» во всю ширину; Wi-Fi, Bluetooth, звук —
  большими плитками по две, разделёнными как в NothingOS 3: круг со значком переключает, остальная плитка открывает
  менеджер), остальное — круглыми переключателями по четыре в ряд («не гасить», микрофон, частицы, цвета; буфер — по
  желанию). Неполный ряд стоит по центру, нечётная большая плитка растягивается во всю строку — симметрия держится при
  любом наборе. Музыка и питание из плиток ушли совсем (для них есть строка «играет» и значок батареи). Сверху время, дата
  и заряд, справа настройки и меню питания — как в подвале шторки Android / **quick settings**, redone after Android and
  NothingOS 3: the shade is the place for a cluster of toggles, what matters is hierarchy, not emptiness. Two tile sizes:
  big for the main things (DND full width; Wi-Fi, Bluetooth, sound in pairs, split like NothingOS 3), round toggles four to
  a row for the rest; an incomplete row is centred, an odd big tile spans the row, so the symmetry holds;
- **питание** (уточнение) — всё нужное вернулось, но слоями: заряд крупно с тихой строкой подробностей (ватты, здоровье,
  циклы, порог) вместо четырёх плашек, профиль — три кнопки, «экран и сон» — обычный список (яркость, «не гасить», когда
  гасить и блокировать). Без кнопок выключения / **power** (refined): everything needed is back, in layers, without the
  power-off buttons;
- **звук**: устройство не повторяется в заголовке, громкость — не повторяется подписью у устройства, пустой раздел
  «приложения» во всплывашке не рисуется / **sound**: no repeats, no empty "apps" section in the popup;
- **Wi-Fi**: во всплывашке — сеть и сигнал, без адреса, скоростей, частот и шифрования; «обновить» — у списка, «другая
  сеть…» — его последней строкой / **Wi-Fi**: the network and the signal; "refresh" by the list, "another network…" as its
  last row;
- **Bluetooth**: поиск — один (у «новых устройств»), строки без подписей «подключено/сопряжено» под разделами с теми же
  названиями, без MAC-адресов, пустые разделы во всплывашке не рисуются / **Bluetooth**: one search, no captions repeating
  the section names, no MAC addresses, no empty sections in the popup.

Заголовки — в виде часов (неко: «это создаёт нужный контраст»; шрифт — «как у пикселей: сглаженный, мягкий, акцентный»):
заголовки окон и разделов, приветствие борда и все часы идут через `ui::heading` — жирно, крупно, мягким скруглённым
шрифтом. Шрифт шелла по умолчанию — Prism Round, и для текста, и для заголовков (неко: «шрифт по умолчанию сделаем
flex+comfortaa… тут проблемы только с жирностью comfortaa… я нашёл замену — Nunito»): латиница и цифры — Google Sans Flex
(шрифт Material 3, скруглённый), кириллица — Nunito, подогнанная по высоте строчных и толщине ствола (обычное — Flex 400 +
Nunito 400, жирное — Flex 600 + Nunito 700), поэтому «VPN · Звук» стоят на одной линии одной жирностью. Обычный текст —
обычной жирности, как в Material 3. Часы — Prism Round Clock: Flex на полной жирности. Машинка Prismspace Type — на выбор и в
мини-консоли (там нужна моноширинность). Ещё Nunito, Rubik, Onest; «Текст и язык» / The shell's default font is Prism Round,
for text and headings: Latin and digits from Google Sans Flex (Material 3's font, rounded), Cyrillic from Nunito matched by
x-height and stem (regular Flex 400 + Nunito 400, bold Flex 600 + Nunito 700). Plain text is regular, as in Material 3.
Clocks get Prism Round Clock; the Prismspace Type typewriter is a choice and the mini console's font.

Дальше — пройти тем же взглядом «Музыку», центр уведомлений, меню приложений, монитор системы, OSD и виджеты стола;
шкала отступов (раздел 3.1) — следом. / Next: the same look over "Music", the notification centre, the launcher, the system
monitor, the OSD and the desk widgets; the spacing scale (section 3.1) after that.


## 8. Детали: разница, которую видно сразу / details: a difference you see at once

Неко: «мне кажется, нам не хватает деталей. из-за этого шелл выглядит скучным». В его примере (сетап на end-4 с
пингвином) красиво не из-за количества, а из-за **разницы**: большое рядом с маленьким, плотное рядом с тихим, и мелочи,
которые технически не нужны. «Воздух» (раздел 7) убрал лишнее; детали — не возврат пульта, а украшение того, что осталось.
neko: "I think we lack details, that's why the shell looks boring". In his example (an end-4 setup with a penguin) it's not
the amount that makes it beautiful but the **difference**: big next to small, dense next to quiet, and small things that
aren't technically needed. "Air" (section 7) removed the excess; details aren't the control panel coming back but ornament on
what's left.

Правила / rules:
1. **Одна большая вещь на карточку и две-три мелочи вокруг.** Большое — в 3–5 раз крупнее подписи (число, цифра даты,
   носитель); мелочи — тихие: `text_dim`, надстрочник, 30–60 % прозрачности. / **One big thing per card and two or three
   small things around it.** The big one is 3–5 times the caption; the small things are quiet.
2. **Единица мельче числа**: «29%», где % — треть высоты цифр и тише цветом (`deco::number`). / **The unit smaller than the
   number.**
3. **Надстрочник** — капсом, вразрядку, мелко, тихо: «СЕЙЧАС ИГРАЕТ», «ПАМЯТЬ» (`deco::overline`). Не дублирует заголовок, а
   называет жанр карточки. / **The overline**: capitals, letter-spaced, small, quiet; it names the card's genre, it doesn't
   repeat a title.
4. **Подложка вместо пустоты**: история значения заливкой под числом (`deco::area`), шкала с рисками, точки недели. Подложка
   не спорит с числом: заливка 10–15 %, линия ~55 %. / **A backing instead of emptiness**: the value's history under the
   number, a scale with ticks, the week's dots. It never argues with the number.
5. **Одна мелочь — одно значение везде.** Цветок дня — это «сегодня»: на виджете даты, в точках недели, в календаре борда.
   Волна — это «играет»: полоса перемотки течёт, пока играет, и выпрямляется на паузе (`deco::wave`, Material 3
   Expressive). / **One small thing, one meaning everywhere.** The day's flower means "today"; the wave means "playing".
5а. **Узоры разные и стоят по-разному, но из одной семьи — фигур Material 3 Expressive** (неко: «они должны быть разными,
   и с разным расположением», и таблица фигур с выбором). Формы дня — точные фигуры Material 3 (`src/shapes.rs`, перенос
   androidx; прототип сверен с таблицей неко — 97–99.7 % по площади): печеньки на 6, 7, 9 и 12 сторон (четырёхсторонняя —
   нет), веер, солнышко, очень солнечное, восьмилистный клевер, мягкий взрыв и цветок. Каждый день — своя, за неделю ни одна
   не повторяется (`deco::Form`). Все, кроме веера, режутся краем карточки: серединой в любом углу (видна четверть), на
   боковом краю (видна целая половина), крупным «восходом» из нижнего края, уходящим за боковой край (число ближе к середине
   формы), — или стоят целиком; у форм с глубокими выемками (цветок)
   четверть крупнее, чтобы число не оказалось между лепестками. Веер — несимметричный: стоит в углу целиком, прямыми углами к
   углу карточки и дугой к середине, будто четверть фигуры (неко: «ему самое место сбоку»). Формы крутятся — оборот
   за 15 секунд (`deco::spin`, выключается в настройках, стоит при «Меньше движения» и когда на странице окна); веер не
   крутится. Свои фигуры не выдумываем: чередование больших и маленьких лепестков было ошибкой — выглядит раздражающе
   несимметрично. / **Patterns differ and sit differently, but come from one family: the Material 3 Expressive shapes.** The
   day's forms are exact Material 3 shapes (an androidx port). Each day its own, no repeats within a week. All but the fan
   are cut by the card's edge (a quarter in any corner, a whole half on a side edge, a sunrise from the bottom) or stand whole;
   deep-notched forms get a bigger quarter so the number never lands between petals. The fan stands whole in a corner, arc
   towards the middle, as if a quarter of a shape. They turn, one turn in 15 seconds; the fan doesn't. We don't invent our own shapes.
5в. **Остальные фигуры Material 3 — для частей интерфейса, не для форм значков** (неко: «если повернуть стрелочку,
   получится кнопка для впна»): стрелка, ракушка, ромб, круг, квадрат, полукруг, таблетка и треугольник (`shapes::path_in`,
   `path_in_flipped`) — кнопки, переключатели, точки страниц. Чтобы всё было цельным, значки тоже станут минималистичными —
   из тех же простых плоских форм. / **The other Material 3 shapes are for interface parts, not icon shapes** (neko: "turn the
   arrow and you get a VPN button"): buttons, toggles, page dots. For everything to be whole, the icons will become minimalist
   too, built from the same simple flat forms.
5б. **Мелочи покачиваются, а не стоят и не мельтешат**: блики на пластинке гуляют на несколько градусов и меняют ширину
   двумя колебаниями разной частоты — как отблеск лампы на чуть бьющей пластинке; на паузе замирают. / **Small things sway,
   neither frozen nor flickering**: the glare on the record wanders by a few degrees and changes width with two swings of
   different speeds; it freezes on pause.
6. **Носитель — плоский предмет в цветах системы и просто показывает «играет»** (неко: «кассета слишком выделяется по
   цветам», «убираем максимализм», «механику показа на кассете времени убираем, просто анимация»). Кассета — по рисунку неко
   для фиолетовой темы (`docs/ideas/cassette-minimal.png`): светлое тело, грань потемнее с тёмными боками, окошко
   посередине, плёнка — самая тёмная (поровну на катушках), ступицы и наклейка — самые светлые, белые винты, плоские
   наклейки с белой высечкой. Пластинка — по рисунку неко (`docs/ideas/record-minimal.png`): почти чёрный диск с оттенком
   акцента, две пары дуг-бликов на дорожках ровно поперёк клиньев (большая и малая в паре — с общей серединой: раскиданные как
   попало — черта максимализма; внешние короче), наклейка со светлой каймой и настоящая прозрачная дырка; два клина
   бликов — окна в цветовую карту (снизу светлее, сверху темнее, мягкая граница в 1/6 высоты), которая не крутится, поэтому
   покачивающиеся клинья и дуги скользят по ней, а дырку карта не трогает. Дуги — тоже блики, поэтому с пластинкой не
   крутятся, а качаются вместе с клиньями. Наклейка — то, чем пластинки отличаются друг от друга, как наклейки на кассетах
   (неко: «что будем делать, если у пластинки не будет обложки?»): есть обложка — она и есть наклейка, с той же сквозной
   дыркой (патч Аманэ 31); нет — наклейка своего цвета у каждой песни (один из трёх акцентов, по хэшу названия), название
   сверху дырки и исполнитель снизу, тёмным того же оттенка; на маленькой пластинке (наклейка меньше 72 px) — только цвет.
   Наклейка, в отличие от бликов, крутится вместе с пластинкой — оборот за 12 с (настоящие 33⅓ об/мин — 200°/с: надпись не
   прочесть, картинка мельтешит). Пока играет, ступицы кассеты и наклейка пластинки крутятся, блики покачиваются; на паузе
   всё стоит. Носитель не занимает всё место и не прилипает к
   соседям — вокруг воздух со всех сторон (`carrier::fit`: 80 % ширины и 78 % высоты; в борде — ещё отступ от вкладок и кнопки очереди; на столе кассета на
   ~18 % меньше). / **The carrier is a flat object in the system's colours and just shows "playing"**: the cassette after
   neko's drawing, the record as a dark accent tone with swaying flat glares; the record's label is what tells records apart:
   the cover with the same see-through hole (Amane patch 31), or, with no cover, each song's own accent colour with the title
   above the hole and the artist below; the label turns with the record, a turn in 12 s. They turn while playing and stand
   still on pause. It doesn't take all the room: air around it.
7. **Мелочи меньше пикселя не рисуются**. Бесконечное движение (катушки, пластинка, волна, формы дня) — от общих часов
   30 кадров в секунду и замирает, когда страницу закрыли окна. / **Details under a pixel
   aren't drawn**; endless motion runs off the shared 30 fps clock and freezes when windows cover the page.

Первый проход: виджеты стола «дата» (день недели заголовком, месяц таблеткой с годом, точки недели, число на цветке дня),
«система» (значок, надстрочник, большое число с маленькой единицей, подпись, история заливкой и тонкая полоса; кольцо —
на выбор), «плеер» (надстрочник и волна), полоса перемотки в «Музыке» и борде — волной, «сегодня» в календаре борда —
цветком дня; носители — кассета, пластинка (новая) или обложка. Следом: панель (точки страниц разной формы), главная борда
(плитки системы с графиком), экран блокировки, OSD. / The first pass: the desktop "date", "system" and "player" widgets, the
wavy seek bar in "Music" and the dashboard, "today" in the dashboard calendar as the day's flower; carriers: cassette, record (new) or
cover. Next: the bar (page dots of different shapes), the dashboard home (system tiles with a graph), the lock screen, the OSD.

## 9. Цвет: три акцента и зоны / colour: three accents and zones

Неко: «у нас очень скудная палитра — используются в основном только два оттенка: акцент и нейтральный… стоит делить экран,
виджеты и вообще всё на цветовые зоны, чтобы темнее были неизменяемые места, на которые не стоит обращать внимания… а
виджеты должны иметь чуть более светлый оттенок, чтобы глаз за них цеплялся». Так и есть: глаз сначала идёт к светлому и
контрастному, а тёмное и ровное читает как фон (фигура и фон); в тёмных темах Material 3 «выше» — значит светлее.
neko: "our palette is very scant: mostly just two shades are used, the accent and the neutral… the screen, the widgets and
everything should be split into colour zones, so the unchanging places nobody needs to look at are darker… and the widgets
should be a bit lighter so the eye catches on them". Right: the eye goes to the light and contrasting first and reads the dark
and even as the background (figure and ground); in Material 3's dark themes "higher" means lighter.

Роли выводятся из палитры при загрузке (`theme::Roles`), palette.json (общий со старым шеллом) не меняется:
The roles are derived from the palette on load (`theme::Roles`); palette.json (shared with the old shell) stays as it is:

- **три акцента**: `accent` (первый), `accent2` (второй, из палитры), `accent3` (третий — ±60° к первому, тот, что дальше от
  второго, как третичный у Material 3; у серой палитры — серый) / **three accents**;
- **коробки** `box1…3` с текстом `on_box1…3`: тёмные насыщенные подложки акцентов со своим светлым текстом, как контейнеры
  Material 3 — для таблеток, значков, мелочей / **boxes**: dark saturated backings with their own light text;
- **зоны**: задник — `frame` и `frame_hi` (рамка, панель с её группами, трей, мини-менеджеры: они выходят из рамки и
  остаются её цвета) — темнее обычной поверхности; передний план — `card` и `card_hi` (виджеты стола и мелочи на них) —
  светлее / **zones**: the backdrop (`frame`, `frame_hi`: the frame, the bar and its groups, the tray, the mini-managers)
  darker than the usual surface; the front (`card`, `card_hi`: the desktop widgets and the small things on them) lighter.

Кому какой цвет (первый проход): плеер — первым акцентом, плитки системы — вторым, дата — третьим (цветок `accent3`, число
`box3`, месяц — таблеткой `box2`); «сегодня» в календаре борда — тем же цветком `accent3`. Правило: на одной карточке не
больше двух акцентов, и каждый что-то значит, а не раскрашивает.
Who gets which colour (the first pass): the player the first accent, the system tiles the second, the date the third; "today"
in the dashboard calendar the same `accent3` flower. The rule: no more than two accents on one card, and each means something
rather than decorating.


## 10. Заход 12.11: питание, панель, меню / the 12 Nov round: power, bar, menu

- **Менеджер питания.** Подпись состояния в фигуре — по центру и тоном между фигурой и числом; «сколько осталось» ушло в тихую
  строку. Фигура медленно крутится (8°/с, втрое медленнее форм стола; выключается вместе с ними). Смена состояния — 450 мс:
  фигура стягивается в круг и раскрывается новой, цвет перетекает. Яркость — печенька и толстая таблетка. Кнопки «гасить» и
  «блокировать» — во всю ширину, значения — из настроек (`idleDimA/B`, `idleLockA/B`).
  **The power manager.** The state caption in the shape is centred, in a tone between the shape and the number; "time left" moved
  to the quiet line. The shape turns slowly (8°/s, a third of the desktop forms' speed; off together with them). A state change
  takes 450 ms: the shape pulls into a circle and opens as the new one, the colour flows. Brightness is a cookie and a thick
  pill. The dim and lock buttons span the width; their values come from the settings (`idleDimA/B`, `idleLockA/B`).
- **Панель.** Заряд — числом внутри батареи («%» мельче, при зарядке вместо него молния), `barBatteryPercent` выключает. Значки
  звука, сети и Bluetooth — цветом батареи и языка. Страницы: текущая лишь чуть крупнее страниц с окнами и отличается цветом;
  круг на текущей — кольцо с точкой.
  **The bar.** The charge is a number inside the battery (a smaller "%", a bolt in its place while charging); `barBatteryPercent`
  turns it off. The sound, network and Bluetooth glyphs take the battery's and language's colour. Pages: the current one is only a
  little bigger than pages with windows and differs by colour; the circle on the current page is a ring with a dot.
- **Меню приложений.** Под раскрытой папкой — зона разгрузки: перенёс значок — он вышел из папки (мимо зоны — вернулся), нажал —
  папка закрылась; имя — `offloadName`. Свой раздел настроек (группы — `menuHiddenCats`), туда ведёт ПКМ по пустому месту меню.
  **The app menu.** Under an open folder sits the offload zone: drag an icon in and it leaves the folder (off the zone it goes
  back), click and the folder closes; the name is `offloadName`. Its own settings section (groups: `menuHiddenCats`), reached by
  a right click on the menu's empty space.
- **Прочее.** Курсор повёрнут на −30°: левый край вертикален. Строки настроек плотнее (×0.86). В фигурах пароля нет полукруга
  и веера. Списочные мини-менеджеры — 460 × 400, постоянной высоты.
  **Other.** The cursor is turned by −30°: its left edge is vertical. Settings rows are denser (×0.86). Password shapes have no
  semicircle or fan. The list mini-managers are 460 × 400, of a constant height.

## 11. Правки 12.11 (вечер) / fixes of 12 Nov (evening)

- **Страницы.** Порядок фигур — с рисунка неко: мягкая звезда-10, очень солнечное, печенька-6, печенька-4, пилюля, круг, печенька-7,
  печенька-9, печенька-12; у страницы фигура постоянная, после девятой ряд идёт сначала.
  **Pages.** The shapes' order is from neko's drawing: soft 10-point burst, very sunny, cookie-6, cookie-4, pill, circle, cookie-7, cookie-9,
  cookie-12; a page keeps its shape, past the ninth the row starts over.
- **Папка в меню.** Раскрытая папка — панель во всю область меню, под ней зона разгрузки во всю ширину (а не квадрат посередине).
  **The menu's folder.** An open folder is a panel across the whole menu area with the offload zone under it across the width
  (not a square in the middle).
- **Батарея.** Корпус постоянный (14 × 21.7), число подстраивается под него; надпись в точных пикселях, мимо «размера текста».
  **The battery.** The body is fixed (14 × 21.7), the number fits it; the caption is in exact pixels, past the "text size" setting.
- **Колокольчик.** Есть уведомления — акцент, нет (или «не беспокоить») — тень.
  **The bell.** Notifications present: the accent; none (or "do not disturb"): a shadow.
- **Блокнот** (`src/note.rs`): «живой» пишется прямо на столе, «только чтение» — карточка, текст правится в панели настроек
  виджета. Разметка: `**жирный**`, `__курсив__`, `` `код` ``, `#`/`##`/`###`, `- пункт`, `- [ ]`/`- [x]`.
  **The notepad** (`src/note.rs`): "live" is written right on the desktop, "read only" is a card whose text is edited in the
  widget's options panel. Markup: `**bold**`, `__italic__`, `` `code` ``, `#`/`##`/`###`, `- item`, `- [ ]`/`- [x]`.

## 12. Блокнот: правка как в обычном редакторе / the notepad: editing like an ordinary editor

Пишешь через пробелы, как везде. «[]» в начале строки сразу становится галочкой, Backspace после неё — галочка стёрта, курсор в
начале строки; «- » — пункт. Галочка — на одну строку, пункт продолжается. Enter делит строку по курсору (пустые строки —
отступы), Shift+Enter или Ctrl+Enter — закончить, Esc тоже. Backspace в начале строки склеивает с предыдущей, Delete в конце — со
следующей, стрелки вверх-вниз — соседние строки, Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) — отмена и возврат: набор подряд — один шаг,
Enter и превращение в галочку — отдельные. Подсветку строки в правке можно выключить в настройках виджета.
You write with spaces, as anywhere. "[]" at a line's start at once becomes a checkbox, Backspace after it erases the checkbox
and leaves the cursor at the line's start; "- " is an item. A checkbox is for one line, an item carries on. Enter splits the line
at the cursor (empty lines are spacing), Shift+Enter or Ctrl+Enter finish, Esc too. Backspace at a line's start joins it with
the line before, Delete at its end with the line after, the up and down arrows go to the neighbouring lines, Ctrl+Z / Ctrl+Y
(Ctrl+Shift+Z) undo and redo: typing in a row is one step, Enter and turning into a checkbox are steps of their own. The edited
line's highlight can be turned off in the widget's options.

## 13. Блокнот — многострочный редактор / the notepad is a multi-line editor

Записка правится целиком (`note::Doc` — чистые правки с тестами, `edit_view` — вид). Выделение — протянуть мышью, Shift со
стрелками, Ctrl+A; стирается и заменяется разом через сколько угодно строк. Выделение по рисунку неко: полоса под выделенными
строками, пилюли под буквами, связки между ними слева; строка с курсором — полоса (выключается). Сочетания: Ctrl+S, Shift+Enter,
Ctrl+Enter, Esc — готово; Ctrl+Z/Y, Ctrl+Shift+Z; Ctrl+C/X/V (wl-copy, wl-paste); Ctrl со стрелками — по словам, Ctrl+Home/End,
Ctrl+Backspace/Delete — по словам. Файл стола пишется через 0.6 с тишины и в конце правки. Правка кончается и когда клавиатура,
побывав у стола, уходит (щелчок в другое окно).
A note is edited as a whole (`note::Doc` holds pure, tested edits, `edit_view` the look). Selecting: drag with the mouse, Shift
with the arrows, Ctrl+A; it is erased and replaced at once across any number of lines. The selection after neko's drawing: a band
under the selected lines, pills under the letters, links between them on the left; the cursor line is a band (can be turned off).
Shortcuts: Ctrl+S, Shift+Enter, Ctrl+Enter, Esc finish; Ctrl+Z/Y, Ctrl+Shift+Z; Ctrl+C/X/V (wl-copy, wl-paste); Ctrl with the
arrows goes by words, Ctrl+Home/End, Ctrl+Backspace/Delete by words. The desktop file is written after 0.6 s of quiet and at the
end of editing. Editing also ends when the keyboard, having been on the desktop, leaves it (a click into another window).

## 14. Правки 12.11 (ночь) / fixes of 12 Nov (night)

- **Блокнот по макету неко (SVG, 12.11).** Все мерки — в долях кегля F: шаг строки 1.55F, строки встык. Строка с курсором —
  полоса от края до края карточки, акцент 26 %, без скругления. Выделение: у каждой выделенной строки полоса вдвое слабее (13 %),
  под буквами пилюли высотой 0.9F, скругление 0.245F, поля 0.09F, акцент ещё 31 % поверх полосы; пустая выделенная строка —
  палочка 0.12F; связок между строками больше нет, курсор при выделении скрыт. Галочка — круг 1.18F, обводка 0.153F, текст через
  2.28F; выполнено — сплошной круг, текст 55 %, зачёркивание толщиной с обводку (0.27F левее текста, 0.3F правее). Пункт — точка
  0.385F у края, текст через 0.98F. Метки — цветом текста. Скругления через `amane::Own`, чтобы «Равное скругление» их не трогало.
  **The notepad after neko's mock-up (SVG, 12 Nov).** All measures are fractions of the type size F: the line pitch is 1.55F,
  lines sit flush. The cursor line is a band from edge to edge of the card, the accent at 26 %, no rounding. Selection: every
  selected row has a band at half strength (13 %), the letters sit on pills 0.9F tall, 0.245F rounding, 0.09F margins, the accent
  at another 31 % over the band; an empty selected row is a 0.12F stick; no more links between rows, the caret hides while
  selecting. A checkbox is a 1.18F circle with a 0.153F stroke, its text 2.28F in; done is a solid circle, the text at 55 %, a
  strike as thick as the stroke (0.27F left of the text, 0.3F past it). An item is a 0.385F dot at the edge, its text 0.98F in.
  The marks take the text colour. Roundings go through `amane::Own` so "Equal rounding" leaves them alone.
- **Тема «neko» вырезана** (неко: «ни мне, ни кому бы то ни было уже не нужна, достаточно монохрома и обоев»). Остались «от обоев»
  и «монохром»; у кого стояла neko — при старте один раз переводится на монохром и palette.json пересчитывается; старое «neko» в
  экспорте настроек и в цветах обоев читается как монохром. Запасные цвета без palette.json — тоже монохром.
  **The "neko" theme is cut** (neko: "nobody needs it any more, me included; mono and the wallpaper are enough"). What's left is
  "from the wallpaper" and "monochrome"; whoever had neko is moved to monochrome once at start and palette.json is recomputed; an
  old "neko" in a settings export or in a wallpaper's colours reads as monochrome. The fallback colours without palette.json are
  monochrome too.
- **Галочки — печеньки M3 (как в Android).** Пустая — печенька-4 обводкой, выполненная — «солнечно» (восьмилучевая), ровно на
  кончике (из SVG брать нельзя: в редакторе печенька стоит криво). Переход 0.46 с (неко выбрал этот вариант): обводка
  заливается из середины двумя печеньками-4, прямой и повёрнутой на 45°, — цветок; из выемок цветка вырастает «солнечно», и
  только потом цветок сжимается внутрь — снаружи фигура не проседает. Обратно — задом наперёд.
  Всё одним цветом, фигуры сливаются. Для снимков: `PRISM_DEMO_CHECK=0.4` замораживает все галочки на этом ходе.
  Попутно: у обводок фигур (`shapes.rs`, перо Аманэ) был отрезок нулевой длины в начале контура, начинающегося с дуги, — обводка
  рисовала на нём шип; переход к первой точке теперь откладывается.
  **Checkboxes are M3 cookies (as on Android).** Open is a 4-cookie as an outline, done is "sunny" (eight rays), standing
  straight on a tip (not from the SVG: in the editor the cookie sits crooked). A 0.46 s transition (the variant neko picked):
  the outline fills in from the middle with two 4-cookies, one straight and one turned by 45°, a flower; "sunny" grows from the
  flower's notches, and only then the flower shrinks into it, so the outer size never sags.
  Unticking plays it backwards. All in one colour, the shapes merge. For screenshots, `PRISM_DEMO_CHECK=0.4` freezes every
  checkbox at that progress. Along the way: shape outlines (`shapes.rs`, the Amane pen) had a zero-length segment at the start
  of an outline beginning with an arc, and the stroke drew a spike on it; the move to the first point is now deferred.
- **Заголовок записки** — в 1.35 раза крупнее текста (как на макете; было 1.6), жирнее (новое начертание Prism Round ExtraBold:
  Flex 700 + Nunito 800, стволы 314/316, `tools/font/round.py`; у других шрифтов — Bold) и с воздухом 0.38 шага под ним.
  **The note heading** is 1.35 times the text (as in the mock-up; it was 1.6), bolder (a new Prism Round ExtraBold: Flex 700 +
  Nunito 800, stems 314/316, `tools/font/round.py`; other fonts get Bold) and has 0.38 of the pitch of room under it.

## 15. Мини-менеджеры: главное — крупно / the mini-managers: the main thing big

- **Bluetooth и Wi-Fi** (неко, 12.11: «показываем самое главное в первую очередь»): подключённое устройство и текущая сеть —
  крупной акцентной карточкой `kit::hero` (108 px): тёмная печенька со значком, имя крупно и жирно, справа внизу главное число —
  заряд устройства или сигнал сети, у сети под именем адрес. Нажатие — как раньше (отключить / сведения о сети), ПКМ — меню.
  Прежний вид сохранён в `rollback/managers-2026-11-12/` (там же как откатить).
  Правки неко в тот же вечер: карточка — ровно две строки списка, а строки всех менеджеров подняты с 40 до 50 (печеньки 32–36,
  название 13), чтобы разница не казалась огромной; у Bluetooth под именем MAC, у сети справа вместо силы сигнала (её и так
  видно полосками) — скорость соединения с точкой в Мбит/с (nmcli RATE: о чём договорились адаптер и роутер, грубая оценка),
  под именем — адрес и сколько качается прямо сейчас.
  **Bluetooth and Wi-Fi** (neko, 12 Nov: "we show the most important thing first"): the connected device and the current network
  are a big accent card, `kit::hero` (108 px): a dark cookie with the icon, the name big and bold, the main number bottom right:
  the device's charge or the network's signal, with the address under the network's name. A click works as before (disconnect /
  network details), a right click opens the menu. The old look is kept in `rollback/managers-2026-11-12/` (with how to roll back).
  neko's fixes the same evening: the card is exactly two list rows, and every manager's rows went from 40 to 50 (cookies
  32–36, title 13) so the difference doesn't look huge; Bluetooth shows the MAC under the name, the network shows the link rate
  in Mbit/s on the right instead of the signal strength (the bars show it anyway; nmcli RATE, what the adapter and the router
  agreed on, a rough estimate), and the address plus what's downloading right now under the name.
- **Питание без профилей** — заглушка по макету неко: те же три таблетки, только неживые: «Профилей нет», крупно «TLP
  отсутствует» и как поставить — командой пакетного менеджера, который есть в системе (pacman, apt, dnf, zypper, xbps, emerge).
  **Power without profiles**: a placeholder after neko's mock-up, the same three pills, only lifeless: "No profiles", "No TLP" in
  big letters and how to install it, as a command for the package manager the system has.
- Для снимков: `PRISM_DEMO_DEVICES=1` — выдуманные сети, устройства Bluetooth и звука, опрос системы для них выключен.
  For screenshots: `PRISM_DEMO_DEVICES=1` gives made-up networks, Bluetooth and audio devices, with their system polling off.
- **Звук**: громкость — главное действие, поэтому ползунки большие (`kit::big_slider`): печенька-кнопка и толстая таблетка
  той же высоты (44, у приложений 34), как яркость в «Питании»; число — внутри дорожки справа, светлое поверх заливки.
  **Sound**: the volume is the main action, so the sliders are big (`kit::big_slider`): a cookie button and a thick pill of the
  same height (44, 34 for apps), like the brightness in "Power"; the number sits inside the track on the right, light over the
  fill.
- **VPN по макету неко (13.11)**: в заголовке окно, настройки и переключатель; карточка подключения (`kit::hero_ex`): сервер
  крупно, внизу жирно «↑ отдача ↓ загрузка • пинг», выключен — тихая плашка; лента групп: открытая — разделённой кнопкой M3E
  [имя | ⋮], где «⋮» — все действия с группой (тест, подписка, сортировка, переименовать, удалить; три точки неко «не смог
  красиво обыграть» — они стали хвостом кнопки той группы, к которой относятся), остальные — тихими таблетками, не влезло —
  «+N» со списком, в конце круглый «+» — импорт; у серверов справа пинг жирно и трафик мелко; кнопка запуска — плавающая в
  правом нижнем углу (`Page::fab`): круг акцентом, «пуск» — стрелка M3, «стоп» — скруглённый квадрат. Для снимков:
  `PRISM_DEMO_VPN=on|off` (state.json не трогается).
  **VPN after neko's mock-up (13 Nov)**: the heading has the window, settings and the switch; the connection card
  (`kit::hero_ex`): the server big, "↑ upload ↓ download • ping" bold at the bottom, a quiet plate when off; the group strip: the
  open one as an M3E split button [name | ⋮] where "⋮" holds all the group's actions (test, subscription, sorting, rename,
  delete; neko "couldn't play the three dots nicely", so they became the tail of the group they belong to), the rest as quiet
  pills, what doesn't fit as "+N" with a list, a round "+" at the end for import; servers show the ping in bold and the traffic
  small on the right; the launch button floats in the bottom right corner (`Page::fab`): an accent circle, "play" is the M3
  arrow, "stop" a rounded square. For screenshots: `PRISM_DEMO_VPN=on|off` (state.json is left alone).
- **Скорость сети** (неко: «на андроиде давно есть… не прожорливая»): на панели двумя строчками у значка сети, как в строке
  состояния Android (выключается: Настройки → Панель и меню → «Скорость сети»), и крупно справа в карточке Wi-Fi; считается по
  счётчикам ядра раз в секунду (`net::Speed`, `net::rate_short`). Скорость канала с точкой ушла в подпись карточки.
  **The network speed** (neko: "Android has had it for ages… it's not hungry"): two lines by the network icon on the bar, like
  Android's status bar (can be turned off: Settings → Bar and menu → "Network speed"), and big on the right of the Wi-Fi card;
  counted from the kernel's counters once a second. The link rate moved into the card's caption.
- **Включение Wi-Fi и Bluetooth** — плавающей кнопкой, как у VPN (неко, 13.11: тумблер в верхнем углу далеко, менеджер растёт от
  панели; варианты «в заголовке», «поменьше» и «полоса внизу» сравнили и убрали). Кнопка — тот же круг, что у VPN, а рисунок на
  ней — своя фигура M3 модуля: Wi-Fi — веер дугой вверх, остриём вниз (как значок сети), Bluetooth — ромб (угловатая руна); включено — фигура
  сплошная, выключено — контуром (неко: «не надо было форму менять… мы не для тупых систему делаем»). У VPN на кнопке —
  треугольник M3 остриём вправо, как play. Средняя кнопка по значкам Wi-Fi и Bluetooth на
  панели включает и выключает их, не открывая менеджер (у VPN и звука так уже было; звук глушится флагом «без звука» звукового
  сервера (PipeWire через pipewire-pulse), громкость остаётся). Уведомления пока с тумблером в заголовке.
  **Turning Wi-Fi and Bluetooth on** is a floating button like the VPN's (neko, 13 Nov: the toggle in the top corner is far, the
  manager grows from the bar; "in the heading", "smaller" and "bottom strip" were compared and dropped). The button is the same circle as the VPN's,
  with the module's own M3 shape drawn on it: Wi-Fi a fan, arc up and tip down (like the network icon), Bluetooth a diamond (an
  angular rune); on: solid, off: an outline (neko: "no need to change the shape… we're not building it for dummies"). The VPN
  button carries the M3 triangle pointing right, like play. The middle button on the bar's
  Wi-Fi and Bluetooth icons toggles them without opening the manager (the VPN and sound already had it; sound mutes with the sound
  server's mute flag (PipeWire through pipewire-pulse), the volume stays). Notifications keep the toggle in the heading for now.
- **Несколько устройств Bluetooth** (неко: «несколько героев — перегрузить интерфейс»): в крупной карточке одно главное
  (`bt::main_device`): сначала по типу — звук, геймпад, телефон, клавиатура и мышь, прочее; при равенстве — подключённое
  последним. Остальные подключённые — группой «подключено» под карточкой. Безымянные (BlueZ подставляет вместо имени адрес)
  называются по типу — «наушники без имени», не сообщившие тип — «устройство без имени» и знак Bluetooth (`bt::display_name`).
  **Several Bluetooth devices** (neko: "several heroes overload the interface"): the big card holds one main device
  (`bt::main_device`): by kind first (audio, gamepad, phone, keyboard and mouse, the rest), on a tie the one connected last. The
  other connected devices form a "connected" group under the card. Nameless ones (BlueZ puts the address instead of a name) are
  named by kind ("nameless headphones"); those that report no kind get "nameless device" and the Bluetooth sign.
- **Базовый язык состояний**: активное — акцентом, неактивное — серым; это касается и кнопок Wi-Fi, Bluetooth и VPN. Фигуры
  активных элементов крутятся (`kit::spin`, 8°/с, 30 кадров, как фигура заряда): печенька в карточке подключения, печенька
  текущего элемента в списке, кнопки ползунков, пока звук идёт, яркость; кнопки-выключатели не крутятся. «Меньше движения» и
  выключенное вращение форм останавливают всё.
  **The base state language**: active is the accent, inactive is grey, the Wi-Fi, Bluetooth and VPN buttons included. Active
  elements' shapes turn (`kit::spin`, 8°/s, 30 frames, like the charge shape): the cookie in the connection card, the current
  list item's cookie, the slider buttons while sound plays, the brightness; the toggle buttons don't turn. "Reduce motion" and
  the forms' turning being off stop it all.
- **VPN «пуск ⇄ стоп»** (неко, 13.11): треугольник растягивается в трапецию и встаёт скруглённым квадратом, 320 мс; кнопка
  перетекает из серой в акцентную, фигура меняет цвет на середине (иначе на сером её не видно); фигура стоит центром масс в
  середине кнопки. Для снимков: `PRISM_DEMO_PLAYSTOP=0.5`.
  **VPN "play ⇄ stop"** (neko, 13 Nov): the triangle stretches into a trapezoid and settles as a rounded square, 320 ms; the
  button flows from grey to the accent, the shape switches colour halfway (or it vanishes on the grey); the shape's centre of
  mass sits in the button's middle. For screenshots: `PRISM_DEMO_PLAYSTOP=0.5`.
- **«Питание», редизайн 13.11** (неко: «самый непроработанный… мало действий, и они крупные»): той же ширины, что остальные
  менеджеры (460), на тех же приёмах. Карточка заряда (`kit::hero_with`): слева фигура заряда со своими переходами (печенька-12,
  на зарядке мягкий взрыв, мало — печенька-9 тревожным цветом; крутится) и значок состояния, название — что происходит, подпись —
  сколько осталось, ватты и здоровье, справа крупно проценты; циклы, порог и износ — тихой строкой ниже. Профиль — связанная
  группа M3E (`kit::seg_group`) со значками и короткими названиями (мощность · баланс · экономия); без TLP — те же кнопки,
  неживые: «недоступно · TLP отсутствует · недоступно», и команда установки строкой ниже. Яркость — большой ползунок, как у
  звука. «Гасить экран» и «Блокировать» — строки: надпись слева, маленькая группа справа. «Не гасить» — плавающая кнопка с
  глазом (ПКМ — меню на время). Высота окна по содержимому теперь учитывает место под плавающую кнопку. Прежний вид —
  `rollback/power-2026-11-13/`.
  **"Power", the 13 Nov redesign** (neko: "the least worked-out… few actions, and big ones"): as wide as the other managers
  (460), on the same tricks. The charge card (`kit::hero_with`): the charge shape with its transitions on the left (cookie-12, a
  soft burst while charging, cookie-9 in the alarm colour when low; it turns) with a state icon, the title says what's
  happening, the caption how long is left, the watts and the health, the percent big on the right; cycles, the limit and wear
  on a quiet line below. The profile is an M3E connected group (`kit::seg_group`) with icons and short names (power · balanced ·
  saver); without TLP the same buttons, lifeless ("unavailable · No TLP · unavailable"), with the install command on a line
  below. The brightness is a big slider like the sound's. "Dim the screen" and "Lock" are rows with the label on the left and a
  small group on the right. "Keep awake" is the floating button with an eye (a right click: the timed menu). A content-sized
  window now leaves room for the floating button. The old look is in `rollback/power-2026-11-13/`.
- **Низкий заряд** (неко, 13.11): своя фигура — скруглённый треугольник M3, знак «внимание», тревожным цветом; не крутится.
  Печенька-12 и мягкий взрыв остаются за спокойными состояниями. Карточка при этом — в тонах тревожного цвета палитры (светлая
  плашка, тёмно-красный текст), название — «низкий заряд». Переход «от батареи → низкий заряд» — тот же, что между прочими
  состояниями (фигура стягивается в круг и раскрывается новой, 450 мс), плюс плашка и текст перетекают в тревожные тона, а фигура
  плавно доворачивается до вертикали. Для снимков: `PRISM_DEMO_BADGE=4:0.5` (из «от батареи», середина перехода).
  **Low charge** (neko, 13 Nov): its own shape, the M3 rounded triangle, the "attention" sign, in the alarm colour; it doesn't
  turn. Cookie-12 and the soft burst stay with the calm states. The card then takes the palette's alarm tones (a light plate,
  dark red text) and the title says "low charge". The change "on battery → low charge" is the same as between the other states
  (the shape pulls into a circle and opens as the new one, 450 ms), plus the plate and text flow into the alarm tones and the
  shape turns smoothly upright. For screenshots: `PRISM_DEMO_BADGE=4:0.5` (from "on battery", halfway).

## 16. Борд под язык менеджеров / the board in the managers' language

Неко, 13.11: «привести в порядок борд, чтобы не сильно выделялся». Карточки — залитые тоном, без обводок, как в менеджерах;
вкладки — значок и слово в строку, текущая на акцентной таблетке (полоска-подчёркивание и разделитель убраны); переключатели
в шапке — включено акцентом, выключено серым; цветок «сегодня» в календаре крутится (активный элемент); главная карточка
погоды — как карточка подключения: акцентная плашка, тёмная печенька со значком погоды (крутится), температура крупно.
neko, 13 Nov: "tidy up the board so it doesn't stand out so much". Cards are tone-filled without outlines, like the managers';
tabs are the icon and the word in one line, the current one on an accent pill (the underline and the separator are gone); the
header toggles are the accent when on and grey when off; the calendar's "today" flower turns (an active element); the main
weather card is like a connection card: an accent plate, a dark cookie with the weather icon (turning), the temperature big.

## 17. Окно пароля polkit / the polkit password window

Символы пароля — случайные фигуры M3E, которые через треть секунды сворачиваются в точки (`pwshapes`, как на блокировке и в
Wi-Fi); рамки нет; в шапке крутящаяся акцентная печенька с ключом; ошибка — тоном поля (тёмно-красным) и строкой под ним, а не
обводкой; «отмена» серая, «подтвердить» акцентом, обе по 40. Проверка: `prismshell ipc polkit-test`.
The password's characters are random M3E shapes that fold into dots after a third of a second (`pwshapes`, as on the lock screen
and in Wi-Fi); no outline; a turning accent cookie with a key in the heading; an error tints the field (dark red) with a line under
it instead of an outline; "cancel" grey, "confirm" the accent, both 40 tall. To check: `prismshell ipc polkit-test`.

## 18. Мини-погода / mini weather

По рисунку неко (13.11, «пример, нежели правило»): квадратный виджет `wmini`, фон — таблетка тоном карточки, лежащая по
диагонали снизу-слева вверх-вправо (ширина 0.78 стороны, длина 1.09; заходит под поля, своей карточки у виджета нет); справа
вверху крупно температура акцентом (не шире 0.42 стороны), слева внизу значок погоды акцентом. Переменная облачность — в два
тона: солнце или луна акцентом, облако приглушённым поверх, как на рисунке. Для снимков: `PRISM_DEMO_WEATHER="2,11,1"` (код,
градусы, ночь).
After neko's drawing (13 Nov, "an example rather than a rule"): a square `wmini` widget whose backing is a pill in the card's
tone lying diagonally from the bottom left to the top right (0.78 of the side wide, 1.09 long; it reaches under the padding, the
widget has no card of its own); the temperature big in the accent at the top right (no wider than 0.42 of the side), the weather
icon in the accent at the bottom left. Partly cloudy is two-tone: the sun or the moon in the accent with a muted cloud over it,
as in the drawing. For screenshots: `PRISM_DEMO_WEATHER="2,11,1"` (code, degrees, night).

## 19. Виджет «Приложение» и подписи под значками / the "App" widget and names under icons

Виджет `app` — значок программы в той же фигуре, что в меню приложений, без карточки, как ярлык на телефоне (неко, 13.11:
«значком приложения без подписи»); нажатие запускает. Программа выбирается в настройках виджета: поиск и до шести совпадений
(вид настройки `app`). Подписи под значками — настройка `appLabels` (Оформление → «Подписи под значками», по умолчанию да):
меню приложений, папки и виджеты приложений; без них значок стоит посередине ячейки. Переключаются и кейбиндом «Подписи
приложений» (`prismshell ipc labels`, коротким тостом) — неко повесит его туда же, где был язык интерфейса.
The `app` widget is the program's icon in the same shape as in the app menu, without a card, like a phone shortcut (neko, 13 Nov:
"the app's icon without a name"); a click launches it. The program is picked in the widget's options: a search and up to six
matches (the `app` option kind). Names under icons are the `appLabels` setting (Look → "Names under icons", on by default): the
app menu, folders and app widgets; without them the icon sits in the middle of the cell. They're also switched by the "App names"
keybind (`prismshell ipc labels`, with a short toast); neko will put it where the interface language used to be.

## 20. Фигуры по ролям / shapes by role

Неко, 13.11: «главная проблема системы — часто повторяющиеся фигуры… иначе визуальный язык превратится в токипону на
максималках». Одна фигура — в двух-трёх местах, не больше; у каждой области своё семейство, а какая фигура где — решено в одном
месте, `src/forms.rs` (с тестом, что роли не повторяются): мини-менеджеры — печеньки по ролям (карточка подключения — печенька-7,
строка списка — печенька-9, кнопка ползунка — печенька-6; у «Питания» свои фигуры заряда, у выключателей свои рисунки); борд —
цветы (погода — цветок M3, календарь — «цветок дня»); системные окна — ракушка (пароль polkit); виджеты стола — четырёхсторонние
и таблетки (мини-погода — диагональная таблетка, приложение — подложка «мягкий взрыв», чтобы было видно, что это виджет, а не голый
стол); блокнот — галочки печенька-4 → «солнечно»; настройки — печенька-12 (шестерёнка) у выбранного раздела (§21).
neko, 13 Nov: "the system's main problem is shapes repeating too often… or the visual language turns into Toki Pona on steroids".
One shape in two or three places, no more; each area has its own family, and which shape goes where is decided in one place,
`src/forms.rs` (with a test that roles don't repeat): mini-managers are cookies by role (the connection card a 7-cookie, a list
row a 9-cookie, a slider button a 6-cookie; "Power" has its own charge shapes, the toggles their own pictures); the board is
flowers (the weather an M3 flower, the calendar the "day flower"); system windows the clamshell (the polkit password); desktop
widgets are four-sided shapes and pills (mini weather a diagonal pill, an app a soft-burst backing so it reads as a widget rather
than the bare desktop); the notepad's checkboxes 4-cookie → "sunny"; the settings a 12-cookie (a gear) on the chosen section (§21).

## 21. Настройки: фигуры, переключатели, ползунки / the settings: shapes, switches, sliders

Неко, 13.11: «использовать фигуры M3, слайдеры там, где их не хватает, а также вместо обычных переключателей примерно такие»
(рисунок: тёмная дорожка-таблетка, выключен — приглушённая печенька-4 слева, включён — светлая «солнечно» справа).
- (Позже, §22: в настройках его сменила печенька-4, встающая на угол; печенька → «солнечно» осталась круглой семье.)
- Переключатель-фигура (`parts::shape_switch`, им же `parts::switch` и маленький `kit::mini_switch` в шапках уведомлений и
  быстрых настроек): ручка катится (поворот на 90°) и перетекает печенька-4 → круг → «солнечно» — та же пара, что у галочек
  блокнота, «отмечено» везде выглядит одинаково. Дорожка подкрашивается акцентом. Выключатели не крутятся. `PRISM_DEMO_SWITCH=k`
  замораживает ход для снимков.
- Переключатели в настройках — 0.78 от 52×32 (неко: «слишком большие»).
- Ползунки (`parts::value_slider`, по второму рисунку неко): где шагов больше восьми (непрозрачность, частицы, волна, скорости,
  яркость), вместо «− число +» — ползунок Material 3 Expressive: заливка акцентом, тонкая ручка-черта с зазорами, остаток дорожки тёмным оттенком акцента; значение всегда слева внутри заливки, цветом
  дорожки, а заливка не бывает уже подписи (на нуле — таблетка ровно под «0%»). Значение снапится к шагу, а настройка пишется,
  только когда правда сменилась. Колесо ползунок не ловит — страница прокручивается. Где важна точность — размытие, скругления,
  размер курсора, высота панели, пороги заряда, секунды, минуты, число страниц — остаётся «−/+» (`Rows::count`, `Rows::exact`).
- Выпадающий список — одна фигура: закрыт — тёмная таблетка со стрелкой вниз; открыт — она светлеет, скругляется меньше и пружиной
  вырастает вниз в плитку со списком (выбранный — акцентная таблетка), стрелка вверх; строка растёт вместе с ней, название — к верху.
- Значок выбранного раздела стоит на печеньке-12 (похожа на шестерёнку) цвета текста акцента и крутится, как всё активное
  (`parts::nav_shaped`, роль `SettingsNav`). Меню приложений и музыка — без фигуры, чтобы не повторяться.
neko, 13 Nov: "use M3 shapes, sliders where they're lacking, and switches like these instead of the usual ones" (the drawing: a
dark pill track; off, a muted 4-cookie on the left; on, a light "sunny" on the right).
- The shape switch (`parts::shape_switch`, behind `parts::switch` and the small `kit::mini_switch` in the notifications' and quick
  settings' headers): the knob rolls (a 90° turn) and flows 4-cookie → circle → "sunny", the same pair as the notepad's
  checkboxes, so "checked" looks the same everywhere. The track takes an accent tint. Toggles don't spin. `PRISM_DEMO_SWITCH=k`
  freezes the progress for screenshots.
- The settings switches are 0.78 of 52×32 (neko: "too big").
- Sliders (`parts::value_slider`, after neko's second drawing): where there are more than eight steps (opacity, particles, the
  wave, speeds, brightness) "− number +" gives way to a Material 3 Expressive slider: an accent fill, a thin handle line with gaps, the rest of the track in a dark shade of the accent; the value always
  sits on the left inside the fill in the track's colour, and the fill is never narrower than its caption (at zero a pill just
  fits "0%"). The value snaps to the step and the setting is written only when it really changed. The slider doesn't take the
  wheel: the page scrolls. Where precision matters (blur, roundings, cursor size, bar height, battery thresholds, seconds,
  minutes, the page count) "−/+" stays (`Rows::count`, `Rows::exact`).
- A dropdown is one shape: closed, a dark pill with a down chevron; open, it lightens, rounds less and springs down into a tile
  with the list (the chosen one an accent pill), the chevron up; the row grows with it and the name moves to the top.
- The chosen section's icon sits on a 12-cookie (it looks like a gear) in the accent's ink and spins like everything active
  (`parts::nav_shaped`, role `SettingsNav`). The app menu and music go without a shape so it doesn't repeat.
- Скругления у всех новых элементов (переключатель, ползунок, список) — общие: с «Равным скруглением» (по умолчанию включено)
  они берут радиус окон, и при маленьком радиусе всё становится «квадратным» семейством, без него — таблетки. Углы у ручки ползунка
  и пункты списка — `parts::joint`, не больше общего радиуса.
- The rounding of all the new controls (switch, slider, dropdown) is shared: with "equal rounding" (on by default) they take the
  windows' radius, so a small radius turns everything into the "square" family; without it, pills. The corners at the slider's
  handle and the list items use `parts::joint`, never more than the shared radius.

## 22. Две семьи: круглая и «квадратная» / two families: round and "square"

Неко, 13.11: «мне нравится, когда система использует один язык, но в разных его проявлениях. мини-менеджеры, меню и борд
относятся к одной семье, а настройки и полноценные менеджеры — к другой… при этом читаемость никуда не девается».
- Круглая семья — мини-менеджеры, меню приложений, борд, стол: таблетки и общее (равное) скругление окон, переключатель
  печенька-4 → «солнечно» (`parts::shape_switch`, `kit::mini_switch`).
- «Квадратная» семья — настройки и полноценные менеджеры (музыка и окна Wi-Fi, Bluetooth, звука, уведомлений, питания, VPN): своё скругление `parts::family_radius` (10 px на масштабе
  1, чуть больше, чем было в песочнице), независимо от «Равного скругления». Вид окна ставит его `amane::set_radius_family`
  (патч Аманэ 42), и все скругления этого окна, таблетки тоже, берут его. Переключатель — `parts::family_switch` (рисунок неко):
  на дорожке-прямоугольнике печенька-4 лепестками по углам; включили — едет вправо, поворачивается на 45° и встаёт на угол
  четырёхконечной звездой, светлея акцентом. Общие части мини-менеджеров в полноценном окне сами переходят на диалект семьи:
  «собственные» скругления (`parts::own`: таблетки, FAB, сегменты) ужимаются до её радиуса, переключатели строк
  (`kit::family_aware_switch`) берут её переключатель.
neko, 13 Nov: "I like it when the system speaks one language in different dialects. the mini-managers, the menu and the board are
one family, the settings and the full managers another… and readability doesn't suffer".
- The round family (mini-managers, the app menu, the board, the desktop): pills and the windows' shared (equal) rounding, the
  4-cookie → "sunny" switch (`parts::shape_switch`, `kit::mini_switch`).
- The "square" family (the settings and the full managers: music and the Wi-Fi, Bluetooth, sound, notifications, power and VPN
  windows): its own rounding `parts::family_radius` (10 px at
  scale 1, a bit more than the sandbox had), regardless of "equal rounding". The window's view sets it with
  `amane::set_radius_family` (Amane patch 42) and every rounding in that window, pills included, takes it. The switch is
  `parts::family_switch` (neko's drawing): a 4-cookie with its lobes to the corners on a rectangular track; switched on, it
  rides right, turns by 45° and stands on its corner as a four-pointed star, lighting up in the accent. The mini-managers'
  shared parts switch to the family's dialect by themselves inside a full window: "own" roundings (`parts::own`: pills, the FAB,
  segments) shrink to its radius, and row switches (`kit::family_aware_switch`) take its switch.

## 23. Полноценный менеджер VPN / the full VPN manager

Неко, 13.11: «полноценные менеджеры по сути своей — просто вытянутые мини-менеджеры с доп функциями. это не должно так быть.
интерфейс мини-менеджеров сделан под простоту и удобство быстрых действий, а полноценные менеджеры должны быть функционалом
с красивым видом… для впн — ближе к NekoBox». Мини-менеджер остаётся телефонным (`vpnui.rs`), окно — своё (`vpnwin.rs`), устроено
как настройки: слева разделы (Серверы, Подключение, Маршруты, DNS, Тонкая настройка, Журнал), справа страница, внизу — строка
состояния (что происходит, сервер, режим, порт, скорость, задержка) с кнопкой «пуск/стоп».
- «Серверы» — вкладки групп (что не влезло — «ещё N»; ПКМ по вкладке — её действия), таблица открытой группы (тип, имя, адрес,
  задержка, трафик; узкая прячет адрес и трафик), справа — карточка сервера: сведения (тип, адрес, транспорт, шифрование,
  задержка, трафик, группа) и действия (подключиться/отключить, переименовать, удалить, задержка, в цепочку). Щелчок по строке —
  в карточку, ПКМ — меню сервера; в узком окне карточки нет и щелчок сразу выбирает сервер.
- Подключение, Маршруты, DNS и Тонкая настройка — те же строки, что в Настройках → VPN (`settings::vpn_page`), одно место правды.
- Журнал — последние 300 строк ядра, ошибки красным, «копировать» — весь.
- Карточка сервера — справа на всех вкладках (неко: «так хотя бы места свободного будет поменьше, да и красивее»), текст в ней
  крупный: имя 24, сведения 14.5/15, кнопки 14.
neko, 13 Nov: "the full managers are basically stretched mini-managers with extra functions. that shouldn't be. the mini-managers'
interface is built for simplicity and quick actions, while the full managers must be functionality with a beautiful look… for
the VPN, closer to NekoBox". The mini-manager stays phone-like (`vpnui.rs`); the window is its own (`vpnwin.rs`), built like the
settings: sections on the left (Servers, Connection, Routes, DNS, Fine-tuning, Log), the page on the right, a status bar at the
bottom (what's happening, the server, the mode, the port, the speed, the latency) with the play/stop button.
- "Servers": group tabs ("N more" for what doesn't fit; right-click a tab for its actions), the open group's table (type, name,
  address, latency, traffic; a narrow one hides the address and traffic), and the server's card on the right: facts (type,
  address, transport, encryption, latency, traffic, group) and actions (connect/disconnect, rename, delete, latency, into a
  chain). A click on a row shows it in the card, a right-click opens the server's menu; a narrow window has no card and a click
  picks the server right away.
- Connection, Routes, DNS and Fine-tuning are the same rows as Settings → VPN (`settings::vpn_page`): one source of truth.
- Log: the core's last 300 lines, errors in red, "copy" takes it all.
- The server's card sits on the right on every tab (neko: "at least there'll be less empty room, and it's prettier"), with big
  text: the name at 24, the facts at 14.5/15, the buttons at 14.

## 24. Окна сети и Bluetooth / the network and Bluetooth windows

По образцу KDE (неко: «за пример разноса функционала я бы взял аналог на кде»), `devwin.rs`. Слева в своей зоне — список:
у сети провод, сохранённые, рядом и «новая сеть»; у Bluetooth мои устройства, найденные рядом и «найти устройства». Подключённое —
значком на крутящейся печеньке, выбранное — акцентом. Справа — страница выбранного: огромное имя, справа от него главное действие
акцентом (подключиться/отключиться, сопрячь) и «забыть»; ниже — вкладки строк настроек (`settings::Rows`, теперь общие для
окон). Сеть: Общее (автоподключение, первой, лимитная), Wi-Fi (точка доступа, адаптер, случайный MAC; у несохранённой — пароль),
Защита (тип, пароль и QR, новый пароль), IPv4 (автоматически/вручную, адрес, шлюз, DNS, что сейчас), IPv6 (авто/выключен).
Bluetooth: доверять, заблокировать, своё имя (Alias по D-Bus), сведения. Внизу — строка состояния и главный переключатель
(Wi-Fi или Bluetooth) переключателем «квадратной» семьи. Сведения — строкой «название … значение», а не подписью под названием.
After KDE (neko: "I'd take the KDE counterpart as the example of how to lay out the functionality"), `devwin.rs`. The list sits
on the left in its own zone: the network has wired, saved, nearby and "new network"; Bluetooth has my devices, found nearby and
"find devices". The connected one has its icon on a spinning cookie, the chosen one is in the accent. On the right, the chosen
one's page: the huge name, the main action in the accent to its right (connect/disconnect, pair) and "forget"; below, tabs of
settings rows (`settings::Rows`, now shared by the windows). Network: General (autoconnect, first, metered), Wi-Fi (the access
point, the adapter, random MAC; an unsaved one gets a password), Security (type, password and QR, a new password), IPv4
(automatic/manual, address, gateway, DNS, what's now), IPv6 (auto/off). Bluetooth: trust, block, own name (Alias over D-Bus),
facts. At the bottom, a status bar and the main switch (Wi-Fi or Bluetooth) as the "square" family's switch. Facts read as one
"name … value" row rather than a caption under the name.

## 25. «Музыка → Звук» и эквалайзер / "Music → Sound" and the equaliser

Неко, 13.11: «там просто куча пустого пространства, а по факту можно добавить разные настройки звука и возможностей
PulseAudio/PipeWire»; затем: «ощущается, как будто не был предусмотрен вид в полноэкранном окне… очередь справа, посередине
кассета и интерфейс, слева — вкладки» (по образцу Amberol). Большое окно (от 900 px) — три колонки: разделы, посередине носитель,
название, перемотка, кнопки и под ними полоса «Звук» (`musicfx::strip`: формат потока, громкость, «куда играет» меню, EQ вкл/выкл,
таймер сна по кругу; ПКМ по EQ — страница «Звук», ПКМ по таймеру — выключить), вся группа по центру по высоте; справа — очередь
целиком с остатком времени. Плеер в середине всегда столбиком (`FORCE_TALL`). Полная страница «Звук» (`musicfx::page`, общие
строки настроек). Данные — `audiofx.rs`: MPD спрашиваем по его протоколу напрямую (формат и ReplayGain
mpc не отдаёт), таймер сна — пауза по времени или одноразовый `single` у MPD, баланс — каналами через pactl и хранится в
настройках (`sound::set_sink_volume` его учитывает, так ползунки громкости его не сбрасывают). Плавный переход из настроек теперь
доходит до MPD сразу (`mpd::on_setting`), а не после перезапуска.
Полосы эквалайзера — по неко: тонкая вертикальная линия, черта нуля посередине и точка-ручка (акцентом, когда включён).
Эквалайзер (`eq.rs`) — без EasyEffects: свой экземпляр PipeWire с filter-chain (полка 31 Гц, восемь пиков, полка 16 кГц, ±12 дБ),
виртуальный выход становится основным и играет в настоящее устройство; полосы — `pw-cli set-param … Props` на лету (не вышло —
перезапуск с новыми усилениями), пресеты: ровно, бас, голос, высокие, ярко, мягко. Выход эквалайзера в списках устройств не
виден — вместо него показано, куда он играет, а смена устройства переносит эквалайзер. Тот же блок полос — виджет стола.
neko, 13 Nov: "there's just a heap of empty space, and in fact you can add various sound settings and PulseAudio/PipeWire
features". On a wide window the "Sound" card sits to the right of the player (`musicfx::card`): the stream format, where it
plays, the volume, the balance, loudness levelling, a sleep timer, the equaliser as mini bands, and "all about sound" → the new
"Sound" page (`musicfx::page`, the shared settings rows). The data is `audiofx.rs`: MPD is asked over its protocol directly (mpc
gives neither the format nor ReplayGain), the sleep timer is a timed pause or MPD's one-shot `single`, the balance goes per
channel via pactl and is kept in the settings (`sound::set_sink_volume` honours it, so volume sliders don't reset it). The
crossfade from the settings now reaches MPD at once (`mpd::on_setting`), not after a restart.
The equaliser's bands follow neko: a thin vertical line, the zero tick in the middle and a dot handle (in the accent when on).
The equaliser (`eq.rs`) needs no EasyEffects: our own PipeWire instance with filter-chain (a 31 Hz shelf, eight peaks, a 16 kHz
shelf, ±12 dB); its virtual output becomes the default and plays into the real device; the bands move live via `pw-cli
set-param … Props` (if that fails, a restart with the new gains); presets: flat, bass, vocal, treble, bright, soft. The
equaliser's output doesn't show in device lists: what it plays into is shown instead, and changing the device moves the
equaliser. The same bands block is the desktop widget.

## 26. Середина плеера: текст трека и индикатор загрузки / the player's middle: lyrics and the loading indicator

Неко, 13.11: «полоса звука выглядит так, будто это основная функция (приложения с названием МУЗЫКА)… можно добавить снизу текст
трека». Середина теперь: носитель, название, толстая перемотка (30 px волной, подписи 12.5), кнопки; под ними тихая полоса из
трёх таблеток — громкость, эквалайзер, таймер сна — и формат потока мелко. Таблетка не открывает меню, а разворачивается в
панель поверх текста (рисунок неко): сверху та же подпись приглушённо (щелчок — свернуть), ниже — ползунок громкости и устройства
плитками (выбранное светлое и крупнее: имя сверху слева, громкость снизу справа), вкл/выкл и пресеты эквалайзера, варианты
таймера; панель растёт пружиной из таблетки, скругление уменьшается, появляется тень; всё, что ниже, — текст трека (`lyrics.rs`). Текст ищется сам при смене трека:
свой кэш → .lrc рядом с треком → теги файла (ffprobe) → LRCLIB (точно по исполнителю, названию, альбому и длине → поиск без
разницы регистра → без текста в скобках и хвоста «- Remastered» → общий поиск). Genius и Musixmatch без своих ключей API честно
не достать (у Genius текста в API нет, у Musixmatch бесплатно 30 %) — их нет. Синхронный текст подсвечивает текущую строку
(крупнее, жирнее), прокрутка плавно догоняет её на трети высоты, щелчок по строке — перемотка; несинхронный — просто столбиком.
Пока ищется — индикатор загрузки M3E (`loading.rs`): фигуры как в androidx (мягкий взрыв, печенька-9, пятиугольник, таблетка,
«солнечно», печенька-4, круг), каждая перетекает в следующую через круг и всё время поворачивается; вариант на круглой подложке.
neko, 13 Nov: "the sound strip looks like it's the main function (of an app called MUSIC)… you could add the track's lyrics at
the bottom". The middle is now: the carrier, the title, a thick seek bar (a 30 px wave, 12.5 captions), the buttons; under them a
quiet strip of three pills (the volume, the equaliser, the sleep timer) and the stream format small. A pill doesn't open a menu
but unfolds into a panel over the lyrics (neko's drawing): the same caption dimmed on top (a click folds it), below it the volume
slider and the devices as tiles (the chosen one light and bigger: the name at the top left, the volume at the bottom right), the
equaliser's on/off and presets, the timer's options; the panel springs out of the pill, its rounding shrinks and a shadow
appears; everything below is the lyrics (`lyrics.rs`). They
are looked up on a track change: our cache → an .lrc next to the track → the file's tags (ffprobe) → LRCLIB (exact by artist,
title, album and length → a search ignoring case → without the text in brackets and a "- Remastered" tail → a general search).
Genius and Musixmatch can't honestly be had without your own API keys (Genius's API has no lyrics, Musixmatch's free tier gives
30 %), so they're absent. Synced lyrics light up the current line (bigger, bolder), the scroll smoothly catches it at a third of
the height, a click on a line seeks; unsynced ones are just a column. While looking, the M3E loading indicator (`loading.rs`):
androidx's shapes (soft burst, 9-cookie, pentagon, pill, sunny, 4-cookie, circle), each morphing into the next through a circle
and turning all the time; a variant on a round plate.

## 27. Отзывчивость и размер / feel and size

- **Отзывчивые кнопки** (Аманэ 45): любой прямоугольник с нажатием и курсором-рукой подрастает под указателем на ~3 px и
  приседает от нажатия на ~6 px — в пикселях, не в процентах, поэтому маленькая кнопка заметно, большая карточка едва.
  Область нажатия не меняется. Своё scale/поворот — не трогаем. Настройка «Отзывчивые кнопки», при «Меньше движения» — нет.
- **Размер интерфейса** (`uiScale`, 75–160 %): окно строится в логическом размере и рисуется увеличенным (`ui::zoomed`) —
  текст и значки рисуются в новом размере, не растягиваются. Мини-менеджеры ещё и вслед за панелью: 60 px — как есть
  (`popupFollowBar`).
- **Выпадающий список** растёт из поля: поле и название стоят там же, где у закрытого, строка растёт вниз.
- **Уведомления**: «не беспокоить» — плавающая кнопка, как главные выключатели других менеджеров; заглушённые приложения —
  одной свёрнутой строкой «заглушены · N», раскрыл — по строке с «разрешить».

- **Responsive buttons** (Amane 45): any rectangle with a click and a hand cursor grows ~3 px under the pointer and squats ~6 px
  when pressed, in pixels rather than percent, so a small button shows it and a big card barely. The hit area stays. Own scale or
  turn is left alone. The "Responsive buttons" setting; off with "Less motion".
- **Interface size** (`uiScale`, 75–160 %): a window is laid out at a logical size and drawn enlarged (`ui::zoomed`); text and
  icons are drawn at the new size, not stretched. Mini-managers also follow the bar: 60 px is as is (`popupFollowBar`).
- **A dropdown** grows out of its field: the field and the name stay where they were when closed, the row grows down.
- **Notifications**: "do not disturb" is the floating button, like the other managers' main switches; muted apps are one folded
  "muted · N" row, unfold it for rows with "allow".

## 28. Быстрые настройки и блокировка / quick settings and the lock

- **Быстрые настройки** — по фото неко (KDE): заголовок и три кнопки; ползунки M3E (заливка со значком, тонкая ручка с
  зазорами, дорожка с точкой-концом); у громкости справа — кнопка вывода. Плитки по смыслу: крупные (Wi-Fi, Bluetooth) —
  светлые при включении, круг переключает; круглые без подписей по четыре; средние тёмные (питание, VPN, звук); внизу —
  скриншот, запись, микрофон, буфер.
- **Блокировка**: верный пароль — группа растворяется и чуть уменьшается, размытие уходит, под ним — снимок стола, и только
  потом композитор снимает блокировку (Аманэ 46, 520 мс). Сон: волна гасит экран, блокировка встаёт за чёрным и проявляется
  при пробуждении — одна анимация, а не три.
- **Масштаб** окон — от высоты экрана: окно в четверть и в половину показывает текст и кнопки одного размера; размер окна
  решает только раскладку.

- **Quick settings** after neko's photo (KDE): a heading and three buttons; M3E sliders (the fill with an icon, a thin handle with
  gaps, the track with an end dot); the volume has the output button on its right. Tiles by meaning: big (Wi-Fi, Bluetooth),
  light when on, the circle toggles; round ones without captions, four to a row; medium dark ones (power, VPN, sound); at the
  bottom a screenshot, a recording, the mic, the clipboard.
- **The lock**: a good password dissolves and slightly shrinks the group, the blur goes, the desktop snapshot is under it, and
  only then the compositor lifts the lock (Amane 46, 520 ms). Sleep: the wave darkens the screen, the lock goes up behind the
  black and rises on waking: one animation, not three.
- **The scale** of windows comes from the screen height: a quarter and a half window show text and buttons at one size; the
  window's size only decides the layout.

## 29. Выход из блокировки, 3D-фигура, kitty / leaving the lock, the 3D shape, kitty

- **Выход из блокировки**: снимок стола делается до блокировки, в сеансе; на самой блокировке ничего не снимается.
  Верный пароль: группа растворяется (260 мс), поверх стола встаёт окно prismshell-unlock с тем же размытым снимком; когда
  оно нарисовано на всех мониторах, блокировка снимается под ним, и накладка тает (560 мс) в живой стол. Не нарисовалась
  за 450 мс — блокировка снимается всё равно.
- **3D-фигура** (виджет «model»): каркас, дальние рёбра тише и тоньше ближних; рука крутит, бросок гаснет к своей скорости
  за ~0.6 с; в правке стола фигуру таскает редактор.
- **kitty**: `~/.config/kitty/prismshell.conf` из палитры: фон — рамка, курсор и выделение — акцент, ANSI — свои оттенки,
  подтянутые к акценту на 12 % (в монохроме — спокойнее); в kitty.conf — одна строка include в конце, один раз.

- **Leaving the lock**: the desktop snapshot is taken before the lock, in the session; nothing is captured on the lock itself. A
  good password: the group dissolves (260 ms), a prismshell-unlock window with the same blurred snapshot goes over the desktop; once
  it's drawn on every monitor the lock is lifted under it and the cover melts (560 ms) into the live desktop. Not drawn within
  450 ms: the lock is lifted anyway.
- **The 3D shape** (the "model" widget): a wireframe, far edges quieter and thinner than near ones; the hand turns it, a fling
  eases into its own speed in ~0.6 s; while editing the desktop the editor moves it.
- **kitty**: `~/.config/kitty/prismshell.conf` from the palette: the background is the frame, the cursor and selection the accent,
  ANSI its own shades pulled 12 % toward the accent (calmer in mono); one include line at the end of kitty.conf, once.

## 30. Блокировка из обоев и цветные модели / the lock from the wallpaper and colour models

- **Блокировка**: снимков стола больше нет — фон из размытых обоев (выключатель «Обои фоном» — чёрный). Окна шелл запоминает
  по месту и рисует плашками цвета поверхности со скруглением окон: при блокировке они сжимаются в скруглённые точки (320 мс),
  при выходе — группа растворяется (260 мс), размытие уходит (с 200 мс, 400 мс), окна вырастают из точек (с 520 мс, 420 мс),
  и накладка с тем же кадром тает над живым столом (300 мс).
- **Цветные модели** (model3d_load.rs): свой разбор .obj/.mtl, .gltf/.glb (узлы, матрицы, COLOR_0, baseColorFactor, PNG-
  текстура по середине треугольника) и .bbmodel (кубы с поворотами элементов и групп, сетки; текстура — по текселям,
  прозрачные клеточки пропускаются). Модель — в единичный шар; рисуется многоугольниками от дальних к ближним, свет сверху
  слева спереди, не больше 24 000 многоугольников.

- **The lock**: no more desktop snapshots, the background is the blurred wallpaper ("Wallpaper as the background" off gives
  black). The shell remembers where the windows were and draws them as surface-coloured plates with the windows' rounding: on
  locking they shrink into rounded dots (320 ms); on leaving the group dissolves (260 ms), the blur goes (from 200 ms, 400 ms), the
  windows grow out of dots (from 520 ms, 420 ms), and a cover with the same frame melts over the live desktop (300 ms).
- **Colour models** (model3d_load.rs): our own reading of .obj/.mtl, .gltf/.glb (nodes, matrices, COLOR_0, baseColorFactor, a PNG
  texture sampled at the middle of each triangle) and .bbmodel (cubes with element and group rotations, meshes; the texture texel
  by texel, transparent cells skipped). The model goes into the unit sphere; drawn as polygons far to near, the light from the top
  left front, at most 24,000 polygons.

## 31. Светлая тема и поиск по настройкам / the light theme and settings search

- **Светлая тема** (`themeMode: light`, «Вид → Тема»): палитра пересчитывается по ролям — рамка светло-серая (0.90), плашки
  белые, наведённая плашка темнее, акцент и второй акцент темнее (0.30–0.48), текст почти чёрный. Тона, заданные в коде
  абсолютной светлотой (`tone_of`), зеркалятся (l → 1 − l) — шелл переворачивается одним местом. kitty — тоже.
- **Поиск по настройкам**: каждое слово запроса — подстрокой, началом слова, с опечатками (1–2) или через синоним
  («громкость» → звук, «тёмная тема» → цвета, «гасить» → простой…).
- Поля ввода в настройках и VPN растут с текстом; на главной борда — переключатель VPN рядом с Wi-Fi и Bluetooth.

- **The light theme** (`themeMode: light`, "Look → Theme"): the palette is recomputed by role: the frame light grey (0.90), plates
  white, a hovered plate darker, the accent and second accent darker (0.30–0.48), text near black. Tones given in code by absolute
  lightness (`tone_of`) are mirrored (l → 1 − l), so the shell flips in one place. kitty too.
- **Settings search**: each query word as a substring, a word start, with typos (1–2) or through a synonym ("volume" → sound,
  "dark theme" → colours, "screen off" → idle…).
- Text fields in the settings and VPN grow with their text; the dashboard home has a VPN toggle next to Wi-Fi and Bluetooth.

## 32. Широкий экран, подписки, сеанс, гифки / ultrawide, subscriptions, the session, GIFs

- **Широкий экран** (`wideMode`: сам при шире 2:1, всегда, никогда; `wideBarWidth` — % экрана, не уже 1100 px): панель —
  отросток по центру, скруглённый сверху, с вогнутыми ушами; рамка идёт до низа тонкой полоской; окошки панели не выходят
  за отросток; меню приложений растёт из его левого края, со скруглением с обеих сторон.
- **Подписки** (окно VPN → «Подписки», Настройки → VPN): ссылка, User-Agent, заголовки (через «;»), обновлять вручную /
  раз в 6 ч / 12 ч / сутки.
- **Сеанс** (session.rs): выход, перезагрузка и выключение из меню питания запоминают открытые программы (по одной на ярлык,
  с её страницей); после входа они запускаются и тихо разъезжаются по своим страницам. Файл одноразовый.
- **Гифки** (gifanim.rs): свой разбор GIF; кадры — PNG в кэше, смена по времени через сервис GifTick (изменение только при
  смене кадра). Значок меню и виджет «картинка»; обои — пока постер (полноэкранные кадры слишком тяжелы для памяти).

- **Ultrawide** (`wideMode`: auto past 2:1, always, never; `wideBarWidth`, % of the screen, no narrower than 1100 px): the bar is
  an outgrowth in the middle, rounded on top with concave ears; the frame runs to the bottom as a thin strip; bar popups stay
  within the outgrowth; the app menu grows from its left end, rounded on both sides.
- **Subscriptions** (the VPN window → "Subscriptions", Settings → VPN): the link, User-Agent, headers (separated by ";"), update
  manually / every 6 h / 12 h / daily.
- **The session** (session.rs): logging out, rebooting and powering off from the power menu remember the open programs (one per
  launcher, with its page); after login they launch and quietly move to their pages. The file is one-shot.
- **GIFs** (gifanim.rs): our own GIF reading; frames as PNGs in the cache, switched by time through the GifTick service (a change
  only when a frame switches). The menu icon and the "image" widget; wallpapers keep a poster for now (full-screen frames are too
  heavy for memory).

## 33. Редактор скриншотов / the screenshot editor

- Открывается кнопкой «Править» в уведомлении о снимке, сразу после снимка (настройка «Скриншот — сразу в редактор») или
  `prismshell ipc shot edit <файл>`; окно prismshell-shot плавает (правило mango, 70 % экрана).
- Слева — панель: инструменты сеткой по два (карандаш, стрелка, рамка, текст, пиксели, размытие, обрезка, наклейка), семь
  цветов (первый — акцент палитры) и толщина — вертикальным ползунком-клином по рисунку неко (широкий круглый верх, книзу в
  точку, заливка растёт снизу). Справа сверху — отменить / вернуть, «копировать», «сохранить». Клавиши: Ctrl+S, Ctrl+C,
  Ctrl+Z, Ctrl+Shift+Z / Ctrl+Y, Esc; Delete — убрать выбранную наклейку.
- Свой цвет: восьмой кружок — радужный (понятно без слов); щелчок — окошко по центру: круг оттенков (по кругу оттенок, от
  центра насыщенность), полоса яркости, пипетка (окошко прячется, щелчок по снимку берёт цвет пикселя), справа снизу
  «сохранить» — кружок обводится выбранным цветом, им и рисуешь. Акцент палитры — со значком палитры внутри: в монохроме он
  почти белый и путался с белым. Сохранённый цвет помнится между запусками (настройка shotCustomColor): тогда у кружка
  тонкое кольцо этого цвета, одиночный щелчок сразу берёт его, двойной (< 380 мс) открывает круг; не сохранён — щелчок
  открывает круг. / The saved colour persists (shotCustomColor): a thin ring in it, a single click picks it, a double click
  opens the wheel; nothing saved: a click opens the wheel.
- Наклейки: картинка (PNG, JPEG, SVG — Аманэ 48) поверх снимка; тащить — двигать, уголок — тянуть с сохранением пропорций,
  колёсико — больше / меньше. При сохранении ложатся под рисунки.
- Пиксели и размытие применяются к самой картинке в фоне — превью честное; рисунки поверх. Обрезка одна, новая заменяет старую.
- Сохранение: пиксельные правки → рисунки как SVG (подписи — контурами шрифта шелла, Аманэ 47) через resvg, наложение →
  обрезка → PNG поверх файла снимка; «копировать» — ещё и в буфер.

- Opens from the "Edit" button in the shot notification, right after a shot (the "Screenshot straight into the editor"
  setting) or `prismshell ipc shot edit <file>`; the prismshell-shot window floats (a mango rule, 70 % of the screen).
- On the left, a panel: tools in a grid of two (pen, arrow, box, text, pixelate, blur, crop, sticker), seven colours (the first
  is the palette's accent) and the thickness as a vertical wedge slider after neko's drawing (a wide round top narrowing to a
  point, the fill growing from below). Top right: undo / redo, "copy", "save". Keys: Ctrl+S, Ctrl+C, Ctrl+Z, Ctrl+Shift+Z / Ctrl+Y,
  Esc; Delete removes the selected sticker.
- A custom colour: the eighth circle is a rainbow (clear without words); a click opens a popup in the middle: a hue wheel (the hue
  around, saturation from the centre), a brightness bar, an eyedropper (the popup hides, a click on the shot takes the pixel's
  colour), "save" at the bottom right: the circle gets ringed in the chosen colour and you draw with it. The palette's accent has
  a palette icon inside: in mono it's nearly white and got mixed up with white.
- Stickers: a picture (PNG, JPEG, SVG: Amane 48) over the shot; drag to move, the corner to resize keeping proportions, the wheel
  for bigger / smaller. On saving they go under the drawings.
- Pixelate and blur are applied to the picture itself in the background, so the preview is honest; drawings go on top. One
  crop; a new one replaces the old.
- Saving: pixel edits → drawings as SVG (captions as the shell font's outlines, Amane 47) via resvg, laid over → the crop → a PNG
  over the shot file; "copy" also puts it on the clipboard.

- Маркер (неко, 14.11): полупрозрачный (40 %) мазок втрое шире пера, но не уже строки текста; концы прямые, одна линия —
  перехлёсты не темнеют. Кружки с цифрами: щелчок — кружок цвета, цифра чёрная или белая по яркости заливки; номер не
  хранится, а считается по порядку кружков, так что после отмены цифры идут подряд. «Сохранить как…» (кнопка с папкой,
  Ctrl+Shift+S): zenity или kdialog, исходный снимок не трогается, пишется всегда PNG (не .png — расширение допишется).
- The marker: a translucent (40 %) stroke three times the pen, no narrower than a text line, square ends, one path so overlaps
  don't darken. Numbered circles: a click places a filled circle, the digit black or white by the fill's brightness; the number
  is the order among circles, so it stays consecutive after an undo. "Save as…" (the folder button, Ctrl+Shift+S): zenity or
  kdialog, the original shot stays, always PNG.
## 34. Превью окон на панели / window previews on the bar

- Курсор задержался на значке панели задач (450 мс) — из панели вырастает «ящик» той же формы, что у монитора системы, с
  миниатюрами окон программы (до шести). Уже открыт — при переходе на соседний значок переезжает сразу. Курсор ушёл и с
  значка, и с ящика — через 260 мс закрывается; щелчок по значку тоже закрывает.
- Миниатюра: снимок с сохранением пропорций, под ним заголовок (обрезан по ширине, а не по числу букв). Отметки: «свёрнуто»,
  «стр. N» для окна на другой странице. Под курсором — крестик (закрыть), СКМ по миниатюре — тоже закрыть, щелчок — к окну.
  Не запущено (закреплённый значок) — только имя и «не запущено». Снимка нет — значок программы.
- Снимки: grim -T по foreign_toplevel_id из mango (одно окно, даже накрытое; пока ящик открыт — раз в 1,2 с). grim без -T
  или снимок не вышел — grim -g по месту окна: только видимое, не накрытое (полноэкранным или плавающим поверх, > 15 %
  площади) и пока поверх нет меню, борда и самого ящика. Видимые окна снимаются раз в 8 с, чтобы у свёрнутых и ушедших на
  другую страницу был последний снимок. Заблокировано — снимков нет.
- Хранение: XDG_RUNTIME_DIR/prismshell/peek (0700, в памяти), новое имя на каждый снимок (Аманэ помнит картинки по пути);
  закрылось окно — снимок удаляется, при старте папка чистится, выключили настройку — стирается всё.
- Попутно: центр значка для меню по ПКМ на широком экране считался без отступа отростка (ox) — исправлено.

- Rest the cursor on a taskbar icon (450 ms) and a drawer shaped like the system monitor's grows out of the bar with thumbnails
  of the app's windows (up to six); already open, it moves to a neighbouring icon at once; it closes 260 ms after the cursor
  leaves both the icon and the drawer, or on a click on the icon.
- A thumbnail keeps proportions, with the title below cut to width; badges "minimised" and "p. N"; a cross under the cursor
  and a middle click close, a click goes to the window. Not running: just the name. No capture: the app icon.
- Captures: grim -T by mango's foreign_toplevel_id (one window, even covered; every 1.2 s while open), else grim -g by place
  (visible, uncovered, nothing of the shell on top). Visible windows every 8 s so hidden ones keep a last capture. None
  while locked. Stored in XDG_RUNTIME_DIR, deleted with the window, wiped on start and when the setting is off.
- Along the way: the right-click menu's icon centre on an ultrawide screen ignored the outgrowth's offset (ox): fixed.

## 35. Живые обои (видео) / live wallpaper (video)

- Играет mpvpaper (mpv на слое обоев): аппаратное декодирование без копий кадров через процессор. Свой декодер через ffmpeg
  гонял бы каждый кадр через процессор и память — на i3 с 8 ГБ это заметно; mpvpaper — одна зависимость, зато честная.
- По процессу на экран: без звука, по кругу, обрезка краёв (panscan=1.0), hwdec=auto-safe. Управление — сокет mpv в
  XDG_RUNTIME_DIR/prismshell/mpv-<экран>.sock (JSON IPC): пауза и «пошли ли кадры» (playback-time).
- Порядок: плеер запущен → сокет ответил → окно обоев шелла получает новую поверхность (raise) и ложится над плеером, пока
  ещё с постером → кадры пошли → постер и подложка гаснут за 0,7 с. Частицы и виджеты заднего плана остаются над видео.
- Пауза: на блокировке — всегда; дальше по настройке «Пауза живых обоев»: «есть окна» (по умолчанию, как в старом шелле),
  «полный экран», «никогда». На паузе до первого кадра виден постер — это и так почти тот же кадр.
- Постера нет (обои поставили не через шелл) — делается сам (ffmpeg, palette.rs). Нет mpvpaper или он падает три раза подряд
  в первые 20 с — остаётся постер, а в настройках строка «Видео не играет» с причиной. Плеер умирает вместе с шеллом
  (PR_SET_PDEATHSIG), оставшиеся от прошлого запуска гасятся при старте. Выключатель «Живые обои» — неподвижный кадр.

- mpvpaper plays it (mpv on the wallpaper layer): hardware decoding with no frame copies through the CPU; our own ffmpeg
  decoder would push every frame through the CPU and memory, noticeable on an i3 with 8 GB.
- One process per screen: muted, looping, cropped (panscan=1.0), hwdec=auto-safe; driven over mpv's socket (pause, and
  whether frames run via playback-time).
- Order: player started → socket answers → the shell's wallpaper window gets a fresh surface above the player, still with the
  poster → frames run → the poster and base fade out over 0.7 s; particles and background widgets stay above the video.
- Pause: always on the lock screen; otherwise "windows open" (default), "fullscreen" or "never".
- A missing poster is made on its own; no mpvpaper or three quick crashes: the poster stays with a settings line explaining
  why. The player dies with the shell; leftovers are stopped on start. "Live wallpaper" off: a still frame.

- В выборе обоев живые обои движутся (неко): гифка — своими кадрами (gifanim.rs), видео — кадрами-превью: ffmpeg один раз
  раскладывает начало видео (не дольше 5 с, 30 к/с, 320 px, JPEG — не гифка, у той 256 цветов и полосы) в
  ~/.cache/prismshell/wall-previews/<md5 пути и времени файла>/, крутит их та же «тикалка», что гифки (gifanim::sequence).
  320 px — чтобы 150 кадров (~35 МБ) влезали в запас Аманэ для непоказанных картинок (48 МБ), иначе кадры вытеснялись бы и
  декодировались заново каждый круг. Двигается только выбранная плитка; кадр показывается, когда загружен (до того —
  прежний), следующий грузится заранее. Постера нет — делается на лету. Анимированный webp пока стоит постером: ffmpeg его
  анимацию не читает, свой разбор webp — отдельная задача.
- Настройка «Превью живых обоев» (неко: «хочу продвинутый вариант без ограничений»): «лёгкое» (по умолчанию, как выше) или
  «полное» — движутся все плитки на виду, всё видео до минуты, 480 px, качество JPEG выше. Кадры не держатся в памяти:
  показанный освобождается, следующий читается заранее, так что платой идёт процессор (~30 разборов JPEG в секунду на
  плитку), и только пока выбор открыт. Минута — потолок ради диска (~35 МБ кадров на видео). ffmpeg делает превью по одному
  и с nice 10: в полном режиме выбор просит превью сразу у всех видео. Папки превью у режимов разные.
- In the picker, live wallpapers move: a GIF by its own frames, a video by preview frames: ffmpeg once lays out the video's
  beginning (up to 5 s, 30 fps, 320 px, JPEG) into ~/.cache/prismshell/wall-previews/, played by the GIF ticker
  (gifanim::sequence). 320 px so 150 frames (~35 MB) fit Amane's budget for unshown pictures; only the chosen tile moves; a
  frame shows once loaded and the next loads ahead; a missing poster is made on the fly. Animated webp stays a poster for now.
- The "Live wallpaper preview" setting: "light" (the default, as above) or "full": every tile in view moves, the whole video up
  to a minute, 480 px, higher JPEG quality. Frames aren't kept in memory, so the price is the CPU (~30 JPEG decodes a second
  per tile), only while the picker is open. A minute is a ceiling for the disk (~35 MB per video). ffmpeg makes previews one at
  a time at nice 10. The modes keep separate preview folders.

## 36. Стратегии балансировщика / balancer strategies

- В меню балансировщика — «стратегия»: наименьший пинг (как было, urltest в sing-box), наименьшая нагрузка, случайный
  сервер, по кругу. Последние три умеет только Xray (помечены «Xray» в меню).
- Для них балансировщиком работает Xray: локальный socks → balancer над участниками (тег m0, m1…), а sing-box ходит в этот
  socks — тот же путь, что у серверов XHTTP, так что правила, DNS и TUN остаются за sing-box. leastLoad — burstObservatory
  (3 замера, до двух лучших, сервер медленнее 2 с не берётся); random и roundRobin — observatory, чтобы обходить упавшие.
  Как часто мерить — та же настройка «проверять задержку».
- Участники переводятся в формат Xray: готовый выход из JSON-подписки, ссылка vless / trojan (в том числе XHTTP — такие
  серверы теперь тоже годятся в балансировщик) или выход sing-box (vless, vmess, trojan, shadowsocks поверх tcp / ws /
  grpc / http / httpupgrade, TLS или Reality). Hysteria, TUIC, WireGuard Xray не умеет — они в такой балансировщик не
  попадают. Нет Xray или не перевёлся ни один участник — остаётся «наименьший пинг» и об этом говорит тост.
- Проверено тестами: перевод sing-box → Xray → sing-box сохраняет главное, конфиг балансировщика собирается. На настоящем
  Xray не проверено.

- The balancer's menu gets "strategy": least ping (as before, sing-box's urltest), least load, random server, round robin; the
  last three exist only in Xray (marked "Xray").
- For those Xray is the balancer: a local socks → a balancer over the members, and sing-box goes to that socks, the same path
  as XHTTP servers, so rules, DNS and TUN stay with sing-box. leastLoad uses burstObservatory; random and roundRobin use
  observatory to skip dead servers; the check interval is the same setting.
- Members are converted to Xray's format: a ready outbound from a JSON subscription, a vless / trojan link (XHTTP included)
  or the sing-box outbound (vless, vmess, trojan, shadowsocks over tcp / ws / grpc / http / httpupgrade, TLS or Reality).
  What Xray can't do stays out. No Xray or no convertible member: "least ping" stays and a toast says so.
- Covered by tests (a round trip of the conversion, the balancer config); not checked on a real Xray.

## 37. Значки: плоские простые формы / icons: flat simple forms

- Неко выбрал вариант A (заливка) из пробной пачки «заливка / контур». 123 значка нарисованы заново на сетке 24×24 только из
  простых форм: круг, пилюля, скруглённый прямоугольник (радиус 2–3), скруглённый многоугольник и толстая линия (2,2–2,6) с
  круглыми концами. Деталей минимум: «приложения» — три квадрата и круг вместо девяти точек, календарь без сетки дней.
- Просветы (окно поверх окна, облако перед солнцем, перечёркивание «выкл.») — выбивкой: из уже нарисованного вычитается
  деталь, раздутая на 1,3, и деталь кладётся сверху. Это контуры, а не маска: Аманэ при повороте и увеличении (наведение)
  сливает значок в один контур с заливкой nonzero, и маска там пропала бы. Сплошные формы — по часовой, дыры — против.
- Проверка `tools/icons` + сверка: каждый значок рисуется как обычно (resvg) и одним контуром, как при наведении; расхождение
  у всех 0 % (до правки — 26 % у ram и 11 % у start_gear, а круглые линии шли гранями — патч Аманэ 49).
- Генератор — `tools/icons/full.py` (`python3 full.py` пишет все в `final/`); рисунки неко (батарея, термометр, шестерёнки,
  карандаш, маркер, кружок с цифрой) в нём не участвуют.
- Правки неко после первого показа: hdd — с объёмом (верх-трапеция над лицевой стороной); палитра — с выемкой у края;
  наконечники у перемешивания, повтора и стрелок по кругу крупнее, у круговых основание на конце дуги, а кончик на окружности
  (угол по дуге); memory (ЦП) — квадрат с ножками со всех сторон, microchip (UEFI) — вытянутый DIP с ключом-выемкой; лапка —
  подушечка и пальцы-овалы вплотную; key — как прежний (кольцо и бородка снизу), он же в поле пароля; build — молоток с толстым
  бойком; usb — пропорции по рисунку неко (наконечник уже и ниже корпуса, тонкий провод); пипетка — с сужением к кончику;
  sports_esports — ручки-овалы; wrench — трубный ключ (крюк, губка, ручка с отверстием); hand_pointer — клик нашим курсором
  (точная стрелка из cursor.rs, `tools/icons/cursor_arrow.txt`) с лучиками отклика.
- neko's fixes after the first look: hdd with depth; the palette with a notch; bigger arrowheads on shuffle, repeat and the loop
  arrows (the loop ones following the arc); memory (CPU) a square chip, microchip (UEFI) an elongated DIP; the paw a pad with oval
  toes close by; key like the old one (also in the password field); build a hammer with a thick head; usb with neko's
  proportions; the eyedropper narrowing to its tip; oval grips on sports_esports; wrench a pipe wrench; hand_pointer a click with
  our own cursor arrow.
- Вторая правка неко: трубный ключ — по его образцу (ручка с расширением на конце, корпус, нижняя губка, крюк со скруглённой
  спиной, зев между ними, гайка и резьбовой стержень под губкой; скругления у каждого угла свои — `poly` принимает список
  радиусов); лапка — контуром, как на его втором образце: у подушечки и пальцев свои кольца, пальцы расставлены так, что
  кольца сливаются, но не заходят в соседние дыры, а крошечные просветы на стыке трёх колец залиты.
- neko's second round: the pipe wrench after his example (a handle with a flared end, the housing, the lower jaw, a hook with a
  rounded back, the mouth between them, the nut and the threaded rod; each corner its own rounding: `poly` takes a list of
  radii); the paw as an outline like his second example: the pad and toes have their own rings, spaced so the rings merge
  without entering the neighbours' holes, and the tiny gaps where three rings meet are filled.
- Третий круг: лапку и трубный ключ неко нарисовал сам (Grafika) — и вышло лучше, они в наборе как его рисунки. Ключ — его
  файл, только вписан в 24×24 с полями как у остальных и поправлен обход контуров (при наведении крюк дырявился). Лапка
  перенесена без масок (`tools/icons/paw_neko.py`): в его файле стыки колец сделаны масками, а при наведении Аманэ маски не
  видит; формы те же (совпадение 99,3 %), боковые пальцы выровнены симметрично (были сдвинуты на 2,3 единицы).
- Third round: neko drew the paw and the pipe wrench himself, and they came out better; they're in the set as his drawings. The
  wrench is his file, framed into 24×24 and with its winding fixed; the paw is carried over without masks (paw_neko.py), the same
  forms (99.3 % match), the side toes made symmetric.
- Четвёртый круг: неко нашёл свободные ассеты — лапку контуром и два трубных ключа; взят первый ключ (сплошной и плотный, как
  молоток и ключ от замка рядом; второй тоньше, его детали в 18 px сливаются). Рисунки не менялись: вписаны в 24×24 с
  полями как у остальных, маска во весь холст (ничего не вырезала) убрана. Источник — Flaticon, автор Magnific, бесплатно
  с указанием авторства (вписано в CREDITS.md и assets/icons/LICENSE.txt).
- Fourth round: neko found free assets, an outlined paw and two pipe wrenches; the first wrench is used (solid and dense like its
  neighbours; the second is thinner and its details merge at 18 px). The drawings are unchanged, only framed into 24×24; the
  source: Flaticon, by Magnific, free with attribution (recorded in CREDITS.md and assets/icons/LICENSE.txt).

- neko picked variant A (filled) from a trial batch "filled / outlined". 123 icons are redrawn on a 24×24 grid from simple forms
  only: circle, pill, rounded rectangle, rounded polygon and a thick round-capped line; minimal detail.
- Gaps (a window over a window, a cloud before the sun, the "off" slash) are knocked out: the detail, grown by 1.3, is
  subtracted from what's drawn, then the detail goes on top. Outlines, not masks: Amane merges an icon into one nonzero outline
  when turned or scaled (hover), where a mask would vanish. Solids clockwise, holes counter-clockwise.
- Checked: each icon drawn normally and as one outline differs by 0 %; Amane patch 49 removes facets on curved lines.
- The generator is `tools/icons/full.py`; neko's drawings stay outside it.

## 38. «Стопка» / the "stack"

- Вертикальная лента mango (vertical_scroller) с одним отличием, ради которого понадобился патч: своя доля по умолчанию.
  Горизонтальная лента держит scroller_default_proportion (треть ширины), вертикальная — nya_vstack_proportion (половина
  высоты). Окно, которого не трогали, при смене режима получает долю той ленты, в которой оказалось; растянутое руками или
  правилом окна сохраняет размер. Одно окно — на весь экран (scroller_default_proportion_single=1.0 уже в конфиге).
- Патч дописан в общий `patch/nyapatch.diff` (37 строк в parse_config.h, parse_config.c, scroll.c) поверх прежнего, на тот же
  коммит mango 19d2c4a0 — его подхватывает обычное `sh ~/nyash.sh --build`. Собрать здесь нечем (нет wlroots 0.20 и scenefx):
  проверено только, что патч целиком ложится на коммит.
- Шелл: переключатель «Режим «стопка»» в «Окнах» добавляет vertical_scroller в Super+Tab, ставит nya_vstack_proportion=0.5,
  только если в файле mango есть имя этой опции (иначе неизвестная опция сыпала бы ошибки конфига), а без патча показывает
  строку «пересобери mango»; Ctrl+Shift+W/S (focusdir вверх/вниз) дописываются, если эти клавиши свободны. На панели — «стопка»
  со значком из трёх полос.

- mango's vertical strip with one difference that needed a patch: its own default proportion (nya_vstack_proportion, half the
  height) instead of the horizontal one (a third); untouched windows take the default of the strip they're in, resized ones
  keep their size. The patch is appended to patch/nyapatch.diff on the same mango commit; not built here (no wlroots 0.20 or
  scenefx), only checked to apply. The shell sets the option only when the mango binary knows it, otherwise shows a "rebuild
  mango" line; Ctrl+Shift+W/S are added if free.


## 39. Без старого шелла / without the old shell

- Папка настроек — `~/.config/prismshell` (theme::config_dir). Старая (`~/.config/quickshell/nyashell`) только читается:
  при старте, если нового settings.json нет, а старый есть, копируются файлы данных (theme::DATA_FILES). Старая папка
  после этого не нужна и может исчезнуть в любой момент.
  / The settings folder is `~/.config/prismshell`; the old one is only read once, to copy the data files when the new
  settings.json is missing. After that it isn't needed and may disappear any time.
- Скрипты, которые раньше брались из папки старого шелла (svc.sh, kill-app.sh, mpd-*), встроены (sys::SCRIPTS) и пишутся
  в `~/.local/share/prismshell/scripts`. Немо — тоже (sys::FILES → `~/.local/share/prismshell/files`): files-setup.sh ставит
  действия, шаблоны, расширение памяти окон и «архив = открыть как папку»; перезапускается, только когда файлы поменялись.
  / Scripts formerly taken from the old shell's folder are embedded; so are the Nemo bits, set up by files-setup.sh only
  when the files change.
- Архиватор: остались «Открыть как папку» и «Распаковать сюда» (nyarc.py); окна просмотра и упаковки убраны до своего
  файлового менеджера — тогда и решим, каким будет архиватор.
  / Archives: "open as folder" and "extract here" stay; the viewer/packer windows wait for our own file manager.
- migrate-binds переписывает пути старой папки на новые (files/, scripts/), `nyars.sh --drop-qs` вырезает запасные
  `|| qs -c nyashell ipc call …` (и в середине строки) и правит строку запуска; закомментированные строки не трогаются.
  / migrate-binds rewrites old-folder paths; `--drop-qs` strips the qs fallbacks (mid-line too) and fixes the start line;
  commented lines are left alone.

## 40. Кадры без лишней работы / frames without needless work (15.11)

- Аманэ (патч 51) не рисует кадр, если он до пикселя совпал с тем, что на экране (отпечаток списка команд). Окна
  перерисовываются по любой службе, которую читали (наведение, часы, ступицы), и раньше полноэкранные обои/виджеты гоняли
  видеокарту по каждому наведению во всплывашке. В `AMANE_FRAMES=1` такие кадры помечены `same`.
  / Amane (patch 51) skips a frame identical to the one on screen; `AMANE_FRAMES=1` marks them `same`.
- Вращение фигур активных элементов (kit::spin, 8°/с) — от своих часов 10 кадров в секунду (cassette::Pace), а не 30:
  шаг меньше полупикселя, а окно перерисовывается втрое реже. Кассета, волна и формы стола остаются на 30.
  / Active shapes turn on their own 10 fps clock; the cassette, wave and desk forms stay at 30.
- «Отклик» кнопки гасит только окно, которое его зажгло (патч 50): раньше панель с секундами раз в секунду сбрасывала
  наведение в любом другом окне — кнопка «билась». Кегль на экране — ступеньками по ¼ пикселя: под анимацией масштаба
  буквы не растрируются заново каждый кадр.
  / The button feel is per window now; the on-screen text size goes in ¼ px steps.
- Часы — табличные цифры (ui::clock_tab): каждая цифра в ячейке ширины самой широкой цифры, поле не дёргается.
  / The clock uses tabular digits, so its field doesn't twitch.
- Закрыть окно (`prismshell ipc close|kill`) — то, что в фокусе у mango прямо сейчас (`mmsg get focusing-client`), а не по
  списку шелла, который мог отстать на мгновение.
  / Closing asks mango for the focused window right now instead of the shell's possibly lagging list.
- Стопка (патч mango): после закрытия нижнего окна лента сдвигается так, чтобы у краёв не оставалось пустоты.
  / The stack slides back so no empty band is left at its ends.
- Всплывашки панели (barpop) — окно ровно по форме карточки с «ушами», а не шириной экрана: при 1920×358 кадр стоил
  5–20 мс видеокарты, по форме — около четверти. `AMANE_NOSKIP=1` выключает пропуск одинаковых кадров — для сравнения.
  / Bar popups are windows the size of their shape, not the screen's width; `AMANE_NOSKIP=1` disables frame skipping.
- Настройки ищут с первой буквы, как меню приложений: набор без клика уходит в поиск, поле забирает клавиатуру. Все поиски
  (меню приложений, настройки, буфер обмена) понимают забытую раскладку: «yfcnhjqrb» = «настройки», «ыеуфь» = «steam».
  / Settings search from the first key like the app menu; all searches understand a forgotten keyboard layout.

## 41. Терминал в стиле шелла / the terminal in the shell's style (15.11)

- kitty (kitty.rs): шрифт — Prismspace Type шелла с межстрочным 112% (переключатель «Шрифт шелла в kitty»), «ярко-чёрный» —
  читаемый приглушённый текст (раньше был цветом плашки и пропадал: дата в приглашении), пурпурный = акцент (логотип fastfetch).
- fish (fish.rs): `prismshell-theme.fish` — цвета подсветки, дополнений и приглашения из палитры; `conf.d/prismshell.fish`
  перечитывает его, когда шелл меняет универсальную `prism_theme_rev`, — открытые fish перекрашиваются сразу. Приглашение
  «таблетками»: тихая таблетка времени и даты, акцентная — папки, ветка git со значком, стрелка (упала команда — её код и
  красная стрелка), машина — только по ssh. Файлы приглашения шелл пишет, только если они его (метка `prismshell-prompt` или
  старое приглашение из дотфайлов); старые — в `*.bak-prismshell`.
- Смена палитры самим шеллом (обои, монохром) теперь доходит до курсора, значков, kitty и fish: раньше theme::touch обходил
  эти обновления.
/ kitty gets the shell's font, a readable bright-black and magenta = accent; fish gets highlighting and a pill prompt from the
palette, live-reloaded through a universal variable; shell-made palette changes now reach the cursor, icons, kitty and fish.

## 42. Меню по правой кнопке / right-click menus (15.11)

- У каждого пункта — значок (17 px в слоте 24, раньше 12 px и у половины пунктов пусто). Пункт выбора со значком — галочка
  справа; без значка — на месте значка, как раньше (списки длительностей и т. п.).
- Между соседними пунктами — тонкая скруглённая линия (`menuDividers`, «Разделители в меню», по умолчанию вкл.); `sep()`
  по-прежнему отделяет группы. Высота меню и места подменю учитывают линии.
- Пункты трея (DBusMenu) — без значков: их имена значков из темы, нашим не соответствуют.
/ Every item has an icon (17 px); a checked item with an icon gets its checkmark on the right; thin dividers between items
(switchable), `sep()` still separates groups; tray items stay without icons.

## 43. Пользователь и выход из блокировки / the user and the way out of the lock (15.11)

- Раздел «Пользователь» (user.rs) — первым, карточкой с аватаром и именем над разделами (макет неко). Аватар: картинка
  обрезается ffmpeg по центру в 512×512 и ложится в ~/.face; форма (`avatarShape`: скруглённый квадрат, круг, фигуры M3)
  — готовой PNG с прозрачностью в ~/.cache/prismshell (маска рисуется resvg по контуру shapes::svg). Её же показывает
  блокировка. Пароль меняет passwd в псевдотерминале (forkpty, LC_ALL=C): текущий — на вопрос «Current…», новый — на
  остальные; правила качества — у PAM, причина отказа показывается строкой.
- Блокировка через волну больше не сжимает окна-плашки (их уже скрыла темнота). Выход: группа растворяется, экран уходит в
  темноту, под ней снимается блокировка, 280 мс окна и панель перерисовываются в темноте, затем свет расходится волной из угла
  (как после сна); волна выключена — стол проявляется из темноты. Плашки при выходе больше не растут.
/ "User" section with the avatar card; the avatar in ~/.face plus a shaped PNG copy; passwd through a pty. The lock's way out goes
through the dark and opens with the wave; no window plates growing.

## 44. Экраны и ночной свет / displays and night light (15.11)

- display.rs: мониторы и их режимы — из обычного вывода `wlr-randr` (он одинаков у всех версий; --json только с 0.4).
  Применение — правилом `monitorrule=name:…,width,height,refresh,scale,rr,x,y,vrr` в конфиге mango: mango перечитывает
  конфиг и применяет правила сразу (reapply_monitor_rules), они же переживают перезапуск. Разрешение, частота, масштаб,
  поворот и выключение — пробой на 15 с с кнопками «оставить/вернуть», без ответа прежнее правило возвращается само;
  VRR и расположение — сразу. Расположение — «слева/справа/сверху/снизу от другого монитора» по логическим размерам.
- nightlight.rs: ведёт ровно один wlsunset (или gammastep) с нужными параметрами: по закату и рассвету в месте погоды
  (weather::coords), по расписанию или всё время; чужой экземпляр гасится, настройка поменялась — перезапуск.
/ Displays via wlr-randr and mango monitorrule with a 15 s trial; night light supervises one wlsunset/gammastep.

## 45. Мелочи 15.11 вечер / small things, 15 Nov evening

- Раздел настроек «Экран» (без «и простой»). Окно настроек при открытии отдаёт клавиатуру поиску, как меню приложений.
- nyars.sh ставит недостающие компоненты (wl-clipboard, libnotify, grim, ffmpeg, curl, xdg-utils, xdg-user-dirs, zenity,
  wlr-randr, wlsunset, qrencode, libpulse, mpc, bluez-utils, networkmanager); mpvpaper и cava — по вопросу; `--deps` — только это.
- Борд: очередь выезжает справа, плеер перетекает из широкого вида в узкий (оба вида сменяются прозрачностью, пока идёт
  переход); номер в «дальше» — по ширине самого длинного; волна прогресса помнится по высоте и впервые (и после того, как её
  полсекунды не рисовали) поднимается из прямой линии.
- «Музыка» слушается размера интерфейса (ui::zoomed, как настройки).
- Редактор скриншота: «сохранить» тоже кладёт итог в буфер — раньше там оставался снимок до правок.
/ "Screen" section name; settings search grabs the keyboard on open; nyars installs components; dashboard queue transition;
wave rises from a line; music follows the UI size; saving an edited shot copies it too.

## 46. Приложения: по умолчанию, автозапуск; правила окон списком (15.11)

- defapps.rs: восемь видов (браузер, файлы, текст, картинки, видео, музыка, PDF, почта) — xdg-mime по набору типов вида;
  кандидаты — .desktop, где MimeType= включает тип; браузер ещё и xdg-settings. Списки кэшируются (не читать сотни файлов
  каждый кадр), при открытии настроек кэш сбрасывается.
- Автозапуск: ~/.config/autostart запускает шелл один раз за сеанс (метка в XDG_RUNTIME_DIR, выключатель `autostart`),
  с учётом Hidden, X-GNOME-Autostart-enabled, TryExec, OnlyShowIn/NotShowIn (своими считаются mango, prismshell, wlroots);
  уже запущенное по имени программы не дублируется. Системные записи (/etc/xdg/autostart) сами не запускаются — включение
  кладёт копию в свою папку. Добавить — копия .desktop программы из меню приложений.
- «Окна → запомнено для программ»: всё, что меню окна записало в конфиг mango, — списком с «забыть».
/ Default apps via xdg-mime; the shell runs ~/.config/autostart once per session; remembered window rules as a list.

## 47. Тема приложений, регион, носители, звуки (15.11)

- apptheme.rs: prismshell.css с именованными цветами Adwaita (GTK 4/libadwaita, adw-gtk3) + @import в начале gtk.css;
  color-scheme через gsettings и gtk-application-prefer-dark-theme в settings.ini (GTK без libadwaita); Qt — схема
  qt6ct/qt5ct (qt*ct.conf правится, только если там не выбрана чужая схема) и группы цветов kdeglobals через kwriteconfig6.
  Проверено на adwaita-1-demo: окно, боковая панель и акцент — из палитры.
- Регион («Текст и язык»): неделя с понедельника/воскресенья (календарь борда), °C/°F и м/с, км/ч — погода хранит пришедшее
  как есть (raw) и пересчитывает показываемое при смене единиц, без нового запроса.
- removable.rs: lsblk раз в 2 с; новый раздел на подключаемом устройстве — уведомление «Открыть / Извлечь» (udisksctl
  mount/unmount/power-off), по желанию — сразу подключить. Что было при запуске, не объявляется.
- sounds.rs: тема freedesktop через pw-play (иначе paplay): уведомление (одно на пачку, «не беспокоить» глушит), носитель
  подключён/вынут, скриншот (`prismshell ipc sound shot` из скрипта). По умолчанию выключено.
/ App theming for GTK/Qt, region units, removable drives with notifications, optional system sounds.
