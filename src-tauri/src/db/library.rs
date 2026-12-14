//! Consultas y operaciones sobre la biblioteca.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

pub type Res<T> = Result<T, String>;

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameDto {
    pub id: String,
    pub title: String,
    pub platforms: Vec<String>,
    pub installed: bool,
    pub minutes: i64,
    pub last_played: Option<String>,
    pub added_at: String,
    pub hue: i64,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub status: String,
    pub favorite: bool,
    pub developer: String,
    pub publisher: String,
    pub year: i64,
    pub description: String,
    pub notes: String,
    pub exe_path: String,
    pub args: String,
    pub work_dir: String,
    pub achievements_source: String,
    pub ach_done: i64,
    pub ach_total: i64,
    pub collections: Vec<String>,
    /// Nombre de archivo de la imagen propia (carpeta de imágenes del usuario).
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub logo: Option<String>,
    pub steam_appid: Option<i64>,
    /// Tiene una fuente Steam (está en su cuenta).
    pub steam_owned: bool,
    pub epic_app: Option<String>,
    /// Hay una imagen remota que bajar bajo demanda (tienda o elegida por el usuario).
    pub remote: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AchDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    pub icon_gray: Option<String>,
    pub unlocked_at: Option<String>,
    pub rarity: Option<f64>,
    pub hidden: bool,
    pub origin: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    pub start: String,
    pub minutes: i64,
    pub platform: String,
    /// false = no suma al total (por ejemplo, tiempo local de un juego que ya mide Steam).
    pub counted: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub achievements: Vec<AchDto>,
    pub sessions: Vec<SessionDto>,
}

pub fn json_vec(s: &str) -> Vec<String> {
    serde_json::from_str(s).unwrap_or_default()
}

pub fn hue_of(title: &str) -> i64 {
    let mut h: u32 = 2166136261;
    for b in title.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h % 360) as i64
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn plat_rank(p: &str) -> u8 {
    match p {
        "steam" => 0,
        "epic" => 1,
        _ => 2,
    }
}

pub fn library(conn: &Connection) -> Res<Vec<GameDto>> {
    let mut by_id: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<GameDto> = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT g.id, g.title, g.added_at, g.hue,
                        m.description, m.developer, m.publisher, m.year, m.genres, m.tags,
                        e.title, e.description, e.developer, e.publisher, e.year, e.genres, e.tags,
                        e.notes, e.status, e.favorite, e.args, e.work_dir, e.steam_appid, e.cover, e.banner, e.logo
                 FROM games g
                 LEFT JOIN metadata m ON m.game_id = g.id
                 LEFT JOIN edits e ON e.game_id = g.id
                 ORDER BY g.title COLLATE NOCASE",
            )
            .map_err(e)?;
        let rows = st
            .query_map([], |r| {
                let g = |i: usize| -> Option<String> { r.get(i).ok().flatten() };
                let base_title: String = r.get(1)?;
                let title = g(10).unwrap_or(base_title);
                let genres = g(15).or_else(|| g(8)).map(|s| json_vec(&s)).unwrap_or_default();
                let tags = g(16).or_else(|| g(9)).map(|s| json_vec(&s)).unwrap_or_default();
                Ok(GameDto {
                    id: r.get(0)?,
                    title,
                    added_at: r.get(2)?,
                    hue: r.get(3)?,
                    description: g(11).or_else(|| g(4)).unwrap_or_default(),
                    developer: g(12).or_else(|| g(5)).unwrap_or_default(),
                    publisher: g(13).or_else(|| g(6)).unwrap_or_default(),
                    year: r.get::<_, Option<i64>>(14)?.or(r.get::<_, Option<i64>>(7)?).unwrap_or(0),
                    genres,
                    tags,
                    notes: g(17).unwrap_or_default(),
                    status: g(18).unwrap_or_else(|| "none".into()),
                    favorite: r.get::<_, Option<i64>>(19)?.unwrap_or(0) != 0,
                    args: g(20).unwrap_or_default(),
                    work_dir: g(21).unwrap_or_default(),
                    steam_appid: r.get::<_, Option<i64>>(22)?,
                    cover: g(23),
                    banner: g(24),
                    logo: g(25),
                    achievements_source: "none".into(),
                    ..Default::default()
                })
            })
            .map_err(e)?;
        for g in rows {
            let g = g.map_err(e)?;
            by_id.insert(g.id.clone(), out.len());
            out.push(g);
        }
    }

    // Fuentes: plataformas, instalado, ruta del exe local, tiempo base y última vez.
    let mut base_minutes: HashMap<String, i64> = HashMap::new();
    let mut has_steam: HashMap<String, bool> = HashMap::new();
    {
        let mut st = conn
            .prepare("SELECT game_id, platform, external_id, minutes, last_played, installed, exe_path FROM sources")
            .map_err(e)?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                ))
            })
            .map_err(e)?;
        for row in rows {
            let (gid, plat, ext, minutes, last, installed, exe) = row.map_err(e)?;
            let Some(&i) = by_id.get(&gid) else { continue };
            let g = &mut out[i];
            if !g.platforms.contains(&plat) {
                g.platforms.push(plat.clone());
            }
            if installed != 0 {
                g.installed = true;
            }
            if plat == "local" && g.exe_path.is_empty() {
                g.exe_path = exe;
            }
            if plat == "steam" {
                has_steam.insert(gid.clone(), true);
                g.steam_owned = true;
                if g.steam_appid.is_none() {
                    g.steam_appid = ext.parse().ok();
                }
            }
            if plat == "epic" {
                g.epic_app = Some(ext);
            }
            *base_minutes.entry(gid).or_default() += minutes;
            if let Some(l) = last
                && g.last_played.as_deref().is_none_or(|c| l.as_str() > c)
            {
                g.last_played = Some(l);
            }
        }
    }
    {
        let mut st = conn.prepare("SELECT game_id FROM sources WHERE platform='steam' UNION SELECT game_id FROM edits WHERE steam_appid IS NOT NULL UNION SELECT game_id FROM remote_images").map_err(e)?;
        let ids: Vec<String> = st.query_map([], |r| r.get::<_, String>(0)).map_err(e)?.filter_map(Result::ok).collect();
        for id in ids {
            if let Some(&i) = by_id.get(&id) {
                out[i].remote = true;
            }
        }
    }
    for g in &mut out {
        g.platforms.sort_by_key(|p| plat_rank(p));
        g.minutes = base_minutes.get(&g.id).copied().unwrap_or(0);
    }

    // Sesiones locales: suman al total salvo en juegos que ya mide Steam.
    {
        let mut st = conn.prepare("SELECT game_id, platform, start, minutes FROM sessions").map_err(e)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))
            .map_err(e)?;
        for row in rows {
            let (gid, plat, start, minutes) = row.map_err(e)?;
            let Some(&i) = by_id.get(&gid) else { continue };
            let g = &mut out[i];
            if !(plat == "local" && has_steam.contains_key(&gid)) {
                g.minutes += minutes;
            }
            if g.last_played.as_deref().is_none_or(|c| start.as_str() > c) {
                g.last_played = Some(start);
            }
        }
    }

    // Logros: recuentos y origen.
    {
        let mut st = conn
            .prepare(
                "SELECT a.game_id, count(*),
                        sum(CASE WHEN a.unlocked_at IS NOT NULL OR m.ach_id IS NOT NULL THEN 1 ELSE 0 END),
                        min(a.origin)
                 FROM achievements a LEFT JOIN ach_manual m ON m.game_id = a.game_id AND m.ach_id = a.ach_id
                 GROUP BY a.game_id",
            )
            .map_err(e)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?)))
            .map_err(e)?;
        for row in rows {
            let (gid, total, done, origin) = row.map_err(e)?;
            if let Some(&i) = by_id.get(&gid) {
                out[i].ach_total = total;
                out[i].ach_done = done;
                out[i].achievements_source = origin;
            }
        }
    }

    // Colecciones.
    {
        let mut st = conn.prepare("SELECT game_id, name FROM game_collections ORDER BY name").map_err(e)?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(e)?;
        for row in rows {
            let (gid, name) = row.map_err(e)?;
            if let Some(&i) = by_id.get(&gid) {
                out[i].collections.push(name);
            }
        }
    }
    Ok(out)
}

pub fn detail(conn: &Connection, id: &str) -> Res<Detail> {
    let mut d = Detail::default();
    let mut st = conn
        .prepare(
            "SELECT a.ach_id, a.name, a.description, a.icon, COALESCE(a.unlocked_at, m.unlocked_at), a.rarity, a.hidden, a.origin, a.icon_gray
             FROM achievements a LEFT JOIN ach_manual m ON m.game_id = a.game_id AND m.ach_id = a.ach_id
             WHERE a.game_id = ?1 ORDER BY a.rowid",
        )
        .map_err(e)?;
    let rows = st
        .query_map([id], |r| {
            Ok(AchDto {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                icon: r.get(3)?,
                unlocked_at: r.get(4)?,
                rarity: r.get(5)?,
                hidden: r.get::<_, i64>(6)? != 0,
                origin: r.get(7)?,
                icon_gray: r.get(8)?,
            })
        })
        .map_err(e)?;
    for a in rows {
        d.achievements.push(a.map_err(e)?);
    }
    let steam: bool = conn
        .query_row("SELECT count(*) FROM sources WHERE game_id = ?1 AND platform = 'steam'", [id], |r| r.get::<_, i64>(0))
        .map_err(e)?
        > 0;
    let mut st = conn.prepare("SELECT start, minutes, platform FROM sessions WHERE game_id = ?1 ORDER BY start DESC").map_err(e)?;
    let rows = st
        .query_map([id], |r| {
            let platform: String = r.get(2)?;
            Ok(SessionDto { start: r.get(0)?, minutes: r.get(1)?, counted: !(platform == "local" && steam), platform })
        })
        .map_err(e)?;
    for s in rows {
        d.sessions.push(s.map_err(e)?);
    }
    Ok(d)
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Crea un juego con una fuente local. `exe_path` debe llegar ya validada.
pub fn add_local(conn: &Connection, title: &str, exe_path: &str) -> Res<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("El título no puede estar vacío".into());
    }
    let exists: Option<String> = conn
        .query_row("SELECT game_id FROM sources WHERE platform = 'local' AND lower(exe_path) = lower(?1)", [exe_path], |r| r.get(0))
        .optional()
        .map_err(e)?;
    if exists.is_some() {
        return Err("Ese ejecutable ya está en la biblioteca".into());
    }
    let id = format!("local-{}", &new_id()[..12]);
    conn.execute("INSERT INTO games(id, title, added_at, hue) VALUES (?1, ?2, ?3, ?4)", params![id, title, now_iso(), hue_of(title)]).map_err(e)?;
    conn.execute(
        "INSERT INTO sources(game_id, platform, external_id, title, installed, exe_path) VALUES (?1, 'local', ?2, ?3, 1, ?4)",
        params![id, new_id(), title, exe_path],
    )
    .map_err(e)?;
    conn.execute("INSERT INTO metadata(game_id) VALUES (?1)", [&id]).map_err(e)?;
    Ok(id)
}

pub fn delete_game(conn: &Connection, id: &str) -> Res<()> {
    conn.execute("DELETE FROM games WHERE id = ?1", [id]).map_err(e)?;
    Ok(())
}

fn base_text(conn: &Connection, id: &str, col: &str) -> Option<String> {
    let sql = if col == "title" { "SELECT title FROM games WHERE id = ?1".to_string() } else { format!("SELECT {col} FROM metadata WHERE game_id = ?1") };
    conn.query_row(&sql, [id], |r| r.get::<_, Option<String>>(0)).ok().flatten()
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default()
}

/// Guarda un parche de ediciones del usuario. Un valor igual al de origen se guarda como
/// "sin cambio" (NULL), para que la sincronización siga pudiendo actualizarlo.
pub fn save_edit(conn: &Connection, id: &str, patch: &Value) -> Res<()> {
    let obj = patch.as_object().ok_or("parche inválido")?;
    conn.execute("INSERT OR IGNORE INTO edits(game_id) VALUES (?1)", [id]).map_err(e)?;
    for (k, v) in obj {
        match k.as_str() {
            "title" | "description" | "developer" | "publisher" => {
                let s = v.as_str().unwrap_or("").trim().to_string();
                let base = base_text(conn, id, k).unwrap_or_default();
                let val: Option<String> = if s.is_empty() || s == base { None } else { Some(s) };
                conn.execute(&format!("UPDATE edits SET {k} = ?1 WHERE game_id = ?2"), params![val, id]).map_err(e)?;
            }
            "year" => {
                let y = v.as_i64().unwrap_or(0);
                let base: i64 = conn.query_row("SELECT year FROM metadata WHERE game_id = ?1", [id], |r| r.get(0)).unwrap_or(0);
                let val = if y <= 0 || y == base { None } else { Some(y) };
                conn.execute("UPDATE edits SET year = ?1 WHERE game_id = ?2", params![val, id]).map_err(e)?;
            }
            "genres" | "tags" => {
                let list = str_list(v);
                let base = json_vec(&base_text(conn, id, k).unwrap_or_default());
                let val: Option<String> = if list == base { None } else { Some(serde_json::to_string(&list).map_err(e)?) };
                conn.execute(&format!("UPDATE edits SET {k} = ?1 WHERE game_id = ?2"), params![val, id]).map_err(e)?;
            }
            "notes" | "args" => {
                conn.execute(&format!("UPDATE edits SET {k} = ?1 WHERE game_id = ?2"), params![v.as_str().unwrap_or(""), id]).map_err(e)?;
            }
            "workDir" => {
                conn.execute("UPDATE edits SET work_dir = ?1 WHERE game_id = ?2", params![v.as_str().unwrap_or(""), id]).map_err(e)?;
            }
            "status" => {
                let s = v.as_str().unwrap_or("none");
                if !["none", "playing", "completed", "pending", "dropped"].contains(&s) {
                    return Err("estado desconocido".into());
                }
                conn.execute("UPDATE edits SET status = ?1 WHERE game_id = ?2", params![s, id]).map_err(e)?;
            }
            "favorite" => {
                conn.execute("UPDATE edits SET favorite = ?1 WHERE game_id = ?2", params![v.as_bool().unwrap_or(false) as i64, id]).map_err(e)?;
            }
            "steamAppid" => {
                conn.execute("UPDATE edits SET steam_appid = ?1 WHERE game_id = ?2", params![v.as_i64(), id]).map_err(e)?;
            }
            "cover" | "banner" | "logo" => {
                conn.execute(&format!("UPDATE edits SET {k} = ?1 WHERE game_id = ?2"), params![v.as_str(), id]).map_err(e)?;
            }
            "exePath" => {
                conn.execute("UPDATE sources SET exe_path = ?1, installed = (?1 <> '') WHERE game_id = ?2 AND platform = 'local'", params![v.as_str().unwrap_or(""), id]).map_err(e)?;
            }
            "collections" => {
                conn.execute("DELETE FROM game_collections WHERE game_id = ?1", [id]).map_err(e)?;
                for name in str_list(v) {
                    conn.execute("INSERT OR IGNORE INTO game_collections(game_id, name) VALUES (?1, ?2)", params![id, name]).map_err(e)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Tiempo base de un juego local (horas jugadas antes de usar Ludoteca).
pub fn set_base_minutes(conn: &Connection, game_id: &str, minutes: i64) -> Res<()> {
    let n = conn.execute("UPDATE sources SET minutes = ?1 WHERE game_id = ?2 AND platform = 'local'", params![minutes.max(0), game_id]).map_err(e)?;
    if n == 0 {
        return Err("Solo los juegos locales tienen tiempo base editable".into());
    }
    Ok(())
}

pub fn record_session(conn: &Connection, game_id: &str, platform: &str, start: &str, minutes: i64) -> Res<()> {
    if minutes <= 0 {
        return Ok(());
    }
    conn.execute("INSERT INTO sessions(game_id, platform, start, minutes) VALUES (?1, ?2, ?3, ?4)", params![game_id, platform, start, minutes]).map_err(e)?;
    Ok(())
}

pub fn delete_session(conn: &Connection, game_id: &str, start: &str) -> Res<()> {
    conn.execute("DELETE FROM sessions WHERE game_id = ?1 AND start = ?2", params![game_id, start]).map_err(e)?;
    Ok(())
}

// ----- Logros manuales -----

pub fn add_manual_achievement(conn: &Connection, game_id: &str, name: &str, description: &str) -> Res<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("El logro necesita un nombre".into());
    }
    let id = format!("m-{}", &new_id()[..10]);
    conn.execute(
        "INSERT INTO achievements(game_id, ach_id, origin, name, description) VALUES (?1, ?2, 'manual', ?3, ?4)",
        params![game_id, id, name, description.trim()],
    )
    .map_err(e)?;
    Ok(id)
}

pub fn set_achievement(conn: &Connection, game_id: &str, ach_id: &str, unlocked: bool) -> Res<()> {
    if unlocked {
        conn.execute("INSERT OR REPLACE INTO ach_manual(game_id, ach_id, unlocked_at) VALUES (?1, ?2, ?3)", params![game_id, ach_id, now_iso()]).map_err(e)?;
    } else {
        conn.execute("DELETE FROM ach_manual WHERE game_id = ?1 AND ach_id = ?2", params![game_id, ach_id]).map_err(e)?;
    }
    Ok(())
}

pub fn delete_manual_achievement(conn: &Connection, game_id: &str, ach_id: &str) -> Res<()> {
    conn.execute("DELETE FROM achievements WHERE game_id = ?1 AND ach_id = ?2 AND origin = 'manual'", params![game_id, ach_id]).map_err(e)?;
    conn.execute("DELETE FROM ach_manual WHERE game_id = ?1 AND ach_id = ?2", params![game_id, ach_id]).map_err(e)?;
    Ok(())
}

// ----- Duplicados -----

/// Renombra una colección (si ya existe otra con ese nombre, se unen).
pub fn rename_collection(conn: &Connection, old: &str, new: &str) -> Res<()> {
    let new = new.trim();
    if new.is_empty() || new.len() > 80 {
        return Err("El nombre de la colección no es válido".into());
    }
    conn.execute("UPDATE OR IGNORE game_collections SET name = ?1 WHERE name = ?2", params![new, old]).map_err(e)?;
    conn.execute("DELETE FROM game_collections WHERE name = ?1", [old]).map_err(e)?;
    Ok(())
}

/// Borra la colección (los juegos no se tocan).
pub fn delete_collection(conn: &Connection, name: &str) -> Res<()> {
    conn.execute("DELETE FROM game_collections WHERE name = ?1", [name]).map_err(e)?;
    Ok(())
}

/// Grupos de juegos con el mismo título normalizado.
pub fn find_duplicates(conn: &Connection) -> Res<Vec<Vec<String>>> {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    for g in library(conn)? {
        let k = crate::naming::loose_key(&g.title);
        if !k.is_empty() {
            groups.entry(k).or_default().push(g.id);
        }
    }
    let mut v: Vec<Vec<String>> = groups.into_values().filter(|g| g.len() > 1).collect();
    v.sort();
    Ok(v)
}

/// Une `drop_id` dentro de `keep_id`: fuentes, sesiones, logros y colecciones pasan al juego que se conserva.
/// Las ediciones del juego conservado mandan; las que le falten se rellenan con las del otro.
pub fn merge_games(conn: &mut Connection, keep_id: &str, drop_id: &str) -> Res<()> {
    if keep_id == drop_id {
        return Err("No se puede unir un juego consigo mismo".into());
    }
    let tx = crate::db::write_tx(conn).map_err(e)?;
    tx.execute("UPDATE sources SET game_id = ?1 WHERE game_id = ?2", params![keep_id, drop_id]).map_err(e)?;
    tx.execute("UPDATE sessions SET game_id = ?1 WHERE game_id = ?2", params![keep_id, drop_id]).map_err(e)?;
    tx.execute("UPDATE OR IGNORE achievements SET game_id = ?1 WHERE game_id = ?2", params![keep_id, drop_id]).map_err(e)?;
    tx.execute("UPDATE OR IGNORE ach_manual SET game_id = ?1 WHERE game_id = ?2", params![keep_id, drop_id]).map_err(e)?;
    tx.execute("INSERT OR IGNORE INTO game_collections(game_id, name) SELECT ?1, name FROM game_collections WHERE game_id = ?2", params![keep_id, drop_id]).map_err(e)?;
    tx.execute("INSERT OR IGNORE INTO edits(game_id) VALUES (?1)", [keep_id]).map_err(e)?;
    tx.execute(
        "UPDATE edits SET
            title = COALESCE(title, (SELECT title FROM edits WHERE game_id = ?2)),
            description = COALESCE(description, (SELECT description FROM edits WHERE game_id = ?2)),
            developer = COALESCE(developer, (SELECT developer FROM edits WHERE game_id = ?2)),
            publisher = COALESCE(publisher, (SELECT publisher FROM edits WHERE game_id = ?2)),
            year = COALESCE(year, (SELECT year FROM edits WHERE game_id = ?2)),
            genres = COALESCE(genres, (SELECT genres FROM edits WHERE game_id = ?2)),
            tags = COALESCE(tags, (SELECT tags FROM edits WHERE game_id = ?2)),
            steam_appid = COALESCE(steam_appid, (SELECT steam_appid FROM edits WHERE game_id = ?2)),
            cover = COALESCE(cover, (SELECT cover FROM edits WHERE game_id = ?2)),
            banner = COALESCE(banner, (SELECT banner FROM edits WHERE game_id = ?2)),
            logo = COALESCE(logo, (SELECT logo FROM edits WHERE game_id = ?2)),
            args = CASE WHEN args = '' THEN COALESCE((SELECT args FROM edits WHERE game_id = ?2), '') ELSE args END,
            work_dir = CASE WHEN work_dir = '' THEN COALESCE((SELECT work_dir FROM edits WHERE game_id = ?2), '') ELSE work_dir END,
            notes = CASE WHEN notes = '' THEN COALESCE((SELECT notes FROM edits WHERE game_id = ?2), '')
                         WHEN COALESCE((SELECT notes FROM edits WHERE game_id = ?2), '') = '' THEN notes
                         ELSE notes || char(10) || (SELECT notes FROM edits WHERE game_id = ?2) END,
            favorite = MAX(favorite, COALESCE((SELECT favorite FROM edits WHERE game_id = ?2), 0)),
            status = CASE WHEN status = 'none' THEN COALESCE((SELECT status FROM edits WHERE game_id = ?2), 'none') ELSE status END
         WHERE game_id = ?1",
        params![keep_id, drop_id],
    )
    .map_err(e)?;
    tx.execute(
        "UPDATE metadata SET
            description = CASE WHEN description = '' THEN COALESCE((SELECT description FROM metadata WHERE game_id = ?2), '') ELSE description END,
            developer = CASE WHEN developer = '' THEN COALESCE((SELECT developer FROM metadata WHERE game_id = ?2), '') ELSE developer END,
            publisher = CASE WHEN publisher = '' THEN COALESCE((SELECT publisher FROM metadata WHERE game_id = ?2), '') ELSE publisher END,
            year = CASE WHEN year = 0 THEN COALESCE((SELECT year FROM metadata WHERE game_id = ?2), 0) ELSE year END,
            genres = CASE WHEN genres = '[]' THEN COALESCE((SELECT genres FROM metadata WHERE game_id = ?2), '[]') ELSE genres END,
            tags = CASE WHEN tags = '[]' THEN COALESCE((SELECT tags FROM metadata WHERE game_id = ?2), '[]') ELSE tags END
         WHERE game_id = ?1",
        params![keep_id, drop_id],
    )
    .map_err(e)?;
    tx.execute("DELETE FROM games WHERE id = ?1", [drop_id]).map_err(e)?;
    tx.commit().map_err(e)?;
    Ok(())
}

/// Datos necesarios para lanzar un juego local registrado.
pub struct LaunchInfo {
    pub exe: String,
    pub args: String,
    pub work_dir: String,
}

pub fn local_launch_info(conn: &Connection, game_id: &str) -> Res<Option<LaunchInfo>> {
    conn.query_row(
        "SELECT s.exe_path, COALESCE(e.args, ''), COALESCE(e.work_dir, '')
         FROM sources s LEFT JOIN edits e ON e.game_id = s.game_id
         WHERE s.game_id = ?1 AND s.platform = 'local' AND s.exe_path <> ''",
        [game_id],
        |r| Ok(LaunchInfo { exe: r.get(0)?, args: r.get(1)?, work_dir: r.get(2)? }),
    )
    .optional()
    .map_err(e)
}

pub fn source_external(conn: &Connection, game_id: &str, platform: &str) -> Option<String> {
    conn.query_row("SELECT external_id FROM sources WHERE game_id = ?1 AND platform = ?2 LIMIT 1", params![game_id, platform], |r| r.get(0)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn conn() -> Connection {
        db::memory()
    }

    fn steam_game(c: &Connection, id: &str, title: &str, appid: &str, minutes: i64) {
        c.execute("INSERT INTO games(id,title,added_at,hue) VALUES (?1,?2,'2026-01-01T00:00:00Z',10)", params![id, title]).unwrap();
        c.execute("INSERT INTO sources(game_id,platform,external_id,title,minutes,installed) VALUES (?1,'steam',?2,?3,?4,1)", params![id, appid, title, minutes]).unwrap();
        c.execute("INSERT INTO metadata(game_id, developer) VALUES (?1, 'Valve')", [id]).unwrap();
    }

    #[test]
    fn juego_local_se_anade_y_no_se_duplica() {
        let c = conn();
        let id = add_local(&c, "Mi juego", "C:\\Juegos\\mi.exe").unwrap();
        let lib = library(&c).unwrap();
        assert_eq!(lib.len(), 1);
        assert_eq!(lib[0].platforms, vec!["local"]);
        assert_eq!(lib[0].exe_path, "C:\\Juegos\\mi.exe");
        assert!(add_local(&c, "Otro", "c:\\juegos\\MI.exe").is_err(), "misma ruta sin distinguir mayúsculas");
        assert!(add_local(&c, "  ", "C:\\x.exe").is_err());
        assert_eq!(id, lib[0].id);
    }

    #[test]
    fn las_ediciones_no_pisan_la_sincronizacion() {
        let c = conn();
        steam_game(&c, "s1", "Portal", "400", 120);
        save_edit(&c, "s1", &serde_json::json!({"title": "Mi Portal", "status": "completed", "favorite": true, "developer": "Valve"})).unwrap();
        let dev: Option<String> = c.query_row("SELECT developer FROM edits WHERE game_id='s1'", [], |r| r.get(0)).unwrap();
        assert_eq!(dev, None, "un valor igual al de origen no es una edición");
        c.execute("UPDATE games SET title = 'Portal (2007)' WHERE id='s1'", []).unwrap();
        c.execute("UPDATE metadata SET developer = 'Valve Corp.' WHERE game_id='s1'", []).unwrap();
        let g = &library(&c).unwrap()[0];
        assert_eq!(g.title, "Mi Portal", "la edición del usuario sigue mandando");
        assert_eq!(g.developer, "Valve Corp.", "lo no editado sí se actualiza");
        assert_eq!(g.status, "completed");
        assert!(g.favorite);
    }

    #[test]
    fn colecciones_se_renombran_se_unen_y_se_borran() {
        let c = crate::db::memory();
        let a = add_local(&c, "A", "C:\\a.exe").unwrap();
        let b = add_local(&c, "B", "C:\\b.exe").unwrap();
        save_edit(&c, &a, &serde_json::json!({"collections": ["Pendientes"]})).unwrap();
        save_edit(&c, &b, &serde_json::json!({"collections": ["Pendientes", "Favs"]})).unwrap();
        rename_collection(&c, "Pendientes", "Favs").unwrap();
        let g = library(&c).unwrap();
        assert!(g.iter().all(|x| x.collections == vec!["Favs".to_string()]));
        delete_collection(&c, "Favs").unwrap();
        assert!(library(&c).unwrap().iter().all(|x| x.collections.is_empty()));
        assert!(rename_collection(&c, "x", "  ").is_err());
    }

    #[test]
    fn estado_invalido_se_rechaza() {
        let c = conn();
        steam_game(&c, "s1", "Portal", "400", 0);
        assert!(save_edit(&c, "s1", &serde_json::json!({"status": "raro"})).is_err());
    }

    #[test]
    fn el_tiempo_local_no_se_cuenta_dos_veces_si_hay_steam() {
        let c = conn();
        steam_game(&c, "s1", "Portal", "400", 120);
        record_session(&c, "s1", "local", "2026-02-01T10:00:00Z", 30).unwrap();
        let g = &library(&c).unwrap()[0];
        assert_eq!(g.minutes, 120, "Steam ya incluye ese tiempo");
        assert_eq!(g.last_played.as_deref(), Some("2026-02-01T10:00:00Z"), "pero la última vez sí cuenta");
        let d = detail(&c, "s1").unwrap();
        assert_eq!(d.sessions.len(), 1);
        assert!(!d.sessions[0].counted);
    }

    #[test]
    fn el_tiempo_local_suma_en_juegos_locales() {
        let c = conn();
        let id = add_local(&c, "Solo local", "C:\\a.exe").unwrap();
        record_session(&c, &id, "local", "2026-02-01T10:00:00Z", 30).unwrap();
        record_session(&c, &id, "local", "2026-02-02T10:00:00Z", 45).unwrap();
        record_session(&c, &id, "local", "2026-02-03T10:00:00Z", 0).unwrap(); // ignorada
        let g = &library(&c).unwrap()[0];
        assert_eq!(g.minutes, 75);
        assert_eq!(detail(&c, &id).unwrap().sessions.len(), 2);
    }

    #[test]
    fn unir_duplicados_suma_horas_y_conserva_ediciones() {
        let mut c = conn();
        steam_game(&c, "s1", "Hades", "1145360", 600);
        let l = add_local(&c, "Hades", "C:\\Hades\\h.exe").unwrap();
        save_edit(&c, &l, &serde_json::json!({"notes": "versión GOG", "collections": ["Roguelikes"], "favorite": true})).unwrap();
        record_session(&c, &l, "local", "2026-03-01T10:00:00Z", 50).unwrap();
        c.execute("INSERT INTO achievements(game_id, ach_id, origin, name) VALUES ('s1','A','steam','Logro A')", []).unwrap();
        assert_eq!(find_duplicates(&c).unwrap().len(), 1);

        merge_games(&mut c, "s1", &l).unwrap();
        let lib = library(&c).unwrap();
        assert_eq!(lib.len(), 1);
        let g = &lib[0];
        assert_eq!(g.platforms, vec!["steam", "local"]);
        assert_eq!(g.minutes, 600, "Steam manda: las 50 min locales no se duplican");
        assert_eq!(g.notes, "versión GOG");
        assert!(g.favorite);
        assert_eq!(g.collections, vec!["Roguelikes"]);
        assert_eq!(g.exe_path, "C:\\Hades\\h.exe");
        assert_eq!(g.ach_total, 1);
        assert!(find_duplicates(&c).unwrap().is_empty());
        assert!(merge_games(&mut c, "s1", "s1").is_err());
    }

    #[test]
    fn logros_manuales_y_marcas() {
        let c = conn();
        let id = add_local(&c, "Juego", "C:\\j.exe").unwrap();
        let a = add_manual_achievement(&c, &id, "Terminar el tutorial", "").unwrap();
        add_manual_achievement(&c, &id, "Sin morir", "Nivel 3").unwrap();
        assert!(add_manual_achievement(&c, &id, " ", "").is_err());
        let g = &library(&c).unwrap()[0];
        assert_eq!((g.ach_done, g.ach_total), (0, 2));
        assert_eq!(g.achievements_source, "manual");
        set_achievement(&c, &id, &a, true).unwrap();
        assert_eq!(library(&c).unwrap()[0].ach_done, 1);
        assert!(detail(&c, &id).unwrap().achievements[0].unlocked_at.is_some());
        set_achievement(&c, &id, &a, false).unwrap();
        delete_manual_achievement(&c, &id, &a).unwrap();
        assert_eq!(library(&c).unwrap()[0].ach_total, 1);
    }

    #[test]
    fn borrar_un_juego_borra_todo_lo_suyo() {
        let c = conn();
        let id = add_local(&c, "Juego", "C:\\j.exe").unwrap();
        record_session(&c, &id, "local", "2026-01-01T00:00:00Z", 5).unwrap();
        save_edit(&c, &id, &serde_json::json!({"collections": ["X"], "notes": "n"})).unwrap();
        delete_game(&c, &id).unwrap();
        for t in ["sources", "sessions", "edits", "game_collections", "metadata"] {
            let n: i64 = c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap();
            assert_eq!(n, 0, "{t}");
        }
    }

    #[test]
    fn lanzar_solo_juegos_locales_registrados() {
        let c = conn();
        steam_game(&c, "s1", "Portal", "400", 0);
        assert!(local_launch_info(&c, "s1").unwrap().is_none(), "un juego de Steam no tiene exe local");
        assert!(local_launch_info(&c, "no-existe").unwrap().is_none());
        let id = add_local(&c, "Juego", "C:\\j.exe").unwrap();
        save_edit(&c, &id, &serde_json::json!({"args": "-windowed", "workDir": "C:\\"})).unwrap();
        let li = local_launch_info(&c, &id).unwrap().unwrap();
        assert_eq!((li.exe.as_str(), li.args.as_str(), li.work_dir.as_str()), ("C:\\j.exe", "-windowed", "C:\\"));
    }
}
