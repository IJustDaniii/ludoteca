//! Identificar un juego (de Steam o no) y traerse todo lo que se sabe de él.
//! Buscar no cambia nada: solo `apply` escribe, y siempre por elección del usuario.
//! Steam: tienda pública. Fuera de Steam: SteamGridDB (imágenes, con la clave del usuario) y
//! Wikipedia/Wikidata (ficha y carátula, sin clave) o IGDB si está configurado. Si SteamGridDB no
//! responde o no hay clave, Wikipedia cubre la búsqueda.

use crate::db::library as lib;
use crate::net::Http;
use crate::{sgdb, steam};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

type Res<T> = Result<T, String>;

const GAP: Duration = Duration::from_millis(350);
const WIKIDATA: &str = "https://www.wikidata.org/w/api.php";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    /// "steam" (appid), "sgdb" (id de SteamGridDB) o "wiki" (solo el nombre).
    pub source: String,
    pub id: i64,
    pub name: String,
    pub thumb: Option<String>,
    pub year: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub title: String,
    pub description: String,
    pub developer: String,
    pub publisher: String,
    pub year: i64,
    pub genres: Vec<String>,
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub logo: Option<String>,
    pub icon: Option<String>,
    pub steam_appid: Option<u32>,
    /// Número de logros que tiene en Steam (0 fuera de Steam).
    pub achievements: usize,
    /// Juego de la biblioteca que ya es este (se le añadirá el ejecutable).
    pub existing: Option<String>,
}

fn enc(s: &str) -> String {
    utf8_percent_encode(s.trim(), NON_ALPHANUMERIC).to_string()
}

fn parse(body: &str, who: &str) -> Res<Value> {
    serde_json::from_str(body).map_err(|_| format!("Respuesta inesperada de {who}"))
}

/// Nombre comparable: sin marcas, signos, mayúsculas ni el paréntesis final.
fn norm(name: &str) -> String {
    name.split(" (").next().unwrap_or(name).chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

pub fn steam_search(http: &dyn Http, term: &str, lang: &str) -> Res<Vec<Hit>> {
    let url = format!("https://store.steampowered.com/api/storesearch/?term={}&l={lang}&cc=ES", enc(term));
    let v = parse(&http.get(&url, "steam.storesearch", GAP)?, "Steam")?;
    Ok(v["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| x["type"].as_str() == Some("app"))
                .take(8)
                .filter_map(|x| {
                    Some(Hit { source: "steam".into(), id: x["id"].as_i64()?, name: x["name"].as_str()?.to_string(), thumb: x["tiny_image"].as_str().map(String::from), year: 0 })
                })
                .collect()
        })
        .unwrap_or_default())
}

fn sgdb_search(http: &dyn Http, key: &str, term: &str) -> Res<Vec<Hit>> {
    Ok(sgdb::search(http, key, term)?
        .into_iter()
        .map(|g| Hit { source: "sgdb".into(), id: g.id, name: g.name, thumb: None, year: g.year })
        .collect())
}

struct WikiPage {
    title: String,
    description: String,
    /// Descripción corta ("videojuego de 2026"): dice si el artículo es un juego.
    kind: String,
    item: Option<String>,
}

fn wiki_pages(http: &dyn Http, term: &str, lang: &str) -> Res<Vec<WikiPage>> {
    let word = if lang == "en" { "video game" } else { "videojuego" };
    let url = format!(
        "https://{lang}.wikipedia.org/w/api.php?action=query&format=json&generator=search&gsrsearch={}&gsrlimit=8&prop=extracts%7Cpageprops%7Cdescription&exintro=1&explaintext=1&exlimit=8&ppprop=wikibase_item",
        enc(&format!("{term} {word}"))
    );
    let v = parse(&http.get(&url, "wiki.search", GAP)?, "Wikipedia")?;
    let mut pages: Vec<&Value> = v["query"]["pages"].as_object().map(|o| o.values().collect()).unwrap_or_default();
    pages.sort_by_key(|p| p["index"].as_i64().unwrap_or(99));
    Ok(pages
        .into_iter()
        .filter_map(|p| {
            Some(WikiPage {
                title: p["title"].as_str()?.to_string(),
                description: p["extract"].as_str().unwrap_or("").to_string(),
                kind: p["description"].as_str().unwrap_or("").to_lowercase(),
                item: p["pageprops"]["wikibase_item"].as_str().map(String::from),
            })
        })
        .collect())
}

/// Resultados de la tienda de Steam y, aparte, de fuera de Steam (sin repetir nombres).
fn is_game(kind: &str) -> bool {
    kind.starts_with("videojuego") || (kind.contains("video game") && !kind.contains("series") && !kind.contains("soundtrack"))
}

fn wiki_search(http: &dyn Http, term: &str, lang: &str) -> Res<Vec<Hit>> {
    let t = norm(term);
    Ok(wiki_pages(http, term, lang)?
        .into_iter()
        .filter(|p| is_game(&p.kind) || norm(&p.title) == t)
        .map(|p| {
            let year = p.kind.split(|c: char| !c.is_ascii_digit()).find(|w| w.len() == 4).and_then(|w| w.parse().ok()).unwrap_or(0);
            Hit { source: "wiki".into(), id: 0, name: p.title, thumb: None, year }
        })
        .collect())
}

pub fn search(http: &dyn Http, sgdb_key: Option<&str>, term: &str, lang: &str) -> Res<Vec<Hit>> {
    let term = term.trim();
    if term.chars().count() < 2 {
        return Ok(vec![]);
    }
    // Las dos fuentes a la vez: una lenta o caída no retrasa a la otra.
    let (steam, other) = std::thread::scope(|sc| {
        let steam = sc.spawn(|| steam_search(http, term, if lang == "en" { "english" } else { "spanish" }));
        let other = match sgdb_key.map(|k| sgdb_search(http, k, term)) {
            Some(Ok(v)) if !v.is_empty() => Ok(v),
            _ => wiki_search(http, term, lang),
        };
        (steam.join().unwrap_or_else(|_| Err("la búsqueda ha fallado".into())), other)
    });
    // Con una fuente caída se enseña lo que haya de la otra.
    if let (Err(e), Err(_)) = (&steam, &other) {
        return Err(e.clone());
    }
    let mut out = steam.unwrap_or_default();
    let seen: Vec<String> = out.iter().map(|h| norm(&h.name)).collect();
    out.extend(other.unwrap_or_default().into_iter().filter(|h| !seen.contains(&norm(&h.name))).take(8));
    Ok(out)
}

fn steam_info(http: &dyn Http, conn: &Connection, appid: u32, name: &str, lang: &str) -> Res<Info> {
    let store_lang = if lang == "en" { "english" } else { "spanish" };
    let item = steam::fetch_items(http, &[appid], store_lang)?.into_iter().next();
    let tags = steam::tag_names(http, conn, store_lang);
    let details = steam::fetch_details(http, appid, store_lang).ok();
    let achievements = steam::achievement_schema(http, appid, store_lang).map(|s| s.len()).unwrap_or(0);
    let first = |k: &str| item.as_ref().and_then(|i| i.images[k][0].as_str().map(String::from));
    let mut info = Info { title: name.to_string(), steam_appid: Some(appid), achievements, cover: first("cover"), banner: first("banner"), logo: first("logo"), ..Default::default() };
    if let Some(i) = &item {
        if !i.name.is_empty() {
            info.title = i.name.clone();
        }
        info.description = i.description.clone();
        info.developer = i.developers.join(", ");
        info.publisher = i.publishers.join(", ");
        info.year = i.year;
        info.genres = i.tagids.iter().filter_map(|t| tags.get(t).cloned()).take(5).collect();
    }
    if let Some(d) = details {
        if let Some(desc) = d["description"].as_str().filter(|s| !s.is_empty()) {
            info.description = desc.to_string();
        }
        let genres: Vec<String> = d["genres"].as_array().map(|a| a.iter().filter_map(|g| g.as_str().map(String::from)).collect()).unwrap_or_default();
        if !genres.is_empty() {
            info.genres = genres;
        }
    }
    Ok(info)
}

/// Rellena lo que falte con Wikipedia y Wikidata. Solo acepta un artículo con el mismo nombre.
fn wiki_fill(http: &dyn Http, info: &mut Info, lang: &str) -> Res<()> {
    let wanted = norm(&info.title);
    let pages = wiki_pages(http, &info.title, lang)?;
    let Some(page) = pages.into_iter().find(|p| norm(&p.title) == wanted) else { return Ok(()) };
    if info.description.is_empty() {
        info.description = page.description.split('\n').next().unwrap_or("").to_string();
    }
    let Some(q) = page.item.filter(|q| q.starts_with('Q') && q[1..].chars().all(|c| c.is_ascii_digit())) else { return Ok(()) };
    let v = parse(&http.get(&format!("{WIKIDATA}?action=wbgetentities&format=json&props=claims%7Csitelinks&sitefilter=enwiki&ids={q}"), "wiki.claims", GAP)?, "Wikidata")?;
    let claims = &v["entities"][&q]["claims"];
    // Logotipo oficial (el "título" que va sobre el banner).
    if let Some(file) = claims["P154"][0]["mainsnak"]["datavalue"]["value"].as_str() {
        let _ = commons_logo(http, info, file);
    }
    if let Some(article) = v["entities"][&q]["sitelinks"]["enwiki"]["title"].as_str() {
        let _ = wiki_image(http, info, article);
        // Sin fondo ni carátula con la que componerlo, sirve una captura del juego.
        if info.banner.is_none() && info.cover.is_none() {
            let _ = wiki_screenshot(http, info, article);
        }
    }
    let ids = |prop: &str| -> Vec<String> {
        claims[prop].as_array().map(|a| a.iter().filter_map(|c| c["mainsnak"]["datavalue"]["value"]["id"].as_str().map(String::from)).take(4).collect()).unwrap_or_default()
    };
    let (dev, publ, genre) = (ids("P178"), ids("P123"), ids("P136"));
    if info.year == 0 {
        info.year = claims["P577"]
            .as_array()
            .and_then(|a| a.iter().filter_map(|c| c["mainsnak"]["datavalue"]["value"]["time"].as_str()?.get(1..5)?.parse::<i64>().ok()).min())
            .unwrap_or(0);
    }
    let all: Vec<&str> = dev.iter().chain(&publ).chain(&genre).map(String::as_str).collect();
    if all.is_empty() {
        return Ok(());
    }
    let url = format!("{WIKIDATA}?action=wbgetentities&format=json&props=labels&languages={lang}%7Cen%7Cmul&ids={}", all.join("%7C"));
    let labels = parse(&http.get(&url, "wiki.labels", GAP)?, "Wikidata")?;
    let names = |ids: &[String]| -> Vec<String> {
        ids.iter()
            .filter_map(|i| {
                let l = &labels["entities"][i]["labels"];
                [lang, "mul", "en"].iter().find_map(|k| l[*k]["value"].as_str().map(String::from))
            })
            .collect()
    };
    if info.developer.is_empty() {
        info.developer = names(&dev).join(", ");
    }
    if info.publisher.is_empty() {
        info.publisher = names(&publ).join(", ");
    }
    if info.genres.is_empty() {
        info.genres = names(&genre);
    }
    Ok(())
}

fn commons_logo(http: &dyn Http, info: &mut Info, file: &str) -> Res<()> {
    let url = format!("https://commons.wikimedia.org/w/api.php?action=query&format=json&prop=imageinfo&iiprop=url&iiurlwidth=640&titles={}", enc(&format!("File:{file}")));
    let v = parse(&http.get(&url, "wiki.logo", GAP)?, "Wikimedia")?;
    let thumb = v["query"]["pages"].as_object().and_then(|o| o.values().find_map(|p| p["imageinfo"][0]["thumburl"].as_str()));
    if info.logo.is_none() {
        info.logo = thumb.map(String::from);
    }
    Ok(())
}

/// Imagen principal del artículo en inglés (suele ser la carátula). Según su forma se usa como
/// portada, logo o fondo.
fn wiki_image(http: &dyn Http, info: &mut Info, article: &str) -> Res<()> {
    let url = format!("https://en.wikipedia.org/w/api.php?action=query&format=json&prop=pageimages&piprop=thumbnail&pithumbsize=600&pilicense=any&titles={}", enc(article));
    let v = parse(&http.get(&url, "wiki.image", GAP)?, "Wikipedia")?;
    let Some(thumb) = v["query"]["pages"].as_object().and_then(|o| o.values().find_map(|p| p["thumbnail"].as_object())) else { return Ok(()) };
    let Some(src) = thumb.get("source").and_then(Value::as_str).map(String::from) else { return Ok(()) };
    let size = |k: &str| thumb.get(k).and_then(Value::as_i64).unwrap_or(0);
    let low = src.to_lowercase();
    // Un SVG es siempre un logotipo, no una carátula ni un fondo.
    let slot = if low.contains("logo") || low.contains(".svg") { &mut info.logo } else if size("height") > size("width") { &mut info.cover } else { &mut info.banner };
    if slot.is_none() {
        *slot = Some(src);
    }
    Ok(())
}

fn wiki_screenshot(http: &dyn Http, info: &mut Info, article: &str) -> Res<()> {
    let url = format!("https://en.wikipedia.org/w/api.php?action=query&format=json&generator=images&gimlimit=50&prop=imageinfo&iiprop=url&iiurlwidth=1280&titles={}", enc(article));
    let v = parse(&http.get(&url, "wiki.screenshot", GAP)?, "Wikipedia")?;
    info.banner = v["query"]["pages"].as_object().and_then(|o| {
        o.values()
            .filter(|p| p["title"].as_str().is_some_and(|t| t.to_lowercase().contains("screenshot")))
            .find_map(|p| p["imageinfo"][0]["thumburl"].as_str().map(String::from))
    });
    Ok(())
}

/// Juego de la biblioteca que ya es este: por appid de Steam o por nombre exacto.
pub fn existing(conn: &Connection, appid: Option<u32>, title: &str) -> Res<Option<String>> {
    if let Some(a) = appid {
        let by_id: Option<String> = conn
            .query_row("SELECT game_id FROM edits WHERE steam_appid=?1 UNION SELECT game_id FROM sources WHERE platform='steam' AND external_id=?2 LIMIT 1", params![a, a.to_string()], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if by_id.is_some() {
            return Ok(by_id);
        }
    }
    let wanted = norm(title);
    let mut st = conn.prepare("SELECT g.id, COALESCE(e.title, g.title) FROM games g LEFT JOIN edits e ON e.game_id=g.id").map_err(|e| e.to_string())?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).find(|(_, t)| !wanted.is_empty() && norm(t) == wanted).map(|(id, _)| id))
}

pub struct Keys<'a> {
    pub sgdb: Option<&'a str>,
    /// Ficha de IGDB ya buscada por quien llama (necesita su propio token).
    pub igdb: Option<crate::igdb::Suggestion>,
}

pub fn info(http: &dyn Http, conn: &Connection, hit: &Hit, keys: Keys, lang: &str) -> Res<Info> {
    let mut info = if hit.source == "steam" {
        let appid = u32::try_from(hit.id).map_err(|_| "appid no válido")?;
        steam_info(http, conn, appid, &hit.name, lang)?
    } else {
        let mut info = Info { title: hit.name.clone(), year: hit.year, ..Default::default() };
        if let Some(s) = keys.igdb.filter(|s| norm(&s.name) == norm(&hit.name)) {
            info.description = s.summary;
            info.developer = s.developer;
            info.publisher = s.publisher;
            info.genres = s.genres;
            info.cover = s.cover;
            if s.year > 0 {
                info.year = s.year;
            }
        }
        // Sin Wikipedia se sigue con lo que haya: la ficha se puede completar a mano.
        let _ = wiki_fill(http, &mut info, lang);
        if let Some(key) = keys.sgdb {
            let id = match hit.source.as_str() {
                "sgdb" => Some(hit.id),
                _ => sgdb::find_game(http, key, None, &hit.name).ok().flatten().map(|g| g.0),
            };
            if let Some(id) = id {
                for kind in ["cover", "banner", "logo", "icon"] {
                    let Ok(found) = sgdb::assets(http, key, id, kind) else { break };
                    let Some(url) = found.into_iter().next().map(|a| a.url) else { continue };
                    match kind {
                        "cover" => info.cover = Some(url),
                        "banner" => info.banner = Some(url),
                        "logo" => info.logo = Some(url),
                        _ => info.icon = Some(url),
                    }
                }
            }
        }
        info
    };
    info.existing = existing(conn, info.steam_appid, &info.title)?;
    Ok(info)
}

/// Guarda la elección. `target` es un juego que ya está en la biblioteca (identificarlo o añadirle el
/// ejecutable); sin él se crea uno nuevo. No toca las ediciones del usuario salvo el appid asociado.
pub fn apply(conn: &mut Connection, info: &Info, exe: Option<&str>, target: Option<&str>) -> Res<String> {
    let title = info.title.trim();
    if title.is_empty() {
        return Err("El título no puede estar vacío".into());
    }
    let tx = crate::db::write_tx(conn).map_err(|e| e.to_string())?;
    let c: &Connection = &tx;
    let e = |e: rusqlite::Error| e.to_string();
    if let Some(exe) = exe {
        let other: Option<String> = c.query_row("SELECT game_id FROM sources WHERE platform='local' AND lower(exe_path)=lower(?1)", [exe], |r| r.get(0)).optional().map_err(e)?;
        if other.is_some_and(|o| Some(o.as_str()) != target) {
            return Err("Ese ejecutable ya está en la biblioteca".into());
        }
    }
    let id = match target {
        Some(id) => {
            let found: i64 = c.query_row("SELECT count(*) FROM games WHERE id=?1", [id], |r| r.get(0)).map_err(e)?;
            if found == 0 {
                return Err("Ese juego ya no está en la biblioteca".into());
            }
            id.to_string()
        }
        None => {
            let id = format!("local-{}", &lib::new_id()[..12]);
            c.execute("INSERT INTO games(id, title, added_at, hue) VALUES (?1,?2,?3,?4)", params![id, title, lib::now_iso(), lib::hue_of(title)]).map_err(e)?;
            c.execute("INSERT INTO sources(game_id, platform, external_id, title, installed, exe_path) VALUES (?1,'local',?2,?3,0,'')", params![id, lib::new_id(), title]).map_err(e)?;
            id
        }
    };
    if let Some(exe) = exe {
        let n = c.execute("UPDATE sources SET exe_path=?2, installed=1 WHERE game_id=?1 AND platform='local'", params![id, exe]).map_err(e)?;
        if n == 0 {
            c.execute("INSERT INTO sources(game_id, platform, external_id, title, installed, exe_path) VALUES (?1,'local',?2,?3,1,?4)", params![id, lib::new_id(), title, exe]).map_err(e)?;
        }
    }
    let steam_owned: i64 = c.query_row("SELECT count(*) FROM sources WHERE game_id=?1 AND platform='steam'", [&id], |r| r.get(0)).map_err(e)?;
    // Un juego de tu cuenta de Steam ya está identificado: solo se le añade el ejecutable.
    if steam_owned == 0 {
        let before = steam::appid_of(c, &id);
        if before != info.steam_appid {
            c.execute("DELETE FROM achievements WHERE game_id=?1 AND origin='steam'", [&id]).map_err(e)?;
            c.execute("DELETE FROM ach_meta WHERE game_id=?1", [&id]).map_err(e)?;
        }
        c.execute("DELETE FROM remote_images WHERE game_id=?1", [&id]).map_err(e)?;
        c.execute("DELETE FROM game_icons WHERE game_id=?1", [&id]).map_err(e)?;
        c.execute("INSERT OR IGNORE INTO edits(game_id) VALUES (?1)", [&id]).map_err(e)?;
        c.execute("UPDATE edits SET steam_appid=?2 WHERE game_id=?1", params![id, info.steam_appid]).map_err(e)?;
        c.execute("UPDATE games SET title=?2 WHERE id=?1", params![id, title]).map_err(e)?;
        c.execute("INSERT OR IGNORE INTO metadata(game_id) VALUES (?1)", [&id]).map_err(e)?;
        c.execute(
            "UPDATE metadata SET description=?2, developer=?3, publisher=?4, year=?5, genres=?6, tags='[]', updated_at=?7 WHERE game_id=?1",
            params![id, info.description, info.developer, info.publisher, info.year, serde_json::to_string(&info.genres).unwrap_or_default(), lib::now_iso()],
        )
        .map_err(e)?;
        // Fuera de Steam las imágenes elegidas son la fuente; la sincronización no las pisa.
        if info.steam_appid.is_none() {
            for (kind, url) in [("cover", &info.cover), ("banner", &info.banner), ("logo", &info.logo)] {
                if let Some(u) = url.as_deref().filter(|u| crate::imgcache::allowed_url(u)) {
                    c.execute("INSERT INTO remote_images(game_id,kind,url,source) VALUES (?1,?2,?3,'user')", params![id, kind, u]).map_err(e)?;
                }
            }
            // Sin icono propio, la carátula en pequeño es mejor que una letra.
            if let Some(u) = info.icon.as_deref().or(info.cover.as_deref()).or(info.logo.as_deref()).filter(|u| crate::imgcache::allowed_url(u)) {
                c.execute("INSERT INTO game_icons(game_id,url) VALUES (?1,?2)", params![id, u]).map_err(e)?;
            }
        }
    }
    tx.commit().map_err(e)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::net::fake::Fake;

    const STORE: &str = r#"{"total":2,"items":[{"type":"app","id":1145360,"name":"Hades","tiny_image":"https://shared.akamai.steamstatic.com/a.jpg"},{"type":"sub","id":9,"name":"Pack"}]}"#;
    const WIKI: &str = r#"{"query":{"pages":{"1":{"index":1,"title":"Grand Theft Auto","extract":"La serie.","description":"serie de videojuegos"},"2":{"index":2,"title":"Grand Theft Auto VI","description":"videojuego de 2026","extract":"El sexto.\nMás texto.","pageprops":{"wikibase_item":"Q2"}}}}}"#;

    fn hit(source: &str, id: i64, name: &str) -> Hit {
        Hit { source: source.into(), id, name: name.into(), thumb: None, year: 0 }
    }

    fn info_of(title: &str) -> Info {
        Info { title: title.into(), description: "d".into(), cover: Some("https://cdn2.steamgriddb.com/grid/a.png".into()), banner: Some("https://malo.example/b.png".into()), ..Default::default() }
    }

    #[test]
    fn un_juego_local_queda_guardado_aunque_haya_otra_escritura() {
        let info = Info { title: "Mi juego".into(), ..Default::default() };
        db::con_escritor_ocupado(|c| {
            let id = apply(c, &info, Some("C:/juegos/mio.exe"), None).unwrap();
            // Se lee con otra conexión, como al volver a abrir la app.
            let path: String = c.query_row("PRAGMA database_list", [], |r| r.get(2)).unwrap();
            let nueva = Connection::open(path).unwrap();
            let lib = crate::db::library::library(&nueva).unwrap();
            assert!(lib.iter().any(|g| g.id == id && g.title == "Mi juego" && g.installed));
        });
    }

    #[test]
    fn busca_en_la_tienda_y_fuera_sin_repetir() {
        let h = Fake::with(&[("storesearch", STORE), ("/search/autocomplete/", r#"{"success":true,"data":[{"id":1,"name":"HADES"},{"id":2,"name":"Hades Mobile","release_date":1600000000}]}"#)]);
        let r = search(&h, Some("K"), "hades", "es").unwrap();
        assert_eq!(r.iter().map(|x| (x.source.as_str(), x.name.as_str())).collect::<Vec<_>>(), vec![("steam", "Hades"), ("sgdb", "Hades Mobile")]);
        assert_eq!(r[1].year, 2020);
        assert!(search(&h, Some("K"), " h ", "es").unwrap().is_empty());
        assert!(search(&Fake::with(&[]), None, "hades", "es").is_err(), "sin red se avisa");
    }

    #[test]
    fn sin_steamgriddb_busca_en_wikipedia_aunque_se_escriba_abreviado() {
        let h = Fake::with(&[("storesearch", r#"{"total":0,"items":[]}"#), ("wikipedia.org", WIKI)]);
        let r = search(&h, Some("K"), "GTA VI", "es").unwrap();
        assert_eq!(r.iter().map(|x| (x.source.as_str(), x.name.as_str(), x.year)).collect::<Vec<_>>(), vec![("wiki", "Grand Theft Auto VI", 2026)]);
    }

    #[test]
    fn un_juego_fuera_de_steam_toma_la_ficha_del_articulo_con_su_nombre() {
        let h = Fake::with(&[
            ("wikipedia.org", WIKI),
            ("props=claims", r#"{"entities":{"Q2":{"claims":{"P178":[{"mainsnak":{"datavalue":{"value":{"id":"Q3"}}}}],"P577":[{"mainsnak":{"datavalue":{"value":{"time":"+2026-11-19T00:00:00Z"}}}}]}}}}"#),
            ("props=labels", r#"{"entities":{"Q3":{"labels":{"en":{"value":"Rockstar North"}}}}}"#),
        ]);
        let c = db::memory();
        let i = info(&h, &c, &hit("wiki", 0, "Grand Theft Auto VI"), Keys { sgdb: None, igdb: None }, "es").unwrap();
        assert_eq!((i.description.as_str(), i.developer.as_str(), i.year, i.steam_appid), ("El sexto.", "Rockstar North", 2026, None));
    }

    #[test]
    fn el_logotipo_oficial_hace_de_titulo() {
        let h = Fake::with(&[
            ("es.wikipedia.org", WIKI),
            ("props=claims", r#"{"entities":{"Q2":{"claims":{"P154":[{"mainsnak":{"datavalue":{"value":"GTA VI logo.svg"}}}]}}}}"#),
            ("titles=File%3AGTA", r#"{"query":{"pages":{"1":{"imageinfo":[{"thumburl":"https://upload.wikimedia.org/logo.png"}]}}}}"#),
        ]);
        let c = db::memory();
        let i = info(&h, &c, &hit("wiki", 0, "Grand Theft Auto VI"), Keys { sgdb: None, igdb: None }, "es").unwrap();
        assert_eq!(i.logo.as_deref(), Some("https://upload.wikimedia.org/logo.png"));
    }

    #[test]
    fn sin_fondo_ni_caratula_se_usa_una_captura() {
        let h = Fake::with(&[
            ("es.wikipedia.org", WIKI),
            ("props=claims", r#"{"entities":{"Q2":{"claims":{},"sitelinks":{"enwiki":{"title":"GTA"}}}}}"#),
            ("prop=pageimages", r#"{"query":{"pages":{"1":{}}}}"#),
            ("generator=images", r#"{"query":{"pages":{"1":{"title":"File:Map.png","imageinfo":[{"thumburl":"https://upload.wikimedia.org/map.png"}]},"2":{"title":"File:GTA Screenshot.png","imageinfo":[{"thumburl":"https://upload.wikimedia.org/s.png"}]}}}}"#),
        ]);
        let c = db::memory();
        let i = info(&h, &c, &hit("wiki", 0, "Grand Theft Auto VI"), Keys { sgdb: None, igdb: None }, "es").unwrap();
        assert_eq!(i.banner.as_deref(), Some("https://upload.wikimedia.org/s.png"));
    }

    #[test]
    fn anadir_sin_ejecutable_y_ponerselo_despues() {
        let mut c = db::memory();
        let id = apply(&mut c, &info_of("GTA VI"), None, None).unwrap();
        let g = &lib::library(&c).unwrap()[0];
        assert_eq!((g.title.as_str(), g.installed, g.description.as_str(), g.remote), ("GTA VI", false, "d", true));
        let urls: i64 = c.query_row("SELECT count(*) FROM remote_images", [], |r| r.get(0)).unwrap();
        assert_eq!(urls, 1, "solo se guardan direcciones de servidores permitidos");

        assert_eq!(existing(&c, None, "gta vi").unwrap(), Some(id.clone()));
        apply(&mut c, &info_of("GTA VI"), Some("C:\\gta\\g.exe"), Some(&id)).unwrap();
        let lib_ = lib::library(&c).unwrap();
        assert_eq!((lib_.len(), lib_[0].installed, lib_[0].exe_path.as_str()), (1, true, "C:\\gta\\g.exe"));
        assert!(apply(&mut c, &info_of("Otro"), Some("c:\\GTA\\g.exe"), None).is_err());
        assert_eq!(lib::library(&c).unwrap().len(), 1, "un fallo no deja un juego a medias");
    }

    #[test]
    fn un_juego_de_tu_cuenta_solo_gana_el_ejecutable() {
        let mut c = db::memory();
        c.execute("INSERT INTO games(id,title,added_at,hue) VALUES ('steam-7','Mío','2026-01-01T00:00:00Z',1)", []).unwrap();
        c.execute("INSERT INTO sources(game_id,platform,external_id,title,installed) VALUES ('steam-7','steam','7','Mío',0)", []).unwrap();
        assert_eq!(existing(&c, Some(7), "Otro nombre").unwrap().as_deref(), Some("steam-7"));
        let mut i = info_of("Otro nombre");
        i.steam_appid = Some(7);
        apply(&mut c, &i, Some("C:\\m.exe"), Some("steam-7")).unwrap();
        let g = &lib::library(&c).unwrap()[0];
        assert_eq!((g.title.as_str(), g.installed, g.platforms.len(), g.steam_owned), ("Mío", true, 2, true));
    }
}
