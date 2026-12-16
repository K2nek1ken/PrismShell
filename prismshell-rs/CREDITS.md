# prismshell-rs — благодарности / credits

Автор идей и концепции — Неко, код — вместе с Сайей.
Ideas and concept by Неко, code together with Сайя.

- **Amane** — движок окон на Rust (своя копия в `amane/`, правки — `amane/NYAPATCHES.md`), MIT.
  **Amane**: the Rust windowing engine (our own copy in `amane/`, changes in `amane/NYAPATCHES.md`), MIT.
- **caelestia-shell** (https://github.com/caelestia-dots/shell) — общая визуальная концепция (рамка экрана, нижняя
  панель, дашборд, экран блокировки) перешла сюда из старого шелла, GPL-3.0.
  **caelestia-shell**: the overall visual concept (the screen frame, the bottom bar, the dashboard, the lock screen)
  came over from the old shell, GPL-3.0.
- **ChillPill-Shell** (https://github.com/LUCKYS1NGHH/ChillPill-Shell) — ориентир по общему визуальному стилю
  (контраст, размер текста, пропорции) и идеи вида дашборда и окна настроек, GPL-3.0. Код не копировался — только решения;
  сами элементы повторяют старый шелл.
  **ChillPill-Shell**: the reference for the overall visual style (contrast, text size, proportions) and the ideas for
  how the dashboard and the settings window look, GPL-3.0. No code was copied, only the decisions; the elements themselves
  repeat the old shell.
- **Material Symbols** (Google, https://github.com/google/material-design-icons) — были основой значков до ноября 2026;
  теперь значки свои (простые плоские формы, генератор `tools/icons`), от Material Symbols в них ничего не осталось.
  **Material Symbols** (Google): were the base of the icons until November 2026; now the icons are our own (simple flat forms,
  the generator in `tools/icons`), nothing of Material Symbols remains in them.
- **Magnific** (Flaticon) — значки лапки и трубного ключа (`assets/icons/pets.svg`, `wrench.svg`), лицензия Flaticon
  «бесплатно с указанием авторства»: «Pawprint» — https://www.flaticon.com/free-icon/pawprint_22744, «Adjustable wrench» —
  https://www.flaticon.com/free-icon/adjustable-wrench_2930374. Векторизованы неко из PNG.
  **Magnific** (Flaticon): the paw and pipe wrench icons, Flaticon's free license with attribution; vectorised by neko from PNG.
- **androidx** (The Android Open Source Project, https://github.com/androidx/androidx) — фигуры Material 3 Expressive в
  `src/shapes.rs`: числа фигур из `compose/material3/MaterialShapes.kt` и алгоритм скругления углов из
  `graphics/graphics-shapes/RoundedPolygon.kt` перенесены на Rust, Apache-2.0.
  Из этих фигур — свой курсор Nya (`src/cursor.rs`) и шестерёнка `assets/icons/settings.svg` (уже не Material Symbols).
  Our own Nya cursor (`src/cursor.rs`) and the `assets/icons/settings.svg` gear (no longer Material Symbols) are made of
  these shapes.
- **resvg** (https://github.com/linebender/resvg) — курсор Nya рисуется в svg и растеризуется им, Apache-2.0 / MIT.
  **resvg**: the Nya cursor is drawn as svg and rasterised by it, Apache-2.0 / MIT.
  **androidx**: the Material 3 Expressive shapes in `src/shapes.rs`: the shapes' numbers from `MaterialShapes.kt` and the
  corner rounding algorithm from `RoundedPolygon.kt` ported to Rust, Apache-2.0.
- **Iosevka** (Renzhi Li aka Belleve Invis, https://github.com/be5invis/Iosevka) — основа шрифта Prismspace Type
  (`assets/fonts`, из Iosevka Slab Extended: буквы обычные, знаки жирные, лишнее вырезано), SIL OFL 1.1 — `assets/fonts/OFL-Iosevka.md`.
  **Iosevka**: the base of the Prismspace Type font (from Iosevka Slab Extended: regular letters, bold symbols, the rest cut out), SIL OFL 1.1.
- **Nerd Fonts** (https://github.com/ryanoasis/nerd-fonts, Symbols Nerd Font Mono) — значки внутри Prismspace Type; сам
  проект — MIT, у наборов значков свои лицензии (Font Awesome, Material Design Icons, Octicons и др.) — `assets/fonts/LICENSE-NerdFonts`.
  **Nerd Fonts**: the icons inside Prismspace Type; the project is MIT, the icon sets keep their own licenses.
- **Zafiro icons** (zayronxio, https://github.com/zayronxio/Zafiro-icons) — основа темы значков `nyacoins/`: она наследует
  Zafiro, папки — перекрашенные папки Zafiro, значки файлов нарисованы в его языке (лист с бликом в углу); GPL-3.0 —
  `nyacoins/LICENSE`. **Zafiro icons**: the base of the `nyacoins/` icon theme: it inherits Zafiro, the folders are Zafiro's
  repainted, the file icons are drawn in its language (a sheet with a corner glint); GPL-3.0.
- **Qogir icon theme** (vinceliuice, https://github.com/vinceliuice/Qogir-icon-theme) — запасная основа `nyacoins/`, если
  Zafiro нет: тогда перекрашиваются папки Qogir; GPL-3.0. **Qogir icon theme**: the fallback base of `nyacoins/` without Zafiro:
  then Qogir's folders get repainted; GPL-3.0.
- **TT2020** (Fredrick Brennan) — образец стиля печатной машинки для шрифта (сам шрифт не используется).
  **TT2020**: the typewriter style reference for the font (the font itself isn't used).
- **glyph-rice** (https://github.com/Nebelung-cloud/glyph-rice) — идея встроенного редактора скриншотов (в планах).
  **glyph-rice**: the idea of a built-in screenshot editor (planned).

prismshell распространяется под GPL-3.0. / prismshell is distributed under GPL-3.0.

## Шрифт / the font

- **PrismFont** (переменный, прямой и курсив; единственный шрифт шелла с 21-го архива) — собран неко: Nunito (© 2014 The Nunito
  Project Authors, SIL OFL 1.1, `assets/fonts/OFL-Nunito.txt`), недостающие знаки из классического Roboto (© Google, его
  лицензия — проверить по скачанному архиву: старые выпуски — Apache 2.0, новые — SIL OFL 1.1), значки Nerd Fonts (MIT,
  `assets/fonts/LICENSE-NerdFonts`) / PrismFont (variable, upright and italic; the shell's only font since archive 21) was built
  by neko from Nunito (OFL), missing glyphs from classic Roboto (Apache 2.0 in older releases, OFL in newer: check the
  downloaded archive) and Nerd Fonts icons (MIT)

