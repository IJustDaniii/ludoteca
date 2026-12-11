//! Lector de archivos VDF/ACF de Valve (libraryfolders.vdf, appmanifest_*.acf) y detección de juegos de Steam instalados.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Str(String),
    Obj(Vec<(String, Node)>),
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Obj(v) => v.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, n)| n),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Node::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn entries(&self) -> &[(String, Node)] {
        match self {
            Node::Obj(v) => v,
            _ => &[],
        }
    }
}

struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

impl Lexer<'_> {
    fn next(&mut self) -> Option<Tok> {
        loop {
            let c = *self.chars.peek()?;
            if c.is_whitespace() {
                self.chars.next();
            } else if c == '/' {
                // Comentario de línea.
                self.chars.next();
                if self.chars.peek() == Some(&'/') {
                    while let Some(&c) = self.chars.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.chars.next();
                    }
                }
            } else {
                break;
            }
        }
        match self.chars.next()? {
            '{' => Some(Tok::Open),
            '}' => Some(Tok::Close),
            '"' => {
                let mut s = String::new();
                while let Some(c) = self.chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match self.chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(o) => s.push(o),
                            None => break,
                        },
                        _ => s.push(c),
                    }
                }
                Some(Tok::Str(s))
            }
            _ => self.next(),
        }
    }
}

fn parse_obj(lex: &mut Lexer, top: bool) -> Result<Vec<(String, Node)>, String> {
    let mut out = Vec::new();
    loop {
        match lex.next() {
            None => {
                return if top { Ok(out) } else { Err("llave sin cerrar".into()) };
            }
            Some(Tok::Close) => {
                return if top { Err("llave de cierre sobrante".into()) } else { Ok(out) };
            }
            Some(Tok::Str(k)) => match lex.next() {
                Some(Tok::Str(v)) => out.push((k, Node::Str(v))),
                Some(Tok::Open) => out.push((k, Node::Obj(parse_obj(lex, false)?))),
                _ => return Err(format!("falta el valor de «{k}»")),
            },
            Some(Tok::Open) => return Err("llave inesperada".into()),
        }
    }
}

pub fn parse(text: &str) -> Result<Node, String> {
    let mut lex = Lexer { chars: text.chars().peekable() };
    Ok(Node::Obj(parse_obj(&mut lex, true)?))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub appid: u32,
    pub name: String,
    pub install_dir: PathBuf,
    pub size: u64,
}

/// Carpetas de biblioteca de Steam (incluye la principal) a partir de libraryfolders.vdf.
pub fn library_folders(vdf_text: &str, steam_root: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam_root.to_path_buf()];
    if let Ok(root) = parse(vdf_text)
        && let Some(lf) = root.get("libraryfolders")
    {
        for (_, entry) in lf.entries() {
            if let Some(p) = entry.str("path") {
                let p = PathBuf::from(p);
                if !out.iter().any(|x| x.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Lee un appmanifest. Solo cuenta como instalado si el juego está completamente descargado (bit 4 de StateFlags).
pub fn parse_manifest(text: &str, steamapps: &Path) -> Option<Installed> {
    let root = parse(text).ok()?;
    let st = root.get("AppState")?;
    let appid: u32 = st.str("appid")?.parse().ok()?;
    let flags: u32 = st.str("StateFlags").and_then(|s| s.parse().ok()).unwrap_or(0);
    if flags & 4 == 0 {
        return None;
    }
    let name = st.str("name").unwrap_or("").to_string();
    let dir = steamapps.join("common").join(st.str("installdir").unwrap_or(""));
    let size = st.str("SizeOnDisk").and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(Installed { appid, name, install_dir: dir, size })
}

/// Todos los juegos instalados en las bibliotecas indicadas.
pub fn installed_games(folders: &[PathBuf]) -> HashMap<u32, Installed> {
    let mut out = HashMap::new();
    for f in folders {
        let steamapps = f.join("steamapps");
        let Ok(rd) = fs::read_dir(&steamapps) else { continue };
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().to_string();
            if name.starts_with("appmanifest_") && name.ends_with(".acf")
                && let Ok(text) = fs::read_to_string(ent.path())
                && let Some(i) = parse_manifest(&text, &steamapps)
            {
                out.insert(i.appid, i);
            }
        }
    }
    out
}

/// Carpeta de instalación de Steam según el registro de Windows.
#[cfg(windows)]
pub fn steam_root() -> Option<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()?;
    let p: String = key.get_value("SteamPath").ok()?;
    let p = PathBuf::from(p.replace('/', "\\"));
    p.is_dir().then_some(p)
}

#[cfg(not(windows))]
pub fn steam_root() -> Option<PathBuf> {
    None
}

/// Detección completa de lo instalado (vacío si Steam no está instalado).
pub fn detect_installed() -> HashMap<u32, Installed> {
    let Some(root) = steam_root() else { return HashMap::new() };
    let text = fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    installed_games(&library_folders(&text, &root))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBS: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"1234"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"apps"
		{
			"1145360"		"99999"
		}
	}
}
"#;

    const ACF: &str = r#"
"AppState"
{
	"appid"		"1145360"
	"Universe"		"1"
	"name"		"Hades"
	"StateFlags"		"4"
	"installdir"		"Hades"
	"SizeOnDisk"		"15000000000"
	// comentario
	"UserConfig"
	{
		"language"		"spanish"
	}
}
"#;

    #[test]
    fn lee_las_bibliotecas() {
        let f = library_folders(LIBS, Path::new("C:\\Program Files (x86)\\Steam"));
        assert_eq!(f.len(), 2, "sin repetir la principal");
        assert_eq!(f[1], PathBuf::from("D:\\SteamLibrary"));
    }

    #[test]
    fn lee_un_manifiesto() {
        let i = parse_manifest(ACF, Path::new("D:\\SteamLibrary\\steamapps")).unwrap();
        assert_eq!(i.appid, 1145360);
        assert_eq!(i.name, "Hades");
        assert_eq!(i.install_dir, PathBuf::from("D:\\SteamLibrary\\steamapps\\common\\Hades"));
        assert_eq!(i.size, 15_000_000_000);
    }

    #[test]
    fn un_juego_a_medio_descargar_no_esta_instalado() {
        let partial = ACF.replace("\"StateFlags\"\t\t\"4\"", "\"StateFlags\"\t\t\"1026\"");
        assert!(parse_manifest(&partial, Path::new("D:\\x")).is_none());
        assert!(parse_manifest("basura {{", Path::new("D:\\x")).is_none());
    }

    #[test]
    fn el_parser_anida_y_rechaza_errores() {
        let n = parse(ACF).unwrap();
        assert_eq!(n.get("AppState").unwrap().get("UserConfig").unwrap().str("language"), Some("spanish"));
        assert!(parse("\"a\" {").is_err());
        assert!(parse("}").is_err());
        assert!(parse("").unwrap().entries().is_empty());
    }

    #[test]
    fn busca_instalados_en_disco() {
        let d = tempfile::tempdir().unwrap();
        let sa = d.path().join("steamapps");
        fs::create_dir_all(&sa).unwrap();
        fs::write(sa.join("appmanifest_1145360.acf"), ACF).unwrap();
        fs::write(sa.join("appmanifest_999.acf"), "roto").unwrap();
        fs::write(sa.join("otro.txt"), "x").unwrap();
        let m = installed_games(&[d.path().to_path_buf()]);
        assert_eq!(m.len(), 1);
        assert!(m.contains_key(&1145360));
    }
}
