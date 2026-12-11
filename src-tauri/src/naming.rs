//! Normalización de nombres de juegos y puntuación de coincidencias.
//! Sirve para detectar duplicados y para emparejar juegos locales con el catálogo de Steam.

#![allow(dead_code)] // el emparejamiento con Steam llega en el hito 5

use std::collections::HashSet;

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    }
}

/// Palabras que no distinguen un juego de otro.
const STOP: &[&str] = &["the", "a", "an", "of", "and", "el", "la", "los", "las", "de", "y"];
/// Sufijos de edición: "Hades" y "Hades Game of the Year Edition" son el mismo juego a efectos de duplicados.
const EDITION: &[&str] = &["goty", "edition", "definitive", "complete", "deluxe", "ultimate", "gold", "game", "year", "enhanced", "directors", "cut", "remastered", "anniversary", "collection", "standard"];
/// Restos típicos de nombres de carpeta o instalador.
const JUNK: &[&str] = &[
    "setup", "installer", "install", "portable", "repack", "fitgirl", "dodi", "codex", "gog", "x64", "x86", "win64", "win32", "windows", "pc", "multi", "multi5", "multi10", "build", "release", "launcher",
];

fn roman(tok: &str) -> Option<&'static str> {
    Some(match tok {
        "ii" => "2",
        "iii" => "3",
        "iv" => "4",
        "vi" => "6",
        "vii" => "7",
        "viii" => "8",
        "ix" => "9",
        "xi" => "11",
        "xii" => "12",
        _ => return None,
    })
}

/// Separa palabras y convierte a minúsculas sin acentos. Los números romanos pasan a cifras.
pub fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        let c = fold(ch.to_lowercase().next().unwrap_or(ch));
        if ch.is_alphanumeric() {
            // Separa CamelCase: "DeadCells" → dead cells.
            if ch.is_uppercase() && prev_lower && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(c);
            prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
        } else {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter().map(|t| roman(&t).map(str::to_string).unwrap_or(t)).collect()
}

/// Limpia un nombre sacado de una carpeta o de un .exe: quita corchetes, versiones y marcas de repack.
pub fn clean_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if let Some(stem) = s.strip_suffix(".exe").or_else(|| s.strip_suffix(".EXE")) {
        s = stem.to_string();
    }
    // Quita [..] y (..).
    let mut out = String::new();
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let spaced: String = out.chars().map(|c| if c == '_' || c == '.' { ' ' } else { c }).collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let mut kept: Vec<String> = Vec::new();
    for w in words {
        let lw = w.to_lowercase();
        let is_version = {
            let t = lw.trim_start_matches('v');
            !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.') && (lw.starts_with('v') || t.contains('.')) && t.chars().any(|c| c.is_ascii_digit())
        };
        let junk = JUNK.contains(&lw.as_str());
        if is_version || junk || lw == "-" {
            // Lo que va después de una versión suele ser basura (build, rama...).
            if is_version && !kept.is_empty() {
                break;
            }
            continue;
        }
        kept.push(w.to_string());
    }
    let joined = kept.join(" ");
    // CamelCase puro ("DeadCells") → "Dead Cells".
    if !joined.contains(' ') && joined.chars().any(|c| c.is_lowercase()) && joined.chars().skip(1).any(|c| c.is_uppercase()) {
        let mut sp = String::new();
        let mut prev_lower = false;
        for c in joined.chars() {
            if c.is_uppercase() && prev_lower {
                sp.push(' ');
            }
            sp.push(c);
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
        }
        return sp;
    }
    joined
}

/// Clave "floja": mismas palabras significativas, sin ediciones ni artículos. Para detectar duplicados.
pub fn loose_key(title: &str) -> String {
    tokens(title).into_iter().filter(|t| !STOP.contains(&t.as_str()) && !EDITION.contains(&t.as_str())).collect::<Vec<_>>().join(" ")
}

fn significant(title: &str) -> Vec<String> {
    tokens(title).into_iter().filter(|t| !STOP.contains(&t.as_str())).collect()
}

fn bigrams(s: &str) -> HashSet<(char, char)> {
    let v: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    v.windows(2).map(|w| (w[0], w[1])).collect()
}

fn dice<T: std::hash::Hash + Eq>(a: &HashSet<T>, b: &HashSet<T>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    2.0 * inter / (a.len() + b.len()) as f64
}

/// Puntuación 0..1 de lo bien que `candidate` coincide con `query`.
pub fn score(query: &str, candidate: &str) -> f64 {
    let qa = significant(query);
    let ca = significant(candidate);
    if qa.is_empty() || ca.is_empty() {
        return 0.0;
    }
    if qa == ca {
        return 1.0;
    }
    let qs: HashSet<&String> = qa.iter().collect();
    let cs: HashSet<&String> = ca.iter().collect();
    let mut tok = dice(&qs, &cs);
    // Una cifra distinta ("Portal 2" frente a "Portal") es otro juego.
    let nums = |v: &[String]| -> HashSet<String> { v.iter().filter(|t| t.chars().all(|c| c.is_ascii_digit())).cloned().collect() };
    if nums(&qa) != nums(&ca) {
        tok *= 0.7;
    }
    // Un candidato con todas las palabras de la consulta y alguna más ("… Definitive Edition") es casi el mismo.
    let q_in_c = qs.iter().all(|t| cs.contains(*t));
    let c_extra_editions = ca.iter().filter(|t| !qs.contains(t)).all(|t| EDITION.contains(&t.as_str()));
    if q_in_c && c_extra_editions {
        tok = tok.max(0.95);
    }
    let bq = bigrams(&qa.join(" "));
    let bc = bigrams(&ca.join(" "));
    let mut big = dice(&bq, &bc) * 0.92;
    if nums(&qa) != nums(&ca) {
        big *= 0.7;
    }
    tok.max(big)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    pub id: i64,
    pub name: String,
    pub score: f64,
}

/// Decide si la mejor coincidencia es lo bastante clara para asociarla sola.
pub fn confident(sorted: &[Scored]) -> Option<&Scored> {
    let best = sorted.first()?;
    let second = sorted.get(1).map(|s| s.score).unwrap_or(0.0);
    if best.score >= 0.92 && best.score - second >= 0.04 { Some(best) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpia_nombres_de_carpeta() {
        assert_eq!(clean_name("Hades_v1.0.2_Setup"), "Hades");
        assert_eq!(clean_name("Dead.Cells.v33.0 [FitGirl Repack]"), "Dead Cells");
        assert_eq!(clean_name("DeadCells"), "Dead Cells");
        assert_eq!(clean_name("Celeste (GOG)"), "Celeste");
        assert_eq!(clean_name("Stardew Valley.exe"), "Stardew Valley");
        assert_eq!(clean_name("Portal 2"), "Portal 2");
    }

    #[test]
    fn tokens_sin_acentos_y_con_romanos() {
        assert_eq!(tokens("Pokémon Edición Ñandú"), vec!["pokemon", "edicion", "nandu"]);
        assert_eq!(tokens("Final Fantasy VII"), vec!["final", "fantasy", "7"]);
        assert_eq!(tokens("Half-Life 2"), vec!["half", "life", "2"]);
    }

    #[test]
    fn clave_de_duplicados_ignora_ediciones_y_articulos() {
        assert_eq!(loose_key("The Witcher 3: Wild Hunt"), loose_key("Witcher 3 Wild Hunt - Game of the Year Edition"));
        assert_ne!(loose_key("Portal"), loose_key("Portal 2"));
        assert_eq!(loose_key("Hades"), loose_key("HADES"));
    }

    #[test]
    fn puntua_coincidencias() {
        assert_eq!(score("Hades", "Hades"), 1.0);
        assert!(score("Dead Cells", "Dead Cells: Return to Castlevania") < 0.9);
        assert!(score("Portal", "Portal 2") < 0.8, "el número distingue");
        assert!(score("Stardew Valey", "Stardew Valley") > 0.85, "tolera erratas");
        assert!(score("Celeste", "Hades") < 0.3);
        assert!(score("Cyberpunk 2077", "Cyberpunk 2077 Ultimate Edition") >= 0.95);
        assert_eq!(score("Final Fantasy VII", "Final Fantasy 7"), 1.0);
    }

    #[test]
    fn asocia_sola_solo_con_confianza() {
        let s = |id, n: &str, q: &str| Scored { id, name: n.into(), score: score(q, n) };
        let mut v = vec![s(1, "Hades", "Hades"), s(2, "Hades II", "Hades")];
        v.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        assert_eq!(confident(&v).map(|x| x.id), Some(1));
        let mut dud = vec![s(1, "Portal", "Portal Knights"), s(2, "Portal Knights 2", "Portal Knights")];
        dud.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        let _ = confident(&dud); // puede o no asociar, pero nunca debe entrar en pánico
        assert!(confident(&[]).is_none());
    }
}
