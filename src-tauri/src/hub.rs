//! Lo que rodea a un juego en la ficha: noticias, amigos que juegan, contenido adicional y perfil.
//! Todo se pide solo al abrir la pantalla que lo enseña y se guarda en `hub_cache`; sin conexión
//! se devuelve lo último guardado.

use crate::db::library::now_iso;
use crate::net::Http;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

const API: &str = "https://api.steampowered.com";
const STORE: &str = "https://store.steampowered.com";
const CLAN: &str = "https://clan.fastly.steamstatic.com/images";
const GAP: Duration = Duration::from_millis(200);
const GAP_STORE: Duration = Duration::from_millis(1500);
const CLAN_BASE: u64 = 103_582_791_429_521_408;
const MAX_FRIENDS: usize = 250;

type Res<T> = Result<T, String>;

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

fn json(text: &str) -> Res<Value> {
    serde_json::from_str(text).map_err(|_| "Respuesta inesperada de Steam".to_string())
}

// ---------------------------------------------------------------- caché

fn cached(c: &Connection, key: &str) -> Option<(Value, String)> {
    c.query_row("SELECT json, fetched_at FROM hub_cache WHERE key=?1", [key], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .optional()
        .ok()
        .flatten()
        .and_then(|(j, t)| serde_json::from_str(&j).ok().map(|v| (v, t)))
}

fn store(c: &Connection, key: &str, v: &Value) -> Res<()> {
    c.execute(
        "INSERT INTO hub_cache(key,json,fetched_at) VALUES (?1,?2,?3) ON CONFLICT(key) DO UPDATE SET json=excluded.json, fetched_at=excluded.fetched_at",
        params![key, v.to_string(), now_iso()],
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// Devuelve lo guardado si está fresco; si no, pide. Si la petición falla, sirve lo viejo.
fn cached_or(c: &Connection, key: &str, ttl_hours: i64, fetch: impl FnOnce() -> Res<Value>) -> Res<Value> {
    let old = cached(c, key);
    if let Some((v, t)) = &old
        && crate::steam::is_fresh(t, ttl_hours)
    {
        return Ok(v.clone());
    }
    match fetch() {
        Ok(v) => {
            store(c, key, &v)?;
            Ok(v)
        }
        Err(e) => old.map(|(v, _)| v).ok_or(e),
    }
}

// ---------------------------------------------------------------- noticias

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub gid: String,
    pub title: String,
    pub summary: String,
    /// "broadcast", "patch", "update" o "news".
    pub kind: String,
    pub date: i64,
    pub image: Option<String>,
    pub comments: i64,
    pub likes: i64,
    pub url: String,
}

/// Quita BBCode, imágenes y saltos de línea: deja el texto corrido del anuncio.
fn plain(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let Some(end) = after.find(']') else {
            rest = after;
            break;
        };
        let tag = &after[1..end];
        // El contenido de imágenes y vídeos no es texto.
        let skip = ["img", "previewyoutube", "video"].iter().find(|t| tag == **t || tag.starts_with(&format!("{t} ")) || tag.starts_with(&format!("{t}=")));
        let mut next = &after[end + 1..];
        if let Some(t) = skip
            && let Some(close) = next.find(&format!("[/{t}]"))
        {
            next = &next[close + t.len() + 3..];
        }
        out.push(' ');
        rest = next;
    }
    out.push_str(rest);
    let joined = out.split_whitespace().collect::<Vec<_>>().join(" ").replace("\\[", "[");
    joined.chars().take(320).collect()
}

fn event_image(e: &Value, body: &str) -> Option<String> {
    let clan = e["clan_steamid"].as_str()?.parse::<u64>().ok()?.checked_sub(CLAN_BASE)?;
    let safe = |f: &str| !f.is_empty() && f.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '/' || c == '-') && !f.contains("..");
    let data: Value = e["jsondata"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    if let Some(f) = data["localized_capsule_image"].as_array().and_then(|a| a.iter().find_map(Value::as_str)).filter(|f| safe(f)) {
        return Some(format!("{CLAN}/{clan}/{f}"));
    }
    let start = body.find("{STEAM_CLAN_")?;
    let tail = &body[start..];
    let open = tail.find('}')? + 1;
    let path = tail[open..].split(['[', '"', ' ', '\n']).next()?.trim_start_matches('/');
    safe(path).then(|| format!("{CLAN}/{path}"))
}

pub fn parse_events(v: &Value, appid: u32) -> Vec<Event> {
    let Some(list) = v["events"].as_array() else { return vec![] };
    list.iter()
        .filter_map(|e| {
            let a = &e["announcement_body"];
            let gid = e["gid"].as_str()?.to_string();
            let title = a["headline"].as_str().or_else(|| e["event_name"].as_str())?.to_string();
            let body = a["body"].as_str().unwrap_or("");
            let num = |x: &Value| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
            let kind = match num(&e["event_type"]) {
                11 => "broadcast",
                12 => "patch",
                13 | 14 => "update",
                _ => "news",
            };
            Some(Event {
                url: format!("{STORE}/news/app/{appid}/view/{gid}"),
                summary: plain(body),
                kind: kind.to_string(),
                date: num(&a["posttime"]).max(0),
                image: if kind == "patch" { None } else { event_image(e, body) },
                comments: num(&a["commentcount"]),
                likes: num(&a["voteupcount"]),
                gid,
                title,
            })
        })
        .collect()
}

pub fn events(http: &dyn Http, c: &Connection, appid: u32, lang: &str) -> Res<Vec<Event>> {
    let v = cached_or(c, &format!("events/{appid}"), 6, || {
        let url = format!("{STORE}/events/ajaxgetpartnereventspageable/?clan_accountid=0&appid={appid}&offset=0&count=10&l={}&origin={STORE}", enc(lang));
        let v = json(&http.get(&url, "steam.events", GAP_STORE)?)?;
        serde_json::to_value(parse_events(&v, appid)).map_err(|e| e.to_string())
    })?;
    serde_json::from_value(v).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- amigos

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub avatar: String,
    /// "ingame", "online", "away" u "offline".
    pub state: String,
    pub url: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FriendPlay {
    #[serde(flatten)]
    pub person: Person,
    pub minutes: i64,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Friends {
    /// Han jugado en las últimas dos semanas.
    pub recent: Vec<FriendPlay>,
    pub before: Vec<FriendPlay>,
}

fn parse_person(p: &Value) -> Option<Person> {
    let state = if p["gameid"].as_str().is_some() {
        "ingame"
    } else {
        match p["personastate"].as_i64().unwrap_or(0) {
            0 => "offline",
            3 | 4 => "away",
            _ => "online",
        }
    };
    let https = |s: &str| if s.starts_with("https://") { s.to_string() } else { String::new() };
    Some(Person {
        id: p["steamid"].as_str()?.to_string(),
        name: p["personaname"].as_str().unwrap_or("").to_string(),
        avatar: https(p["avatarmedium"].as_str().unwrap_or("")),
        state: state.to_string(),
        url: https(p["profileurl"].as_str().unwrap_or("")),
    })
}

fn summaries(http: &dyn Http, key: &str, ids: &[String]) -> Res<Vec<Person>> {
    let mut out = vec![];
    for chunk in ids.chunks(100) {
        let url = format!("{API}/ISteamUser/GetPlayerSummaries/v2/?key={}&steamids={}", enc(key), chunk.join(","));
        let v = json(&http.get(&url, "steam.summaries", GAP)?)?;
        if let Some(a) = v["response"]["players"].as_array() {
            out.extend(a.iter().filter_map(parse_person));
        }
    }
    Ok(out)
}

/// Juegos de un amigo: appid → (minutos totales, minutos en dos semanas). Perfil privado = vacío.
fn library_of(http: &dyn Http, c: &Connection, key: &str, friend: &str) -> Res<HashMap<u32, (i64, i64)>> {
    let v = cached_or(c, &format!("friendlib/{friend}"), 24, || {
        let url = format!("{API}/IPlayerService/GetOwnedGames/v1/?key={}&steamid={}&include_played_free_games=1&format=json", enc(key), enc(friend));
        let v = json(&http.get(&url, "steam.friendgames", GAP)?)?;
        let mut map = HashMap::new();
        for g in v["response"]["games"].as_array().into_iter().flatten() {
            let total = g["playtime_forever"].as_i64().unwrap_or(0);
            if let Some(a) = g["appid"].as_u64()
                && total > 0
            {
                map.insert(a as u32, (total, g["playtime_2weeks"].as_i64().unwrap_or(0)));
            }
        }
        serde_json::to_value(map).map_err(|e| e.to_string())
    })?;
    serde_json::from_value(v).map_err(|e| e.to_string())
}

pub fn friends(http: &dyn Http, c: &Connection, key: &str, steamid: &str, appid: u32) -> Res<Friends> {
    let people = cached_or(c, "friends", 1, || {
        let url = format!("{API}/ISteamUser/GetFriendList/v1/?key={}&steamid={}&relationship=friend", enc(key), enc(steamid));
        let v = json(&http.get(&url, "steam.friends", GAP).map_err(|e| {
            if e.contains("401") { "Tu lista de amigos de Steam es privada.".to_string() } else { e }
        })?)?;
        let ids: Vec<String> = v["friendslist"]["friends"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["steamid"].as_str())
            .filter(|s| s.chars().all(|c| c.is_ascii_digit()))
            .take(MAX_FRIENDS)
            .map(String::from)
            .collect();
        serde_json::to_value(summaries(http, key, &ids)?).map_err(|e| e.to_string())
    })?;
    let people: Vec<Person> = serde_json::from_value(people).map_err(|e| e.to_string())?;
    let mut out = Friends::default();
    for p in people {
        let Ok(lib) = library_of(http, c, key, &p.id) else { continue };
        let Some(&(total, recent)) = lib.get(&appid) else { continue };
        let play = FriendPlay { person: p, minutes: total };
        if recent > 0 { out.recent.push(play) } else { out.before.push(play) }
    }
    out.recent.sort_by_key(|f| std::cmp::Reverse(f.minutes));
    out.before.sort_by_key(|f| std::cmp::Reverse(f.minutes));
    Ok(out)
}

/// Cuántos amigos tienen cada juego, con lo que ya esté guardado (sin red).
pub fn friend_counts(c: &Connection) -> Res<HashMap<u32, u32>> {
    let mut st = c.prepare("SELECT json FROM hub_cache WHERE key LIKE 'friendlib/%'").map_err(|e| e.to_string())?;
    let rows = st.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
    let mut out = HashMap::new();
    for j in rows.flatten() {
        if let Ok(m) = serde_json::from_str::<HashMap<u32, (i64, i64)>>(&j) {
            for appid in m.keys() {
                *out.entry(*appid).or_insert(0) += 1;
            }
        }
    }
    Ok(out)
}

pub fn profile(http: &dyn Http, c: &Connection, key: &str, steamid: &str) -> Res<Option<Person>> {
    let v = cached_or(c, &format!("profile/{steamid}"), 24, || {
        serde_json::to_value(summaries(http, key, &[steamid.to_string()])?.into_iter().next()).map_err(|e| e.to_string())
    })?;
    serde_json::from_value(v).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- contenido adicional

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Dlc {
    pub appid: u32,
    pub name: String,
    pub by: String,
    pub image: String,
    pub url: String,
}

fn app_data(http: &dyn Http, appid: u32, lang: &str) -> Res<Value> {
    let url = format!("{STORE}/api/appdetails?appids={appid}&l={}&filters=basic,developers", enc(lang));
    let v = json(&http.get(&url, "steam.appdetails", GAP_STORE)?)?;
    Ok(v[appid.to_string()]["data"].clone())
}

pub fn dlc(http: &dyn Http, c: &Connection, appid: u32, lang: &str) -> Res<Vec<Dlc>> {
    let v = cached_or(c, &format!("dlc/{appid}"), 24 * 30, || {
        let base = app_data(http, appid, lang)?;
        let ids: Vec<u32> = base["dlc"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()).map(|x| x as u32).take(3).collect();
        let mut out = vec![];
        for id in ids {
            let Ok(d) = app_data(http, id, lang) else { continue };
            let Some(name) = d["name"].as_str() else { continue };
            out.push(Dlc {
                appid: id,
                name: name.to_string(),
                by: d["developers"][0].as_str().unwrap_or("").to_string(),
                image: d["header_image"].as_str().filter(|s| s.starts_with("https://")).unwrap_or("").to_string(),
                url: format!("{STORE}/app/{id}"),
            });
        }
        serde_json::to_value(out).map_err(|e| e.to_string())
    })?;
    serde_json::from_value(v).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::fake::Fake;

    #[test]
    fn lee_noticias_con_imagen_y_texto_limpio() {
        let v = serde_json::json!({ "events": [{
            "gid": "9", "clan_steamid": "103582791432902485", "event_type": "11", "event_name": "x", "jsondata": "{}",
            "announcement_body": { "headline": "Final", "posttime": "100", "commentcount": "3", "voteupcount": "7",
                "body": "[img]{STEAM_CLAN_LOC_IMAGE}/3381077/abc.png[/img]\nTwo [b]teams[/b] remain" }
        }]});
        let e = &parse_events(&v, 730)[0];
        assert_eq!(e.image.as_deref(), Some("https://clan.fastly.steamstatic.com/images/3381077/abc.png"));
        assert_eq!((e.summary.as_str(), e.kind.as_str(), e.comments, e.likes), ("Two teams remain", "broadcast", 3, 7));
    }

    #[test]
    fn separa_amigos_recientes_y_sirve_la_cache_sin_red() {
        let c = crate::db::memory();
        let http = Fake::with(&[
            ("GetFriendList", r#"{"friendslist":{"friends":[{"steamid":"1"},{"steamid":"2"}]}}"#),
            ("GetPlayerSummaries", r#"{"response":{"players":[{"steamid":"1","personaname":"A","personastate":1},{"steamid":"2","personaname":"B","personastate":0}]}}"#),
            ("steamid=1", r#"{"response":{"games":[{"appid":730,"playtime_forever":60,"playtime_2weeks":5}]}}"#),
            ("steamid=2", r#"{"response":{"games":[{"appid":730,"playtime_forever":90}]}}"#),
        ]);
        // La lista de amigos también lleva "steamid=": su ruta va antes.
        let f = friends(&http, &c, "K", "99", 730).unwrap();
        assert_eq!(f.recent.iter().map(|x| x.person.name.as_str()).collect::<Vec<_>>(), ["A"]);
        assert_eq!(f.before.iter().map(|x| x.person.name.as_str()).collect::<Vec<_>>(), ["B"]);
        let calls = http.count();
        friends(&http, &c, "K", "99", 730).unwrap();
        assert_eq!(http.count(), calls);
        assert_eq!(friend_counts(&c).unwrap()[&730], 2);
    }
}
