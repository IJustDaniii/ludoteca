//! IGDB (Twitch): metadatos de respaldo (descripción, año, desarrolladora, géneros, portada).
//! Uso no comercial, 4 peticiones por segundo como máximo y siempre con confirmación del usuario.

use crate::net::Http;
use serde::Serialize;
use serde_json::Value;
use std::sync::Mutex;
use std::time::Duration;

type Res<T> = Result<T, String>;

/// 4 peticiones por segundo → una cada 260 ms.
const GAP: Duration = Duration::from_millis(260);
const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: i64,
    pub name: String,
    pub summary: String,
    pub year: i64,
    pub developer: String,
    pub publisher: String,
    pub genres: Vec<String>,
    pub cover: Option<String>,
}

#[derive(Default)]
pub struct Igdb {
    /// (token, caduca en segundos desde epoch). Solo en memoria.
    token: Mutex<Option<(String, i64)>>,
}

impl Igdb {
    fn token(&self, http: &dyn Http, id: &str, secret: &str) -> Res<String> {
        let now = chrono::Utc::now().timestamp();
        if let Some((t, exp)) = self.token.lock().map_err(|_| "estado bloqueado")?.as_ref()
            && *exp > now + 60
        {
            return Ok(t.clone());
        }
        let form = vec![("client_id".to_string(), id.to_string()), ("client_secret".to_string(), secret.to_string()), ("grant_type".to_string(), "client_credentials".to_string())];
        let body = http.post_form(TOKEN_URL, "igdb.token", &form)?;
        let v: Value = serde_json::from_str(&body).map_err(|_| "Respuesta inesperada de Twitch".to_string())?;
        let t = v["access_token"].as_str().ok_or("Twitch rechazó el ID o el secreto de IGDB. Revísalos en Ajustes.")?.to_string();
        let exp = now + v["expires_in"].as_i64().unwrap_or(3600);
        *self.token.lock().map_err(|_| "estado bloqueado")? = Some((t.clone(), exp));
        Ok(t)
    }

    pub fn search(&self, http: &dyn Http, id: &str, secret: &str, name: &str) -> Res<Vec<Suggestion>> {
        let token = self.token(http, id, secret)?;
        let term: String = name.chars().filter(|c| *c != '"' && *c != '\\' && !c.is_control()).take(120).collect();
        let body = format!(
            "search \"{term}\"; fields name,summary,first_release_date,genres.name,involved_companies.developer,involved_companies.publisher,involved_companies.company.name,cover.image_id; where category = (0,8,9,10,11); limit 6;"
        );
        let bearer = format!("Bearer {token}");
        let resp = http.post_text("https://api.igdb.com/v4/games", "igdb.search", GAP, &[("Client-ID", id), ("Authorization", &bearer), ("Accept", "application/json")], &body)?;
        Ok(parse(&resp))
    }
}

pub fn parse(json: &str) -> Vec<Suggestion> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    let companies = |role: &str| -> String {
                        g["involved_companies"].as_array().map(|c| c.iter().filter(|x| x[role].as_bool() == Some(true)).filter_map(|x| x["company"]["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default()
                    };
                    Some(Suggestion {
                        id: g["id"].as_i64()?,
                        name: g["name"].as_str()?.to_string(),
                        summary: g["summary"].as_str().unwrap_or("").to_string(),
                        year: g["first_release_date"].as_i64().and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|d| chrono::Datelike::year(&d) as i64).unwrap_or(0),
                        developer: companies("developer"),
                        publisher: companies("publisher"),
                        genres: g["genres"].as_array().map(|x| x.iter().filter_map(|y| y["name"].as_str().map(String::from)).collect()).unwrap_or_default(),
                        cover: g["cover"]["image_id"].as_str().filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric())).map(|i| format!("https://images.igdb.com/igdb/image/upload/t_cover_big/{i}.jpg")),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::fake::Fake;

    const RESP: &str = r#"[{"id":1,"name":"Hades","summary":"Escapa.","first_release_date":1600353507,"genres":[{"name":"Role-playing (RPG)"}],
      "involved_companies":[{"developer":true,"publisher":false,"company":{"name":"Supergiant"}},{"developer":false,"publisher":true,"company":{"name":"Supergiant Pub"}}],"cover":{"image_id":"co1abc"}}]"#;

    #[test]
    fn busca_y_lee_sugerencias() {
        let h = Fake::with(&[("id.twitch.tv", r#"{"access_token":"tok","expires_in":5000}"#), ("api.igdb.com", RESP)]);
        let ig = Igdb::default();
        let s = ig.search(&h, "id", "secret", "Hades").unwrap();
        assert_eq!((s[0].year, s[0].developer.as_str(), s[0].publisher.as_str()), (2020, "Supergiant", "Supergiant Pub"));
        assert_eq!(s[0].cover.as_deref(), Some("https://images.igdb.com/igdb/image/upload/t_cover_big/co1abc.jpg"));
        // El token se reutiliza: una sola petición a Twitch para dos búsquedas.
        ig.search(&h, "id", "secret", "Otra").unwrap();
        let tw = h.calls.lock().unwrap().iter().filter(|c| c.contains("id.twitch.tv")).count();
        assert_eq!(tw, 1);
    }

    #[test]
    fn el_nombre_no_puede_romper_la_consulta() {
        let h = Fake::with(&[("id.twitch.tv", r#"{"access_token":"t","expires_in":5000}"#), ("api.igdb.com", "[]")]);
        Igdb::default().search(&h, "i", "s", "a\"; fields *; \"b").unwrap();
        let body = h.calls.lock().unwrap().iter().find(|c| c.starts_with("BODY")).cloned().unwrap();
        assert!(body.starts_with("BODY search \"a; fields *; b\";"), "{body}");
    }

    #[test]
    fn credenciales_malas_dan_un_aviso() {
        let h = Fake::with(&[("id.twitch.tv", r#"{"status":400,"message":"invalid client"}"#)]);
        assert!(Igdb::default().search(&h, "i", "s", "x").unwrap_err().contains("IGDB"));
        assert!(parse("basura").is_empty());
    }
}
