//! SteamGridDB: portadas, fondos y logos alternativos. Necesita la clave del usuario (almacén de
//! credenciales). Solo ofrece opciones: nada se aplica sin que el usuario elija una.

use crate::net::Http;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

type Res<T> = Result<T, String>;

const API: &str = "https://www.steamgriddb.com/api/v2";
const GAP: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub url: String,
    pub thumb: String,
    pub width: i64,
    pub height: i64,
    pub author: String,
}

fn get(http: &dyn Http, key: &str, path: &str, kind: &str) -> Res<Value> {
    let bearer = format!("Bearer {key}");
    let body = http.get_with(&format!("{API}{path}"), kind, GAP, &[("Authorization", &bearer)]).map_err(|e| {
        if e.contains("401") || e.contains("403") { "SteamGridDB rechazó la clave. Revísala en Ajustes.".to_string() } else { e }
    })?;
    let v: Value = serde_json::from_str(&body).map_err(|_| "Respuesta inesperada de SteamGridDB".to_string())?;
    if v["success"].as_bool() == Some(false) {
        return Err(v["errors"][0].as_str().unwrap_or("SteamGridDB no pudo responder").to_string());
    }
    Ok(v)
}

/// Id del juego en SteamGridDB: por appid de Steam si lo hay; si no, buscando por nombre.
pub fn find_game(http: &dyn Http, key: &str, steam_appid: Option<u32>, name: &str) -> Res<Option<(i64, String)>> {
    if let Some(a) = steam_appid
        && let Ok(v) = get(http, key, &format!("/games/steam/{a}"), "sgdb.game")
        && let Some(id) = v["data"]["id"].as_i64()
    {
        return Ok(Some((id, v["data"]["name"].as_str().unwrap_or(name).to_string())));
    }
    let v = get(http, key, &format!("/search/autocomplete/{}", utf8_percent_encode(name.trim(), NON_ALPHANUMERIC)), "sgdb.search")?;
    Ok(v["data"].as_array().and_then(|a| a.first()).and_then(|g| Some((g["id"].as_i64()?, g["name"].as_str()?.to_string()))))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub id: i64,
    pub name: String,
    pub year: i64,
}

pub fn search(http: &dyn Http, key: &str, name: &str) -> Res<Vec<Found>> {
    let v = get(http, key, &format!("/search/autocomplete/{}", utf8_percent_encode(name.trim(), NON_ALPHANUMERIC)), "sgdb.search")?;
    Ok(v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    let year = g["release_date"].as_i64().and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|d| chrono::Datelike::year(&d) as i64);
                    Some(Found { id: g["id"].as_i64()?, name: g["name"].as_str()?.to_string(), year: year.unwrap_or(0) })
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn assets(http: &dyn Http, key: &str, game_id: i64, kind: &str) -> Res<Vec<Asset>> {
    let path = match kind {
        "cover" => format!("/grids/game/{game_id}?dimensions=600x900,342x482,660x930&types=static"),
        "banner" => format!("/heroes/game/{game_id}?types=static"),
        "logo" => format!("/logos/game/{game_id}?types=static"),
        "icon" => format!("/icons/game/{game_id}?types=static&mimes=image/png"),
        _ => return Err("tipo de imagen desconocido".into()),
    };
    let v = get(http, key, &path, "sgdb.assets")?;
    Ok(v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .take(24)
                .filter_map(|x| {
                    let url = x["url"].as_str()?.to_string();
                    Some(Asset { thumb: x["thumb"].as_str().unwrap_or(&url).to_string(), url, width: x["width"].as_i64().unwrap_or(0), height: x["height"].as_i64().unwrap_or(0), author: x["author"]["name"].as_str().unwrap_or("").to_string() })
                })
                .collect()
        })
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::fake::Fake;

    #[test]
    fn busca_por_appid_y_cae_a_la_busqueda_por_nombre() {
        let h = Fake::with(&[("/games/steam/10", r#"{"success":true,"data":{"id":5,"name":"Hades"}}"#)]);
        assert_eq!(find_game(&h, "K", Some(10), "x").unwrap(), Some((5, "Hades".into())));
        let h = Fake::with(&[("/search/autocomplete/Hollow%20Knight", r#"{"success":true,"data":[{"id":9,"name":"Hollow Knight"},{"id":10,"name":"Otro"}]}"#)]);
        assert_eq!(find_game(&h, "K", Some(999), "Hollow Knight").unwrap(), Some((9, "Hollow Knight".into())));
        let h = Fake::with(&[("/search/autocomplete/", r#"{"success":true,"data":[]}"#)]);
        assert_eq!(find_game(&h, "K", None, "zzz").unwrap(), None);
    }

    #[test]
    fn lista_opciones_con_miniatura_y_autor() {
        let h = Fake::with(&[("/grids/game/5", r#"{"success":true,"data":[{"url":"https://cdn2.steamgriddb.com/grid/a.png","thumb":"https://cdn2.steamgriddb.com/thumb/a.jpg","width":600,"height":900,"author":{"name":"ana"}}]}"#)]);
        let a = assets(&h, "K", 5, "cover").unwrap();
        assert_eq!((a[0].width, a[0].author.as_str(), a[0].thumb.as_str()), (600, "ana", "https://cdn2.steamgriddb.com/thumb/a.jpg"));
        assert!(assets(&h, "K", 5, "otro").is_err());
    }

    #[test]
    fn clave_rechazada_da_un_aviso_claro() {
        let h = Fake::with(&[]);
        assert!(find_game(&h, "K", None, "x").is_err());
        let ok = Fake::with(&[("/grids/", r#"{"success":false,"errors":["Game not found"]}"#)]);
        assert_eq!(assets(&ok, "K", 1, "cover").unwrap_err(), "Game not found");
    }
}
