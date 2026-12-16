// сборка конфигов ядра для VPN: sing-box (основное ядро), временный sing-box для проверки пинга и Xray для узлов, которые
// sing-box не умеет. Перенесено из VpnParse.js старого шелла один в один, чтобы серверы, подписки и цепочки из
// ~/.config/prismshell-vpn/state.json работали одинаково в обоих шеллах. Новое — балансировщик (как в Exclave).
// Чистые функции без состояния: на вход узел и настройки, на выход JSON — поэтому они проверяются тестами внизу файла.
// building the core configs for the VPN: sing-box (the main core), a temporary sing-box for ping checks and Xray for nodes
// sing-box can't do. Ported from the old shell's VpnParse.js one to one, so servers, subscriptions and chains from
// ~/.config/prismshell-vpn/state.json work the same in both shells. New: the balancer (as in Exclave).
// Pure functions with no state: a node and settings in, JSON out, so the tests at the bottom of the file check them.
//
// Узел — объект JSON из state.json: { name, proto, server, port, outbound (выход sing-box), needsXray, uri, xray, hops… }.
// proto = "chain" — цепочка: hops — выходы по порядку (первый — вход, последний — выход в интернет).
// proto = "balancer" — балансировщик: members — уже найденные выходы участников (их подставляет vpn.rs), strategy —
// leastPing / random / leastLoad. У sing-box есть только urltest — это и есть «наименьший пинг»: он сам меряет задержку
// и переключается на самый быстрый. random, roundRobin и leastLoad есть только в Xray (на нём и ядро Exclave): для них
// балансировщиком работает Xray (build_xray_config), а sing-box ходит в него через локальный socks, как к узлам XHTTP.
// A node is a JSON object from state.json: { name, proto, server, port, outbound (a sing-box outbound), needsXray, uri, xray,
// hops… }. proto = "chain": hops are outbounds in order (the first is the entry, the last the exit to the internet).
// proto = "balancer": members are the members' outbounds already found (vpn.rs fills them in), strategy is leastPing / random
// / leastLoad. sing-box only has urltest, which is exactly "least ping": it measures latency itself and switches to the
// fastest. random, roundRobin and leastLoad exist only in Xray (Exclave's core is built on it): for those Xray is the
// balancer (build_xray_config) and sing-box reaches it over a local socks, as it does for XHTTP nodes.

use serde_json::{Map, Value, json};

const GEOSITE: &str = "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-";
const GEOIP: &str = "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-";
pub const TEST_URL: &str = "https://www.google.com/generate_204";

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn b(v: &Value, k: &str, def: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(def)
}

// объект с добавленными полями (как Object.assign) / an object with fields added (like Object.assign)
fn with(base: &Value, extra: Value) -> Value {
    let mut m = base.as_object().cloned().unwrap_or_default();
    if let Value::Object(e) = extra {
        for (k, v) in e {
            m.insert(k, v);
        }
    }
    Value::Object(m)
}

// ─── разбор ссылки на части (нужен Xray-конфигу из ссылки; разбор подписок — в vpnparse.rs) ───
// ─── splitting a link into parts (the Xray config from a link needs it; subscription parsing is in vpnparse.rs) ───

pub fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

pub fn query(q: &str) -> Map<String, Value> {
    let mut o = Map::new();
    for kv in q.split('&').filter(|x| !x.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        o.insert(dec(k), Value::String(dec(v)));
    }
    o
}

pub struct Parts {
    pub scheme: String,
    pub user: String,
    pub host: String,
    pub port: u16,
    pub q: Map<String, Value>,
    #[allow(dead_code)] // имя из ссылки — для разбора подписок (vpnparse.rs) / the name from a link, for subscription parsing
    pub name: String,
}

// user@host:port?query#name → части / user@host:port?query#name → parts
pub fn split(uri: &str) -> Option<Parts> {
    let (scheme, rest) = uri.split_once("://")?;
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let (rest, name) = match rest.split_once('#') { Some((r, n)) => (r, dec(n)), None => (rest, String::new()) };
    let (rest, q) = match rest.split_once('?') { Some((r, q)) => (r, q), None => (rest, "") };
    let rest = rest.trim_end_matches('/');
    let (user, hostport) = match rest.rfind('@') { Some(i) => (&rest[..i], &rest[i + 1..]), None => ("", rest) };
    let (mut host, mut port) = (hostport.to_string(), 0u16);
    if let Some(h) = hostport.strip_prefix('[') {
        if let Some((h, p)) = h.split_once("]:") {
            if let Ok(p) = p.parse() {
                host = h.to_string();
                port = p;
            }
        }
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        if let Ok(p) = p.parse() {
            host = h.to_string();
            port = p;
        }
    }
    Some(Parts { scheme: scheme.to_lowercase(), user: dec(user), host, port, q: query(q), name })
}

// ─── DNS и правила / DNS and rules ───

// адрес DNS → сервер sing-box 1.12: tls://1.1.1.1, https://dns.google/dns-query, udp://77.88.8.8, tcp://…, local
// a DNS address → a sing-box 1.12 server: tls://1.1.1.1, https://dns.google/dns-query, udp://77.88.8.8, tcp://…, local
pub fn dns_server(tag: &str, addr: &str, detour: &str) -> Value {
    let addr = addr.trim();
    let mut o = Map::new();
    if addr.is_empty() || addr == "local" {
        o.insert("type".into(), json!("local"));
    } else if let Some((kind, rest)) = addr.split_once("://").filter(|(k, _)| ["tls", "https", "udp", "tcp", "quic", "h3"].contains(k)) {
        let (hostport, path) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "") };
        let (host, port) = match hostport.rsplit_once(':') { Some((h, p)) if p.parse::<u16>().is_ok() => (h, p.parse::<u16>().ok()), _ => (hostport, None) };
        o.insert("type".into(), json!(kind));
        o.insert("server".into(), json!(host));
        if let Some(p) = port {
            o.insert("server_port".into(), json!(p));
        }
        if !path.is_empty() && kind == "https" {
            o.insert("path".into(), json!(path));
        }
    } else {
        o.insert("type".into(), json!("udp"));
        o.insert("server".into(), json!(addr));
    }
    o.insert("tag".into(), json!(tag));
    if !detour.is_empty() && o.get("type").and_then(Value::as_str) != Some("local") {
        o.insert("detour".into(), json!(detour));
    }
    Value::Object(o)
}

fn lines(t: &str) -> Vec<String> {
    t.split(['\n', ',']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && !x.starts_with('#')).collect()
}

// одно наше правило → наборы условий sing-box. Домены, адреса и процессы — отдельными правилами: в одном правиле
// sing-box разные виды условий складываются через «И», а нам нужно «или» (как в Exclave: «эти сайты или эти приложения»)
// one of our rules → sets of sing-box conditions. Domains, addresses and processes are separate rules: within one sing-box
// rule different kinds of conditions are ANDed, and we need OR (as in Exclave: "these sites or these apps")
fn rule_matches(r: &Value, sets: &mut Map<String, Value>) -> Vec<Map<String, Value>> {
    let add = |m: &mut Map<String, Value>, k: &str, v: String| {
        m.entry(k.to_string()).or_insert_with(|| json!([])).as_array_mut().map(|a| a.push(json!(v)));
    };
    let (mut dom, mut ip, mut proc_, mut path) = (Map::new(), Map::new(), Map::new(), Map::new());
    for d in lines(s(r, "domains")) {
        if let Some(n) = d.strip_prefix("geosite:") {
            sets.insert(format!("geosite-{n}"), json!(format!("{GEOSITE}{n}.srs")));
            add(&mut dom, "rule_set", format!("geosite-{n}"));
        } else if let Some(v) = d.strip_prefix("full:").or_else(|| d.strip_prefix("domain:")) {
            add(&mut dom, "domain", v.to_string());
        } else if let Some(v) = d.strip_prefix("keyword:") {
            add(&mut dom, "domain_keyword", v.to_string());
        } else if let Some(v) = d.strip_prefix("regexp:") {
            add(&mut dom, "domain_regex", v.to_string());
        } else {
            add(&mut dom, "domain_suffix", d.trim_start_matches("*.").to_string());
        }
    }
    for a in lines(s(r, "ips")) {
        if let Some(n) = a.strip_prefix("geoip:") {
            sets.insert(format!("geoip-{n}"), json!(format!("{GEOIP}{n}.srs")));
            add(&mut ip, "rule_set", format!("geoip-{n}"));
        } else {
            let cidr = if a.contains('/') { a } else if a.contains(':') { format!("{a}/128") } else { format!("{a}/32") };
            add(&mut ip, "ip_cidr", cidr);
        }
    }
    for p in lines(s(r, "processes")) {
        if p.contains('/') { add(&mut path, "process_path", p) } else { add(&mut proc_, "process_name", p) }
    }
    [dom, ip, proc_, path].into_iter().filter(|m| !m.is_empty()).collect()
}

// ─── основной конфиг / the main config ───

pub struct Opts<'a> {
    pub tun: bool,
    pub port: u16,
    pub xray_port: u16,
    pub rules: &'a [Value],
    pub o: &'a Value,
}

// выход «proxy» и вспомогательные выходы для узла / the "proxy" outbound and helper outbounds for a node
fn proxy_outbounds(node: &Value, xray_port: u16) -> (Value, Vec<Value>) {
    match s(node, "proto") {
        // цепочка: трафик идёт через первый узел, потом через второй… (у каждого следующего detour = предыдущий)
        // chain: traffic goes through the first node, then the second… (each next one has detour = the previous)
        "chain" => {
            let hops: Vec<Value> = node.get("hops").and_then(Value::as_array).cloned().unwrap_or_default();
            let n = hops.len();
            let extra: Vec<Value> = hops.iter().take(n.saturating_sub(1)).enumerate().map(|(i, h)| {
                let mut e = json!({ "tag": format!("hop{i}") });
                if i > 0 {
                    e["detour"] = json!(format!("hop{}", i - 1));
                }
                with(h, e)
            }).collect();
            let last = hops.last().cloned().unwrap_or_else(|| json!({}));
            let mut e = json!({ "tag": "proxy" });
            if n > 1 {
                e["detour"] = json!(format!("hop{}", n - 2));
            }
            (with(&last, e), extra)
        }
        // балансировщик: участники — отдельные выходы, сверху urltest «proxy», который сам выбирает самый быстрый
        // the balancer: members are separate outbounds, with a urltest "proxy" on top that picks the fastest itself
        // балансировщик на Xray (random, roundRobin, leastLoad): sing-box просто ходит в его socks / a balancer on Xray: sing-box
        // just goes to its socks
        "balancer" if b(node, "viaXray", false) => (json!({ "type": "socks", "tag": "proxy", "server": "127.0.0.1", "server_port": xray_port }), Vec::new()),
        "balancer" => {
            let members: Vec<Value> = node.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
            let extra: Vec<Value> = members.iter().enumerate().map(|(i, m)| with(m, json!({ "tag": format!("m{i}") }))).collect();
            let tags: Vec<String> = (0..extra.len()).map(|i| format!("m{i}")).collect();
            let url = { let u = s(node, "url"); if u.is_empty() { TEST_URL } else { u } };
            let interval = node.get("interval").and_then(Value::as_u64).unwrap_or(180);
            let proxy = json!({
                "type": "urltest", "tag": "proxy", "outbounds": tags, "url": url,
                "interval": format!("{interval}s"), "tolerance": node.get("tolerance").and_then(Value::as_u64).unwrap_or(50),
                "interrupt_exist_connections": false,
            });
            (proxy, extra)
        }
        _ if b(node, "needsXray", false) => (json!({ "type": "socks", "tag": "proxy", "server": "127.0.0.1", "server_port": xray_port }), Vec::new()),
        _ => (with(node.get("outbound").unwrap_or(&json!({})), json!({ "tag": "proxy" })), Vec::new()),
    }
}

pub fn build_config(node: &Value, opts: &Opts) -> Value {
    let defaults = json!({ "remoteDns": "tcp://1.1.1.1", "directDns": "local", "strategy": "prefer_ipv4", "fakeDns": false,
        "fragment": false, "ipv6": true, "bypassLan": true, "mtu": 9000, "stack": "mixed", "mode": "rule" });
    let o = with(&defaults, opts.o.clone());
    let mode = s(&o, "mode").to_string();
    let (proxy, extra) = proxy_outbounds(node, opts.xray_port);

    let mut inbounds = vec![json!({ "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": opts.port })];
    if opts.tun {
        let addr = if b(&o, "ipv6", true) { json!(["172.19.0.1/30", "fdfe:dcba:9876::1/126"]) } else { json!(["172.19.0.1/30"]) };
        inbounds.push(json!({ "type": "tun", "tag": "tun-in", "interface_name": "prism-tun", "address": addr,
            "mtu": o.get("mtu").cloned().unwrap_or(json!(9000)), "auto_route": true, "strict_route": true, "stack": s(&o, "stack") }));
    }

    // маршруты: сначала служебное, потом твои правила сверху вниз, в конце — режим. Сам Xray должен ходить к серверу
    // напрямую — иначе в режиме TUN его DNS-запрос уходит через прокси, а прокси — это он сам (петля без ошибок в журнале)
    // routes: housekeeping first, then your rules top to bottom, the mode at the end. Xray itself must reach the server
    // directly, otherwise in TUN mode its DNS query goes through the proxy, which is Xray itself (a loop with no errors logged)
    let mut sets = Map::new();
    let mut rules: Vec<Value> = Vec::new();
    if b(node, "needsXray", false) {
        rules.push(json!({ "process_name": ["xray"], "outbound": "direct" }));
    }
    rules.push(json!({ "action": "sniff" }));
    rules.push(json!({ "protocol": "dns", "action": "hijack-dns" }));
    if b(&o, "fragment", false) {
        rules.push(json!({ "action": "route-options", "tls_fragment": true }));
    }
    if b(&o, "bypassLan", true) {
        rules.push(json!({ "ip_is_private": true, "outbound": "direct" }));
    }
    let mut dns_rules: Vec<Value> = Vec::new();
    if mode == "rule" {
        for r in opts.rules.iter().filter(|r| b(r, "on", false)) {
            let out = s(r, "outbound");
            for m in rule_matches(r, &mut sets) {
                let is_domain = ["domain", "domain_suffix", "domain_keyword", "domain_regex"].iter().any(|k| m.contains_key(*k))
                    || m.get("rule_set").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| x.starts_with("geosite-"))));
                let mv = Value::Object(m);
                if out == "block" {
                    rules.push(with(&mv, json!({ "action": "reject" })));
                } else {
                    rules.push(with(&mv, json!({ "outbound": if out == "direct" { "direct" } else { "proxy" } })));
                }
                // домены «обхода» резолвим прямым DNS / "bypass" domains are resolved with the direct DNS
                if out == "direct" && is_domain {
                    dns_rules.push(with(&mv, json!({ "server": "direct" })));
                }
            }
        }
    }
    let direct_dns = s(&o, "directDns").to_string();
    let mut dns_servers = vec![dns_server("remote", s(&o, "remoteDns"), "proxy"), dns_server("direct", &direct_dns, "")];
    if direct_dns != "local" {
        dns_servers.push(json!({ "tag": "local", "type": "local" }));
    }
    let fake = b(&o, "fakeDns", false) && opts.tun;
    if fake {
        dns_servers.push(json!({ "tag": "fakeip", "type": "fakeip", "inet4_range": "198.18.0.0/15", "inet6_range": "fc00::/18" }));
        dns_rules.push(json!({ "query_type": ["A", "AAAA"], "server": "fakeip" }));
    }
    let mut outbounds = vec![proxy];
    outbounds.extend(extra);
    outbounds.push(json!({ "type": "direct", "tag": "direct" }));
    let rule_set: Vec<Value> = sets.iter().map(|(t, u)| json!({ "tag": t, "type": "remote", "format": "binary", "url": u, "download_detour": "direct" })).collect();
    let mut route = json!({
        "rules": rules,
        "final": if mode == "direct" { "direct" } else { "proxy" },
        "auto_detect_interface": true,
        "default_domain_resolver": if direct_dns == "local" { "direct" } else { "local" },
    });
    if !rule_set.is_empty() {
        route["rule_set"] = json!(rule_set);
    }
    let level = { let l = s(&o, "logLevel"); if l.is_empty() { "warn" } else { l } };
    json!({
        "log": { "level": level, "timestamp": true },
        "dns": { "servers": dns_servers, "rules": dns_rules, "final": if mode == "direct" { "direct" } else { "remote" }, "strategy": s(&o, "strategy") },
        "inbounds": inbounds,
        "outbounds": outbounds,
        "route": route,
        "experimental": { "clash_api": { "external_controller": "127.0.0.1:9090" }, "cache_file": { "enabled": true, "store_fakeip": fake } },
    })
}

// конфиг для проверки пинга: все узлы — отдельными выходами n<номер>, без входов и TUN; задержку меряет настоящий запрос
// через каждый узел (API sing-box /proxies/<tag>/delay)
// the ping-check config: every node as a separate outbound n<index>, no inbounds or TUN; latency is measured with a real
// request through each node (sing-box API /proxies/<tag>/delay)
pub fn build_test_config(nodes: &[Value], api_port: u16) -> Value {
    let mut obs: Vec<Value> = nodes.iter().enumerate()
        .filter(|(_, n)| !b(n, "needsXray", false) && !matches!(s(n, "proto"), "chain" | "balancer" | "custom"))
        .filter_map(|(i, n)| n.get("outbound").map(|o| with(o, json!({ "tag": format!("n{i}") }))))
        .collect();
    obs.push(json!({ "type": "direct", "tag": "direct" }));
    json!({
        "log": { "level": "error" },
        "dns": { "servers": [{ "tag": "local", "type": "local" }] },
        "outbounds": obs,
        "route": { "final": "direct", "default_domain_resolver": "local" },
        "experimental": { "clash_api": { "external_controller": format!("127.0.0.1:{api_port}") } },
    })
}

fn xray_level(l: &str) -> &'static str {
    match l {
        "trace" | "debug" => "debug",
        "info" => "info",
        "error" => "error",
        _ => "warning",
    }
}

// ─── Xray ───

// стратегии балансировщика, которые умеет только Xray / balancer strategies only Xray can do
pub fn xray_strategy(node: &Value) -> Option<&'static str> {
    if s(node, "proto") != "balancer" {
        return None;
    }
    match s(node, "strategy") {
        "random" => Some("random"),
        "roundRobin" => Some("roundRobin"),
        "leastLoad" => Some("leastLoad"),
        _ => None,
    }
}

// выход Xray из ссылки vless:// или trojan:// (в том числе XHTTP, которого нет в sing-box) / an Xray outbound from a vless://
// or trojan:// link (XHTTP included, which sing-box lacks)
fn xray_from_uri(uri: &str) -> Option<Value> {
    let p = split(uri)?;
    if p.scheme != "vless" && p.scheme != "trojan" {
        return None;
    }
    let q = |k: &str| p.q.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let net = { let t = q("type"); if t == "splithttp" { String::from("xhttp") } else if t.is_empty() { String::from("tcp") } else { t } };
    let sec = { let t = q("security"); if t.is_empty() { String::from("none") } else { t } };
    let mut stream = json!({ "network": net, "security": sec });
    let or = |v: String, d: &str| if v.is_empty() { d.to_string() } else { v };
    match net.as_str() {
        "xhttp" => stream["xhttpSettings"] = json!({ "path": or(q("path"), "/"), "host": q("host"), "mode": or(q("mode"), "auto") }),
        "ws" => {
            let mut ws = json!({ "path": or(q("path"), "/") });
            if !q("host").is_empty() {
                ws["headers"] = json!({ "Host": q("host") });
            }
            stream["wsSettings"] = ws;
        }
        "grpc" => stream["grpcSettings"] = json!({ "serviceName": q("serviceName") }),
        _ => {}
    }
    if sec == "tls" {
        let mut t = json!({ "serverName": or(q("sni"), &p.host), "fingerprint": or(q("fp"), "chrome") });
        if !q("alpn").is_empty() {
            t["alpn"] = json!(q("alpn").split(',').collect::<Vec<_>>());
        }
        stream["tlsSettings"] = t;
    }
    if sec == "reality" {
        stream["realitySettings"] = json!({ "serverName": q("sni"), "fingerprint": or(q("fp"), "chrome"), "publicKey": q("pbk"), "shortId": q("sid"), "spiderX": q("spx") });
    }
    let mut ob = if p.scheme == "vless" {
        json!({ "protocol": "vless", "settings": { "vnext": [{ "address": p.host, "port": p.port, "users": [{ "id": p.user, "encryption": or(q("encryption"), "none"), "flow": q("flow") }] }] } })
    } else {
        json!({ "protocol": "trojan", "settings": { "servers": [{ "address": p.host, "port": p.port, "password": p.user }] } })
    };
    ob["streamSettings"] = stream;
    Some(ob)
}

// выход sing-box → выход Xray: vless, vmess, trojan, shadowsocks поверх tcp / ws / grpc / http / httpupgrade с TLS или
// Reality. Чего Xray не умеет (hysteria, tuic, wireguard…) или чего тут нет — None, такой сервер в балансировщик не попадёт
// a sing-box outbound → an Xray outbound: vless, vmess, trojan, shadowsocks over tcp / ws / grpc / http / httpupgrade with TLS
// or Reality. What Xray can't do (hysteria, tuic, wireguard…) or what isn't covered here gives None: such a server stays out
// of the balancer
fn sing_box_to_xray(ob: &Value) -> Option<Value> {
    let (addr, port) = (s(ob, "server"), ob.get("server_port").and_then(Value::as_u64)?);
    if addr.is_empty() {
        return None;
    }
    let mut out = match s(ob, "type") {
        "vless" => json!({ "protocol": "vless", "settings": { "vnext": [{ "address": addr, "port": port,
            "users": [{ "id": s(ob, "uuid"), "encryption": "none", "flow": s(ob, "flow") }] }] } }),
        "vmess" => json!({ "protocol": "vmess", "settings": { "vnext": [{ "address": addr, "port": port,
            "users": [{ "id": s(ob, "uuid"), "alterId": ob.get("alter_id").and_then(Value::as_u64).unwrap_or(0),
                        "security": (if s(ob, "security").is_empty() { "auto" } else { s(ob, "security") }) }] }] } }),
        "trojan" => json!({ "protocol": "trojan", "settings": { "servers": [{ "address": addr, "port": port, "password": s(ob, "password") }] } }),
        "shadowsocks" => {
            // плагины (obfs, v2ray-plugin) Xray не умеет / Xray has no plugins (obfs, v2ray-plugin)
            if !s(ob, "plugin").is_empty() {
                return None;
            }
            json!({ "protocol": "shadowsocks", "settings": { "servers": [{ "address": addr, "port": port, "method": s(ob, "method"), "password": s(ob, "password") }] } })
        }
        _ => return None,
    };
    let mut stream = json!({ "network": "tcp", "security": "none" });
    if let Some(tr) = ob.get("transport").filter(|t| t.is_object()) {
        let host1 = || match tr.get("host") {
            Some(Value::String(h)) => h.clone(),
            Some(Value::Array(a)) => a.first().and_then(Value::as_str).unwrap_or("").to_string(),
            _ => String::new(),
        };
        let path = { let p = s(tr, "path"); if p.is_empty() { "/" } else { p } };
        match s(tr, "type") {
            "ws" => {
                let mut ws = json!({ "path": path });
                if let Some(h) = tr.get("headers").and_then(|h| h.get("Host")).and_then(Value::as_str).filter(|h| !h.is_empty()) {
                    ws["headers"] = json!({ "Host": h });
                }
                stream["network"] = json!("ws");
                stream["wsSettings"] = ws;
            }
            "grpc" => {
                stream["network"] = json!("grpc");
                stream["grpcSettings"] = json!({ "serviceName": s(tr, "service_name") });
            }
            "http" => {
                stream["network"] = json!("http");
                let h = host1();
                stream["httpSettings"] = json!({ "path": path, "host": if h.is_empty() { json!([]) } else { json!([h]) } });
            }
            "httpupgrade" => {
                stream["network"] = json!("httpupgrade");
                stream["httpupgradeSettings"] = json!({ "path": path, "host": host1() });
            }
            _ => return None,
        }
    }
    if let Some(tls) = ob.get("tls").filter(|t| b(t, "enabled", false)) {
        let fp = tls.get("utls").map(|u| s(u, "fingerprint")).filter(|f| !f.is_empty());
        let sni = { let n = s(tls, "server_name"); if n.is_empty() { addr } else { n } };
        match tls.get("reality").filter(|r| b(r, "enabled", false)) {
            Some(r) => {
                stream["security"] = json!("reality");
                stream["realitySettings"] = json!({ "serverName": sni, "fingerprint": fp.unwrap_or("chrome"),
                    "publicKey": s(r, "public_key"), "shortId": s(r, "short_id") });
            }
            None => {
                stream["security"] = json!("tls");
                let mut t = json!({ "serverName": sni, "allowInsecure": b(tls, "insecure", false) });
                if let Some(f) = fp {
                    t["fingerprint"] = json!(f);
                }
                if let Some(a) = tls.get("alpn").filter(|a| a.is_array()) {
                    t["alpn"] = a.clone();
                }
                stream["tlsSettings"] = t;
            }
        }
    }
    out["streamSettings"] = stream;
    Some(out)
}

// выход Xray для сервера: готовый (из JSON-подписки), из ссылки или пересчитанный из выхода sing-box / an Xray outbound for a
// server: ready-made (from a JSON subscription), from its link, or converted from the sing-box outbound
pub fn xray_outbound(node: &Value) -> Option<Value> {
    if let Some(x) = node.get("xray").filter(|x| x.is_object()) {
        return Some(x.clone());
    }
    xray_from_uri(s(node, "uri")).or_else(|| node.get("outbound").and_then(sing_box_to_xray))
}

// конфиг Xray: для узлов, которые sing-box не умеет (XHTTP, готовые Xray-выходы из JSON-подписок), — локальный socks → узел;
// для балансировщика со стратегией Xray — локальный socks → балансировщик над участниками (xmembers — их выходы Xray,
// подставляет vpn.rs). random и roundRobin выбирают выход на каждое соединение; leastLoad держит несколько лучших по
// замерам burstObservatory и раскидывает соединения между ними
// the Xray config: for nodes sing-box can't do (XHTTP, ready-made Xray outbounds from JSON subscriptions), a local socks → the
// node; for a balancer with an Xray strategy, a local socks → a balancer over the members (xmembers are their Xray outbounds,
// filled in by vpn.rs). random and roundRobin pick an outbound per connection; leastLoad keeps a few best ones by
// burstObservatory's measurements and spreads connections between them
pub fn build_xray_config(node: &Value, port: u16, level: &str) -> Option<Value> {
    let log = json!({ "loglevel": xray_level(level), "access": if matches!(level, "trace" | "debug") { "" } else { "none" } });
    let inb = json!([{ "tag": "in", "listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": { "udp": true } }]);
    if let Some(strategy) = xray_strategy(node) {
        let members: Vec<Value> = node.get("xmembers").and_then(Value::as_array).cloned().unwrap_or_default();
        if members.is_empty() {
            return None;
        }
        let outbounds: Vec<Value> = members.iter().enumerate().map(|(i, m)| with(m, json!({ "tag": format!("m{i}") }))).collect();
        let url = { let u = s(node, "url"); if u.is_empty() { TEST_URL } else { u } };
        let interval = format!("{}s", node.get("interval").and_then(Value::as_u64).unwrap_or(180));
        let mut strat = json!({ "type": strategy });
        if strategy == "leastLoad" {
            // до двух лучших; сервер медленнее 2 с не берём / up to the two best; a server slower than 2 s isn't taken
            strat["settings"] = json!({ "expected": outbounds.len().min(2), "maxRTT": "2s" });
        }
        let mut cfg = json!({
            "log": log, "inbounds": inb, "outbounds": outbounds,
            "routing": {
                "domainStrategy": "AsIs",
                "balancers": [{ "tag": "bal", "selector": ["m"], "strategy": strat, "fallbackTag": "m0" }],
                "rules": [{ "type": "field", "inboundTag": ["in"], "balancerTag": "bal" }],
            },
        });
        // замеры: leastLoad считает по ним, random и roundRobin благодаря им обходят упавшие серверы / measurements: leastLoad
        // decides by them, random and roundRobin skip dead servers thanks to them
        if strategy == "leastLoad" {
            cfg["burstObservatory"] = json!({ "subjectSelector": ["m"],
                "pingConfig": { "destination": url, "interval": interval, "sampling": 3, "timeout": "5s" } });
        } else {
            cfg["observatory"] = json!({ "subjectSelector": ["m"], "probeUrl": url, "probeInterval": interval, "enableConcurrency": true });
        }
        return Some(cfg);
    }
    let ob = xray_outbound(node)?;
    Some(json!({ "log": log, "inbounds": inb, "outbounds": [with(&ob, json!({ "tag": "out" }))] }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // выдуманные узлы, без настоящих адресов и ключей / made-up nodes, no real addresses or keys
    fn node(name: &str, port: u16) -> Value {
        json!({ "name": name, "proto": "trojan", "server": "example.invalid", "port": port,
                "outbound": { "type": "trojan", "server": "example.invalid", "server_port": port, "password": "x" } })
    }

    fn opts(o: &Value) -> Opts<'_> {
        Opts { tun: true, port: 2080, xray_port: 10808, rules: &[], o }
    }

    #[test]
    fn plain_node_is_the_proxy() {
        let o = json!({});
        let c = build_config(&node("a", 443), &opts(&o));
        assert_eq!(c["outbounds"][0]["tag"], "proxy");
        assert_eq!(c["outbounds"][0]["server_port"], 443);
        assert_eq!(c["inbounds"][1]["type"], "tun");
        assert_eq!(c["route"]["final"], "proxy");
    }

    #[test]
    fn chain_links_hops_by_detour() {
        let o = json!({});
        let n = json!({ "proto": "chain", "hops": [node("a", 1)["outbound"], node("b", 2)["outbound"], node("c", 3)["outbound"]] });
        let c = build_config(&n, &opts(&o));
        assert_eq!(c["outbounds"][0]["tag"], "proxy");
        assert_eq!(c["outbounds"][0]["server_port"], 3);
        assert_eq!(c["outbounds"][0]["detour"], "hop1");
        assert_eq!(c["outbounds"][2]["tag"], "hop1");
        assert_eq!(c["outbounds"][2]["detour"], "hop0");
    }

    #[test]
    fn balancer_is_urltest_over_members() {
        let o = json!({});
        let n = json!({ "proto": "balancer", "strategy": "leastPing", "interval": 120,
                        "members": [node("a", 1)["outbound"], node("b", 2)["outbound"]] });
        let c = build_config(&n, &opts(&o));
        assert_eq!(c["outbounds"][0]["type"], "urltest");
        assert_eq!(c["outbounds"][0]["outbounds"], json!(["m0", "m1"]));
        assert_eq!(c["outbounds"][0]["interval"], "120s");
        assert_eq!(c["outbounds"][1]["tag"], "m0");
    }

    #[test]
    fn rules_split_into_or_groups() {
        let o = json!({});
        let rules = [json!({ "on": true, "outbound": "direct", "domains": "geosite:ru, example.org", "processes": "steam" })];
        let c = build_config(&node("a", 1), &Opts { tun: false, port: 2080, xray_port: 10808, rules: &rules, o: &o });
        let r = c["route"]["rules"].as_array().unwrap();
        assert!(r.iter().any(|x| x["process_name"] == json!(["steam"])));
        assert!(r.iter().any(|x| x["rule_set"] == json!(["geosite-ru"]) && x["domain_suffix"] == json!(["example.org"])));
        assert_eq!(c["route"]["rule_set"][0]["tag"], "geosite-ru");
        assert_eq!(c["dns"]["rules"][0]["server"], "direct");
    }

    #[test]
    fn dns_addresses() {
        assert_eq!(dns_server("r", "https://dns.example/dns-query", "proxy")["path"], "/dns-query");
        assert_eq!(dns_server("r", "tcp://1.1.1.1:53", "proxy")["server_port"], 53);
        assert!(dns_server("d", "local", "proxy").get("detour").is_none());
    }

    #[test]
    fn split_handles_ipv6_and_names() {
        let p = split("vless://id@[2001:db8::1]:443?type=ws&path=%2Fx#%D0%BD%D1%8F").unwrap();
        assert_eq!(p.host, "2001:db8::1");
        assert_eq!(p.port, 443);
        assert_eq!(p.q["path"], "/x");
        assert_eq!(p.name, "ня");
    }

    // выход sing-box → Xray → обратно sing-box: главное сохраняется / a sing-box outbound → Xray → back to sing-box: the
    // essentials survive
    #[test]
    fn sing_box_to_xray_round_trip() {
        let links = [
            "vless://11111111-2222-3333-4444-555555555555@a.example:443?type=ws&security=tls&sni=a.example&host=cdn.example&path=%2Fws&fp=chrome#one",
            "vless://11111111-2222-3333-4444-555555555555@b.example:443?security=reality&sni=www.example.com&pbk=PUBKEY&sid=ab12&fp=firefox&flow=xtls-rprx-vision#two",
            "trojan://secret@c.example:443?type=grpc&security=tls&serviceName=svc&sni=c.example#three",
        ];
        for l in links {
            let n = crate::vpnparse::parse_uri(l).expect("parses");
            let sb = n.get("outbound").expect("outbound");
            let x = sing_box_to_xray(sb).expect("converts");
            let back = crate::vpnparse::xray_to_sing_box(&x).expect("converts back");
            let back = back.get("outbound").cloned().unwrap_or(back);
            for k in ["type", "server", "server_port", "uuid", "password", "flow"] {
                assert_eq!(sb.get(k), back.get(k), "{k} in {l}");
            }
            assert_eq!(sb["tls"]["server_name"], back["tls"]["server_name"], "sni in {l}");
            assert_eq!(sb["tls"]["reality"]["public_key"], back["tls"]["reality"]["public_key"], "reality in {l}");
            assert_eq!(sb["transport"]["type"], back["transport"]["type"], "transport in {l}");
        }
        // чего Xray не умеет — не переводится / what Xray can't do doesn't convert
        assert!(sing_box_to_xray(&json!({ "type": "hysteria2", "server": "h.example", "server_port": 443 })).is_none());
        assert!(sing_box_to_xray(&json!({ "type": "tuic", "server": "t.example", "server_port": 443 })).is_none());
    }

    #[test]
    fn xray_balancer_config() {
        let m = |h: &str| json!({ "protocol": "trojan", "settings": { "servers": [{ "address": h, "port": 443, "password": "p" }] } });
        let mut n = json!({ "proto": "balancer", "strategy": "leastLoad", "interval": 60, "xmembers": [m("a"), m("b"), m("c")], "viaXray": true });
        let c = build_xray_config(&n, 10808, "warn").expect("config");
        assert_eq!(c["outbounds"].as_array().map(Vec::len), Some(3));
        assert_eq!(c["outbounds"][2]["tag"], "m2");
        assert_eq!(c["routing"]["balancers"][0]["strategy"]["type"], "leastLoad");
        assert_eq!(c["routing"]["balancers"][0]["strategy"]["settings"]["expected"], 2);
        assert_eq!(c["routing"]["rules"][0]["balancerTag"], "bal");
        assert_eq!(c["burstObservatory"]["pingConfig"]["interval"], "60s");
        assert!(c.get("observatory").is_none());
        n["strategy"] = json!("random");
        let c = build_xray_config(&n, 10808, "warn").expect("config");
        assert_eq!(c["routing"]["balancers"][0]["strategy"]["type"], "random");
        assert_eq!(c["observatory"]["probeInterval"], "60s");
        // sing-box при этом просто ходит в socks Xray / sing-box then just goes to Xray's socks
        let (proxy, extra) = proxy_outbounds(&n, 10808);
        assert_eq!(proxy["type"], "socks");
        assert!(extra.is_empty());
        // «наименьший пинг» остаётся за sing-box / "least ping" stays with sing-box
        n["strategy"] = json!("leastPing");
        assert!(xray_strategy(&n).is_none());
        // без участников конфига нет / no members, no config
        assert!(build_xray_config(&json!({ "proto": "balancer", "strategy": "random", "xmembers": [] }), 10808, "warn").is_none());
    }
}
