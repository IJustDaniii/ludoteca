//! Epic Games Store mediante `legendary` (GPL-3.0). Usa servicios internos de Epic, así que va
//! aislado y se puede desactivar en Ajustes. El inicio de sesión ocurre en el navegador: Ludoteca
//! nunca pide ni guarda la contraseña de Epic. El token de legendary se guarda cifrado con DPAPI
//! y solo existe en claro mientras corre un comando.

use crate::db::library::{hue_of, now_iso};
use crate::net::Http;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Res<T> = Result<T, String>;

pub const VERSION: &str = "0.21.1";
pub const DOWNLOAD_URL: &str = "https://github.com/derrod/legendary/releases/download/0.21.1/legendary_windows_x64.exe";
pub const SHA256: &str = "6be77857dc0a6dd33ea7442ce8b5291944ec6da53757f81ca95b57ce794baf5b";
pub const LOGIN_URL: &str = "https://legendary.gl/epiclogin";
const MAX_BYTES: usize = 120 * 1024 * 1024;

/// URL de protocolo para lanzar un juego instalado con el launcher de Epic.
pub fn launch_url(app_name: &str) -> Res<String> {
    if !valid_app_name(app_name) {
        return Err("Identificador de Epic no válido".into());
    }
    Ok(format!("com.epicgames.launcher://apps/{app_name}?action=launch&silent=true"))
}

pub fn valid_app_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Código de autorización de Epic (32 caracteres alfanuméricos).
pub fn valid_code(s: &str) -> bool {
    s.len() == 32 && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Saca el código de lo que el usuario pegue: el JSON completo de Epic, comillas o el código solo.
pub fn extract_code(pasted: &str) -> Option<String> {
    let t = pasted.trim();
    if let Ok(v) = serde_json::from_str::<Value>(t)
        && let Some(c) = v["authorizationCode"].as_str()
    {
        return valid_code(c).then(|| c.to_string());
    }
    let c = t.trim_matches(|c: char| c == '"' || c.is_whitespace());
    valid_code(c).then(|| c.to_string())
}

// ---------------------------------------------------------------- cifrado del token (DPAPI)

#[cfg(windows)]
pub mod dpapi {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: `input` apunta a `data` durante la llamada; la salida se copia y se libera con LocalFree.
        unsafe {
            CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).map_err(|e| format!("No se pudo cifrar el token: {e}"))?;
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Ok(v)
        }
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: igual que `protect`.
        unsafe {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).map_err(|e| format!("No se pudo descifrar el token: {e}"))?;
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Ok(v)
        }
    }
}

// ---------------------------------------------------------------- legendary

pub struct Legendary {
    pub exe: PathBuf,
    pub config: PathBuf,
}

impl Legendary {
    pub fn new(data: &Path) -> Legendary {
        let dir = data.join("legendary");
        Legendary { exe: dir.join("legendary.exe"), config: dir.join("config") }
    }
    fn token_file(&self) -> PathBuf {
        self.config.parent().unwrap_or(&self.config).join("token.bin")
    }
    fn plain_token(&self) -> PathBuf {
        self.config.join("user.json")
    }
    pub fn installed(&self) -> bool {
        self.exe.is_file()
    }
    pub fn logged_in(&self) -> bool {
        self.token_file().is_file()
    }

    /// Descarga la versión fija y la acepta solo si el SHA-256 coincide.
    pub fn install(&self, http: &dyn Http) -> Res<()> {
        let bytes = http.get_bytes(DOWNLOAD_URL, "epic.legendary", Duration::ZERO, MAX_BYTES)?;
        verify_sha256(&bytes, SHA256)?;
        std::fs::create_dir_all(self.exe.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.config).map_err(|e| e.to_string())?;
        let tmp = self.exe.with_extension("part");
        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.exe).map_err(|e| e.to_string())
    }

    /// Ejecuta legendary con su configuración propia. El token se descifra solo durante el comando.
    pub fn run(&self, args: &[&str], timeout: Duration) -> Res<CmdOutput> {
        if !self.installed() {
            return Err("Falta legendary: conecta Epic en Ajustes para descargarlo.".into());
        }
        std::fs::create_dir_all(&self.config).map_err(|e| e.to_string())?;
        self.restore_token()?;
        let out = self.spawn(args, timeout);
        // Pase lo que pase, el token vuelve a quedar cifrado y se borra el archivo en claro.
        let saved = self.stash_token();
        let out = out?;
        saved?;
        Ok(out)
    }

    fn restore_token(&self) -> Res<()> {
        let tf = self.token_file();
        if !tf.is_file() {
            return Ok(());
        }
        let enc = std::fs::read(&tf).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        let plain = dpapi::unprotect(&enc)?;
        #[cfg(not(windows))]
        let plain = enc;
        std::fs::write(self.plain_token(), plain).map_err(|e| e.to_string())
    }

    /// Cifra el token (puede haberse renovado) y borra el archivo en claro.
    fn stash_token(&self) -> Res<()> {
        let p = self.plain_token();
        if !p.is_file() {
            return Ok(());
        }
        let plain = std::fs::read(&p).map_err(|e| e.to_string());
        let res = plain.and_then(|plain| {
            #[cfg(windows)]
            let enc = dpapi::protect(&plain)?;
            #[cfg(not(windows))]
            let enc = plain;
            std::fs::write(self.token_file(), enc).map_err(|e| e.to_string())
        });
        let _ = std::fs::remove_file(&p);
        res
    }

    fn spawn(&self, args: &[&str], timeout: Duration) -> Res<CmdOutput> {
        use std::io::Read;
        use std::process::{Command, Stdio};
        let mut cmd = Command::new(&self.exe);
        cmd.args(args).env("LEGENDARY_CONFIG_PATH", &self.config).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // sin ventana de consola
        }
        let mut child = cmd.spawn().map_err(|e| format!("No se pudo ejecutar legendary: {e}"))?;
        let mut so = child.stdout.take();
        let mut se = child.stderr.take();
        let t_out = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(o) = so.as_mut() {
                let mut b = vec![];
                let _ = o.read_to_end(&mut b);
                s = String::from_utf8_lossy(&b).to_string();
            }
            s
        });
        let t_err = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(o) = se.as_mut() {
                let mut b = vec![];
                let _ = o.read_to_end(&mut b);
                s = String::from_utf8_lossy(&b).to_string();
            }
            s
        });
        let deadline = std::time::Instant::now() + timeout;
        let status = loop {
            if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
                break st;
            }
            if std::time::Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("legendary tardó demasiado y se canceló".into());
            }
            std::thread::sleep(Duration::from_millis(150));
        };
        Ok(CmdOutput { stdout: t_out.join().unwrap_or_default(), stderr: t_err.join().unwrap_or_default(), ok: status.success() })
    }

    pub fn logout(&self) {
        let _ = std::fs::remove_file(self.token_file());
        let _ = std::fs::remove_file(self.plain_token());
    }
}

pub struct CmdOutput {
    pub stdout: String,
    pub stderr: String,
    pub ok: bool,
}

/// Lo que ejecuta comandos de legendary (en las pruebas, un simulador).
pub trait Runner {
    fn exec(&self, args: &[&str]) -> Res<CmdOutput>;
}

impl Runner for Legendary {
    fn exec(&self, args: &[&str]) -> Res<CmdOutput> {
        self.run(args, Duration::from_secs(180))
    }
}

pub fn verify_sha256(bytes: &[u8], expected: &str) -> Res<()> {
    let got = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    if got.eq_ignore_ascii_case(expected) { Ok(()) } else { Err("La descarga de legendary no coincide con la huella esperada (SHA-256). No se ha instalado.".into()) }
}

// ---------------------------------------------------------------- biblioteca

#[derive(Debug, Clone, PartialEq)]
pub struct EpicGame {
    pub app_name: String,
    pub title: String,
    pub description: String,
    pub developer: String,
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub logo: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpicInstalled {
    pub app_name: String,
    pub path: String,
}

pub fn parse_library(json: &str) -> Res<Vec<EpicGame>> {
    let v: Value = serde_json::from_str(json.trim()).map_err(|_| "Respuesta inesperada de legendary".to_string())?;
    let arr = v.as_array().ok_or("Respuesta inesperada de legendary")?;
    let img = |meta: &Value, kinds: &[&str]| -> Option<String> {
        let imgs = meta["keyImages"].as_array()?;
        kinds.iter().find_map(|k| imgs.iter().find(|i| i["type"].as_str() == Some(k)).and_then(|i| i["url"].as_str()).map(String::from))
    };
    Ok(arr
        .iter()
        .filter_map(|g| {
            let app_name = g["app_name"].as_str()?.to_string();
            if !valid_app_name(&app_name) {
                return None;
            }
            let meta = &g["metadata"];
            // Contenido adicional (DLC) y entradas sin título no son juegos de la biblioteca.
            if meta.get("mainGameItem").is_some_and(|m| !m.is_null()) {
                return None;
            }
            let title = g["app_title"].as_str().or(meta["title"].as_str())?.to_string();
            Some(EpicGame {
                app_name,
                title,
                description: meta["description"].as_str().unwrap_or("").to_string(),
                developer: meta["developer"].as_str().unwrap_or("").to_string(),
                cover: img(meta, &["DieselGameBoxTall", "OfferImageTall"]),
                banner: img(meta, &["DieselGameBox", "OfferImageWide", "Thumbnail"]),
                logo: img(meta, &["DieselGameBoxLogo"]),
            })
        })
        .collect())
}

pub fn parse_installed(json: &str) -> Vec<EpicInstalled> {
    let Ok(v) = serde_json::from_str::<Value>(json.trim()) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| Some(EpicInstalled { app_name: g["app_name"].as_str()?.to_string(), path: g["install_path"].as_str().unwrap_or("").to_string() }))
                .collect()
        })
        .unwrap_or_default()
}

pub fn fetch_library(r: &dyn Runner) -> Res<(Vec<EpicGame>, Vec<EpicInstalled>)> {
    let list = r.exec(&["list", "--json"])?;
    if !list.ok {
        return Err(friendly(&list.stderr));
    }
    let games = parse_library(&list.stdout)?;
    // Instalados: si falla, la biblioteca sigue valiendo.
    let inst = r.exec(&["list-installed", "--json"]).ok().filter(|o| o.ok).map(|o| parse_installed(&o.stdout)).unwrap_or_default();
    Ok((games, inst))
}

fn friendly(stderr: &str) -> String {
    let low = stderr.to_lowercase();
    if low.contains("not logged in") || low.contains("login") || low.contains("auth") {
        "La sesión de Epic ha caducado. Vuelve a iniciar sesión en Ajustes.".into()
    } else {
        let last = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("error desconocido");
        format!("legendary falló: {}", last.chars().take(200).collect::<String>())
    }
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub added: usize,
    pub updated: usize,
    pub total: usize,
}

/// Biblioteca de Epic → base de datos. No toca las ediciones del usuario. Sin tiempo de juego (Epic no lo da).
pub fn sync_library(conn: &mut Connection, games: &[EpicGame], installed: &[EpicInstalled]) -> Res<SyncReport> {
    let inst: HashMap<&str, &EpicInstalled> = installed.iter().map(|i| (i.app_name.as_str(), i)).collect();
    let tx = crate::db::write_tx(conn).map_err(|e| e.to_string())?;
    let mut rep = SyncReport { total: games.len(), ..Default::default() };
    for g in games {
        let i = inst.get(g.app_name.as_str());
        let (flag, path) = (i.is_some() as i64, i.map(|i| i.path.clone()).unwrap_or_default());
        let existing: Option<(i64, String)> = tx
            .query_row("SELECT id, game_id FROM sources WHERE platform='epic' AND external_id=?1", [&g.app_name], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(|e| e.to_string())?;
        let game_id = if let Some((sid, gid)) = existing {
            tx.execute("UPDATE sources SET title=?1, installed=?2, install_path=?3 WHERE id=?4", params![g.title, flag, path, sid]).map_err(|e| e.to_string())?;
            rep.updated += 1;
            gid
        } else {
            let gid = format!("epic-{}", g.app_name);
            tx.execute("INSERT OR IGNORE INTO games(id,title,added_at,hue) VALUES (?1,?2,?3,?4)", params![gid, g.title, now_iso(), hue_of(&g.title)]).map_err(|e| e.to_string())?;
            tx.execute("INSERT OR IGNORE INTO metadata(game_id) VALUES (?1)", [&gid]).map_err(|e| e.to_string())?;
            tx.execute("INSERT INTO sources(game_id,platform,external_id,title,installed,install_path) VALUES (?1,'epic',?2,?3,?4,?5)", params![gid, g.app_name, g.title, flag, path]).map_err(|e| e.to_string())?;
            rep.added += 1;
            gid
        };
        tx.execute(
            "UPDATE metadata SET description=CASE WHEN ?2<>'' THEN ?2 ELSE description END, developer=CASE WHEN ?3<>'' THEN ?3 ELSE developer END, updated_at=?4 WHERE game_id=?1",
            params![game_id, g.description, g.developer, now_iso()],
        )
        .map_err(|e| e.to_string())?;
        for (kind, url) in [("cover", &g.cover), ("banner", &g.banner), ("logo", &g.logo)] {
            if let Some(u) = url {
                tx.execute("INSERT INTO remote_images(game_id,kind,url) VALUES (?1,?2,?3) ON CONFLICT(game_id,kind) DO UPDATE SET url=excluded.url WHERE remote_images.source='sync'", params![game_id, kind, u]).map_err(|e| e.to_string())?;
            }
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(rep)
}

// ---------------------------------------------------------------- logros

#[derive(Debug, Clone, PartialEq)]
pub struct EpicAch {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    pub hidden: bool,
    pub rarity: Option<f64>,
    pub unlocked_at: Option<String>,
}

/// Lee la salida de `legendary achievements --json` con tolerancia: acepta una lista o un objeto con la lista dentro.
pub fn parse_achievements(json: &str) -> Res<Vec<EpicAch>> {
    let v: Value = serde_json::from_str(json.trim()).map_err(|_| "Respuesta inesperada de legendary".to_string())?;
    let list = if v.is_array() { v } else { ["achievements", "items", "data"].iter().find_map(|k| v.get(k).filter(|x| x.is_array()).cloned()).ok_or("Sin lista de logros")? };
    let s = |x: &Value, keys: &[&str]| keys.iter().find_map(|k| x[k].as_str().filter(|s| !s.is_empty())).map(String::from);
    Ok(list
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .filter_map(|a| {
            let id = s(a, &["name", "id", "achievementName"])?;
            let unlocked = a["unlocked"].as_bool().unwrap_or(false) || a["unlockDate"].as_str().is_some_and(|d| !d.is_empty() && !d.starts_with("9999") && !d.starts_with("0001"));
            let when = s(a, &["unlockDate", "unlocked_at", "unlockTime"]).filter(|_| unlocked);
            Some(EpicAch {
                name: s(a, &["unlockedDisplayName", "displayName", "title"]).unwrap_or_else(|| id.clone()),
                description: s(a, &["unlockedDescription", "description", "lockedDescription"]).unwrap_or_default(),
                icon: s(a, &["unlockedIconLink", "iconLink", "icon"]),
                hidden: a["hidden"].as_bool().unwrap_or(false),
                rarity: a["rarity"]["percent"].as_f64().or(a["percent"].as_f64()),
                unlocked_at: when.or(if unlocked { Some(now_iso()) } else { None }),
                id,
            })
        })
        .collect())
}

pub fn apply_achievements(conn: &mut Connection, game_id: &str, list: &[EpicAch]) -> Res<()> {
    let tx = crate::db::write_tx(conn).map_err(|e| e.to_string())?;
    for a in list {
        tx.execute(
            "INSERT INTO achievements(game_id,ach_id,origin,name,description,icon,rarity,hidden,unlocked_at) VALUES (?1,?2,'epic',?3,?4,?5,?6,?7,?8)
             ON CONFLICT(game_id,ach_id) DO UPDATE SET name=excluded.name, description=excluded.description, icon=excluded.icon, rarity=excluded.rarity, hidden=excluded.hidden, unlocked_at=excluded.unlocked_at",
            params![game_id, a.id, a.name, a.description, a.icon, a.rarity, a.hidden as i64, a.unlocked_at],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute("INSERT INTO ach_meta(game_id,fetched_at) VALUES (?1,?2) ON CONFLICT(game_id) DO UPDATE SET fetched_at=excluded.fetched_at", params![game_id, now_iso()]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

/// Logros de un juego de Epic (al abrir la ficha, como mucho cada 24 h).
pub fn refresh_achievements(r: &dyn Runner, conn: &mut Connection, game_id: &str, force: bool) -> Res<bool> {
    let app: Option<String> = conn.query_row("SELECT external_id FROM sources WHERE game_id=?1 AND platform='epic'", [game_id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    let Some(app) = app else { return Ok(false) };
    if !force && !crate::steam::achievements_stale(conn, game_id) {
        return Ok(false);
    }
    if !valid_app_name(&app) {
        return Err("Identificador de Epic no válido".into());
    }
    let out = r.exec(&["achievements", &app, "--json"])?;
    if !out.ok {
        return Err(friendly(&out.stderr));
    }
    let list = parse_achievements(&out.stdout)?;
    apply_achievements(conn, game_id, &list)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::net::fake::Fake;
    use std::cell::RefCell;

    struct Sim {
        routes: Vec<(&'static str, &'static str)>,
        calls: RefCell<Vec<String>>,
    }
    impl Runner for Sim {
        fn exec(&self, args: &[&str]) -> Res<CmdOutput> {
            let line = args.join(" ");
            self.calls.borrow_mut().push(line.clone());
            match self.routes.iter().find(|(k, _)| line.starts_with(k)) {
                Some((_, out)) => Ok(CmdOutput { stdout: out.to_string(), stderr: String::new(), ok: true }),
                None => Ok(CmdOutput { stdout: String::new(), stderr: "ERROR: unknown command".into(), ok: false }),
            }
        }
    }

    const LIST: &str = r#"[
      {"app_name":"Sugar","app_title":"Rocket League","metadata":{"description":"Futbol con coches","developer":"Psyonix",
        "keyImages":[{"type":"DieselGameBoxTall","url":"https://cdn.epic/tall.jpg"},{"type":"DieselGameBox","url":"https://cdn.epic/wide.jpg"},{"type":"DieselGameBoxLogo","url":"https://cdn.epic/logo.png"}]}},
      {"app_name":"SugarDLC","app_title":"Pack","metadata":{"mainGameItem":{"id":"x"}}},
      {"app_name":"bad name!","app_title":"X","metadata":{}}]"#;
    const INSTALLED: &str = r#"[{"app_name":"Sugar","title":"Rocket League","install_path":"D:\\Epic\\RL"}]"#;

    #[test]
    fn lee_la_biblioteca_y_salta_dlc_y_nombres_raros() {
        let g = parse_library(LIST).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].title, "Rocket League");
        assert_eq!(g[0].cover.as_deref(), Some("https://cdn.epic/tall.jpg"));
        assert_eq!(g[0].logo.as_deref(), Some("https://cdn.epic/logo.png"));
        assert!(parse_library("no es json").is_err());
        assert_eq!(parse_installed(INSTALLED)[0].path, "D:\\Epic\\RL");
        assert!(parse_installed("basura").is_empty());
    }

    #[test]
    fn sincroniza_sin_duplicar_con_instalados_e_imagenes() {
        let sim = Sim { routes: vec![("list --json", LIST), ("list-installed", INSTALLED)], calls: RefCell::new(vec![]) };
        let (g, i) = fetch_library(&sim).unwrap();
        let mut c = db::memory();
        let r = sync_library(&mut c, &g, &i).unwrap();
        assert_eq!((r.added, r.updated), (1, 0));
        let r = sync_library(&mut c, &g, &i).unwrap();
        assert_eq!((r.added, r.updated), (0, 1));
        let lib = crate::db::library::library(&c).unwrap();
        assert_eq!(lib.len(), 1);
        assert_eq!((lib[0].platforms.clone(), lib[0].installed, lib[0].developer.as_str()), (vec!["epic".to_string()], true, "Psyonix"));
        assert_eq!(lib[0].minutes, 0, "Epic no da tiempo de juego");
        let n: i64 = c.query_row("SELECT count(*) FROM remote_images", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 3);
    }

    #[test]
    fn logros_de_epic_con_ttl() {
        let mut c = db::memory();
        let (g, i) = (parse_library(LIST).unwrap(), vec![]);
        sync_library(&mut c, &g, &i).unwrap();
        let ach = r#"{"achievements":[{"name":"A","unlockedDisplayName":"Primer gol","unlockedDescription":"Marca","unlocked":true,"unlockDate":"2025-05-01T10:00:00Z","rarity":{"percent":12.5}},
                     {"name":"B","displayName":"Hat-trick","hidden":true,"unlocked":false,"unlockDate":"9999-12-31T23:59:59Z"}]}"#;
        let sim = Sim { routes: vec![("achievements Sugar --json", ach)], calls: RefCell::new(vec![]) };
        assert!(refresh_achievements(&sim, &mut c, "epic-Sugar", false).unwrap());
        let gm = &crate::db::library::library(&c).unwrap()[0];
        assert_eq!((gm.ach_done, gm.ach_total, gm.achievements_source.as_str()), (1, 2, "epic"));
        assert!(!refresh_achievements(&sim, &mut c, "epic-Sugar", false).unwrap(), "frescos: no se vuelve a pedir");
        assert_eq!(sim.calls.borrow().len(), 1);
    }

    #[test]
    fn errores_legibles_y_sin_comando() {
        let sim = Sim { routes: vec![], calls: RefCell::new(vec![]) };
        assert!(fetch_library(&sim).unwrap_err().starts_with("legendary falló"));
        let mut c = db::memory();
        assert!(!refresh_achievements(&sim, &mut c, "nope", false).unwrap());
    }

    #[test]
    fn el_codigo_de_epic_se_extrae_de_lo_pegado() {
        let code = "a1b2c3d4e5f60718293a4b5c6d7e8f90";
        assert_eq!(extract_code(code).as_deref(), Some(code));
        assert_eq!(extract_code(&format!("\"{code}\"")).as_deref(), Some(code));
        assert_eq!(extract_code(&format!("{{\"redirectUrl\":\"x\",\"authorizationCode\":\"{code}\",\"sid\":null}}")).as_deref(), Some(code));
        assert_eq!(extract_code("hola"), None);
        assert_eq!(extract_code("{\"authorizationCode\":\"corto\"}"), None);
    }

    #[test]
    fn la_descarga_solo_se_acepta_con_la_huella_correcta() {
        // SHA-256 de "abc".
        let h = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_sha256(b"abc", h).is_ok());
        assert!(verify_sha256(b"abd", h).is_err());
        let dir = tempfile::tempdir().unwrap();
        let l = Legendary::new(dir.path());
        let fake = Fake::with(&[("legendary_windows_x64.exe", "contenido falso")]);
        assert!(l.install(&fake).is_err());
        assert!(!l.installed(), "una descarga que no coincide no se instala");
    }

    #[test]
    fn lanzamiento_valida_el_identificador() {
        assert!(launch_url("Sugar").unwrap().starts_with("com.epicgames.launcher://apps/Sugar?"));
        assert!(launch_url("a/b").is_err());
        assert!(launch_url("a b&x=1").is_err());
        assert!(launch_url("").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_cifra_y_descifra() {
        let enc = dpapi::protect(b"{\"token\":\"secreto\"}").unwrap();
        assert!(!String::from_utf8_lossy(&enc).contains("secreto"));
        assert_eq!(dpapi::unprotect(&enc).unwrap(), b"{\"token\":\"secreto\"}");
    }

    #[cfg(windows)]
    #[test]
    fn el_token_solo_esta_en_claro_durante_el_comando() {
        let dir = tempfile::tempdir().unwrap();
        let l = Legendary::new(dir.path());
        std::fs::create_dir_all(&l.config).unwrap();
        std::fs::write(l.plain_token(), b"{\"refresh\":\"abc\"}").unwrap();
        l.stash_token().unwrap();
        assert!(!l.plain_token().exists(), "no queda en claro");
        assert!(l.logged_in());
        l.restore_token().unwrap();
        assert_eq!(std::fs::read(l.plain_token()).unwrap(), b"{\"refresh\":\"abc\"}");
        l.stash_token().unwrap();
        l.logout();
        assert!(!l.logged_in());
    }
}
