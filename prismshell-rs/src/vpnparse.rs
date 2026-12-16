// разбор ссылок и списков серверов для VPN (перенос parseUri и части parseSubscription из VpnParse.js старого шелла):
// ссылки vless / vmess / trojan / ss / hysteria2 / hysteria / tuic / socks / http, список ссылок построчно или в base64,
// JSON sing-box (его outbounds). Результат — узел того же вида, что лежит в state.json, поэтому дальше он идёт тем же
// путём, что узлы из старого шелла. JSON Xray и YAML Clash — следующим шагом (подписки пока обновляет старый шелл).
// parsing links and server lists for the VPN (a port of parseUri and part of parseSubscription from the old shell's
// VpnParse.js): vless / vmess / trojan / ss / hysteria2 / hysteria / tuic / socks / http links, a list of links per line or in
// base64, sing-box JSON (its outbounds). The result is a node of the same shape state.json holds, so from there it goes the
// same way as the old shell's nodes. Xray JSON and Clash YAML come next (the old shell updates subscriptions for now).

use serde_json::{Map, Value, json};

use crate::vpncfg::{Parts, split};

// base64 (обычный и для адресов, без «=» в конце — тоже) / base64 (standard and URL-safe, also without trailing "=")
pub fn b64(s: &str) -> String {
    let mut bits: u32 = 0;
    let mut n = 0;
    let mut out = Vec::new();
    for c in s.trim().bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return String::new(),
        };
        bits = (bits << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

fn q<'a>(p: &'a Parts, k: &str) -> &'a str {
    p.q.get(k).and_then(Value::as_str).unwrap_or("")
}

fn qm<'a>(m: &'a Map<String, Value>, k: &str) -> &'a str {
    m.get(k).and_then(Value::as_str).unwrap_or("")
}

// убрать null-поля (как JSON.parse(JSON.stringify(o)) убирает undefined) / drop null fields (as the JS round trip drops undefined)
fn clean(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.into_iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k, clean(v))).collect()),
        Value::Array(a) => Value::Array(a.into_iter().map(clean).collect()),
        x => x,
    }
}

fn or<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.is_empty() { b } else { a }
}

fn opt(s: &str) -> Value {
    if s.is_empty() { Value::Null } else { json!(s) }
}

fn list(s: &str) -> Value {
    if s.is_empty() { Value::Null } else { json!(s.split(',').collect::<Vec<_>>()) }
}

// TLS из параметров ссылки / TLS from the link's parameters
fn tls(m: &Map<String, Value>, def_security: &str) -> Value {
    let sec = or(qm(m, "security"), def_security);
    if sec != "tls" && sec != "reality" {
        return Value::Null;
    }
    let mut t = json!({ "enabled": true, "server_name": or(or(qm(m, "sni"), qm(m, "peer")), qm(m, "host")),
                        "insecure": qm(m, "allowInsecure") == "1" || qm(m, "insecure") == "1" });
    if !qm(m, "alpn").is_empty() {
        t["alpn"] = list(qm(m, "alpn"));
    }
    if !qm(m, "fp").is_empty() {
        t["utls"] = json!({ "enabled": true, "fingerprint": qm(m, "fp") });
    }
    if sec == "reality" {
        t["reality"] = json!({ "enabled": true, "public_key": qm(m, "pbk"), "short_id": qm(m, "sid") });
        if t.get("utls").is_none() {
            t["utls"] = json!({ "enabled": true, "fingerprint": "chrome" });
        }
    }
    t
}

// транспорт; Some(None) — XHTTP, это умеет только Xray / the transport; Some(None) is XHTTP, only Xray can do it
fn transport(m: &Map<String, Value>) -> Option<Option<Value>> {
    let ty = or(or(qm(m, "type"), qm(m, "net")), "tcp");
    let host = qm(m, "host");
    Some(Some(match ty {
        "ws" => clean(json!({ "type": "ws", "path": or(qm(m, "path"), "/"), "headers": if host.is_empty() { Value::Null } else { json!({ "Host": host }) } })),
        "grpc" => json!({ "type": "grpc", "service_name": or(qm(m, "serviceName"), qm(m, "path")) }),
        "http" | "h2" => clean(json!({ "type": "http", "path": or(qm(m, "path"), "/"), "host": if host.is_empty() { Value::Null } else { json!([host]) } })),
        "httpupgrade" => clean(json!({ "type": "httpupgrade", "path": or(qm(m, "path"), "/"), "host": opt(host) })),
        "xhttp" | "splithttp" => return Some(None),
        _ => return None,
    }))
}

fn node(name: &str, proto: &str, server: &str, port: u64, ob: Value, needs_xray: bool, uri: &str) -> Value {
    json!({ "name": or(name, server), "proto": proto, "server": server, "port": port, "outbound": clean(ob), "needsXray": needs_xray, "uri": uri })
}

// одна ссылка → узел / one link → a node
pub fn parse_uri(uri: &str) -> Option<Value> {
    let uri = uri.trim();
    if uri.is_empty() || uri.starts_with('#') {
        return None;
    }
    let lower = uri.to_ascii_lowercase();
    if lower.starts_with("vmess://") {
        let j: Value = serde_json::from_str(&b64(&uri[8..])).ok()?;
        let js = |k: &str| match j.get(k) { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
        let mut m = Map::new();
        for (k, from) in [("type", "net"), ("host", "host"), ("path", "path"), ("security", "tls"), ("sni", "sni"), ("alpn", "alpn"), ("fp", "fp"), ("serviceName", "path")] {
            m.insert(k.into(), json!(js(from)));
        }
        let tr = transport(&m);
        let xray = matches!(tr, Some(None));
        let port: u64 = js("port").parse().unwrap_or(0);
        let ob = json!({ "type": "vmess", "server": js("add"), "server_port": port, "uuid": js("id"),
            "alter_id": js("aid").parse::<u64>().unwrap_or(0), "security": or(&js("scy"), "auto"),
            "tls": tls(&m, ""), "transport": tr.flatten() });
        return Some(node(&js("ps"), "vmess", &js("add"), port, ob, xray, uri));
    }
    if lower.starts_with("ss://") {
        // ss://base64(method:pass)@host:port#name  или / or  ss://base64(method:pass@host:port)#name
        let mut p = split(uri)?;
        let (method, pass);
        if p.port > 0 {
            let u = if p.user.contains(':') { p.user.clone() } else { b64(&p.user) };
            let (m, pw) = u.split_once(':')?;
            method = m.to_string();
            pass = pw.to_string();
        } else {
            let all = b64(uri[5..].split('#').next().unwrap_or(""));
            let (mp, hp) = all.rsplit_once('@')?;
            let (m, pw) = mp.split_once(':')?;
            let (h, port) = hp.rsplit_once(':')?;
            method = m.to_string();
            pass = pw.to_string();
            p.host = h.to_string();
            p.port = port.parse().ok()?;
        }
        let ob = json!({ "type": "shadowsocks", "server": p.host, "server_port": p.port, "method": method, "password": pass });
        return Some(node(&p.name, "ss", &p.host, p.port as u64, ob, false, uri));
    }
    let p = split(uri)?;
    if p.host.is_empty() {
        return None;
    }
    let port = p.port as u64;
    let mut xray = false;
    let ob = match p.scheme.as_str() {
        "vless" | "trojan" => {
            let tr = transport(&p.q);
            xray = matches!(tr, Some(None));
            let mut ob = if p.scheme == "vless" {
                json!({ "type": "vless", "server": p.host, "server_port": port, "uuid": p.user, "flow": opt(q(&p, "flow")) })
            } else {
                json!({ "type": "trojan", "server": p.host, "server_port": port, "password": p.user })
            };
            ob["tls"] = tls(&p.q, if p.scheme == "trojan" { "tls" } else { "" });
            if let Some(Some(t)) = tr {
                ob["transport"] = t;
            }
            if !q(&p, "packetEncoding").is_empty() || p.scheme == "vless" {
                ob["packet_encoding"] = json!(or(q(&p, "packetEncoding"), "xudp"));
            }
            ob
        }
        "hysteria2" | "hy2" => {
            let mut ob = json!({ "type": "hysteria2", "server": p.host, "server_port": port, "password": p.user,
                "tls": { "enabled": true, "server_name": or(q(&p, "sni"), &p.host), "insecure": q(&p, "insecure") == "1", "alpn": list(q(&p, "alpn")) } });
            if !q(&p, "obfs").is_empty() {
                ob["obfs"] = json!({ "type": q(&p, "obfs"), "password": q(&p, "obfs-password") });
            }
            if !q(&p, "mport").is_empty() {
                ob["server_ports"] = json!(q(&p, "mport").split(',').map(|x| x.replacen('-', ":", 1)).collect::<Vec<_>>());
            }
            ob
        }
        "hysteria" => {
            let num = |a: &str, b: &str, d: u64| q(&p, a).parse().or_else(|_| q(&p, b).parse()).unwrap_or(d);
            let mut ob = json!({ "type": "hysteria", "server": p.host, "server_port": port, "auth_str": opt(or(q(&p, "auth"), &p.user)),
                "up_mbps": num("upmbps", "up", 50), "down_mbps": num("downmbps", "down", 100), "obfs": opt(or(q(&p, "obfsParam"), q(&p, "obfs"))),
                "tls": { "enabled": true, "server_name": or(or(q(&p, "peer"), q(&p, "sni")), &p.host), "insecure": q(&p, "insecure") == "1",
                         "alpn": json!(or(q(&p, "alpn"), "hysteria").split(',').collect::<Vec<_>>()) } });
            if !q(&p, "mport").is_empty() {
                ob["server_ports"] = json!(q(&p, "mport").split(',').map(|x| x.replacen('-', ":", 1)).collect::<Vec<_>>());
            }
            ob
        }
        "tuic" => {
            let (uuid, pass) = p.user.split_once(':').unwrap_or((&p.user, ""));
            json!({ "type": "tuic", "server": p.host, "server_port": port, "uuid": uuid, "password": pass,
                "congestion_control": or(q(&p, "congestion_control"), "bbr"),
                "tls": { "enabled": true, "server_name": or(q(&p, "sni"), &p.host), "insecure": q(&p, "allow_insecure") == "1" || q(&p, "insecure") == "1",
                         "alpn": json!(or(q(&p, "alpn"), "h3").split(',').collect::<Vec<_>>()) } })
        }
        "socks" | "socks5" | "http" | "https" => {
            // логин и пароль иногда в base64 / the login and password are sometimes base64
            let mut u = p.user.clone();
            if !u.is_empty() && !u.contains(':') {
                let d = b64(&u);
                if d.contains(':') {
                    u = d;
                }
            }
            let http = p.scheme.starts_with("http");
            let (user, pass) = match u.split_once(':') { Some((a, b)) => (opt(a), json!(b)), None => (opt(&u), Value::Null) };
            let sport = if port > 0 { port } else if http { 8080 } else { 1080 };
            let mut ob = json!({ "type": if http { "http" } else { "socks" }, "server": p.host, "server_port": sport, "username": user, "password": pass });
            if !http {
                ob["version"] = json!("5");
            }
            if p.scheme == "https" {
                ob["tls"] = json!({ "enabled": true, "server_name": or(q(&p, "sni"), &p.host), "insecure": q(&p, "insecure") == "1" });
            }
            return Some(node(&p.name, if http { "http" } else { "socks" }, &p.host, sport, ob, false, uri));
        }
        _ => return None,
    };
    let proto = if p.scheme == "hy2" { "hysteria2" } else { p.scheme.as_str() };
    Some(node(&p.name, proto, &p.host, port, ob, xray, uri))
}

// JSON sing-box: выходы с адресом сервера / sing-box JSON: the outbounds that have a server address
fn from_sing_box(j: &Value) -> Vec<Value> {
    let skip = ["direct", "block", "dns", "selector", "urltest"];
    j.get("outbounds").and_then(Value::as_array).into_iter().flatten()
        .filter(|o| truthy(o.get("server")) && !skip.contains(&o.get("type").and_then(Value::as_str).unwrap_or("")))
        .map(|o| {
            let server = o.get("server").cloned().unwrap_or(json!(""));
            let name = o.get("tag").filter(|t| truthy(Some(t))).cloned().unwrap_or_else(|| server.clone());
            let mut ob = o.clone();
            if let Some(m) = ob.as_object_mut() {
                m.remove("tag");
                m.remove("detour");
            }
            json!({ "name": name, "proto": o.get("type").cloned().unwrap_or(json!("")), "server": server,
                    "port": o.get("server_port").filter(|p| truthy(Some(p))).cloned().unwrap_or(json!(0)),
                    "outbound": ob, "needsXray": false, "uri": "" })
        })
        .collect()
}

// ─── как в JS: правдивость, строка, parseInt / as in JS: truthiness, string, parseInt ───
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

fn jstr(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn parse_int(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().map(|f| f.trunc() as i64).unwrap_or(0),
        Some(Value::String(s)) => {
            let t = s.trim();
            let (neg, d) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t) };
            let digits: String = d.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<i64>().map(|x| if neg { -x } else { x }).unwrap_or(0)
        }
        _ => 0,
    }
}

fn or_def(s: String, d: &str) -> String {
    if s.is_empty() { d.to_string() } else { s }
}

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    v.get(k).unwrap_or(&NULL)
}

// ─── JSON Xray (подписки Happ / v2rayNG): каждый конфиг — сервер, название — remarks. Как в Exclave, выход переводится в
// «родной» формат sing-box; через Xray остаются только узлы, которые sing-box не умеет ───
// ─── Xray JSON (Happ / v2rayNG subscriptions): each config is a server, the name is remarks. As in Exclave, the outbound
// is converted to sing-box's "native" format; only nodes sing-box can't do stay on Xray ───
const XRAY_PROXY: [&str; 8] = ["vless", "vmess", "trojan", "shadowsocks", "socks", "http", "hysteria", "hysteria2"];

fn from_xray_json(list: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for c in list.iter().filter(|c| c.is_object()) {
        for ob in c.get("outbounds").and_then(Value::as_array).into_iter().flatten() {
            let proto = jstr(ob.get("protocol")).to_lowercase();
            if !XRAY_PROXY.contains(&proto.as_str()) {
                continue;
            }
            let name = [c.get("remarks"), c.get("name"), ob.get("tag")].into_iter().find(|v| truthy(*v)).flatten().cloned().unwrap_or_else(|| json!(proto));
            if let Some(mut n) = xray_to_sing_box(ob) {
                n["name"] = name;
                n["xray"] = ob.clone();
                out.push(n);
                break;
            }
            // sing-box не умеет — оставляем Xray / sing-box can't do it: keep Xray
            let st = get(ob, "settings");
            let v = st.get("vnext").or(st.get("servers")).and_then(Value::as_array).and_then(|a| a.first()).unwrap_or(st);
            let net = { let n = jstr(get(ob, "streamSettings").get("network")).to_lowercase(); if n.is_empty() { String::from("tcp") } else { n } };
            out.push(json!({ "name": name, "proto": format!("{proto}/{net}"), "server": jstr(v.get("address")), "port": parse_int(v.get("port")),
                             "needsXray": true, "xray": ob, "uri": "" }));
            break;
        }
    }
    out
}

// диапазон портов Xray («20000-30000», «443,8443», число) → server_ports sing-box («20000:30000»)
// Xray port range ("20000-30000", "443,8443", a number) → sing-box server_ports ("20000:30000")
fn xray_ports(p: Option<&Value>) -> Option<Vec<String>> {
    match p {
        None | Some(Value::Null) => None,
        Some(v) => {
            let s = jstr(Some(v));
            if s.is_empty() {
                return None;
            }
            Some(s.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| x.replacen('-', ":", 1)).collect())
        }
    }
}

// Err — sing-box этого не умеет (в JS — false) / Err: sing-box can't do this (false in the JS)
fn xray_tls(ss: &Value) -> Result<Option<Value>, ()> {
    let sec = { let s = jstr(ss.get("security")).to_lowercase(); if s.is_empty() { String::from("none") } else { s } };
    if sec == "tls" || sec == "xtls" || sec == "utls" {
        let utls = get(ss, "utlsSettings");
        let t = ss.get("tlsSettings").filter(|x| truthy(Some(x))).or(ss.get("xtlsSettings").filter(|x| truthy(Some(x))))
            .or(utls.get("tlsConfig").filter(|x| truthy(Some(x)))).cloned().unwrap_or(json!({}));
        let mut o = json!({ "enabled": true, "server_name": jstr(t.get("serverName")), "insecure": truthy(t.get("allowInsecure")) });
        let alpn: Option<Vec<Value>> = match t.get("alpn") {
            Some(Value::Array(a)) => Some(a.clone()),
            v if truthy(v) => Some(jstr(v).split(',').map(|x| json!(x)).collect()),
            _ => None,
        };
        if let Some(a) = alpn.filter(|a| !a.is_empty()) {
            o["alpn"] = json!(a);
        }
        let fp = t.get("fingerprint").filter(|x| truthy(Some(x))).or(utls.get("imitate").filter(|x| truthy(Some(x))));
        if let Some(fp) = fp {
            o["utls"] = json!({ "enabled": true, "fingerprint": fp });
        }
        return Ok(Some(o));
    }
    if sec == "reality" {
        let r = get(ss, "realitySettings");
        if truthy(r.get("mldsa65Verify")) {
            return Err(());
        }
        let fp = { let f = jstr(r.get("fingerprint")); if f.is_empty() { String::from("chrome") } else { f } };
        let pk = { let p = jstr(r.get("publicKey")); if p.is_empty() { jstr(r.get("password")) } else { p } };
        return Ok(Some(json!({ "enabled": true, "server_name": jstr(r.get("serverName")),
            "utls": { "enabled": true, "fingerprint": fp },
            "reality": { "enabled": true, "public_key": pk, "short_id": jstr(r.get("shortId")) } })));
    }
    Ok(None)
}

fn xray_transport(ss: &Value) -> Result<Option<Value>, ()> {
    let net = { let n = jstr(ss.get("network")).to_lowercase(); if n.is_empty() { String::from("tcp") } else { n } };
    if get(get(ss, "finalmask"), "tcp").as_array().is_some_and(|a| !a.is_empty()) {
        return Err(());
    }
    let first = |a: &str, b: &str| ss.get(a).filter(|x| truthy(Some(x))).or(ss.get(b).filter(|x| truthy(Some(x)))).cloned().unwrap_or(json!({}));
    match net.as_str() {
        "tcp" | "raw" => {
            let h = get(&first("tcpSettings", "rawSettings"), "header").clone();
            let ty = jstr(h.get("type"));
            if ty.is_empty() || ty == "none" { Ok(None) } else { Err(()) }
        }
        "ws" | "websocket" => {
            let w = get(ss, "wsSettings").clone();
            let mut path = { let p = jstr(w.get("path")); if p.is_empty() { String::from("/") } else { p } };
            let mut ed = 0i64;
            // ?ed=2048 в пути — ранние данные / ?ed=2048 in the path: early data
            if let Some(pos) = path.find("?ed=").or_else(|| path.find("&ed=")) {
                let digits: String = path[pos + 4..].chars().take_while(char::is_ascii_digit).collect();
                if !digits.is_empty() {
                    ed = digits.parse().unwrap_or(0);
                    path = format!("{}{}", &path[..pos], &path[pos + 4 + digits.len()..]);
                    if path.ends_with('?') {
                        path.pop();
                    }
                    if path.is_empty() {
                        path = String::from("/");
                    }
                }
            }
            let headers = get(&w, "headers");
            let host = [w.get("host"), headers.get("Host"), headers.get("host")].into_iter().find(|v| truthy(*v)).flatten().cloned();
            let mut t = json!({ "type": "ws", "path": path });
            if let Some(h) = host {
                t["headers"] = json!({ "Host": h });
            }
            let med = if ed != 0 { json!(ed) } else { w.get("maxEarlyData").cloned().unwrap_or(Value::Null) };
            if truthy(Some(&med)) {
                t["max_early_data"] = med;
                t["early_data_header_name"] = json!("Sec-WebSocket-Protocol");
            }
            Ok(Some(t))
        }
        "grpc" | "gun" => Ok(Some(json!({ "type": "grpc", "service_name": jstr(first("grpcSettings", "gunSettings").get("serviceName")) }))),
        "httpupgrade" => {
            let u = get(ss, "httpupgradeSettings");
            let p = { let p = jstr(u.get("path")); if p.is_empty() { String::from("/") } else { p } };
            Ok(Some(clean(json!({ "type": "httpupgrade", "path": p, "host": u.get("host").filter(|h| truthy(Some(h))).cloned().unwrap_or(Value::Null) }))))
        }
        "http" | "h2" => {
            let u = get(ss, "httpSettings");
            let p = { let p = jstr(u.get("path")); if p.is_empty() { String::from("/") } else { p } };
            let host = match u.get("host") { Some(Value::Array(a)) if !a.is_empty() => json!(a), v if truthy(v) => json!([v]), _ => Value::Null };
            Ok(Some(clean(json!({ "type": "http", "path": p, "host": host }))))
        }
        _ => Err(()), // xhttp, splithttp, kcp, quic…
    }
}

pub(crate) fn xray_to_sing_box(ob: &Value) -> Option<Value> {
    let proto = jstr(ob.get("protocol")).to_lowercase();
    let st = get(ob, "settings");
    let ss = get(ob, "streamSettings");
    // Hysteria 2 из Xray: protocol "hysteria" (version 2) или "hysteria2" / Hysteria 2 from Xray
    if proto == "hysteria" || proto == "hysteria2" {
        let sv = if truthy(st.get("address")) { st.clone() } else { st.get("servers").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(json!({})) };
        if proto == "hysteria" && truthy(st.get("version")) && parse_int(st.get("version")) != 2 {
            return None;
        }
        let hs = get(ss, "hysteriaSettings");
        let h2 = get(ss, "hy2Settings");
        if proto == "hysteria" && truthy(hs.get("version")) && parse_int(hs.get("version")) != 2 {
            return None;
        }
        let port = { let p = parse_int(sv.get("port")); if p == 0 { 443 } else { p } };
        let pass = { let a = jstr(hs.get("auth")); if a.is_empty() { jstr(h2.get("password")) } else { a } };
        let mut o = json!({ "type": "hysteria2", "server": sv.get("address").cloned().unwrap_or(Value::Null), "server_port": port, "password": pass });
        let mut tls = match xray_tls(ss) { Ok(Some(t)) => t, _ => json!({ "enabled": true, "server_name": sv.get("address").cloned().unwrap_or(Value::Null) }) };
        if tls.get("alpn").is_none() {
            tls["alpn"] = json!(["h3"]);
        }
        if let Some(m) = tls.as_object_mut() {
            m.remove("utls");
            m.remove("reality");
        }
        o["tls"] = tls;
        let fm = get(ss, "finalmask");
        let hop = hs.get("udphop").filter(|x| truthy(Some(x))).or(get(fm, "quicParams").get("udphop").filter(|x| truthy(Some(x))));
        let masks: Vec<Value> = get(fm, "udp").as_array().cloned().unwrap_or_default();
        let ty = |m: &Value| jstr(m.get("type"));
        let hop_mask = masks.iter().find(|m| ty(m) == "udphop");
        let obfs_mask = masks.iter().find(|m| ty(m) == "salamander");
        if masks.iter().any(|m| ty(m) != "udphop" && ty(m) != "salamander") {
            return None;
        }
        let ports = if let Some(h) = hop { xray_ports(h.get("ports")) } else if let Some(m) = hop_mask { xray_ports(get(m, "settings").get("remotePorts")) }
                    else if truthy(h2.get("hopPorts")) { xray_ports(h2.get("hopPorts")) } else { None };
        if let Some(p) = ports {
            o["server_ports"] = json!(p);
        }
        let h2o = get(h2, "obfs");
        let obfs_pass = if let Some(m) = obfs_mask { get(m, "settings").get("password").cloned() }
                        else if truthy(Some(h2o)) && jstr(h2o.get("type")) == "salamander" { h2o.get("password").cloned() } else { None };
        if truthy(Some(h2o)) && truthy(h2o.get("type")) && jstr(h2o.get("type")) != "salamander" {
            return None;
        }
        if let Some(pw) = obfs_pass.filter(|p| truthy(Some(p))) {
            o["obfs"] = json!({ "type": "salamander", "password": pw });
        }
        if !truthy(o.get("server")) {
            return None;
        }
        let (server, port) = (o["server"].clone(), o["server_port"].clone());
        return Some(json!({ "proto": "hysteria2", "server": server, "port": port, "outbound": clean(o), "needsXray": false, "uri": "" }));
    }
    let v = st.get("vnext").or(st.get("servers")).and_then(Value::as_array).and_then(|a| a.first()).unwrap_or(st);
    let u = v.get("users").and_then(Value::as_array).and_then(|a| a.first()).unwrap_or(v);
    let server = v.get("address").cloned().unwrap_or(Value::Null);
    let port = parse_int(v.get("port"));
    if !truthy(Some(&server)) || port == 0 {
        return None;
    }
    let tls = xray_tls(ss).ok()?;
    let tr = xray_transport(ss).ok()?;
    let or_v = |a: Option<&Value>, b: Option<&Value>| a.filter(|x| truthy(Some(x))).or(b).cloned().unwrap_or(Value::Null);
    let opt_v = |a: Option<&Value>| a.filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null);
    let mut o = match proto.as_str() {
        "vless" => {
            let flow = jstr(u.get("flow"));
            if !flow.is_empty() && flow != "xtls-rprx-vision" {
                return None;
            }
            if truthy(u.get("encryption")) && jstr(u.get("encryption")) != "none" {
                return None;
            }
            json!({ "type": "vless", "server": server, "server_port": port, "uuid": u.get("id").cloned().unwrap_or(Value::Null),
                    "flow": if flow.is_empty() { Value::Null } else { json!(flow) }, "packet_encoding": "xudp" })
        }
        "vmess" => json!({ "type": "vmess", "server": server, "server_port": port, "uuid": u.get("id").cloned().unwrap_or(Value::Null),
                           "alter_id": parse_int(u.get("alterId")), "security": or_def(jstr(u.get("security")), "auto") }),
        "trojan" => json!({ "type": "trojan", "server": server, "server_port": port, "password": or_v(u.get("password"), v.get("password")) }),
        "shadowsocks" => json!({ "type": "shadowsocks", "server": server, "server_port": port, "method": or_v(u.get("method"), v.get("method")),
                                 "password": or_v(u.get("password"), v.get("password")) }),
        "socks" | "http" => json!({ "type": proto, "server": server, "server_port": port, "username": opt_v(u.get("user")), "password": opt_v(u.get("pass")) }),
        _ => return None,
    };
    if let Some(mut t) = tls {
        if !truthy(t.get("server_name")) && t.get("reality").is_none() {
            t["server_name"] = server.clone();
        }
        o["tls"] = t;
    }
    if let Some(t) = tr {
        o["transport"] = t;
    }
    Some(json!({ "proto": proto, "server": server, "port": port, "outbound": clean(o), "needsXray": false, "uri": "" }))
}

// ─── YAML Clash/Mihomo: только раздел proxies (и «- {…}» в одну строку, и блоками с вложенными опциями) ───
// ─── Clash/Mihomo YAML: only the proxies section (both one-line "- {…}" and blocks with nested options) ───
fn yaml_value(v: &str) -> Value {
    let v = v.trim();
    if v.len() >= 2 && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\''))) {
        return json!(v[1..v.len() - 1]);
    }
    if v == "true" {
        return json!(true);
    }
    if v == "false" {
        return json!(false);
    }
    let num = { let d = v.strip_prefix('-').unwrap_or(v); !d.is_empty() && d.split_once('.').map_or(d.chars().all(|c| c.is_ascii_digit()), |(a, b)| !a.is_empty() && !b.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit())) };
    if num {
        if let Ok(f) = v.parse::<f64>() {
            return if f.fract() == 0.0 && f.abs() < 9.0e15 { json!(f as i64) } else { json!(f) };
        }
    }
    if v.starts_with('[') && v.ends_with(']') {
        return json!(v[1..v.len() - 1].split(',').map(yaml_value).filter(|x| x != &json!("")).collect::<Vec<_>>());
    }
    if v.starts_with('{') && v.ends_with('}') {
        return flow_map(v);
    }
    json!(v)
}

fn unquote_key(k: &str) -> String {
    let k = k.trim();
    let k = k.strip_prefix(['"', '\'']).unwrap_or(k);
    k.strip_suffix(['"', '\'']).unwrap_or(k).to_string()
}

fn flow_map(v: &str) -> Value {
    let body = v.trim();
    let body = &body[1..body.len().saturating_sub(1).max(1)];
    let (mut depth, mut cur, mut parts) = (0i32, String::new(), Vec::new());
    for ch in body.chars() {
        if ch == '{' || ch == '[' {
            depth += 1;
        }
        if ch == '}' || ch == ']' {
            depth -= 1;
        }
        if ch == ',' && depth == 0 {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    let mut o = Map::new();
    for p in parts {
        if let Some(i) = p.find(':').filter(|i| *i > 0) {
            o.insert(unquote_key(&p[..i]), yaml_value(&p[i + 1..]));
        }
    }
    Value::Object(o)
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

fn from_clash(text: &str) -> Vec<Value> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| { let t = l.trim_start(); t.strip_prefix("proxies").is_some_and(|r| r.trim_start().starts_with(':')) }) else { return Vec::new() };
    let base = indent(lines[start]);
    let mut out: Vec<Value> = Vec::new();
    let mut cur: Option<Value> = None;
    // путь к вложенному объекту и его отступ / the path to a nested object and its indent
    let mut stack: Vec<(usize, Vec<String>)> = Vec::new();
    fn at<'a>(root: &'a mut Value, path: &[String]) -> &'a mut Value {
        path.iter().fold(root, |v, k| &mut v[k.as_str()])
    }
    for l in &lines[start + 1..] {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let ind = indent(l);
        if ind <= base && !t.starts_with('-') {
            break;
        }
        if let Some(rest) = t.strip_prefix("- ") {
            if let Some(c) = cur.take() {
                out.push(c);
            }
            let rest = rest.trim();
            if rest.starts_with('{') {
                cur = Some(flow_map(rest));
                stack.clear();
                continue;
            }
            let mut obj = json!({});
            stack = vec![(ind + 2, Vec::new())];
            if let Some(k) = rest.find(':').filter(|k| *k > 0) {
                let (key, val) = (rest[..k].trim().to_string(), &rest[k + 1..]);
                if !val.trim().is_empty() {
                    obj[key.as_str()] = yaml_value(val);
                } else {
                    obj[key.as_str()] = json!({});
                    stack.push((ind + 4, vec![key]));
                }
            }
            cur = Some(obj);
            continue;
        }
        let Some(c) = cur.as_mut() else { continue };
        while stack.len() > 1 && ind < stack.last().map(|s| s.0).unwrap_or(0) {
            stack.pop();
        }
        let Some(k) = t.find(':').filter(|k| *k > 0) else { continue };
        let (key, val) = (unquote_key(&t[..k]), &t[k + 1..]);
        let path = stack.last().map(|s| s.1.clone()).unwrap_or_default();
        let target = at(c, &path);
        if !val.trim().is_empty() {
            target[key.as_str()] = yaml_value(val);
        } else {
            target[key.as_str()] = json!({});
            let mut np = path.clone();
            np.push(key);
            stack.push((ind + 2, np));
        }
    }
    if let Some(c) = cur {
        out.push(c);
    }
    out.iter().filter_map(clash_node).collect()
}

fn clash_node(c: &Value) -> Option<Value> {
    let ty = jstr(c.get("type")).to_lowercase();
    let server = c.get("server").cloned().unwrap_or(Value::Null);
    let port = parse_int(c.get("port"));
    if !truthy(Some(&server)) || port == 0 {
        return None;
    }
    let reality = c.get("reality-opts").filter(|x| truthy(Some(x)));
    let tls_on = c.get("tls") == Some(&json!(true)) || ["trojan", "hysteria2", "tuic"].contains(&ty.as_str()) || reality.is_some();
    let mut t = if tls_on {
        let sn = [c.get("servername"), c.get("sni")].into_iter().find(|v| truthy(*v)).flatten().cloned().unwrap_or_else(|| server.clone());
        Some(json!({ "enabled": true, "server_name": sn, "insecure": truthy(c.get("skip-cert-verify")) }))
    } else { None };
    if let Some(t) = t.as_mut() {
        if truthy(c.get("alpn")) {
            t["alpn"] = match c.get("alpn") { Some(Value::Array(a)) => json!(a), Some(v) => json!([v]), None => Value::Null };
        }
        if truthy(c.get("client-fingerprint")) {
            t["utls"] = json!({ "enabled": true, "fingerprint": c["client-fingerprint"] });
        }
        if let Some(r) = reality {
            t["reality"] = json!({ "enabled": true, "public_key": jstr(r.get("public-key")), "short_id": jstr(r.get("short-id")) });
            if t.get("utls").is_none() {
                t["utls"] = json!({ "enabled": true, "fingerprint": "chrome" });
            }
        }
    }
    let net = jstr(c.get("network"));
    let tr = match net.as_str() {
        "ws" => {
            let w = get(c, "ws-opts");
            let p = { let p = jstr(w.get("path")); if p.is_empty() { String::from("/") } else { p } };
            Some(clean(json!({ "type": "ws", "path": p, "headers": w.get("headers").filter(|h| truthy(Some(h))).cloned().unwrap_or(Value::Null) })))
        }
        "grpc" => Some(json!({ "type": "grpc", "service_name": jstr(get(c, "grpc-opts").get("grpc-service-name")) })),
        "h2" | "http" => {
            let h = c.get("h2-opts").filter(|x| truthy(Some(x))).or(c.get("http-opts").filter(|x| truthy(Some(x)))).cloned().unwrap_or(json!({}));
            let p = match h.get("path") { Some(Value::Array(a)) => a.first().cloned().unwrap_or(json!("/")), v if truthy(v) => v.cloned().unwrap_or(json!("/")), _ => json!("/") };
            let host = match h.get("host") { Some(Value::Array(a)) => json!(a), v if truthy(v) => json!([v]), _ => Value::Null };
            Some(clean(json!({ "type": "http", "path": p, "host": host })))
        }
        _ => None,
    };
    let t = t.unwrap_or(Value::Null);
    let tr = tr.unwrap_or(Value::Null);
    let ob = match ty.as_str() {
        "ss" => json!({ "type": "shadowsocks", "server": server, "server_port": port, "method": c.get("cipher").cloned().unwrap_or(Value::Null), "password": jstr(c.get("password")) }),
        "vmess" => json!({ "type": "vmess", "server": server, "server_port": port, "uuid": c.get("uuid").cloned().unwrap_or(Value::Null),
                           "alter_id": parse_int(c.get("alterId")), "security": or_def(jstr(c.get("cipher")), "auto"), "tls": t, "transport": tr }),
        "vless" => json!({ "type": "vless", "server": server, "server_port": port, "uuid": c.get("uuid").cloned().unwrap_or(Value::Null),
                           "flow": c.get("flow").filter(|f| truthy(Some(f))).cloned().unwrap_or(Value::Null), "tls": t, "transport": tr, "packet_encoding": "xudp" }),
        "trojan" => json!({ "type": "trojan", "server": server, "server_port": port, "password": jstr(c.get("password")), "tls": t, "transport": tr }),
        "hysteria2" => {
            let pw = { let p = jstr(c.get("password")); if p.is_empty() { jstr(c.get("auth")) } else { p } };
            let mut o = json!({ "type": "hysteria2", "server": server, "server_port": port, "password": pw, "tls": t });
            if truthy(c.get("obfs")) {
                o["obfs"] = json!({ "type": c["obfs"], "password": jstr(c.get("obfs-password")) });
            }
            o
        }
        "tuic" => json!({ "type": "tuic", "server": server, "server_port": port, "uuid": c.get("uuid").cloned().unwrap_or(Value::Null), "password": jstr(c.get("password")),
                          "congestion_control": or_def(jstr(c.get("congestion-controller")), "bbr"), "tls": t }),
        _ => return None,
    };
    let name = c.get("name").filter(|n| truthy(Some(n))).cloned().unwrap_or_else(|| server.clone());
    Some(json!({ "name": name, "proto": if ty == "ss" { "ss" } else { &ty }, "server": server, "port": port, "outbound": clean(ob), "needsXray": false, "uri": "" }))
}

// что за формат: true — это целый конфиг ядра или один выход (для «своей конфигурации»)
// what format: true means a whole core config or a single outbound (for "custom configuration")
pub enum Custom {
    Full(Value),
    Outbound(Value),
}

pub fn custom(text: &str) -> Option<Custom> {
    let j: Value = serde_json::from_str(text.trim()).ok()?;
    if j.get("outbounds").is_some() || j.get("inbounds").is_some() {
        return Some(Custom::Full(j));
    }
    if j.get("type").and_then(Value::as_str).is_some() {
        return Some(Custom::Outbound(j));
    }
    None
}

// текст (буфер, файл) → узлы: JSON sing-box, ссылки построчно, base64 со ссылками
// text (the clipboard, a file) → nodes: sing-box JSON, links per line, base64 with links
pub fn parse_text(text: &str) -> Vec<Value> {
    let t = text.trim();
    // JSON: sing-box (outbounds с type) или Xray (outbounds с protocol; часто — массив целых конфигов, как у Happ/v2rayNG)
    // JSON: sing-box (outbounds with type) or Xray (outbounds with protocol; often an array of whole configs, as in Happ/v2rayNG)
    if t.starts_with('{') || t.starts_with('[') {
        if let Ok(j) = serde_json::from_str::<Value>(t) {
            let list: Vec<Value> = match j { Value::Array(a) => a, o => vec![o] };
            let xr = list.iter().any(|c| c.get("outbounds").and_then(Value::as_array).is_some_and(|a| a.iter().any(|o| truthy(o.get("protocol")))));
            return if xr { from_xray_json(&list) } else { list.first().map(from_sing_box).unwrap_or_default() };
        }
    }
    if t.lines().any(|l| l.trim_start().strip_prefix("proxies").is_some_and(|r| r.trim_start().starts_with(':'))) {
        return from_clash(t);
    }
    let decoded;
    let body = if t.contains("://") { t } else { decoded = b64(t); decoded.as_str() };
    body.lines().filter_map(parse_uri).collect()
}

// одинаковые узлы (для дедупликации): по виду и выходу без имени / identical nodes (for dedup): by kind and outbound without the name
pub fn node_key(n: &Value) -> String {
    let proto = n.get("proto").and_then(Value::as_str).unwrap_or("");
    match proto {
        "chain" => format!("chain:{}", n.get("hops").map(Value::to_string).unwrap_or_default()),
        "balancer" => format!("balancer:{}:{}", n.get("group").map(Value::to_string).unwrap_or_default(), n.get("refs").map(Value::to_string).unwrap_or_default()),
        "custom" => format!("custom:{}", n.get("config").or(n.get("outbound")).map(Value::to_string).unwrap_or_default()),
        _ => {
            let mut o = n.get("outbound").cloned().unwrap_or(json!({}));
            if let Some(m) = o.as_object_mut() {
                m.remove("tag");
            }
            format!("{proto}|{o}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // выдуманные ссылки, без настоящих серверов и ключей / made-up links, no real servers or keys
    #[test]
    fn vless_reality() {
        let n = parse_uri("vless://00000000-0000-0000-0000-000000000000@example.invalid:443?security=reality&sni=sni.invalid&pbk=KEY&sid=ab&fp=chrome&type=grpc&serviceName=g&flow=xtls-rprx-vision#%D1%82%D0%B5%D1%81%D1%82").unwrap();
        assert_eq!(n["name"], "тест");
        assert_eq!(n["outbound"]["tls"]["reality"]["public_key"], "KEY");
        assert_eq!(n["outbound"]["transport"]["service_name"], "g");
        assert_eq!(n["outbound"]["packet_encoding"], "xudp");
        assert_eq!(n["needsXray"], false);
    }

    #[test]
    fn xhttp_needs_xray() {
        let n = parse_uri("vless://id@example.invalid:443?type=xhttp&security=tls#x").unwrap();
        assert_eq!(n["needsXray"], true);
        assert!(n["outbound"].get("transport").is_none());
    }

    #[test]
    fn ss_both_forms() {
        let a = parse_uri("ss://YWVzLTI1Ni1nY206cGFzcw@example.invalid:8388#a").unwrap();
        assert_eq!(a["outbound"]["method"], "aes-256-gcm");
        assert_eq!(a["outbound"]["password"], "pass");
        // base64("aes-256-gcm:pass@example.invalid:8388")
        let b = parse_uri("ss://YWVzLTI1Ni1nY206cGFzc0BleGFtcGxlLmludmFsaWQ6ODM4OA#b").unwrap();
        assert_eq!(b["server"], "example.invalid");
        assert_eq!(b["port"], 8388);
    }

    #[test]
    fn vmess_json() {
        // base64 от {"ps":"v","add":"example.invalid","port":"443","id":"x","net":"ws","path":"/p","tls":"tls"}
        let link = "vmess://eyJwcyI6InYiLCJhZGQiOiJleGFtcGxlLmludmFsaWQiLCJwb3J0IjoiNDQzIiwiaWQiOiJ4IiwibmV0Ijoid3MiLCJwYXRoIjoiL3AiLCJ0bHMiOiJ0bHMifQ";
        let n = parse_uri(link).unwrap();
        assert_eq!(n["outbound"]["transport"]["path"], "/p");
        assert_eq!(n["outbound"]["tls"]["enabled"], true);
        assert_eq!(n["port"], 443);
    }

    #[test]
    fn text_lists() {
        let links = "trojan://p@example.invalid:443#a\nhy2://p@example.invalid:8443?sni=s#b\n# комментарий\n";
        assert_eq!(parse_text(links).len(), 2);
        // то же в base64 / the same in base64
        let enc = "dHJvamFuOi8vcEBleGFtcGxlLmludmFsaWQ6NDQzI2EKaHkyOi8vcEBleGFtcGxlLmludmFsaWQ6ODQ0Mz9zbmk9cyNi";
        assert_eq!(parse_text(enc).len(), 2);
        let sb = r#"{"outbounds":[{"type":"trojan","tag":"t","server":"example.invalid","server_port":443,"password":"p"},{"type":"direct","tag":"direct"}]}"#;
        let n = parse_text(sb);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0]["name"], "t");
    }

    #[test]
    fn dedup_key_ignores_names() {
        let a = parse_uri("trojan://p@example.invalid:443#one").unwrap();
        let b = parse_uri("trojan://p@example.invalid:443#two").unwrap();
        assert_eq!(node_key(&a), node_key(&b));
    }

    #[test]
    fn xray_json_native_and_fallback() {
        let j = r#"[{"remarks":"a","outbounds":[{"protocol":"vless","settings":{"vnext":[{"address":"a.invalid","port":443,"users":[{"id":"u","flow":"xtls-rprx-vision"}]}]},"streamSettings":{"security":"reality","realitySettings":{"publicKey":"PK"}}}]},
                     {"remarks":"b","outbounds":[{"protocol":"vless","settings":{"vnext":[{"address":"b.invalid","port":443,"users":[{"id":"u"}]}]},"streamSettings":{"network":"xhttp"}}]}]"#;
        let n = parse_text(j);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0]["outbound"]["tls"]["reality"]["public_key"], "PK");
        assert_eq!(n[0]["needsXray"], false);
        assert_eq!(n[1]["needsXray"], true);
        assert_eq!(n[1]["proto"], "vless/xhttp");
    }

    #[test]
    fn clash_blocks_and_flow_maps() {
        let y = "proxies:\n  - {name: a, type: ss, server: a.invalid, port: 8388, cipher: aes-256-gcm, password: p}\n  - name: b\n    type: trojan\n    server: b.invalid\n    port: 443\n    password: q\n    network: ws\n    ws-opts:\n      path: /w\nrules:\n  - MATCH,DIRECT\n";
        let n = parse_text(y);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0]["outbound"]["method"], "aes-256-gcm");
        assert_eq!(n[1]["outbound"]["transport"]["path"], "/w");
        assert_eq!(n[1]["outbound"]["tls"]["server_name"], "b.invalid");
    }

}
