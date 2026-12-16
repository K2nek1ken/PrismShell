// погода — как Weather.qml + WeatherParse.js в старом шелле. Где мы: по точкам Wi-Fi (beacondb), не вышло — по IP,
// не вышло — запасной город; или город из настроек (weatherCity). Откуда погода: Open-Meteo, при отказе — wttr.in,
// потом MET Norway (или один выбранный в настройках, weatherProvider). Раз в 20 минут; без данных — раз в минуту
// the weather, like Weather.qml + WeatherParse.js in the old shell. Where we are: from Wi-Fi access points (beacondb), failing that
// by IP, failing that a fallback city; or a city from the settings (weatherCity). Where the weather comes from: Open-Meteo, if it
// fails wttr.in, then MET Norway (or the single one chosen in the settings, weatherProvider). Every 20 minutes; every minute with no data

use std::time::{Duration, Instant};

use amane::Service;
use chrono::{Local, NaiveDateTime, Timelike};
use serde_json::Value;

use crate::l10n::t;
use crate::sys::{self, bg, fields};

const UA: &str = "prismshell/1.0 (personal desktop shell)";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hour {
    pub h: u32,
    pub temp: i32,
    pub code: i32,
    pub pop: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub date: String,
    pub max: i32,
    pub min: i32,
    pub code: i32,
    pub pop: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub temp: i32,
    pub feels: i32,
    pub humidity: i32,
    pub wind: f32,
    pub pressure: i32,
    pub uv: f32,
    pub code: i32,
    pub is_day: bool,
    pub sunrise: String,
    pub sunset: String,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}

pub struct Weather {
    pub ok: bool,
    pub now: Now,
    pub city: String,
    pub source: String, // wifi | ip | manual | fallback
    pub last_error: String,
    lat: f64,
    lon: f64,
    // как пришло (°C, м/с) и в каких единицах показываем сейчас / as it came (°C, m/s) and the units shown now
    raw: Now,
    units: (bool, bool),
    next_fetch: Instant,
    next_locate: Instant,
    busy: bool,
    manual: String,
}

impl Service for Weather {
    fn new() -> Self {
        let now = Instant::now();
        Weather {
            ok: false,
            now: Now::default(),
            city: t("Лондон").to_string(),
            source: String::from("fallback"),
            last_error: String::new(),
            lat: 51.507,
            lon: -0.128,
            raw: Now::default(),
            units: units(),
            next_fetch: now + Duration::from_secs(3600),
            next_locate: now,
            busy: false,
            manual: String::new(),
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(2)
    }

    fn update(&mut self) -> bool {
        // единицы в настройках поменялись — пересчитать из того, что пришло / the units in the settings changed: recount from what came
        let u = units();
        if u != self.units {
            self.units = u;
            self.now = localize(&self.raw, u);
            return true;
        }
        let now = Instant::now();
        // город из настроек поменялся — искать заново / the city in the settings changed: locate again
        let manual = crate::theme::weather_city();
        if manual != self.manual {
            self.manual = manual;
            self.next_locate = now;
        }
        if self.busy {
            return false;
        }
        if now >= self.next_locate {
            self.next_locate = now + Duration::from_secs(3 * 3600);
            self.busy = true;
            let manual = self.manual.clone();
            bg(move || locate(&manual));
        } else if now >= self.next_fetch {
            self.busy = true;
            let (lat, lon) = (self.lat, self.lon);
            bg(move || fetch(lat, lon));
        }
        false
    }
}

// ─── единицы (настройки «Регион») / units (the "Region" settings) ───

// (градусы Фаренгейта, ветер в км/ч) / (Fahrenheit degrees, wind in km/h)
pub fn units() -> (bool, bool) {
    (crate::theme::setting_str("tempUnit", "c") == "f", crate::theme::setting_str("windUnit", "ms") == "kmh")
}

fn localize(n: &Now, (f, kmh): (bool, bool)) -> Now {
    let mut n = n.clone();
    if f {
        let cf = |c: i32| (c as f32 * 9.0 / 5.0 + 32.0).round() as i32;
        n.temp = cf(n.temp);
        n.feels = cf(n.feels);
        for h in &mut n.hours { h.temp = cf(h.temp); }
        for d in &mut n.days { d.max = cf(d.max); d.min = cf(d.min); }
    }
    if kmh {
        n.wind *= 3.6;
    }
    n
}

// подпись к скорости ветра / the wind speed's unit label
pub fn wind_unit() -> &'static str {
    if units().1 { t(" км/ч") } else { t(" м/с") }
}

// где мы — для ночного света (закат и рассвет считает wlsunset) / where we are, for night light (wlsunset works out sunset and
// sunrise)
pub fn coords() -> (f64, f64) {
    let w = Weather::read();
    (w.lat, w.lon)
}

pub fn describe(c: i32) -> &'static str {
    match c {
        0 => t("ясно"),
        1 => t("преимущественно ясно"),
        2 => t("переменная облачность"),
        3 => t("пасмурно"),
        45 | 48 => t("туман"),
        51..=55 => t("морось"),
        56 | 57 => t("ледяная морось"),
        61 => t("небольшой дождь"),
        63 => t("дождь"),
        65 => t("сильный дождь"),
        66 | 67 => t("ледяной дождь"),
        71 => t("небольшой снег"),
        73 => t("снег"),
        75 => t("сильный снег"),
        77 => t("снежная крупа"),
        80..=82 => t("ливень"),
        85 | 86 => t("снегопад"),
        95 => t("гроза"),
        96 | 99 => t("гроза с градом"),
        _ => "",
    }
}

pub fn icon_for(c: i32, night: bool) -> &'static str {
    match c {
        0 | 1 => if night { "w_night" } else { "w_sunny" },
        2 => "w_partly",
        3 => "w_cloudy",
        45 | 48 => "w_fog",
        c if c >= 95 => "w_thunder",
        71..=77 | 85 | 86 => "w_snow",
        _ => "w_rain",
    }
}

fn curl(args: &[&str]) -> String {
    let mut all = vec!["curl", "-sf", "-L", "--max-time", "20", "-A", UA];
    all.extend_from_slice(args);
    sys::run(&all).out
}

fn lang() -> &'static str {
    if crate::l10n::english() { "en" } else { "ru" }
}

// ─── где мы / where we are ───
fn locate(manual: &str) {
    if !manual.is_empty() {
        let q: String = url_encode(manual);
        let out = curl(&[&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&language={}&name={q}", lang())]);
        let r = serde_json::from_str::<Value>(&out).ok().and_then(|j| j["results"].get(0).cloned());
        match r {
            Some(r) => {
                let (lat, lon) = (r["latitude"].as_f64().unwrap_or(0.0), r["longitude"].as_f64().unwrap_or(0.0));
                {
                    let mut w = Weather::write();
                    w.lat = lat;
                    w.lon = lon;
                    w.city = r["name"].as_str().unwrap_or(manual).to_string();
                    w.source = String::from("manual");
                }
                fetch(lat, lon);
            }
            None => {
                let mut w = Weather::write();
                w.last_error = format!("{}{manual}{}", t("город «"), t("» не нашёлся"));
                w.busy = false;
            }
        }
        return;
    }
    // точки Wi-Fi вокруг: адрес и сила сигнала / Wi-Fi access points around: address and signal strength
    let o = sys::run(&["nmcli", "-t", "-f", "BSSID,SIGNAL", "dev", "wifi", "list"]);
    let aps: Vec<Value> = o.out.lines().filter(|l| !l.is_empty()).map(fields)
        .filter(|f| f.first().map(|b| b.len() == 17).unwrap_or(false))
        .map(|f| serde_json::json!({
            "macAddress": f[0].to_lowercase(),
            "signalStrength": (f.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0) / 2 - 100),
        }))
        .collect();
    let mut found = None;
    if aps.len() >= 2 {
        found = geolocate(serde_json::json!({ "considerIp": false, "wifiAccessPoints": aps })).map(|p| (p, "wifi"));
    }
    if found.is_none() {
        found = geolocate(serde_json::json!({ "considerIp": true })).map(|p| (p, "ip"));
    }
    let (lat, lon) = match found {
        Some(((lat, lon), src)) => {
            {
                let mut w = Weather::write();
                w.lat = lat;
                w.lon = lon;
                w.source = src.to_string();
            }
            // название города / the city name
            let out = curl(&[&format!(
                "https://nominatim.openstreetmap.org/reverse?format=json&zoom=10&accept-language={}&lat={lat}&lon={lon}", lang())]);
            if let Ok(j) = serde_json::from_str::<Value>(&out) {
                let a = &j["address"];
                let name = ["city", "town", "village", "municipality", "county"].iter()
                    .find_map(|k| a[*k].as_str()).map(String::from);
                if let Some(n) = name {
                    Weather::write().city = n;
                }
            }
            (lat, lon)
        }
        None => {
            let mut w = Weather::write();
            w.lat = 51.507;
            w.lon = -0.128;
            w.city = t("Лондон").to_string();
            w.source = String::from("fallback");
            (w.lat, w.lon)
        }
    };
    fetch(lat, lon);
}

fn geolocate(body: Value) -> Option<(f64, f64)> {
    let out = curl(&["-H", "Content-Type: application/json", "-d", &body.to_string(), "https://api.beacondb.net/v1/geolocate"]);
    let j: Value = serde_json::from_str(&out).ok()?;
    Some((j["location"]["lat"].as_f64()?, j["location"]["lng"].as_f64()?))
}

fn url_encode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

// ─── погода / the weather ───
fn fetch(lat: f64, lon: f64) {
    let chosen = crate::theme::weather_provider();
    let order: Vec<&str> = if chosen == "auto" || chosen.is_empty() { vec!["openmeteo", "wttr", "metno"] } else { vec![chosen.as_str()] };
    let mut err = String::new();
    for p in &order {
        let out = curl(&[&url_for(p, lat, lon)]);
        match parse(p, &out) {
            Some(now) => {
                let mut w = Weather::write();
                w.now = localize(&now, w.units);
                w.raw = now;
                w.ok = true;
                w.last_error.clear();
                w.busy = false;
                w.next_fetch = Instant::now() + Duration::from_secs(20 * 60);
                return;
            }
            None => {
                let name = match *p { "wttr" => "wttr.in", "metno" => "MET Norway", _ => "Open-Meteo" };
                err = if out.trim().is_empty() { format!("{}{name}", t("нет ответа от ")) } else { format!("{name}{}", t(" ответил что-то непонятное")) };
            }
        }
    }
    let mut w = Weather::write();
    w.last_error = err;
    w.busy = false;
    w.next_fetch = Instant::now() + Duration::from_secs(if w.ok { 20 * 60 } else { 60 });
}

fn url_for(p: &str, lat: f64, lon: f64) -> String {
    match p {
        "wttr" => format!("https://wttr.in/{lat},{lon}?format=j1"),
        "metno" => format!("https://api.met.no/weatherapi/locationforecast/2.0/compact?lat={lat:.3}&lon={lon:.3}"),
        _ => format!(
            "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day,pressure_msl\
&hourly=temperature_2m,weather_code,precipitation_probability\
&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_probability_max,uv_index_max\
&timezone=auto&forecast_days=7&wind_speed_unit=ms"),
    }
}

fn parse(p: &str, text: &str) -> Option<Now> {
    let j: Value = serde_json::from_str(text).ok()?;
    match p {
        "wttr" => wttr(&j),
        "metno" => metno(&j),
        _ => open_meteo(&j),
    }
}

fn f(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0)
}

fn i(v: &Value) -> i32 {
    f(v).round() as i32
}

fn open_meteo(j: &Value) -> Option<Now> {
    let c = &j["current"];
    let d = &j["daily"];
    let hr = &j["hourly"];
    c.get("temperature_2m")?;
    let times = hr["time"].as_array()?;
    let now = Local::now().naive_local();
    let start = times.iter().position(|t| {
        t.as_str().and_then(|s| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok()).map(|x| x >= now).unwrap_or(false)
    }).unwrap_or(0);
    let mut hours = Vec::new();
    let mut k = start;
    while k < times.len() && hours.len() < 8 {
        let h = times[k].as_str().and_then(|s| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok()).map(|x| x.hour()).unwrap_or(0);
        hours.push(Hour { h, temp: i(&hr["temperature_2m"][k]), code: i(&hr["weather_code"][k]), pop: i(&hr["precipitation_probability"][k]) });
        k += 3;
    }
    let days = d["time"].as_array().map(|ts| ts.iter().enumerate().map(|(n, t)| Day {
        date: t.as_str().unwrap_or("").to_string(),
        max: i(&d["temperature_2m_max"][n]),
        min: i(&d["temperature_2m_min"][n]),
        code: i(&d["weather_code"][n]),
        pop: i(&d["precipitation_probability_max"][n]),
    }).collect()).unwrap_or_default();
    let hm = |v: &Value| v.as_str().map(|s| s.get(11..16).unwrap_or("").to_string()).unwrap_or_default();
    Some(Now {
        temp: i(&c["temperature_2m"]),
        feels: i(&c["apparent_temperature"]),
        humidity: i(&c["relative_humidity_2m"]),
        wind: f(&c["wind_speed_10m"]) as f32,
        pressure: (f(&c["pressure_msl"]) * 0.750062).round() as i32,
        code: i(&c["weather_code"]),
        is_day: i(&c["is_day"]) == 1,
        uv: f(&d["uv_index_max"][0]) as f32,
        sunrise: hm(&d["sunrise"][0]),
        sunset: hm(&d["sunset"][0]),
        hours,
        days,
    })
}

// коды wttr (WWO) → WMO / wttr codes (WWO) → WMO
fn wwo(c: i32) -> i32 {
    match c {
        113 => 0,
        116 => 2,
        119 | 122 => 3,
        143 | 248 | 260 => 45,
        176 | 263 | 266 | 293 | 296 | 353 => 61,
        299 | 302 | 356 => 63,
        305 | 308 | 359 => 65,
        179 | 227 | 323 | 326 | 368 => 71,
        329 | 332 | 371 => 73,
        230 | 335 | 338 => 75,
        182 | 185 | 281 | 284 | 311 | 314 | 317 | 320 | 350 | 362 | 365 | 374 | 377 => 66,
        200 | 386 | 389 | 392 | 395 => 95,
        _ => 3,
    }
}

// «07:12 PM» → «19:12»
fn ampm(s: &str) -> String {
    let s = s.trim();
    let Some((hm, ap)) = s.split_once(' ') else { return String::new() };
    let Some((h, m)) = hm.split_once(':') else { return String::new() };
    let mut h: u32 = h.parse().unwrap_or(0) % 12;
    if ap.eq_ignore_ascii_case("pm") {
        h += 12;
    }
    format!("{h:02}:{m}")
}

fn wttr(j: &Value) -> Option<Now> {
    let c = j["current_condition"].get(0)?;
    let weather = j["weather"].as_array()?;
    let today = weather.first()?;
    let ast = &today["astronomy"][0];
    let (sr, ss) = (ampm(ast["sunrise"].as_str().unwrap_or("")), ampm(ast["sunset"].as_str().unwrap_or("")));
    let now_h = Local::now().hour();
    let mut hours = Vec::new();
    for (di, day) in weather.iter().enumerate() {
        for h in day["hourly"].as_array().into_iter().flatten() {
            let hh = (f(&h["time"]) as u32) / 100;
            if di == 0 && hh + 3 <= now_h {
                continue;
            }
            if hours.len() < 8 {
                hours.push(Hour { h: hh, temp: i(&h["tempC"]), code: wwo(i(&h["weatherCode"])), pop: i(&h["chanceofrain"]) });
            }
        }
    }
    let now_s = format!("{now_h:02}:00");
    let days = weather.iter().map(|d| {
        let hourly = d["hourly"].as_array().cloned().unwrap_or_default();
        let mid = hourly.get(4).or(hourly.first()).cloned().unwrap_or(Value::Null);
        Day {
            date: d["date"].as_str().unwrap_or("").to_string(),
            max: i(&d["maxtempC"]),
            min: i(&d["mintempC"]),
            code: wwo(i(&mid["weatherCode"])),
            pop: hourly.iter().map(|h| i(&h["chanceofrain"])).max().unwrap_or(0),
        }
    }).collect();
    Some(Now {
        temp: i(&c["temp_C"]),
        feels: i(&c["FeelsLikeC"]),
        humidity: i(&c["humidity"]),
        wind: ((f(&c["windspeedKmph"]) / 3.6) * 10.0).round() as f32 / 10.0,
        pressure: (f(&c["pressure"]) * 0.750062).round() as i32,
        code: wwo(i(&c["weatherCode"])),
        is_day: sr.is_empty() || ss.is_empty() || (now_s >= sr && now_s < ss),
        uv: f(&c["uvIndex"]) as f32,
        sunrise: sr,
        sunset: ss,
        hours,
        days,
    })
}

// символы MET Norway → WMO / MET Norway symbols → WMO
fn sym(s: &str) -> i32 {
    let s = s.trim_end_matches("_day").trim_end_matches("_night").trim_end_matches("_polartwilight");
    match s {
        "clearsky" => 0,
        "fair" => 1,
        "partlycloudy" => 2,
        "cloudy" => 3,
        "fog" => 45,
        s if s.contains("thunder") => 95,
        s if s.contains("sleet") => 66,
        s if s.contains("heavysnow") => 75,
        s if s.contains("lightsnow") => 71,
        s if s.contains("snow") => 73,
        s if s.contains("heavyrain") => 65,
        s if s.contains("lightrain") => 61,
        s if s.contains("rain") => 63,
        _ => 3,
    }
}

fn metno(j: &Value) -> Option<Now> {
    let ts = j["properties"]["timeseries"].as_array()?;
    let now = chrono::Utc::now();
    let parse_t = |v: &Value| v.as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
    let i0 = ts.iter().position(|t| parse_t(&t["time"]).map(|x| x >= now - chrono::Duration::hours(1)).unwrap_or(false)).unwrap_or(0);
    let cur = ts.get(i0)?;
    let det = &cur["data"]["instant"]["details"];
    let sym_now = cur["data"]["next_1_hours"]["summary"]["symbol_code"].as_str()
        .or(cur["data"]["next_6_hours"]["summary"]["symbol_code"].as_str()).unwrap_or("");
    let mut hours = Vec::new();
    let mut k = i0;
    while k < ts.len() && hours.len() < 8 {
        let t = &ts[k];
        let s = if t["data"]["next_1_hours"].is_null() { &t["data"]["next_6_hours"] } else { &t["data"]["next_1_hours"] };
        hours.push(Hour {
            h: parse_t(&t["time"]).map(|x| x.with_timezone(&Local).hour()).unwrap_or(0),
            temp: i(&t["data"]["instant"]["details"]["air_temperature"]),
            code: sym(s["summary"]["symbol_code"].as_str().unwrap_or("")),
            pop: i(&s["details"]["probability_of_precipitation"]),
        });
        k += 3;
    }
    let mut days: Vec<(Day, i32)> = Vec::new();
    for t in ts {
        let date = t["time"].as_str().unwrap_or("").get(0..10).unwrap_or("").to_string();
        let v = f(&t["data"]["instant"]["details"]["air_temperature"]);
        let h = parse_t(&t["time"]).map(|x| x.hour() as i32).unwrap_or(0);
        let s = if t["data"]["next_6_hours"].is_null() { &t["data"]["next_1_hours"] } else { &t["data"]["next_6_hours"] };
        if days.last().map(|(d, _)| d.date != date).unwrap_or(true) {
            if days.len() >= 7 {
                break;
            }
            days.push((Day { date: date.clone(), max: -99, min: 99, code: 3, pop: 0 }, 99));
        }
        let (d, mid) = days.last_mut().unwrap();
        d.max = d.max.max(v.round() as i32);
        d.min = d.min.min(v.round() as i32);
        if !s.is_null() && (h - 12).abs() < *mid {
            *mid = (h - 12).abs();
            d.code = sym(s["summary"]["symbol_code"].as_str().unwrap_or(""));
        }
    }
    Some(Now {
        temp: i(&det["air_temperature"]),
        feels: i(&det["air_temperature"]),
        humidity: i(&det["relative_humidity"]),
        wind: f(&det["wind_speed"]) as f32,
        pressure: (f(&det["air_pressure_at_sea_level"]) * 0.750062).round() as i32,
        code: sym(sym_now),
        is_day: !sym_now.ends_with("_night"),
        uv: f(&det["ultraviolet_index_clear_sky"]) as f32,
        sunrise: String::new(),
        sunset: String::new(),
        hours,
        days: days.into_iter().map(|(d, _)| d).collect(),
    })
}
