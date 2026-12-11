//! Escáner de juegos locales. Todo lo que encuentra va a una bandeja de revisión (`inbox`):
//! nada se importa sin que el usuario lo vea.

use crate::naming;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub name: String,
    pub exe_path: String,
    pub folder: String,
    /// downloads | folders | startmenu | registry
    pub origin: String,
    pub size: u64,
    /// Parece un juego (motor conocido, carpeta de juegos...). Si no, se muestra sin marcar.
    pub likely: bool,
}

const MIN_SIZE: u64 = 1_000_000;

/// Nombres de ejecutables que no son el juego.
fn is_junk_exe(file: &str) -> bool {
    let f = file.to_lowercase();
    const PREFIX: &[&str] = &[
        "unins", "uninst", "setup", "install", "vcredist", "vc_redist", "dxsetup", "dotnet", "ndp", "crashhandler", "crashreport", "unitycrashhandler", "notification_helper",
        "updater", "update", "redist", "oalinst", "directx", "physx", "easyanticheat", "beclient", "bootstrap", "unrealcefsubprocess", "createdump", "7z", "cefprocess", "helper",
    ];
    const CONTAINS: &[&str] = &["crashpad", "uninstall", "_redist", "-setup", "_setup", "installer"];
    PREFIX.iter().any(|p| f.starts_with(p)) || CONTAINS.iter().any(|p| f.contains(p))
}

fn is_installer_like(file: &str) -> bool {
    let f = file.to_lowercase();
    ["setup", "install", "installer", "unins", "redist", "vc_redist", "vcredist", "chrome", "discord", "vscode", "node-v", "python-", "git-"].iter().any(|p| f.contains(p))
}

fn has_ext(p: &Path, exts: &[&str]) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x))).unwrap_or(false)
}

/// ¿La carpeta tiene pinta de ser un juego? Mira marcas de motores y formatos de recursos (un nivel).
pub fn looks_like_game(dir: &Path) -> bool {
    const FILES: &[&str] = &[
        "unityplayer.dll", "gameassembly.dll", "steam_api.dll", "steam_api64.dll", "data.win", "godot.exe", "xinput1_3.dll", "d3d11.dll", "unitycrashhandler64.exe",
        "unrealcefsubprocess.exe", "galaxy64.dll", "eossdk-win64-shipping.dll", "libcef.dll",
    ];
    const EXTS: &[&str] = &["pak", "utoc", "ucas", "bsa", "ba2", "wad", "vpk", "pck", "rpa", "arc", "gcf", "xp3", "assets", "unity3d"];
    const DIRS: &[&str] = &["engine", "content", "paks", "_data", "saves", "mods", "data"];
    let mut score = 0;
    let Ok(rd) = fs::read_dir(dir) else { return false };
    for ent in rd.flatten().take(400) {
        let name = ent.file_name().to_string_lossy().to_lowercase();
        let path = ent.path();
        if path.is_dir() {
            if name.ends_with("_data") || DIRS.contains(&name.as_str()) {
                score += 1;
            }
            if name == "engine" || name == "binaries" {
                score += 2;
            }
            // Un nivel más: Content\Paks, *_Data\ ...
            if (name == "content" || name == "data") && let Ok(rd2) = fs::read_dir(&path) {
                for e2 in rd2.flatten().take(200) {
                    if has_ext(&e2.path(), EXTS) || e2.file_name().to_string_lossy().eq_ignore_ascii_case("paks") {
                        score += 2;
                        break;
                    }
                }
            }
        } else if FILES.contains(&name.as_str()) || has_ext(&path, EXTS) {
            score += 2;
        }
        if score >= 2 {
            return true;
        }
    }
    false
}

/// Busca los ejecutables razonables de una carpeta (hasta `depth` niveles) y devuelve el mejor.
pub fn best_exe_in(dir: &Path, name_hint: &str, depth: u32) -> Option<(PathBuf, u64)> {
    let mut found: Vec<(PathBuf, u64, u32)> = Vec::new();
    collect_exes(dir, depth, 0, &mut found);
    let hint = naming::tokens(name_hint);
    found
        .into_iter()
        .map(|(p, size, d)| {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let st = naming::tokens(stem);
            let overlap = st.iter().filter(|t| hint.contains(t)).count() as f64;
            let name_score = if st.is_empty() { 0.0 } else { overlap / st.len() as f64 };
            // Coincidir con el nombre de la carpeta pesa más que el tamaño; lo más superficial, mejor.
            let rank = name_score * 100.0 + (size as f64 / 1e6).min(200.0) / 4.0 - d as f64 * 6.0;
            (p, size, rank)
        })
        .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(p, s, _)| (p, s))
}

fn collect_exes(dir: &Path, max: u32, level: u32, out: &mut Vec<(PathBuf, u64, u32)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for ent in rd.flatten().take(600) {
        let path = ent.path();
        let Ok(meta) = ent.metadata() else { continue };
        if meta.is_dir() {
            let n = ent.file_name().to_string_lossy().to_lowercase();
            if level < max && !["_commonredist", "redist", "directx", "__installer", "$recycle.bin", "node_modules", ".git"].contains(&n.as_str()) {
                collect_exes(&path, max, level + 1, out);
            }
        } else if has_ext(&path, &["exe"]) {
            let file = ent.file_name().to_string_lossy().to_string();
            if !is_junk_exe(&file) && meta.len() >= MIN_SIZE {
                out.push((path, meta.len(), level));
            }
        }
    }
}

fn path_is_managed_elsewhere(p: &str) -> bool {
    let l = p.to_lowercase().replace('/', "\\");
    l.contains("\\steamapps\\") || l.contains("\\windowsapps\\") || l.starts_with("c:\\windows\\") || l.contains("\\epic games\\") || l.contains("\\microsoft\\")
}

fn candidate(origin: &str, name: &str, exe: &Path, size: u64, folder: &Path, likely_hint: bool) -> Candidate {
    Candidate {
        name: name.to_string(),
        exe_path: exe.to_string_lossy().to_string(),
        folder: folder.to_string_lossy().to_string(),
        origin: origin.to_string(),
        size,
        likely: likely_hint || looks_like_game(folder),
    }
}

/// Subcarpetas de `root` (una por juego) y .exe sueltos. Sirve para Descargas y para carpetas de instalación.
pub fn scan_folder(root: &Path, origin: &str, loose_exes: bool, force_likely: bool) -> Vec<Candidate> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(root) else { return out };
    for ent in rd.flatten().take(2000) {
        let path = ent.path();
        let fname = ent.file_name().to_string_lossy().to_string();
        let Ok(meta) = ent.metadata() else { continue };
        if meta.is_dir() {
            if fname.starts_with('.') || fname.starts_with('$') || path_is_managed_elsewhere(&path.to_string_lossy()) {
                continue;
            }
            let name = naming::clean_name(&fname);
            if let Some((exe, size)) = best_exe_in(&path, &name, 3) {
                out.push(candidate(origin, &name, &exe, size, &path, force_likely));
            }
        } else if loose_exes && has_ext(&path, &["exe"]) && meta.len() >= MIN_SIZE && !is_junk_exe(&fname) && !is_installer_like(&fname) {
            let name = naming::clean_name(&fname);
            out.push(candidate(origin, &name, &path, meta.len(), root, false));
        }
    }
    out
}

/// Carpetas habituales donde se instalan juegos que no son de Steam ni de Epic.
pub fn common_game_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for drive in ["C", "D", "E", "F"] {
        for sub in ["Games", "Juegos", "GOG Games", "Program Files\\GOG Galaxy\\Games", "Program Files (x86)\\GOG Galaxy\\Games", "Riot Games", "Program Files\\Ubisoft\\Ubisoft Game Launcher\\games", "Program Files (x86)\\Ubisoft\\Ubisoft Game Launcher\\games", "Program Files\\EA Games", "Program Files (x86)\\Origin Games", "XboxGames"] {
            let p = PathBuf::from(format!("{drive}:\\{sub}"));
            if p.is_dir() {
                roots.push(p);
            }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        for sub in ["Games", "Juegos"] {
            let p = PathBuf::from(&home).join(sub);
            if p.is_dir() {
                roots.push(p);
            }
        }
    }
    roots
}

#[cfg(windows)]
pub mod win {
    use super::*;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{Interface, PCWSTR};
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    fn resolve_lnk(lnk: &Path) -> Option<PathBuf> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = link.cast().ok()?;
            let wide: Vec<u16> = lnk.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
            file.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
            let mut buf = [0u16; 520];
            let mut fd = windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW::default();
            link.GetPath(&mut buf, &mut fd, 0).ok()?;
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..n]);
            if s.is_empty() { None } else { Some(PathBuf::from(s)) }
        }
    }

    pub fn scan_start_menu() -> Vec<Candidate> {
        let mut out = Vec::new();
        let mut dirs = Vec::new();
        if let Ok(p) = std::env::var("ProgramData") {
            dirs.push(PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
        if let Ok(p) = std::env::var("APPDATA") {
            dirs.push(PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        for d in dirs {
            let mut stack = vec![(d, 0u32)];
            while let Some((dir, lvl)) = stack.pop() {
                let Ok(rd) = fs::read_dir(&dir) else { continue };
                for ent in rd.flatten().take(1500) {
                    let path = ent.path();
                    if path.is_dir() {
                        if lvl < 3 {
                            stack.push((path, lvl + 1));
                        }
                        continue;
                    }
                    if !has_ext(&path, &["lnk"]) {
                        continue;
                    }
                    let in_games_folder = dir.to_string_lossy().to_lowercase().contains("game");
                    let Some(target) = resolve_lnk(&path) else { continue };
                    let t = target.to_string_lossy().to_string();
                    let fname = target.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                    if !has_ext(&target, &["exe"]) || path_is_managed_elsewhere(&t) || is_junk_exe(&fname) || is_installer_like(&fname) {
                        continue;
                    }
                    let Ok(meta) = fs::metadata(&target) else { continue };
                    let folder = target.parent().unwrap_or(Path::new(""));
                    let name = naming::clean_name(path.file_stem().and_then(|s| s.to_str()).unwrap_or(&fname));
                    out.push(candidate("startmenu", &name, &target, meta.len(), folder, in_games_folder));
                }
            }
        }
        if com {
            unsafe { CoUninitialize() };
        }
        out
    }

    pub fn scan_registry() -> Vec<Candidate> {
        let mut out = Vec::new();
        let roots = [
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
            (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        ];
        for (hive, path) in roots {
            let Ok(key) = RegKey::predef(hive).open_subkey(path) else { continue };
            for name in key.enum_keys().flatten() {
                let Ok(sub) = key.open_subkey(&name) else { continue };
                let display: String = sub.get_value("DisplayName").unwrap_or_default();
                if display.is_empty() || sub.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
                    continue;
                }
                let loc: String = sub.get_value("InstallLocation").unwrap_or_default();
                let loc = loc.trim().trim_matches('"').to_string();
                if loc.is_empty() || path_is_managed_elsewhere(&loc) {
                    continue;
                }
                let dir = PathBuf::from(&loc);
                if !dir.is_dir() {
                    continue;
                }
                let clean = naming::clean_name(&display);
                if let Some((exe, size)) = best_exe_in(&dir, &clean, 2) {
                    out.push(candidate("registry", &clean, &exe, size, &dir, false));
                }
            }
        }
        out
    }
}

#[cfg(not(windows))]
pub mod win {
    use super::*;
    pub fn scan_start_menu() -> Vec<Candidate> { Vec::new() }
    pub fn scan_registry() -> Vec<Candidate> { Vec::new() }
}

/// Ejecuta todos los escáneres. `downloads` es la carpeta de Descargas del usuario.
pub fn scan_all(downloads: Option<&Path>) -> Vec<Candidate> {
    let mut all: Vec<Candidate> = Vec::new();
    if let Some(d) = downloads {
        all.extend(scan_folder(d, "downloads", true, false));
    }
    for root in common_game_roots() {
        all.extend(scan_folder(&root, "folders", false, true));
    }
    all.extend(win::scan_start_menu());
    all.extend(win::scan_registry());
    // Sin repetidos por ruta (gana el que parece juego).
    all.sort_by(|a, b| a.exe_path.to_lowercase().cmp(&b.exe_path.to_lowercase()).then(b.likely.cmp(&a.likely)));
    all.dedup_by(|b, a| a.exe_path.eq_ignore_ascii_case(&b.exe_path));
    all
}

// ----- Bandeja de revisión -----

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub id: i64,
    pub name: String,
    pub exe_path: String,
    pub folder: String,
    pub origin: String,
    pub size: i64,
    pub likely: bool,
}

/// Añade candidatos a la bandeja, salvo los ya registrados como juego o descartados antes.
/// Devuelve cuántos son nuevos.
pub fn inbox_add(conn: &Connection, cands: &[Candidate]) -> rusqlite::Result<usize> {
    let mut added = 0;
    for c in cands {
        let registered: i64 = conn.query_row("SELECT count(*) FROM sources WHERE platform='local' AND lower(exe_path)=lower(?1)", [&c.exe_path], |r| r.get(0))?;
        if registered > 0 {
            continue;
        }
        let n = conn.execute(
            "INSERT OR IGNORE INTO inbox(name, exe_path, folder, origin, size, likely, found_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![c.name, c.exe_path, c.folder, c.origin, c.size as i64, c.likely as i64, crate::db::library::now_iso()],
        )?;
        added += n;
    }
    // Lo que ya no existe en disco sale de la bandeja.
    let mut stale = Vec::new();
    {
        let mut st = conn.prepare("SELECT id, exe_path FROM inbox")?;
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, p) = row?;
            if !Path::new(&p).exists() {
                stale.push(id);
            }
        }
    }
    for id in stale {
        conn.execute("DELETE FROM inbox WHERE id=?1", [id])?;
    }
    Ok(added)
}

pub fn inbox_list(conn: &Connection) -> rusqlite::Result<Vec<InboxItem>> {
    let mut st = conn.prepare("SELECT id, name, exe_path, folder, origin, size, likely FROM inbox WHERE dismissed = 0 ORDER BY likely DESC, name COLLATE NOCASE")?;
    let rows = st.query_map([], |r| {
        Ok(InboxItem { id: r.get(0)?, name: r.get(1)?, exe_path: r.get(2)?, folder: r.get(3)?, origin: r.get(4)?, size: r.get(5)?, likely: r.get::<_, i64>(6)? != 0 })
    })?;
    rows.collect()
}

/// Marca como descartados (no vuelven a aparecer aunque se repita el escaneo).
pub fn inbox_dismiss(conn: &Connection, ids: &[i64]) -> rusqlite::Result<()> {
    for id in ids {
        conn.execute("UPDATE inbox SET dismissed = 1 WHERE id = ?1", [id])?;
    }
    Ok(())
}

pub fn inbox_remove(conn: &Connection, ids: &[i64]) -> rusqlite::Result<()> {
    for id in ids {
        conn.execute("DELETE FROM inbox WHERE id = ?1", [id])?;
    }
    Ok(())
}

const GENERIC_DIRS: &[&str] = &["bin", "binaries", "win64", "win32", "x64", "x86", "game", "release", "windows", "shipping", "app", "client", "retail", "program files", "program files (x86)", "downloads", "descargas", "games", "juegos", "desktop", "escritorio", "users", "documents", "documentos"];

/// Propone un título para un ejecutable: el de su carpeta si es descriptiva y, si no, el del propio archivo.
pub fn suggest_title(exe: &Path) -> String {
    let stem = naming::clean_name(exe.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
    for dir in exe.ancestors().skip(1).take(3) {
        let Some(n) = dir.file_name().and_then(|n| n.to_str()) else { break };
        if GENERIC_DIRS.contains(&n.to_lowercase().as_str()) {
            if ["bin", "binaries", "win64", "win32", "x64", "x86", "shipping", "release", "retail", "game", "app", "client", "windows"].contains(&n.to_lowercase().as_str()) {
                continue;
            }
            break;
        }
        let c = naming::clean_name(n);
        if !c.is_empty() {
            return c;
        }
    }
    stem
}

/// Valida un ejecutable que el usuario quiere registrar: ruta absoluta, existente, archivo y extensión permitida.
pub fn validate_exe(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path.trim().trim_matches('"'));
    if !p.is_absolute() {
        return Err("La ruta del ejecutable debe ser absoluta".into());
    }
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err("La ruta no puede contener «..»".into());
    }
    let canon = fs::canonicalize(&p).map_err(|_| "No encuentro ese archivo".to_string())?;
    let canon = strip_verbatim(canon);
    if !canon.is_file() {
        return Err("La ruta no es un archivo".into());
    }
    if !has_ext(&canon, &["exe", "bat", "cmd"]) {
        return Err("Solo se pueden registrar archivos .exe, .bat o .cmd".into());
    }
    Ok(canon)
}

pub fn validate_dir(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path.trim().trim_matches('"'));
    if !p.is_absolute() {
        return Err("La carpeta debe ser una ruta absoluta".into());
    }
    let canon = strip_verbatim(fs::canonicalize(&p).map_err(|_| "No encuentro esa carpeta".to_string())?);
    if !canon.is_dir() {
        return Err("La ruta no es una carpeta".into());
    }
    Ok(canon)
}

/// `canonicalize` en Windows devuelve `\\?\C:\...`; las apps esperan `C:\...`.
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix("\\\\?\\UNC\\") {
        PathBuf::from(format!("\\\\{rest}"))
    } else if let Some(rest) = s.strip_prefix("\\\\?\\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn write(path: &Path, size: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![b'x'; size]).unwrap();
    }

    #[test]
    fn escanea_una_carpeta_de_descargas() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        // Un juego en su carpeta, con desinstalador y utilidades que deben ignorarse.
        write(&root.join("Hades_v1.0.2_Setup\\Hades.exe"), 3_000_000);
        write(&root.join("Hades_v1.0.2_Setup\\unins000.exe"), 4_000_000);
        write(&root.join("Hades_v1.0.2_Setup\\UnityCrashHandler64.exe"), 2_000_000);
        write(&root.join("Hades_v1.0.2_Setup\\UnityPlayer.dll"), 10);
        // Un instalador suelto y un exe suelto que sí parece un programa.
        write(&root.join("ChromeSetup.exe"), 2_000_000);
        write(&root.join("MiJuego.exe"), 2_000_000);
        // Un archivo pequeño (< 1 MB) no cuenta.
        write(&root.join("pequeño.exe"), 100);
        // Una carpeta sin ejecutables.
        write(&root.join("Documentos\\nota.txt"), 10);

        let mut found = scan_folder(root, "downloads", true, false);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["Hades", "Mi Juego"], "{found:?}");
        let hades = &found[0];
        assert!(hades.exe_path.ends_with("Hades.exe"));
        assert!(hades.likely, "tiene UnityPlayer.dll");
        assert!(!found[1].likely);
    }

    #[test]
    fn elige_el_exe_que_coincide_con_la_carpeta() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("Celeste\\Launcher.exe"), 5_000_000);
        write(&d.path().join("Celeste\\Celeste.exe"), 3_000_000);
        write(&d.path().join("Celeste\\bin\\tool.exe"), 9_000_000);
        let (best, _) = best_exe_in(&d.path().join("Celeste"), "Celeste", 3).unwrap();
        assert_eq!(best.file_name().unwrap(), "Celeste.exe");
    }

    #[test]
    fn la_bandeja_no_repite_ni_vuelve_a_ofrecer_lo_descartado() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("A\\a.exe");
        write(&exe, 2_000_000);
        let c = db::memory();
        let cand = Candidate { name: "A".into(), exe_path: exe.to_string_lossy().into(), folder: "".into(), origin: "downloads".into(), size: 2_000_000, likely: true };
        assert_eq!(inbox_add(&c, std::slice::from_ref(&cand)).unwrap(), 1);
        assert_eq!(inbox_add(&c, std::slice::from_ref(&cand)).unwrap(), 0, "sin duplicados");
        let items = inbox_list(&c).unwrap();
        assert_eq!(items.len(), 1);
        inbox_dismiss(&c, &[items[0].id]).unwrap();
        assert!(inbox_list(&c).unwrap().is_empty());
        assert_eq!(inbox_add(&c, &[cand]).unwrap(), 0, "lo descartado no vuelve");
    }

    #[test]
    fn la_bandeja_omite_lo_ya_registrado_y_lo_que_ya_no_existe() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("B\\b.exe");
        write(&exe, 2_000_000);
        let c = db::memory();
        let path = exe.to_string_lossy().to_string();
        db::library::add_local(&c, "B", &path).unwrap();
        let cand = Candidate { name: "B".into(), exe_path: path.to_uppercase(), folder: "".into(), origin: "folders".into(), size: 1, likely: true };
        assert_eq!(inbox_add(&c, &[cand]).unwrap(), 0);
        // Algo en la bandeja cuyo archivo desaparece se retira solo.
        let gone = Candidate { name: "G".into(), exe_path: "C:\\no\\existe\\g.exe".into(), folder: "".into(), origin: "folders".into(), size: 1, likely: false };
        inbox_add(&c, &[gone]).unwrap();
        assert!(inbox_list(&c).unwrap().is_empty());
    }

    #[test]
    fn valida_rutas_de_ejecutables() {
        let d = tempfile::tempdir().unwrap();
        let ok = d.path().join("juego.exe");
        write(&ok, 10);
        let txt = d.path().join("notas.txt");
        write(&txt, 10);
        assert!(validate_exe(ok.to_str().unwrap()).is_ok());
        assert!(validate_exe(&format!("\"{}\"", ok.display())).is_ok(), "admite comillas");
        assert!(validate_exe("juego.exe").unwrap_err().contains("absoluta"));
        assert!(validate_exe(txt.to_str().unwrap()).unwrap_err().contains(".exe"));
        assert!(validate_exe(d.path().to_str().unwrap()).is_err());
        assert!(validate_exe(&format!("{}\\..\\juego.exe", d.path().display())).is_err());
        assert!(validate_exe("C:\\no\\existe.exe").is_err());
        assert!(validate_dir(d.path().to_str().unwrap()).is_ok());
        assert!(validate_dir(ok.to_str().unwrap()).is_err());
        let canon = validate_exe(ok.to_str().unwrap()).unwrap();
        assert!(!canon.to_string_lossy().starts_with("\\\\?\\"));
    }

    #[test]
    fn propone_titulos() {
        assert_eq!(suggest_title(Path::new("C:\\Games\\Hades_v1.2\\Hades.exe")), "Hades");
        assert_eq!(suggest_title(Path::new("C:\\Games\\Elden Ring\\Game\\eldenring.exe")), "Elden Ring", "salta la carpeta Game");
        assert_eq!(suggest_title(Path::new("C:\\Games\\Fantasy\\Binaries\\Win64\\Fantasy-Win64-Shipping.exe")), "Fantasy");
        assert_eq!(suggest_title(Path::new("C:\\Users\\x\\Downloads\\MiJuego.exe")), "Mi Juego");
    }

    #[test]
    fn detecta_carpetas_de_juego_y_no_otras() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("j\\UnityPlayer.dll"), 10);
        write(&d.path().join("p\\readme.txt"), 10);
        write(&d.path().join("u\\Content\\Paks\\x.pak"), 10);
        assert!(looks_like_game(&d.path().join("j")));
        assert!(!looks_like_game(&d.path().join("p")));
        assert!(looks_like_game(&d.path().join("u")));
    }
}
