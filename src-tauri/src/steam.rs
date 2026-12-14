//! Steam: biblioteca, instalados, metadatos, logros, catálogo para emparejar y conexión OpenID.
//! Solo se usan las APIs web documentadas de Valve y la clave que pega el usuario (guardada en el
//! Administrador de credenciales). Nunca se pide ni se guarda una contraseña.

use crate::db::library::{hue_of, now_iso};
use crate::naming;
use crate::net::Http;
use crate::vdf::Installed;
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

pub const API: &str = "https://api.steampowered.com";
const GAP: Duration = Duration::from_millis(300);
/// `appdetails` admite unas 200 peticiones cada 5 minutos: una cada 1,6 s queda por debajo.
const GAP_STORE: Duration = Duration::from_millis(1600);
const ASSET_BASE: &str = "https://shared.akamai.steamstatic.com/store_item_assets/";
pub const ICON_BASE: &str = "https://shared.akamai.steamstatic.com/community_assets/images/apps/";
/// Ruta antigua: ya no sirve los iconos de muchos juegos.
pub const OLD_ICON_BASE: &str = "https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/";

pub const ACH_TTL_HOURS: i64 = 24;
pub const META_TTL_DAYS: i64 = 30;

type Res<T> = Result<T, String>;

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

fn json(text: &str) -> Res<Value> {
    serde_json::from_str(text).map_err(|_| "Respuesta inesperada de Steam".to_string())
}

// ---------------------------------------------------------------- biblioteca

#[derive(Debug, Clone, PartialEq)]
pub struct Owned {
    pub appid: u32,
    pub name: String,
    pub minutes: i64,
    pub last_played: Option<String>,
    /// Iconito pequeño del juego (URL de la tienda).
    pub icon: Option<String>,
}

pub fn owned_games(http: &dyn Http, key: &str, steamid: &str) -> Res<Vec<Owned>> {
    let url = format!("{API}/IPlayerService/GetOwnedGames/v1/?key={}&steamid={}&include_appinfo=1&include_played_free_games=1&format=json", enc(key), enc(steamid));
    let body = http.get(&url, "steam.owned", GAP).map_err(|e| {
        if e.contains("403") || e.contains("401") { "Steam rechazó la clave de API. Revísala en Ajustes.".to_string() } else { e }
    })?;
    let v = json(&body)?;
    let resp = v.get("response").ok_or("Respuesta inesperada de Steam")?;
    let Some(games) = resp.get("games").and_then(Value::as_array) else {
        if resp.get("game_count").and_then(Value::as_i64) == Some(0) {
            return Ok(vec![]);
        }
        return Err("Steam no devuelve tus juegos. Pon tu perfil con «Detalles del juego» en público (Steam → Perfil → Editar perfil → Privacidad) y vuelve a sincronizar.".into());
    };
    Ok(games
        .iter()
        .filter_map(|g| {
            let appid = g.get("appid")?.as_u64()? as u32;
            let icon = g.get("img_icon_url").and_then(Value::as_str).filter(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric())).map(|h| format!("{ICON_BASE}{appid}/{h}.jpg"));
            let last = g.get("rtime_last_played").and_then(Value::as_i64).filter(|t| *t > 0).and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
            Some(Owned { appid, name: g.get("name").and_then(Value::as_str).unwrap_or("").to_string(), minutes: g.get("playtime_forever").and_then(Value::as_i64).unwrap_or(0), last_played: last, icon })
        })
        .collect())
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub added: usize,
    pub updated: usize,
    pub total: usize,
}

/// Mete la biblioteca de Steam en la base. Un juego local ya asociado a ese appid recibe la fuente Steam
/// (así se unen sin duplicar); el resto de juegos nuevos se crean. Nunca toca las ediciones del usuario.
pub fn sync_library(conn: &mut Connection, owned: &[Owned], installed: &HashMap<u32, Installed>) -> Res<SyncReport> {
    let tx = crate::db::write_tx(conn).map_err(|e| e.to_string())?;
    let mut rep = SyncReport { total: owned.len(), ..Default::default() };
    for o in owned {
        let ext = o.appid.to_string();
        let inst = installed.get(&o.appid);
        let (installed_flag, path) = (inst.is_some() as i64, inst.map(|i| i.install_dir.to_string_lossy().to_string()).unwrap_or_default());
        let icon = o.icon.clone();
        let existing: Option<i64> = tx.query_row("SELECT id FROM sources WHERE platform='steam' AND external_id=?1", [&ext], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        if let Some(sid) = existing {
            tx.execute(
                "UPDATE sources SET title=?1, minutes=?2, last_played=COALESCE(?3,last_played), installed=?4, install_path=?5 WHERE id=?6",
                params![o.name, o.minutes, o.last_played, installed_flag, path, sid],
            )
            .map_err(|e| e.to_string())?;
            rep.updated += 1;
            if let Some(u) = &icon {
                tx.execute("INSERT INTO game_icons(game_id,url) SELECT game_id,?1 FROM sources WHERE id=?2 ON CONFLICT(game_id) DO UPDATE SET url=excluded.url", params![u, sid]).map_err(|e| e.to_string())?;
            }
            continue;
        }
        let linked: Option<String> = tx.query_row("SELECT game_id FROM edits WHERE steam_appid=?1 LIMIT 1", [o.appid], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        let game_id = match linked {
            Some(g) => g,
            None => {
                let id = format!("steam-{}", o.appid);
                tx.execute("INSERT OR IGNORE INTO games(id,title,added_at,hue) VALUES (?1,?2,?3,?4)", params![id, o.name, now_iso(), hue_of(&o.name)]).map_err(|e| e.to_string())?;
                tx.execute("INSERT OR IGNORE INTO metadata(game_id) VALUES (?1)", [&id]).map_err(|e| e.to_string())?;
                id
            }
        };
        tx.execute(
            "INSERT INTO sources(game_id,platform,external_id,title,minutes,last_played,installed,install_path) VALUES (?1,'steam',?2,?3,?4,?5,?6,?7)",
            params![game_id, ext, o.name, o.minutes, o.last_played, installed_flag, path],
        )
        .map_err(|e| e.to_string())?;
        if let Some(u) = &icon {
            tx.execute("INSERT INTO game_icons(game_id,url) VALUES (?1,?2) ON CONFLICT(game_id) DO UPDATE SET url=excluded.url", params![game_id, u]).map_err(|e| e.to_string())?;
        }
        rep.added += 1;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(rep)
}

/// appid de Steam de un juego: el asociado por el usuario o el de su fuente Steam.
pub fn appid_of(conn: &Connection, game_id: &str) -> Option<u32> {
    let assoc: Option<i64> = conn.query_row("SELECT steam_appid FROM edits WHERE game_id=?1", [game_id], |r| r.get(0)).ok().flatten();
    if let Some(a) = assoc {
        return u32::try_from(a).ok();
    }
    conn.query_row("SELECT external_id FROM sources WHERE game_id=?1 AND platform='steam' LIMIT 1", [game_id], |r| r.get::<_, String>(0)).ok().and_then(|s| s.parse().ok())
}

// ---------------------------------------------------------------- metadatos e imágenes

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub appid: u32,
    pub name: String,
    pub description: String,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub year: i64,
    pub tagids: Vec<u32>,
    /// Candidatas de imagen ya resueltas a URL: {"cover":[..],"banner":[..],"logo":[..]}.
    pub images: Value,
}

fn resolve_assets(appid: u32, assets: &Value) -> Value {
    let fmt = assets.get("asset_url_format").and_then(Value::as_str).unwrap_or("");
    let url = |name: Option<&str>| -> Option<String> { name.filter(|n| !n.is_empty()).map(|n| format!("{ASSET_BASE}{}", fmt.replace("${FILENAME}", n))) };
    let get = |k: &str| url(assets.get(k).and_then(Value::as_str));
    let fixed = |f: &str| format!("{ASSET_BASE}steam/apps/{appid}/{f}");
    // Primero las rutas con hash que devuelve la tienda (existen también en juegos nuevos); la ruta fija es la reserva.
    let list = |v: Vec<Option<String>>, fallback: Vec<String>| -> Vec<String> {
        let mut out: Vec<String> = v.into_iter().flatten().collect();
        for f in fallback {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out
    };
    serde_json::json!({
        "cover": list(vec![get("library_capsule_2x"), get("library_capsule")], vec![fixed("library_600x900.jpg")]),
        "banner": list(vec![get("library_hero_2x"), get("library_hero"), get("page_background_path").map(|_| fixed("page_bg_raw.jpg"))], vec![fixed("library_hero.jpg"), fixed("header.jpg")]),
        "logo": list(vec![get("library_logo_2x"), get("library_logo")], vec![fixed("logo.png"), fixed("library_logo.png")]),
        "wide": list(vec![get("main_capsule"), get("header")], vec![fixed("header.jpg")]),
    })
}

pub fn fetch_items(http: &dyn Http, appids: &[u32], lang: &str) -> Res<Vec<Item>> {
    if appids.is_empty() {
        return Ok(vec![]);
    }
    let ids: Vec<Value> = appids.iter().map(|a| serde_json::json!({ "appid": a })).collect();
    let input = serde_json::json!({
        "ids": ids,
        "context": { "language": lang, "country_code": "ES" },
        "data_request": { "include_assets": true, "include_basic_info": true, "include_release": true, "include_tag_count": 8 }
    });
    let url = format!("{API}/IStoreBrowseService/GetItems/v1?input_json={}", enc(&input.to_string()));
    let v = json(&http.get(&url, "steam.items", GAP)?)?;
    let mut out = vec![];
    for it in v["response"]["store_items"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if it.get("success").and_then(Value::as_i64) != Some(1) {
            continue;
        }
        let appid = it["appid"].as_u64().unwrap_or(0) as u32;
        let names = |k: &str| -> Vec<String> { it["basic_info"][k].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default() };
        let year = it["release"]["steam_release_date"].as_i64().and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|d| chrono::Datelike::year(&d) as i64).unwrap_or(0);
        out.push(Item {
            appid,
            name: it["name"].as_str().unwrap_or("").to_string(),
            description: it["basic_info"]["short_description"].as_str().unwrap_or("").to_string(),
            developers: names("developers"),
            publishers: names("publishers"),
            year,
            tagids: it["tagids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default(),
            images: resolve_assets(appid, &it["assets"]),
        });
    }
    Ok(out)
}

/// Nombres de etiquetas de Steam (una petición pública, guardada 30 días).
pub fn tag_names(http: &dyn Http, conn: &Connection, lang: &str) -> HashMap<u32, String> {
    let key = format!("steam_tags_{lang}");
    let cached = crate::db::get_setting(conn, &key).and_then(|s| serde_json::from_str::<Value>(&s).ok());
    if let Some(c) = &cached
        && let Some(at) = c["at"].as_str()
        && is_fresh(at, META_TTL_DAYS * 24)
    {
        return parse_tags(&c["tags"]);
    }
    let url = format!("{API}/IStoreService/GetTagList/v1/?language={lang}");
    if let Ok(body) = http.get(&url, "steam.tags", GAP)
        && let Ok(v) = serde_json::from_str::<Value>(&body)
    {
        let tags = v["response"]["tags"].clone();
        let _ = crate::db::set_setting(conn, &key, &serde_json::json!({ "at": now_iso(), "tags": tags }).to_string());
        return parse_tags(&tags);
    }
    cached.map(|c| parse_tags(&c["tags"])).unwrap_or_default()
}

fn parse_tags(v: &Value) -> HashMap<u32, String> {
    v.as_array().map(|a| a.iter().filter_map(|t| Some((t["tagid"].as_u64()? as u32, t["name"].as_str()?.to_string()))).collect()).unwrap_or_default()
}

pub fn is_fresh(iso: &str, hours: i64) -> bool {
    chrono::DateTime::parse_from_rfc3339(iso).map(|d| chrono::Utc::now().signed_duration_since(d).num_hours() < hours).unwrap_or(false)
}

const GENRES: &[&str] = &[
    "Acción", "Aventura", "Estrategia", "Rol", "Simulación", "Deportes", "Carreras", "Indie", "Puzles", "Plataformas", "Shooter", "Terror", "Metroidvania", "Roguelike", "Action", "Adventure", "Strategy", "RPG", "Simulation", "Sports", "Racing", "Puzzle", "Platformer", "Horror",
];

/// Escribe metadatos de tienda en `metadata` y las imágenes candidatas en `steam_assets`.
/// Afecta a todo juego que tenga ese appid (fuente Steam o asociación del usuario). No toca `edits`.
pub fn apply_items(conn: &Connection, items: &[Item], tags: &HashMap<u32, String>) -> Res<usize> {
    let mut n = 0;
    for it in items {
        let tag_list: Vec<String> = it.tagids.iter().filter_map(|t| tags.get(t).cloned()).collect();
        let genres: Vec<String> = tag_list.iter().filter(|t| GENRES.contains(&t.as_str())).cloned().collect();
        conn.execute("INSERT INTO steam_assets(appid,json,fetched_at) VALUES (?1,?2,?3) ON CONFLICT(appid) DO UPDATE SET json=excluded.json, fetched_at=excluded.fetched_at", params![it.appid, it.images.to_string(), now_iso()]).map_err(|e| e.to_string())?;
        let mut ids: Vec<String> = Vec::new();
        {
            let mut st = conn
                .prepare("SELECT game_id FROM sources WHERE platform='steam' AND external_id=?1 UNION SELECT game_id FROM edits WHERE steam_appid=?1")
                .map_err(|e| e.to_string())?;
            for r in st.query_map([it.appid.to_string()], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())? {
                ids.push(r.map_err(|e| e.to_string())?);
            }
        }
        for id in ids {
            conn.execute("INSERT OR IGNORE INTO metadata(game_id) VALUES (?1)", [&id]).map_err(|e| e.to_string())?;
            conn.execute(
                "UPDATE metadata SET description=CASE WHEN ?2<>'' THEN ?2 ELSE description END, developer=CASE WHEN ?3<>'' THEN ?3 ELSE developer END,
                 publisher=CASE WHEN ?4<>'' THEN ?4 ELSE publisher END, year=CASE WHEN ?5>0 THEN ?5 ELSE year END,
                 genres=CASE WHEN ?6<>'[]' THEN ?6 ELSE genres END, tags=?7, updated_at=?8 WHERE game_id=?1",
                params![id, it.description, it.developers.join(", "), it.publishers.join(", "), it.year, serde_json::to_string(&genres).unwrap_or_default(), serde_json::to_string(&tag_list).unwrap_or_default(), now_iso()],
            )
            .map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// Opciones de imagen guardadas para un appid: {"cover":[...], "banner":[...], "logo":[...], "wide":[...]}.
pub fn image_options(conn: &Connection, appid: u32) -> Value {
    conn.query_row("SELECT json FROM steam_assets WHERE appid=?1", [appid], |r| r.get::<_, String>(0)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| resolve_assets(appid, &Value::Null))
}

/// Detalles de la ficha (`appdetails`, solo al abrir una ficha): géneros, capturas y descripción en tu idioma.
pub fn fetch_details(http: &dyn Http, appid: u32, lang: &str) -> Res<Value> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={lang}&filters=genres,screenshots,short_description,release_date");
    let v = json(&http.get(&url, "steam.appdetails", GAP_STORE)?)?;
    let d = &v[appid.to_string()];
    if d["success"].as_bool() != Some(true) {
        return Err("Steam no tiene detalles de este juego".into());
    }
    let data = &d["data"];
    Ok(serde_json::json!({
        "genres": data["genres"].as_array().map(|a| a.iter().filter_map(|g| g["description"].as_str()).collect::<Vec<_>>()).unwrap_or_default(),
        "screenshots": data["screenshots"].as_array().map(|a| a.iter().filter_map(|s| s["path_thumbnail"].as_str()).take(8).collect::<Vec<_>>()).unwrap_or_default(),
        "description": data["short_description"].as_str().unwrap_or(""),
    }))
}

pub fn apply_details(conn: &Connection, appid: u32, d: &Value) -> Res<()> {
    conn.execute("INSERT INTO steam_details(appid,json,fetched_at) VALUES (?1,?2,?3) ON CONFLICT(appid) DO UPDATE SET json=excluded.json, fetched_at=excluded.fetched_at", params![appid, d.to_string(), now_iso()]).map_err(|e| e.to_string())?;
    let genres = serde_json::to_string(&d["genres"]).unwrap_or_else(|_| "[]".into());
    let desc = d["description"].as_str().unwrap_or("");
    conn.execute(
        "UPDATE metadata SET genres=CASE WHEN ?2<>'[]' THEN ?2 ELSE genres END, description=CASE WHEN ?3<>'' THEN ?3 ELSE description END
         WHERE game_id IN (SELECT game_id FROM sources WHERE platform='steam' AND external_id=?1 UNION SELECT game_id FROM edits WHERE steam_appid=?1)",
        params![appid.to_string(), genres, desc],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn screenshots(conn: &Connection, appid: u32) -> Vec<String> {
    conn.query_row("SELECT json FROM steam_details WHERE appid=?1", [appid], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["screenshots"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()))
        .unwrap_or_default()
}

pub fn details_fresh(conn: &Connection, appid: u32) -> bool {
    conn.query_row("SELECT fetched_at FROM steam_details WHERE appid=?1", [appid], |r| r.get::<_, String>(0)).map(|t| is_fresh(&t, META_TTL_DAYS * 24)).unwrap_or(false)
}

// ---------------------------------------------------------------- logros

#[derive(Debug, Clone, PartialEq)]
pub struct SchemaAch {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    pub icon_gray: Option<String>,
    pub hidden: bool,
    pub percent: Option<f64>,
}

/// Esquema y rareza de los logros (pública, no necesita clave).
pub fn achievement_schema(http: &dyn Http, appid: u32, lang: &str) -> Res<Vec<SchemaAch>> {
    let url = format!("{API}/IPlayerService/GetGameAchievements/v1/?appid={appid}&language={lang}");
    let v = json(&http.get(&url, "steam.schema", GAP)?)?;
    Ok(v["response"]["achievements"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(SchemaAch {
                        id: x["internal_name"].as_str()?.to_string(),
                        name: x["localized_name"].as_str().unwrap_or("").to_string(),
                        description: x["localized_desc"].as_str().unwrap_or("").to_string(),
                        icon: x["icon"].as_str().filter(|s| !s.is_empty()).map(|h| format!("{ICON_BASE}{appid}/{h}")),
                        icon_gray: x["icon_gray"].as_str().filter(|s| !s.is_empty()).map(|h| format!("{ICON_BASE}{appid}/{h}")),
                        hidden: x["hidden"].as_bool().unwrap_or(false),
                        percent: x["player_percent_unlocked"].as_str().and_then(|s| s.parse().ok()).or_else(|| x["player_percent_unlocked"].as_f64()),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Logros desbloqueados por el usuario: apiname → fecha ISO. `Ok(None)` si el juego no tiene logros o el perfil es privado.
pub fn player_achievements(http: &dyn Http, key: &str, steamid: &str, appid: u32) -> Res<Option<HashMap<String, String>>> {
    let url = format!("{API}/ISteamUserStats/GetPlayerAchievements/v1/?key={}&steamid={}&appid={appid}", enc(key), enc(steamid));
    let body = match http.get(&url, "steam.player_ach", GAP) {
        Ok(b) => b,
        // Steam responde 400 si el juego no tiene logros o el perfil es privado.
        Err(e) if e.contains("400") || e.contains("403") => return Ok(None),
        Err(e) => return Err(e),
    };
    let v = json(&body)?;
    let ps = &v["playerstats"];
    if ps["success"].as_bool() != Some(true) {
        return Ok(None);
    }
    Ok(Some(
        ps["achievements"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|x| x["achieved"].as_i64() == Some(1))
                    .filter_map(|x| {
                        let t = x["unlocktime"].as_i64().unwrap_or(0);
                        let iso = chrono::DateTime::from_timestamp(t.max(1), 0)?.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
                        Some((x["apiname"].as_str()?.to_string(), iso))
                    })
                    .collect()
            })
            .unwrap_or_default(),
    ))
}

/// Guarda el esquema; si `unlocked` es `Some`, es el progreso real del usuario y manda sobre las marcas manuales.
pub fn apply_achievements(conn: &mut Connection, game_id: &str, schema: &[SchemaAch], unlocked: Option<&HashMap<String, String>>) -> Res<()> {
    let tx = crate::db::write_tx(conn).map_err(|e| e.to_string())?;
    for s in schema {
        let at: Option<&String> = unlocked.and_then(|m| m.get(&s.id));
        tx.execute(
            "INSERT INTO achievements(game_id,ach_id,origin,name,description,icon,rarity,hidden,unlocked_at,icon_gray) VALUES (?1,?2,'steam',?3,?4,?5,?6,?7,?8,?10)
             ON CONFLICT(game_id,ach_id) DO UPDATE SET name=excluded.name, description=excluded.description, icon=excluded.icon, icon_gray=excluded.icon_gray, rarity=excluded.rarity, hidden=excluded.hidden,
                unlocked_at = CASE WHEN ?9 THEN excluded.unlocked_at ELSE achievements.unlocked_at END",
            params![game_id, s.id, s.name, s.description, s.icon, s.percent, s.hidden as i64, at, unlocked.is_some(), s.icon_gray],
        )
        .map_err(|e| e.to_string())?;
    }
    // Logros que Steam ya no lista (origen Steam) se retiran.
    let keep: Vec<&str> = s_ids(schema);
    let mut st = tx.prepare("SELECT ach_id FROM achievements WHERE game_id=?1 AND origin='steam'").map_err(|e| e.to_string())?;
    let stale: Vec<String> = st.query_map([game_id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.filter_map(Result::ok).filter(|id| !keep.contains(&id.as_str())).collect();
    drop(st);
    for id in stale {
        tx.execute("DELETE FROM achievements WHERE game_id=?1 AND ach_id=?2", params![game_id, id]).map_err(|e| e.to_string())?;
    }
    tx.execute("INSERT INTO ach_meta(game_id,fetched_at) VALUES (?1,?2) ON CONFLICT(game_id) DO UPDATE SET fetched_at=excluded.fetched_at", params![game_id, now_iso()]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

fn s_ids(s: &[SchemaAch]) -> Vec<&str> {
    s.iter().map(|x| x.id.as_str()).collect()
}

pub fn achievements_stale(conn: &Connection, game_id: &str) -> bool {
    !conn.query_row("SELECT fetched_at FROM ach_meta WHERE game_id=?1", [game_id], |r| r.get::<_, String>(0)).map(|t| is_fresh(&t, ACH_TTL_HOURS)).unwrap_or(false)
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RefreshReport {
    pub details: bool,
    pub achievements: bool,
    pub requests: usize,
}

/// Actualiza lo de un juego al abrir su ficha. Solo pide lo que está caducado: sin cambios, cero peticiones.
pub fn refresh_game(http: &dyn Http, conn: &mut Connection, creds: Option<(&str, &str)>, game_id: &str, lang: &str, force: bool) -> Res<RefreshReport> {
    let mut rep = RefreshReport::default();
    let Some(appid) = appid_of(conn, game_id) else { return Ok(rep) };
    if force || !details_fresh(conn, appid) {
        if let Ok(d) = fetch_details(http, appid, lang) {
            apply_details(conn, appid, &d)?;
            rep.details = true;
        }
        rep.requests += 1;
    }
    if force || achievements_stale(conn, game_id) {
        let owned = owns(conn, game_id)?;
        rep.requests += 1 + usize::from(owned && creds.is_some());
        refresh_achievements(http, conn, creds, game_id, appid, lang)?;
        rep.achievements = true;
    }
    Ok(rep)
}

fn owns(conn: &Connection, game_id: &str) -> Res<bool> {
    conn.query_row("SELECT count(*) FROM sources WHERE game_id=?1 AND platform='steam'", [game_id], |r| r.get::<_, i64>(0)).map(|n| n > 0).map_err(|e| e.to_string())
}

/// Lista completa de logros de un juego y, si está en la cuenta, cuáles tiene el usuario.
pub fn refresh_achievements(http: &dyn Http, conn: &mut Connection, creds: Option<(&str, &str)>, game_id: &str, appid: u32, lang: &str) -> Res<()> {
    let schema = achievement_schema(http, appid, lang)?;
    // El progreso real solo existe si el juego está en la cuenta; sin logros no se pregunta.
    let progress = match creds {
        Some((key, sid)) if !schema.is_empty() && owns(conn, game_id)? => player_achievements(http, key, sid, appid)?,
        _ => None,
    };
    if !schema.is_empty() {
        apply_achievements(conn, game_id, &schema, progress.as_ref())
    } else {
        conn.execute("INSERT INTO ach_meta(game_id,fetched_at) VALUES (?1,?2) ON CONFLICT(game_id) DO UPDATE SET fetched_at=excluded.fetched_at", params![game_id, now_iso()]).map(|_| ()).map_err(|e| e.to_string())
    }
}

// ---------------------------------------------------------------- catálogo y emparejamiento

/// Descarga el catálogo de apps (juegos) con la clave del usuario. Devuelve cuántas guarda.
pub fn sync_applist(http: &dyn Http, conn: &mut Connection, key: &str) -> Res<usize> {
    let mut last = 0u64;
    let mut total = 0;
    loop {
        let url = format!("{API}/IStoreService/GetAppList/v1/?key={}&include_games=true&include_dlc=false&include_software=false&include_videos=false&include_hardware=false&max_results=50000&last_appid={last}", enc(key));
        let v = json(&http.get(&url, "steam.applist", GAP)?)?;
        let r = &v["response"];
        let apps = r["apps"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let tx = crate::db::write_tx(conn).map_err(|e| e.to_string())?;
        for a in apps {
            let (Some(id), Some(name)) = (a["appid"].as_u64(), a["name"].as_str()) else { continue };
            tx.execute("INSERT OR REPLACE INTO steam_apps(appid,name,norm) VALUES (?1,?2,?3)", params![id as i64, name, naming::tokens(name).join(" ")]).map_err(|e| e.to_string())?;
            total += 1;
        }
        tx.commit().map_err(|e| e.to_string())?;
        let more = r["have_more_results"].as_bool().unwrap_or(false);
        let next = r["last_appid"].as_u64().unwrap_or(0);
        if !more || next == 0 || next == last {
            break;
        }
        last = next;
    }
    crate::db::set_setting(conn, "steam_applist_at", &now_iso())?;
    Ok(total)
}

pub fn applist_size(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM steam_apps", [], |r| r.get(0)).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub appid: u32,
    pub name: String,
    pub score: f64,
    pub cover: String,
}

/// Busca en el catálogo local (sin red) y puntúa cada coincidencia.
pub fn candidates(conn: &Connection, query: &str, limit: usize) -> Vec<Candidate> {
    let cleaned = naming::clean_name(query);
    let mut toks: Vec<String> = naming::tokens(&cleaned).into_iter().filter(|t| t.len() > 1 || t.chars().all(|c| c.is_ascii_digit())).collect();
    if toks.is_empty() {
        return vec![];
    }
    toks.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let mut rows: Vec<(u32, String)> = vec![];
    for n in [2usize, 1] {
        let use_toks: Vec<&String> = toks.iter().filter(|t| t.len() > 2).take(n).collect();
        if use_toks.is_empty() {
            continue;
        }
        let cond = vec!["norm LIKE ?"; use_toks.len()].join(" AND ");
        let sql = format!("SELECT appid, name FROM steam_apps WHERE {cond} LIMIT 600");
        let pats: Vec<String> = use_toks.iter().map(|t| format!("%{t}%")).collect();
        if let Ok(mut st) = conn.prepare(&sql)
            && let Ok(it) = st.query_map(rusqlite::params_from_iter(pats.iter()), |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))
        {
            rows = it.filter_map(Result::ok).collect();
        }
        if !rows.is_empty() {
            break;
        }
    }
    let mut out: Vec<Candidate> = rows
        .into_iter()
        .map(|(appid, name)| Candidate { appid, score: naming::score(&cleaned, &name), cover: format!("{ASSET_BASE}steam/apps/{appid}/library_600x900.jpg"), name })
        .filter(|c| c.score > 0.35)
        .collect();
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then(a.name.len().cmp(&b.name.len())));
    out.truncate(limit);
    out
}

/// Asocia solos los juegos locales cuya coincidencia es clara. Devuelve (asociados, sin resolver).
pub fn auto_match(conn: &Connection) -> Res<(Vec<(String, u32)>, usize)> {
    let mut st = conn
        .prepare(
            "SELECT g.id, COALESCE(e.title, g.title) FROM games g LEFT JOIN edits e ON e.game_id=g.id
             WHERE EXISTS (SELECT 1 FROM sources s WHERE s.game_id=g.id AND s.platform='local')
               AND NOT EXISTS (SELECT 1 FROM sources s WHERE s.game_id=g.id AND s.platform='steam')
               AND (e.steam_appid IS NULL)",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<(String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    let mut done = vec![];
    let mut unresolved = 0;
    for (id, title) in rows {
        let c = candidates(conn, &title, 5);
        let scored: Vec<naming::Scored> = c.iter().map(|x| naming::Scored { id: x.appid as i64, name: x.name.clone(), score: x.score }).collect();
        if let Some(best) = naming::confident(&scored) {
            conn.execute("INSERT OR IGNORE INTO edits(game_id) VALUES (?1)", [&id]).map_err(|e| e.to_string())?;
            conn.execute("UPDATE edits SET steam_appid=?1 WHERE game_id=?2", params![best.id, id]).map_err(|e| e.to_string())?;
            done.push((id, best.id as u32));
        } else {
            unresolved += 1;
        }
    }
    Ok((done, unresolved))
}

// ---------------------------------------------------------------- OpenID (conexión sin contraseñas)

pub fn openid_url(return_to: &str, realm: &str) -> String {
    let p = [
        ("openid.ns", "http://specs.openid.net/auth/2.0"),
        ("openid.mode", "checkid_setup"),
        ("openid.return_to", return_to),
        ("openid.realm", realm),
        ("openid.identity", "http://specs.openid.net/auth/2.0/identifier_select"),
        ("openid.claimed_id", "http://specs.openid.net/auth/2.0/identifier_select"),
    ];
    let q: Vec<String> = p.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
    format!("https://steamcommunity.com/openid/login?{}", q.join("&"))
}

pub fn parse_query(q: &str) -> HashMap<String, String> {
    q.split('&')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((percent_decode_str(&k.replace('+', " ")).decode_utf8_lossy().to_string(), percent_decode_str(&v.replace('+', " ")).decode_utf8_lossy().to_string()))
        })
        .collect()
}

/// SteamID64 de la identidad reclamada (`https://steamcommunity.com/openid/id/<17 dígitos>`).
pub fn steamid_from_claim(claim: &str) -> Option<String> {
    let id = claim.strip_prefix("https://steamcommunity.com/openid/id/").or_else(|| claim.strip_prefix("http://steamcommunity.com/openid/id/"))?;
    (id.len() == 17 && id.chars().all(|c| c.is_ascii_digit())).then(|| id.to_string())
}

/// Comprueba con Steam que la respuesta del navegador es auténtica y devuelve el SteamID.
pub fn verify_openid(http: &dyn Http, params: &HashMap<String, String>) -> Res<String> {
    if params.get("openid.mode").map(String::as_str) != Some("id_res") {
        return Err("Inicio de sesión cancelado".into());
    }
    let sid = steamid_from_claim(params.get("openid.claimed_id").ok_or("Respuesta sin identidad")?).ok_or("Identidad de Steam no válida")?;
    let mut form: Vec<(String, String)> = params.iter().filter(|(k, _)| k.starts_with("openid.")).map(|(k, v)| (k.clone(), v.clone())).collect();
    for f in form.iter_mut() {
        if f.0 == "openid.mode" {
            f.1 = "check_authentication".into();
        }
    }
    let resp = http.post_form("https://steamcommunity.com/openid/login", "steam.openid", &form)?;
    if resp.lines().any(|l| l.trim() == "is_valid:true") { Ok(sid) } else { Err("Steam no confirmó el inicio de sesión".into()) }
}

/// Abre el navegador, espera la redirección en 127.0.0.1 (un solo uso, máx. 3 min) y verifica.
pub fn login(http: &dyn Http, open_browser: &dyn Fn(&str)) -> Res<String> {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let base = format!("http://127.0.0.1:{port}");
    open_browser(&openid_url(&format!("{base}/steam-callback"), &base));
    let deadline = std::time::Instant::now() + Duration::from_secs(180);
    loop {
        match listener.accept() {
            Ok((mut s, _)) => {
                let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
                let body = "<html><meta charset=utf-8><body style='font-family:sans-serif;background:#1b2838;color:#dfe3e6;padding:40px'><h2>Listo</h2><p>Ya puedes cerrar esta pestaña y volver a Ludoteca.</p></body></html>";
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let Some(q) = path.strip_prefix("/steam-callback?") else { continue };
                return verify_openid(http, &parse_query(q));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() > deadline {
                    return Err("Se agotó el tiempo para iniciar sesión en el navegador".into());
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::net::fake::Fake;

    const OWNED: &str = r#"{"response":{"game_count":2,"games":[
        {"appid":1145360,"name":"Hades","img_icon_url":"abc","playtime_forever":600,"rtime_last_played":1760000000},
        {"appid":400,"name":"Portal","playtime_forever":0,"rtime_last_played":0}]}}"#;

    fn inst(appid: u32) -> HashMap<u32, Installed> {
        HashMap::from([(appid, Installed { appid, name: "x".into(), install_dir: "D:\\S\\common\\x".into(), size: 1 })])
    }

    #[test]
    fn lee_los_juegos_de_la_cuenta() {
        let h = Fake::with(&[("GetOwnedGames", OWNED)]);
        let g = owned_games(&h, "KEY", "7656119").unwrap();
        assert_eq!(g.len(), 2);
        assert_eq!(g[0], Owned { appid: 1145360, name: "Hades".into(), minutes: 600, last_played: Some("2025-10-09T08:53:20Z".into()), icon: Some("https://shared.akamai.steamstatic.com/community_assets/images/apps/1145360/abc.jpg".into()) });
        assert_eq!(g[1].last_played, None);
        assert_eq!(g[1].icon, None);
    }

    #[test]
    fn perfil_privado_da_un_aviso_util() {
        let h = Fake::with(&[("GetOwnedGames", r#"{"response":{}}"#)]);
        assert!(owned_games(&h, "K", "1").unwrap_err().contains("Detalles del juego"));
        let h = Fake::with(&[("GetOwnedGames", r#"{"response":{"game_count":0}}"#)]);
        assert!(owned_games(&h, "K", "1").unwrap().is_empty());
    }

    /// Al abrir la app, la precarga escribe mientras se sincroniza: hay que esperar el turno, no fallar.
    #[test]
    fn sincroniza_aunque_otra_conexion_este_escribiendo() {
        let owned = vec![Owned { appid: 400, name: "Portal".into(), minutes: 1, last_played: None, icon: None }];
        db::con_escritor_ocupado(|c| {
            sync_library(c, &owned, &HashMap::new()).unwrap();
        });
    }

    #[test]
    fn sincroniza_sin_duplicar_y_no_pisa_ediciones() {
        let mut c = db::memory();
        let owned = vec![Owned { appid: 1145360, name: "Hades".into(), minutes: 600, last_played: None, icon: None }];
        let r = sync_library(&mut c, &owned, &inst(1145360)).unwrap();
        assert_eq!((r.added, r.updated), (1, 0));
        crate::db::library::save_edit(&c, "steam-1145360", &serde_json::json!({"title": "Mi Hades", "favorite": true})).unwrap();
        let owned2 = vec![Owned { appid: 1145360, name: "Hades GOTY".into(), minutes: 700, last_played: Some("2026-01-01T00:00:00Z".into()), icon: None }];
        let r = sync_library(&mut c, &owned2, &HashMap::new()).unwrap();
        assert_eq!((r.added, r.updated), (0, 1));
        let g = &crate::db::library::library(&c).unwrap()[0];
        assert_eq!((g.title.as_str(), g.minutes, g.installed, g.favorite), ("Mi Hades", 700, false, true));
        assert_eq!(g.last_played.as_deref(), Some("2026-01-01T00:00:00Z"));
    }

    #[test]
    fn un_juego_local_asociado_recibe_la_fuente_steam() {
        let mut c = db::memory();
        let local = crate::db::library::add_local(&c, "Hades", "C:\\h.exe").unwrap();
        crate::db::library::save_edit(&c, &local, &serde_json::json!({"steamAppid": 1145360})).unwrap();
        sync_library(&mut c, &[Owned { appid: 1145360, name: "Hades".into(), minutes: 300, last_played: None, icon: None }], &HashMap::new()).unwrap();
        let lib = crate::db::library::library(&c).unwrap();
        assert_eq!(lib.len(), 1, "se une, no se duplica");
        assert_eq!(lib[0].platforms, vec!["steam", "local"]);
        assert!(lib[0].steam_owned);
    }

    #[test]
    fn metadatos_por_lotes_con_rutas_de_hash_y_reserva() {
        let body = r#"{"response":{"store_items":[{"success":1,"appid":1145360,"name":"Hades","tagids":[3959,42804,9],
          "basic_info":{"short_description":"Fuga","developers":[{"name":"Supergiant"}],"publishers":[{"name":"Supergiant"}]},
          "release":{"steam_release_date":1600353507},
          "assets":{"asset_url_format":"steam/apps/1145360/${FILENAME}?t=1","library_capsule":"library_600x900.jpg","library_hero":"library_hero.jpg"}},
          {"success":2,"appid":5}]}}"#;
        let h = Fake::with(&[("GetItems", body)]);
        let items = fetch_items(&h, &[1145360, 5], "spanish").unwrap();
        assert_eq!(items.len(), 1);
        let it = &items[0];
        assert_eq!((it.year, it.developers.clone()), (2020, vec!["Supergiant".to_string()]));
        assert!(it.images["cover"][0].as_str().unwrap().ends_with("library_600x900.jpg?t=1"), "primero la ruta con hash");
        assert!(it.images["cover"].as_array().unwrap().len() >= 2, "y la ruta fija de reserva");

        let mut c = db::memory();
        sync_library(&mut c, &[Owned { appid: 1145360, name: "Hades".into(), minutes: 1, last_played: None, icon: None }], &HashMap::new()).unwrap();
        let tags = HashMap::from([(3959, "Roguelike".to_string()), (42804, "Acción".to_string()), (9, "Estrategia".to_string())]);
        assert_eq!(apply_items(&c, &items, &tags).unwrap(), 1);
        let g = &crate::db::library::library(&c).unwrap()[0];
        assert_eq!((g.developer.as_str(), g.year, g.description.as_str()), ("Supergiant", 2020, "Fuga"));
        assert!(g.genres.contains(&"Roguelike".to_string()) && g.tags.len() == 3);
        assert!(image_options(&c, 1145360)["cover"][0].as_str().unwrap().contains("library_600x900"));
        assert!(image_options(&c, 7)["cover"][0].as_str().unwrap().contains("steam/apps/7/"), "sin datos guardados, ruta fija");
    }

    const SCHEMA: &str = r#"{"response":{"achievements":[
        {"internal_name":"A1","localized_name":"Uno","localized_desc":"d1","icon":"h1.jpg","hidden":false,"player_percent_unlocked":"81.7"},
        {"internal_name":"A2","localized_name":"Dos","localized_desc":"","icon":"h2.jpg","hidden":true,"player_percent_unlocked":"2.5"}]}}"#;
    const PLAYER: &str = r#"{"playerstats":{"success":true,"achievements":[{"apiname":"A1","achieved":1,"unlocktime":1700000000},{"apiname":"A2","achieved":0,"unlocktime":0}]}}"#;

    #[test]
    fn logros_con_progreso_real_y_ttl_de_24_horas() {
        let mut c = db::memory();
        sync_library(&mut c, &[Owned { appid: 10, name: "Juego".into(), minutes: 1, last_played: None, icon: None }], &HashMap::new()).unwrap();
        let h = Fake::with(&[("GetGameAchievements", SCHEMA), ("GetPlayerAchievements", PLAYER), ("appdetails", r#"{"10":{"success":false}}"#)]);
        let r = refresh_game(&h, &mut c, Some(("K", "S")), "steam-10", "spanish", false).unwrap();
        assert!(r.achievements);
        let g = &crate::db::library::library(&c).unwrap()[0];
        assert_eq!((g.ach_done, g.ach_total, g.achievements_source.as_str()), (1, 2, "steam"));
        let d = crate::db::library::detail(&c, "steam-10").unwrap();
        assert_eq!(d.achievements[1].rarity, Some(2.5));
        assert!(d.achievements[1].hidden);
        assert!(d.achievements[0].icon.as_deref().unwrap().ends_with("/10/h1.jpg"));
        // Segunda apertura de la ficha: logros frescos → ninguna petición de logros.
        let before = h.count();
        let r2 = refresh_game(&h, &mut c, Some(("K", "S")), "steam-10", "spanish", false).unwrap();
        assert!(!r2.achievements);
        assert_eq!(h.count(), before + usize::from(r2.details || !details_fresh(&c, 10)), "sin logros nuevos que pedir");
        // Caducados: se vuelve a pedir.
        c.execute("UPDATE ach_meta SET fetched_at='2020-01-01T00:00:00Z'", []).unwrap();
        assert!(achievements_stale(&c, "steam-10"));
    }

    #[test]
    fn juego_local_con_esquema_usa_marcas_manuales() {
        let mut c = db::memory();
        let local = crate::db::library::add_local(&c, "Hades", "C:\\h.exe").unwrap();
        crate::db::library::save_edit(&c, &local, &serde_json::json!({"steamAppid": 10})).unwrap();
        let h = Fake::with(&[("GetGameAchievements", SCHEMA), ("appdetails", r#"{"10":{"success":false}}"#)]);
        refresh_game(&h, &mut c, Some(("K", "S")), &local, "spanish", false).unwrap();
        assert_eq!(h.calls.lock().unwrap().iter().filter(|u| u.contains("GetPlayerAchievements")).count(), 0, "no es de su cuenta: sin progreso real");
        crate::db::library::set_achievement(&c, &local, "A1", true).unwrap();
        let g = &crate::db::library::library(&c).unwrap()[0];
        assert_eq!((g.ach_done, g.ach_total), (1, 2));
    }

    #[test]
    fn perfil_privado_en_logros_no_es_un_error() {
        let h = Fake::with(&[("GetPlayerAchievements", r#"{"playerstats":{"success":false,"error":"Profile is not public"}}"#)]);
        assert_eq!(player_achievements(&h, "K", "1", 5).unwrap(), None);
    }

    #[test]
    fn catalogo_y_emparejamiento() {
        let mut c = db::memory();
        let applist = r#"{"response":{"apps":[{"appid":1145360,"name":"Hades"},{"appid":1145350,"name":"Hades II"},{"appid":367520,"name":"Hollow Knight"},{"appid":400,"name":"Portal"},{"appid":620,"name":"Portal 2"},{"appid":504230,"name":"Celeste"}],"have_more_results":false}}"#;
        let h = Fake::with(&[("GetAppList", applist)]);
        assert_eq!(sync_applist(&h, &mut c, "K").unwrap(), 6);
        let cands = candidates(&c, "Hades_v1.0.2_Setup", 5);
        assert_eq!(cands[0].appid, 1145360);
        assert!(cands[0].cover.contains("library_600x900"));
        assert_eq!(candidates(&c, "Portal 2", 3)[0].appid, 620);
        assert!(candidates(&c, "zzzzqq", 3).is_empty());

        crate::db::library::add_local(&c, "Hades", "C:\\a.exe").unwrap();
        crate::db::library::add_local(&c, "Un juego rarísimo sin catálogo", "C:\\b.exe").unwrap();
        crate::db::library::add_local(&c, "Celeste", "C:\\c.exe").unwrap();
        let (done, unresolved) = auto_match(&c).unwrap();
        assert_eq!(done.len(), 2);
        assert_eq!(unresolved, 1);
        assert!(done.iter().any(|(_, a)| *a == 1145360));
        // Lo ya asociado no se vuelve a procesar.
        assert_eq!(auto_match(&c).unwrap().0.len(), 0);
    }

    #[test]
    fn openid_valida_y_extrae_el_steamid() {
        assert!(openid_url("http://127.0.0.1:1/cb", "http://127.0.0.1:1").starts_with("https://steamcommunity.com/openid/login?"));
        assert_eq!(steamid_from_claim("https://steamcommunity.com/openid/id/76561198000000000"), Some("76561198000000000".into()));
        assert_eq!(steamid_from_claim("https://evil.example/openid/id/76561198000000000"), None);
        assert_eq!(steamid_from_claim("https://steamcommunity.com/openid/id/123"), None);
        let q = parse_query("openid.mode=id_res&openid.claimed_id=https%3A%2F%2Fsteamcommunity.com%2Fopenid%2Fid%2F76561198000000000&openid.sig=a%2Bb");
        assert_eq!(q["openid.sig"], "a+b");
        let ok = Fake::with(&[("openid/login", "ns:http://specs.openid.net/auth/2.0\nis_valid:true\n")]);
        assert_eq!(verify_openid(&ok, &q).unwrap(), "76561198000000000");
        let bad = Fake::with(&[("openid/login", "is_valid:false\n")]);
        assert!(verify_openid(&bad, &q).is_err());
        let mut cancel = q.clone();
        cancel.insert("openid.mode".into(), "cancel".into());
        assert!(verify_openid(&ok, &cancel).is_err());
    }

    #[test]
    fn el_inicio_de_sesion_recibe_la_redireccion_local() {
        use std::io::{Read, Write};
        let ok = Fake::with(&[("openid/login", "is_valid:true\n")]);
        let opener = |url: &str| {
            let ret = parse_query(url.split_once('?').unwrap().1)["openid.return_to"].clone();
            let host = ret.trim_start_matches("http://").split('/').next().unwrap().to_string();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                let mut s = std::net::TcpStream::connect(host).unwrap();
                write!(s, "GET /steam-callback?openid.mode=id_res&openid.claimed_id=https%3A%2F%2Fsteamcommunity.com%2Fopenid%2Fid%2F76561198000000001 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut r = String::new();
                let _ = s.read_to_string(&mut r);
            });
        };
        assert_eq!(login(&ok, &opener).unwrap(), "76561198000000001");
    }
}
