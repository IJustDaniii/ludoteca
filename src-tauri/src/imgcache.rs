//! Caché de imágenes remotas: se bajan solo cuando se van a ver (carga perezosa), se reducen
//! (portada ~300x450) y se guardan en WebP. Presupuesto en MB con borrado LRU. Las imágenes que sube
//! el usuario viven en otra carpeta (`images.rs`) y nunca cuentan ni se borran aquí.

use crate::db::library::now_iso;
use crate::net::Http;
use image::imageops::FilterType;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

type Res<T> = Result<T, String>;

pub const DEFAULT_BUDGET_MB: u64 = 500;
const MAX_DOWNLOAD: usize = 12 * 1024 * 1024;
const GAP: Duration = Duration::from_millis(120);

/// Servidores de imágenes de los que se acepta descargar (todo https).
const HOSTS: &[&str] = &["steamstatic.com", "steamgriddb.com", "epicgames.com", "epicgames.dev", "igdb.com", "unrealengine.com", "wikimedia.org"];

pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.contains('@') || host.contains(':') {
        return false;
    }
    HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// Tamaño máximo (ancho, alto) por tipo de imagen. La portada queda en ~300x450.
pub fn bounds(kind: &str) -> (u32, u32) {
    match kind {
        "banner" => (1920, 620),
        "logo" => (480, 240),
        "icon" => (64, 64),
        _ => (300, 450),
    }
}

pub fn file_name(url: &str) -> String {
    let h = Sha256::digest(url.as_bytes());
    let hex: String = h.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("{hex}.webp")
}

/// Reduce y codifica en WebP en memoria.
pub fn thumb(bytes: &[u8], kind: &str) -> Res<Vec<u8>> {
    let img = image::load_from_memory(bytes).map_err(|_| "Imagen no válida".to_string())?;
    let (w, h) = bounds(kind);
    let img = if img.width() > w || img.height() > h { img.resize(w, h, FilterType::Lanczos3) } else { img };
    let rgba = img.to_rgba8();
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out).encode(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Imagen ya guardada. Marca el uso (para el LRU) como mucho una vez por hora, para no escribir en cada vista.
/// Clave de la caché: la URL y el tamaño de destino (si cambia el tamaño, se vuelve a bajar).
pub fn ckey(url: &str, kind: &str) -> String {
    let (w, h) = bounds(kind);
    format!("{url}|{w}x{h}")
}

pub fn cached(conn: &Connection, dir: &Path, url: &str, kind: &str) -> Option<PathBuf> {
    let key = ckey(url, kind);
    let url = key.as_str();
    let (file, used): (String, String) = conn.query_row("SELECT file, last_used FROM image_cache WHERE url=?1", [url], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()??;
    let p = dir.join(&file);
    if !p.is_file() {
        let _ = conn.execute("DELETE FROM image_cache WHERE url=?1", [url]);
        return None;
    }
    if !crate::steam::is_fresh(&used, 1) {
        let _ = conn.execute("UPDATE image_cache SET last_used=?2 WHERE url=?1", params![url, now_iso()]);
    }
    Some(p)
}

/// Prefijo de las imágenes que se leen de la caché del cliente de Steam (sin red).
const LOCAL: &str = "steamlocal:";

/// Imagen que el propio cliente de Steam ya tiene guardada para un juego.
fn local_art(root: &Path, appid: u32, kind: &str, icon_url: Option<&str>) -> Option<PathBuf> {
    let base = root.join("appcache").join("librarycache").join(appid.to_string());
    // Los archivos están en la carpeta del juego o en una subcarpeta con nombre de hash.
    let mut files = vec![];
    for e in std::fs::read_dir(&base).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            files.extend(std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()));
        } else {
            files.push(p);
        }
    }
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let named = |wanted: &[&str]| wanted.iter().find_map(|w| files.iter().find(|p| name(p) == *w).cloned());
    match kind {
        "cover" => named(&["library_600x900_2x.jpg", "library_600x900.jpg", "library_capsule_2x.jpg", "library_capsule.jpg"]),
        "banner" => named(&["library_hero_2x.jpg", "library_hero.jpg"]),
        "logo" => named(&["logo_2x.png", "logo.png", "library_logo.png"]),
        "icon" => {
            let hashed = |p: &&PathBuf| {
                let n = name(p);
                n.len() == 44 && n.ends_with(".jpg") && n[..40].bytes().all(|b| b.is_ascii_hexdigit())
            };
            let wanted = icon_url.and_then(|u| u.rsplit('/').next()).map(str::to_lowercase);
            files.iter().find(|p| wanted.as_deref() == Some(name(p).as_str())).or_else(|| files.iter().find(hashed)).cloned()
        }
        _ => None,
    }
}

/// Baja (o lee del disco) una imagen y la deja reducida en WebP, sin tocar la base de datos.
pub fn load(http: &dyn Http, url: &str, kind: &str, gap: Duration) -> Res<Vec<u8>> {
    let raw = match url.strip_prefix(LOCAL) {
        Some(p) => std::fs::read(p).map_err(|e| e.to_string())?,
        None if allowed_url(url) => http.get_bytes(url, "image", gap, MAX_DOWNLOAD)?,
        None => return Err("Servidor de imágenes no permitido".into()),
    };
    thumb(&raw, kind)
}

pub fn store(conn: &Connection, dir: &Path, url: &str, kind: &str, webp: &[u8]) -> Res<PathBuf> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let key = ckey(url, kind);
    let name = file_name(&key);
    let path = dir.join(&name);
    std::fs::write(&path, webp).map_err(|e| e.to_string())?;
    let now = now_iso();
    conn.execute(
        "INSERT INTO image_cache(url,file,bytes,fetched_at,last_used) VALUES (?1,?2,?3,?4,?4) ON CONFLICT(url) DO UPDATE SET file=excluded.file, bytes=excluded.bytes, fetched_at=excluded.fetched_at, last_used=excluded.last_used",
        params![key, name, webp.len() as i64, now],
    )
    .map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn fetch_and_store(http: &dyn Http, conn: &Connection, dir: &Path, url: &str, kind: &str, budget: u64) -> Res<PathBuf> {
    let webp = load(http, url, kind, GAP)?;
    let path = store(conn, dir, url, kind, &webp)?;
    enforce_budget(conn, dir, budget)?;
    Ok(path)
}

/// Quita las imágenes menos usadas hasta quedar dentro del presupuesto. Nunca toca las del usuario.
pub fn enforce_budget(conn: &Connection, dir: &Path, budget: u64) -> Res<u64> {
    let mut total: i64 = conn.query_row("SELECT COALESCE(SUM(bytes),0) FROM image_cache", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let mut freed = 0u64;
    while total as u64 > budget {
        let row: Option<(String, String, i64)> = conn.query_row("SELECT url, file, bytes FROM image_cache ORDER BY last_used ASC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().map_err(|e| e.to_string())?;
        let Some((url, file, bytes)) = row else { break };
        if !file.contains(['/', '\\']) && !file.contains("..") {
            let _ = std::fs::remove_file(dir.join(&file));
        }
        conn.execute("DELETE FROM image_cache WHERE url=?1", [&url]).map_err(|e| e.to_string())?;
        total -= bytes;
        freed += bytes as u64;
    }
    Ok(freed)
}

pub fn stats(conn: &Connection) -> (i64, i64) {
    conn.query_row("SELECT count(*), COALESCE(SUM(bytes),0) FROM image_cache", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap_or((0, 0))
}

pub fn clear(conn: &Connection, dir: &Path) -> Res<()> {
    conn.execute("DELETE FROM image_cache", []).map_err(|e| e.to_string())?;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x == "webp") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

pub fn budget_bytes(conn: &Connection) -> u64 {
    crate::db::get_setting(conn, "cacheMb").and_then(|s| s.parse::<u64>().ok()).unwrap_or(DEFAULT_BUDGET_MB).clamp(50, 20_000) * 1024 * 1024
}

/// Candidatas para un juego, de más a menos preferida: la elegida por el usuario, la que ya tiene el
/// cliente de Steam en este PC y las de la tienda (rutas con hash primero, ruta fija de reserva).
pub fn candidates(conn: &Connection, game_id: &str, kind: &str, steam: Option<&Path>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let appid = crate::steam::appid_of(conn, game_id);
    let local = |icon: Option<&str>| steam.zip(appid).and_then(|(root, a)| local_art(root, a, kind, icon)).map(|p| format!("{LOCAL}{}", p.to_string_lossy()));
    if kind == "icon" {
        let url = conn.query_row("SELECT url FROM game_icons WHERE game_id=?1", [game_id], |r| r.get::<_, String>(0)).ok();
        out.extend(local(url.as_deref()));
        if let Some(u) = url {
            out.extend(Some(u.replace(crate::steam::OLD_ICON_BASE, crate::steam::ICON_BASE)).filter(|u| allowed_url(u)));
        }
        return out;
    }
    if let Ok(u) = conn.query_row("SELECT url FROM remote_images WHERE game_id=?1 AND kind=?2", params![game_id, kind], |r| r.get::<_, String>(0)) {
        out.extend(Some(u).filter(|u| allowed_url(u)));
    }
    out.extend(local(None));
    if let Some(appid) = appid {
        let opts = crate::steam::image_options(conn, appid);
        if let Some(a) = opts[kind].as_array() {
            out.extend(a.iter().filter_map(|x| x.as_str()).filter(|u| allowed_url(u)).map(String::from));
        }
    }
    out.dedup();
    out
}

/// Devuelve el archivo de la imagen de un juego. Primero lo que ya hay guardado (sin red); solo si no hay
/// nada se lee o descarga, una candidata tras otra hasta que una funcione.
pub fn image_for(http: &dyn Http, conn: &Connection, dir: &Path, game_id: &str, kind: &str, steam: Option<&Path>) -> Res<Option<PathBuf>> {
    if !(crate::images::kind_ok(kind) || kind == "icon") {
        return Err("tipo de imagen desconocido".into());
    }
    let urls = candidates(conn, game_id, kind, steam);
    for u in &urls {
        if let Some(p) = cached(conn, dir, u, kind) {
            return Ok(Some(p));
        }
    }
    let budget = budget_bytes(conn);
    for u in &urls {
        if let Ok(p) = fetch_and_store(http, conn, dir, u, kind, budget) {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::sync::Mutex;

    struct Bin {
        data: Vec<u8>,
        fail_first: bool,
        calls: Mutex<Vec<String>>,
    }
    impl Http for Bin {
        fn get(&self, _: &str, _: &str, _: Duration) -> Res<String> {
            Err("no".into())
        }
        fn get_bytes(&self, url: &str, _: &str, _: Duration, _: usize) -> Res<Vec<u8>> {
            let mut c = self.calls.lock().unwrap();
            c.push(url.to_string());
            if self.fail_first && c.len() == 1 { Err("HTTP 404".into()) } else { Ok(self.data.clone()) }
        }
        fn get_with(&self, _: &str, _: &str, _: Duration, _: &[(&str, &str)]) -> Res<String> {
            Err("no".into())
        }
        fn post_text(&self, _: &str, _: &str, _: Duration, _: &[(&str, &str)], _: &str) -> Res<String> {
            Err("no".into())
        }
        fn post_form(&self, _: &str, _: &str, _: &[(String, String)]) -> Res<String> {
            Err("no".into())
        }
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x % 251) as u8, (y % 241) as u8, ((x * y) % 255) as u8, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn solo_servidores_de_imagenes_conocidos() {
        assert!(allowed_url("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1/x.jpg"));
        assert!(allowed_url("https://cdn2.steamgriddb.com/grid/a.png"));
        assert!(allowed_url("https://images.igdb.com/igdb/image/upload/t_cover_big/a.jpg"));
        assert!(!allowed_url("http://shared.akamai.steamstatic.com/x.jpg"), "solo https");
        assert!(!allowed_url("https://evil.example/steamstatic.com/x.jpg"));
        assert!(!allowed_url("https://steamstatic.com.evil.example/x.jpg"));
        assert!(!allowed_url("https://user@steamstatic.com/x.jpg"));
    }

    #[test]
    fn reduce_la_portada_a_300x450_en_webp() {
        let out = thumb(&png(600, 900), "cover").unwrap();
        let img = image::load_from_memory_with_format(&out, image::ImageFormat::WebP).unwrap();
        assert_eq!((img.width(), img.height()), (300, 450));
        let small = image::load_from_memory(&thumb(&png(100, 150), "cover").unwrap()).unwrap();
        assert_eq!(small.width(), 100, "no agranda");
        assert!(thumb(b"no es una imagen", "cover").is_err());
    }

    #[test]
    fn descarga_una_vez_y_prueba_la_siguiente_candidata() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = db::memory();
        crate::steam::sync_library(&mut c, &[crate::steam::Owned { appid: 7, name: "Juego".into(), minutes: 1, last_played: None, icon: None }], &Default::default()).unwrap();
        c.execute("INSERT INTO steam_assets(appid,json,fetched_at) VALUES (7, ?1, '2026-01-01T00:00:00Z')", [r#"{"cover":["https://shared.akamai.steamstatic.com/a.jpg","https://shared.akamai.steamstatic.com/b.jpg"]}"#]).unwrap();
        let http = Bin { data: png(600, 900), fail_first: true, calls: Mutex::new(vec![]) };
        let p = image_for(&http, &c, dir.path(), "steam-7", "cover", None).unwrap().expect("alguna candidata funciona");
        assert!(p.is_file());
        assert_eq!(http.calls.lock().unwrap().len(), 2, "la primera dio 404 y se pasó a la siguiente");
        // Segunda vez: sale de la caché y no hay peticiones nuevas.
        let again = image_for(&http, &c, dir.path(), "steam-7", "cover", None).unwrap().unwrap();
        assert_eq!(again, p);
        assert_eq!(http.calls.lock().unwrap().len(), 2);
        assert_eq!(stats(&c).0, 1);
    }

    #[test]
    fn la_eleccion_del_usuario_va_la_primera_y_la_sincronizacion_no_la_pisa() {
        let mut c = db::memory();
        crate::steam::sync_library(&mut c, &[crate::steam::Owned { appid: 7, name: "Juego".into(), minutes: 1, last_played: None, icon: None }], &Default::default()).unwrap();
        c.execute("INSERT INTO remote_images(game_id,kind,url,source) VALUES ('steam-7','cover','https://cdn2.steamgriddb.com/grid/mia.png','user')", []).unwrap();
        assert_eq!(candidates(&c, "steam-7", "cover", None)[0], "https://cdn2.steamgriddb.com/grid/mia.png");
    }

    #[test]
    fn lru_respeta_el_presupuesto_y_borra_lo_menos_usado() {
        let dir = tempfile::tempdir().unwrap();
        let c = db::memory();
        for (i, used) in ["2026-01-01T00:00:00Z", "2026-03-01T00:00:00Z", "2026-02-01T00:00:00Z"].iter().enumerate() {
            let f = format!("f{i}.webp");
            std::fs::write(dir.path().join(&f), vec![0u8; 100]).unwrap();
            c.execute("INSERT INTO image_cache(url,file,bytes,fetched_at,last_used) VALUES (?1,?2,100,?3,?3)", params![format!("u{i}"), f, used]).unwrap();
        }
        let freed = enforce_budget(&c, dir.path(), 200).unwrap();
        assert_eq!(freed, 100);
        assert!(!dir.path().join("f0.webp").exists(), "el más antiguo se va");
        assert!(dir.path().join("f1.webp").exists() && dir.path().join("f2.webp").exists());
        assert_eq!(stats(&c), (2, 200));
        clear(&c, dir.path()).unwrap();
        assert_eq!(stats(&c), (0, 0));
    }

    #[test]
    fn las_imagenes_del_usuario_no_se_tocan_al_limpiar_la_cache() {
        let cache = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        std::fs::write(user.path().join("mia.webp"), b"x").unwrap();
        std::fs::write(cache.path().join("a.webp"), b"x").unwrap();
        let c = db::memory();
        clear(&c, cache.path()).unwrap();
        assert!(user.path().join("mia.webp").exists());
        assert!(!cache.path().join("a.webp").exists());
    }

    #[test]
    fn usa_las_imagenes_que_ya_tiene_el_cliente_de_steam() {
        let steam = tempfile::tempdir().unwrap();
        let app = steam.path().join("appcache/librarycache/7");
        std::fs::create_dir_all(app.join("abc")).unwrap();
        let icon = "0123456789012345678901234567890123456789.jpg";
        std::fs::write(app.join(icon), png(32, 32)).unwrap();
        std::fs::write(app.join("abc/library_600x900.jpg"), png(600, 900)).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut c = db::memory();
        crate::steam::sync_library(&mut c, &[crate::steam::Owned { appid: 7, name: "Juego".into(), minutes: 1, last_played: None, icon: Some(format!("{}7/{icon}", crate::steam::OLD_ICON_BASE)) }], &Default::default()).unwrap();
        let http = Bin { data: png(10, 10), fail_first: false, calls: Mutex::new(vec![]) };
        for kind in ["icon", "cover"] {
            assert!(image_for(&http, &c, dir.path(), "steam-7", kind, Some(steam.path())).unwrap().is_some());
        }
        assert!(http.calls.lock().unwrap().is_empty(), "sin peticiones de red");
        assert!(candidates(&c, "steam-7", "icon", None)[0].starts_with(crate::steam::ICON_BASE), "la ruta antigua se corrige");
    }
}
