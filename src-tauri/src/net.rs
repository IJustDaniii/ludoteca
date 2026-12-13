//! Acceso a la red: un único sitio por donde sale todo, con límite de ritmo por servidor y
//! un registro de cada petición (tabla `request_log`). Sin telemetría: solo hablamos con las
//! APIs que el usuario ha activado.

use rusqlite::Connection;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub trait Http: Send + Sync {
    /// GET con límite de ritmo. `kind` identifica el tipo de petición en el registro.
    fn get(&self, url: &str, kind: &str, min_gap: Duration) -> Result<String, String>;
    /// GET de un binario (imágenes). Devuelve los bytes.
    fn get_bytes(&self, url: &str, kind: &str, min_gap: Duration, max_bytes: usize) -> Result<Vec<u8>, String>;
    /// GET con cabeceras (SteamGridDB: Bearer). Las cabeceras nunca se registran.
    fn get_with(&self, url: &str, kind: &str, min_gap: Duration, headers: &[(&str, &str)]) -> Result<String, String>;
    /// POST de texto con cabeceras (IGDB). Las cabeceras nunca se registran.
    fn post_text(&self, url: &str, kind: &str, min_gap: Duration, headers: &[(&str, &str)], body: &str) -> Result<String, String>;
    /// POST de un formulario (OpenID y token de Twitch).
    fn post_form(&self, url: &str, kind: &str, form: &[(String, String)]) -> Result<String, String>;
}

pub struct Net {
    agent: ureq::Agent,
    last: Mutex<HashMap<String, Instant>>,
    log: Mutex<Connection>,
}

pub fn host_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or(url).split(['/', '?']).next().unwrap_or("").to_string()
}

impl Net {
    pub fn new(db_path: &std::path::Path) -> Result<Net, String> {
        let log = Connection::open(db_path).map_err(|e| e.to_string())?;
        log.busy_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(25)))
            .timeout_connect(Some(Duration::from_secs(6)))
            .user_agent("Ludoteca/1.0 (+https://github.com/IJustDaniii/ludoteca)")
            .http_status_as_error(false)
            .build()
            .into();
        Ok(Net { agent, last: Mutex::new(HashMap::new()), log: Mutex::new(log) })
    }

    fn pace(&self, host: &str, gap: Duration) {
        let wait = {
            let mut m = self.last.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let next = m.get(host).map(|t| *t + gap).unwrap_or(now);
            let when = next.max(now);
            m.insert(host.to_string(), when);
            when.saturating_duration_since(now)
        };
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }

    /// Lee la respuesta, la registra y convierte un estado no 2xx en error.
    fn finish(&self, url: &str, kind: &str, r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<String, String> {
        match r {
            Ok(mut r) => {
                let status = r.status().as_u16() as i64;
                let body = r.body_mut().read_to_string().map_err(|e| e.to_string());
                self.record(url, kind, status, body.as_ref().map(|b| b.len()).unwrap_or(0));
                if !(200..300).contains(&status) {
                    return Err(format!("HTTP {status}"));
                }
                body
            }
            Err(e) => {
                self.record(url, kind, 0, 0);
                Err(format!("sin conexión o error de red: {e}"))
            }
        }
    }

    fn record(&self, url: &str, kind: &str, status: i64, bytes: usize) {
        if let Ok(c) = self.log.lock() {
            let _ = c.execute(
                "INSERT INTO request_log(ts, host, kind, status, bytes) VALUES (?1,?2,?3,?4,?5)",
                rusqlite::params![crate::db::library::now_iso(), host_of(url), kind, status, bytes as i64],
            );
        }
    }
}

impl Http for Net {
    fn get(&self, url: &str, kind: &str, min_gap: Duration) -> Result<String, String> {
        self.pace(&host_of(url), min_gap);
        match self.agent.get(url).call() {
            Ok(mut r) => {
                let status = r.status().as_u16() as i64;
                let body = r.body_mut().read_to_string().map_err(|e| e.to_string());
                self.record(url, kind, status, body.as_ref().map(|b| b.len()).unwrap_or(0));
                if !(200..300).contains(&status) {
                    return Err(format!("HTTP {status}"));
                }
                body
            }
            Err(e) => {
                self.record(url, kind, 0, 0);
                Err(format!("sin conexión o error de red: {e}"))
            }
        }
    }

    fn get_bytes(&self, url: &str, kind: &str, min_gap: Duration, max_bytes: usize) -> Result<Vec<u8>, String> {
        self.pace(&host_of(url), min_gap);
        match self.agent.get(url).call() {
            Ok(mut r) => {
                let status = r.status().as_u16() as i64;
                let body = r.body_mut().with_config().limit(max_bytes as u64).read_to_vec().map_err(|e| e.to_string());
                self.record(url, kind, status, body.as_ref().map(|b| b.len()).unwrap_or(0));
                if !(200..300).contains(&status) {
                    return Err(format!("HTTP {status}"));
                }
                body
            }
            Err(e) => {
                self.record(url, kind, 0, 0);
                Err(format!("sin conexión o error de red: {e}"))
            }
        }
    }

    fn get_with(&self, url: &str, kind: &str, min_gap: Duration, headers: &[(&str, &str)]) -> Result<String, String> {
        self.pace(&host_of(url), min_gap);
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        self.finish(url, kind, req.call())
    }

    fn post_text(&self, url: &str, kind: &str, min_gap: Duration, headers: &[(&str, &str)], body: &str) -> Result<String, String> {
        self.pace(&host_of(url), min_gap);
        let mut req = self.agent.post(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        self.finish(url, kind, req.send(body))
    }

    fn post_form(&self, url: &str, kind: &str, form: &[(String, String)]) -> Result<String, String> {
        let pairs: Vec<(&str, &str)> = form.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        match self.agent.post(url).send_form(pairs) {
            Ok(mut r) => {
                let status = r.status().as_u16() as i64;
                let body = r.body_mut().read_to_string().map_err(|e| e.to_string());
                self.record(url, kind, status, body.as_ref().map(|b| b.len()).unwrap_or(0));
                body
            }
            Err(e) => {
                self.record(url, kind, 0, 0);
                Err(e.to_string())
            }
        }
    }
}

/// Cuántas peticiones se hicieron desde `since` (ISO). Sirve para demostrar "cero descargas al abrir".
#[cfg(test)]
pub fn requests_since(conn: &Connection, since: &str) -> rusqlite::Result<i64> {
    conn.query_row("SELECT count(*) FROM request_log WHERE ts >= ?1", [since], |r| r.get(0))
}

pub fn prune_log(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM request_log WHERE id NOT IN (SELECT id FROM request_log ORDER BY id DESC LIMIT 2000)", [])?;
    Ok(())
}

/// Cliente falso para pruebas: devuelve respuestas guardadas y apunta lo que se pidió.
#[cfg(test)]
pub mod fake {
    use super::*;

    #[derive(Default)]
    pub struct Fake {
        pub routes: Vec<(String, String)>,
        pub calls: Mutex<Vec<String>>,
    }

    impl Fake {
        pub fn with(routes: &[(&str, &str)]) -> Fake {
            Fake { routes: routes.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), calls: Mutex::new(vec![]) }
        }
        pub fn count(&self) -> usize {
            self.calls.lock().unwrap().len()
        }
    }

    impl Http for Fake {
        fn get(&self, url: &str, _kind: &str, _gap: Duration) -> Result<String, String> {
            self.calls.lock().unwrap().push(url.to_string());
            self.routes.iter().find(|(k, _)| url.contains(k.as_str())).map(|(_, v)| v.clone()).ok_or_else(|| "HTTP 404".to_string())
        }
        fn get_bytes(&self, url: &str, kind: &str, gap: Duration, _max: usize) -> Result<Vec<u8>, String> {
            self.get(url, kind, gap).map(|s| s.into_bytes())
        }
        fn post_form(&self, url: &str, kind: &str, _form: &[(String, String)]) -> Result<String, String> {
            self.get(url, kind, Duration::ZERO)
        }
        fn get_with(&self, url: &str, kind: &str, gap: Duration, _h: &[(&str, &str)]) -> Result<String, String> {
            self.get(url, kind, gap)
        }
        fn post_text(&self, url: &str, kind: &str, gap: Duration, _h: &[(&str, &str)], body: &str) -> Result<String, String> {
            self.calls.lock().unwrap().push(format!("BODY {body}"));
            self.get(url, kind, gap)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrae_el_servidor() {
        assert_eq!(host_of("https://api.steampowered.com/IPlayerService/x?a=1"), "api.steampowered.com");
        assert_eq!(host_of("http://127.0.0.1:5000/cb"), "127.0.0.1:5000");
    }

    #[test]
    fn el_registro_cuenta_peticiones() {
        let c = crate::db::memory();
        c.execute("INSERT INTO request_log(ts,host,kind,status) VALUES ('2026-01-01T00:00:00Z','h','k',200)", []).unwrap();
        c.execute("INSERT INTO request_log(ts,host,kind,status) VALUES ('2026-02-01T00:00:00Z','h','k',200)", []).unwrap();
        assert_eq!(requests_since(&c, "2026-01-15T00:00:00Z").unwrap(), 1);
        prune_log(&c).unwrap();
    }
}
