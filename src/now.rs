// «сейчас играет» — один источник для всех мест (docs/dev/DESIGN.md, раздел 4): блокировка, строка на столе и кнопки под кассетой
// раньше смотрели только в MPRIS, а борд и «Музыка» — в MPD. Без моста MPD → MPRIS блокировка показывала «тишину», хотя
// музыка играла. Теперь так:
// 1. играет MPD — показываем MPD;
// 2. играет кто-то через MPRIS (браузер, mpv) — его; мост от самого MPD (org.mpris.MediaPlayer2.mpd…) — это всё ещё MPD;
// 3. ничего не играет — то, что стоит на паузе: сначала MPD, потом последний плеер MPRIS.
// Кнопки управляют тем, кого показываем.
// "now playing", one source for every place (docs/dev/DESIGN.md, section 4): the lock screen, the line on the desk and the buttons
// under the cassette used to look only at MPRIS, while the dashboard and "Music" looked at MPD. Without an MPD → MPRIS bridge
// the lock showed "silence" while music played. Now:
// 1. MPD plays: show MPD;
// 2. someone plays via MPRIS (a browser, mpv): show them; MPD's own bridge (org.mpris.MediaPlayer2.mpd…) is still MPD;
// 3. nothing plays: whatever is paused, MPD first, then the last MPRIS player.
// The buttons control whoever is shown.

use amane::{Media, Service};

use crate::mpd::Mpd;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum From {
    Mpd,
    Mpris,
    Nothing,
}

// исполнитель, обложка и has() были у старой блокировки; оставлены для виджетов стола / the artist, cover and has() served the
// old lock; kept for desktop widgets
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Now {
    pub from: From,
    pub title: String,
    pub artist: String,
    // путь к обложке или ссылка file:// / https:// / the cover's path or a file:// / https:// link
    pub art: String,
    pub playing: bool,
    // плеер MPRIS, которым управляют кнопки / the MPRIS player the buttons control
    player: String,
}

impl Now {
    #[allow(dead_code)]
    pub fn has(&self) -> bool {
        self.from != From::Nothing
    }
}

// мост MPD → MPRIS (mpDris2, mpd-mpris) — это тот же MPD / an MPD → MPRIS bridge (mpDris2, mpd-mpris) is the same MPD
fn is_mpd_bridge(name: &str) -> bool {
    name.strip_prefix("org.mpris.MediaPlayer2.").is_some_and(|n| n == "mpd" || n.starts_with("mpd."))
}

fn from_mpd(m: &Mpd) -> Now {
    let title = if !m.cur.title.is_empty() { m.cur.title.clone() } else { m.cur.file.rsplit('/').next().unwrap_or("").to_string() };
    Now {
        from: From::Mpd,
        title,
        artist: m.cur.artist.clone(),
        art: m.art.clone(),
        playing: m.playing,
        player: String::new(),
    }
}

pub fn now() -> Now {
    let m = Mpd::read();
    let mpd_on = m.alive && !m.cur.file.is_empty();
    if mpd_on && m.playing {
        return from_mpd(&m);
    }
    let media = Media::read();
    let mpris = |playing_only: bool| {
        media.players().iter()
            .filter(|p| !is_mpd_bridge(p.name()) && (!playing_only || p.playing()))
            .max_by_key(|p| media.active().is_some_and(|a| a.name() == p.name()))
            .map(|p| {
                Now {
                    from: From::Mpris,
                    title: p.title().to_string(),
                    artist: p.artist().to_string(),
                    art: p.art_url().to_string(),
                    playing: p.playing(),
                    player: p.name().to_string(),
                }
            })
    };
    if let Some(n) = mpris(true) {
        return n;
    }
    if mpd_on && m.paused {
        return from_mpd(&m);
    }
    mpris(false).unwrap_or(Now {
        from: From::Nothing, title: String::new(), artist: String::new(), art: String::new(), playing: false, player: String::new(),
    })
}

// команда тому плееру MPRIS, которого показываем / a command to the MPRIS player being shown
fn to_player(name: &str, f: fn(&amane::MediaPlayer)) {
    let media = Media::read();
    if let Some(p) = media.players().iter().find(|p| p.name() == name) {
        f(p);
    }
}

pub fn toggle() {
    let n = now();
    match n.from {
        From::Mpd => crate::mpd::toggle(),
        From::Mpris => to_player(&n.player, amane::MediaPlayer::play_pause),
        From::Nothing => {}
    }
}

pub fn next() {
    let n = now();
    match n.from {
        From::Mpd => crate::mpd::next(),
        From::Mpris => to_player(&n.player, amane::MediaPlayer::next),
        From::Nothing => {}
    }
}

pub fn prev() {
    let n = now();
    match n.from {
        From::Mpd => crate::mpd::prev(),
        From::Mpris => to_player(&n.player, amane::MediaPlayer::previous),
        From::Nothing => {}
    }
}
