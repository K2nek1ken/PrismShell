# nyacoins

**insert coin.** Тема значков для nyashell на основе [Zafiro](https://github.com/zayronxio/Zafiro-icons) (минималистичная,
плоская; выбор неко): значки программ и папки — от Zafiro, а свои у nyacoins — значки файлов. Они в языке Zafiro (плоский
лист с треугольным бликом в углу), только символы на них наши, ретро, как предметы в самом шелле:

- аудио — лист с **кассетой** (MP3, FLAC, OPUS, WAV, плейлисты…);
- видео — лист со **старой кинокамерой** (MKV, MP4, WEBM…);
- программы — лист с **дискетой** (EXE, MSI, APK, AppImage; без подписи — обычная программа);
- игры — не лист, а сам **картридж** (NES, SNES, GB, GBC, GBA, N64, MD, NDS…);
- **всё в цветах палитры шелла**: аудио — первым акцентом (как плеер), программы — вторым (как система), видео — третьим,
  картриджи — каким выпадет по названию; папкам Zafiro вкладка красится тем же тоном, что аудио, а тело — светлым тоном
  акцента. nyashell перекрашивает значки при каждой смене обоев (выключается в «Вид → цвета и обои»), без шелла остаются
  спокойные цвета-заглушки.

Формат внизу листа — шрифтом шелла Prismspace Type, превращённым в контуры: шрифт для значков ставить не нужно.

**insert coin.** An icon theme for nyashell based on Zafiro (minimalist, flat; neko's pick): app icons and folders come from
Zafiro, and nyacoins' own are the file icons. They speak Zafiro's language (a flat sheet with a triangular glint in the corner),
only the symbols on them are ours, retro, like the objects in the shell itself: audio is a sheet with a **cassette**, video one
with an **old film camera**, programs one with a **floppy**, and games aren't a sheet but the **cartridge** itself. **Everything
is in the shell palette's colours**: audio in the first accent (like the player), programs in the second (like the system), video
in the third, cartridges in whichever their name picks; Zafiro's folders get their tab in the audio tone and their body in a light
accent tone. nyashell repaints the icons on every wallpaper change; without the shell they keep calm stand-in colours. The format
at the bottom of the sheet is the shell's Prismspace Type turned into outlines, so the font isn't needed.

![preview](preview.png)

## Установка / Install

```
yay -S zafiro-icon-theme   # или папку Dark из github.com/zayronxio/Zafiro-icons — в ~/.local/share/icons/Zafiro-icons-Dark
                           # or the Dark folder from the repo into ~/.local/share/icons/Zafiro-icons-Dark
sh install.sh              # значки — в палитру nyashell / icons in the nyashell palette
sh install.sh '#dfbfbe'    # или свой цвет / or your own colour
```
Включить — `nwg-look` или `gsettings set org.gnome.desktop.interface icon-theme nyacoins`. Без Zafiro тема берёт значки
программ и папки у Qogir, если он стоит (так было раньше).
Turn it on with `nwg-look` or `gsettings set org.gnome.desktop.interface icon-theme nyacoins`. Without Zafiro the theme takes app
icons and folders from Qogir if it's installed (as before).

## Сборка / Building

`tools/build.py ../assets/fonts/PrismspaceType-Bold.ttf .` — заново рисует `scalable/mimetypes` (какой тип чем рисуется — таблицы
в конце скрипта; цвета-заглушки — `TONES`). `tools/paint.py ПАПКА_ТЕМЫ [#цвет]` — красит папки базовой темы и значки файлов
в палитру, то же делает шелл (`src/nyacoins.rs`; заглушки там — `STAND_INS`, менять вместе).
`tools/build.py ../assets/fonts/PrismspaceType-Bold.ttf .` redraws `scalable/mimetypes` (which type gets which drawing: the tables
at the end of the script; the stand-in colours: `TONES`). `tools/paint.py THEME_DIR [#colour]` paints the base theme's folders and
the file icons with the palette, the same thing the shell does (`src/nyacoins.rs`; the stand-ins there are `STAND_INS`, change
them together).

## Лицензия / License

GPL-3.0, как у Zafiro (и Qogir): папки — перекрашенные папки базовой темы. Значки файлов нарисованы с нуля в языке Zafiro.
Буквы — из Prismspace Type (на основе Iosevka, SIL OFL 1.1).
GPL-3.0 like Zafiro (and Qogir): the folders are the base theme's folders repainted. The file icons are drawn from scratch in
Zafiro's language. The letters come from Prismspace Type (based on Iosevka, SIL OFL 1.1).
