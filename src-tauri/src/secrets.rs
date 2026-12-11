//! Claves de API del usuario: solo en el Administrador de credenciales de Windows.
//! Nunca se escriben en la base de datos, en el repositorio ni en los registros.

#![allow(dead_code)] // SteamGridDB e IGDB llegan en el hito 7

const SERVICE: &str = "Ludoteca";

pub const STEAM_KEY: &str = "steam-api-key";
pub const SGDB_KEY: &str = "steamgriddb-key";
pub const IGDB_ID: &str = "igdb-client-id";
pub const IGDB_SECRET: &str = "igdb-client-secret";

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, name).map_err(|e| format!("Almacén de credenciales no disponible: {e}"))
}

pub fn get(name: &str) -> Option<String> {
    entry(name).ok()?.get_password().ok().filter(|s| !s.is_empty())
}

pub fn set(name: &str, value: &str) -> Result<(), String> {
    entry(name)?.set_password(value).map_err(|e| format!("No se pudo guardar en el Administrador de credenciales: {e}"))
}

pub fn delete(name: &str) {
    if let Ok(e) = entry(name) {
        let _ = e.delete_credential();
    }
}

pub fn has(name: &str) -> bool {
    get(name).is_some()
}

/// Quita cualquier clave que haya acabado dentro de un mensaje de error antes de enseñarlo.
pub fn scrub(msg: &str, secrets: &[&str]) -> String {
    let mut out = msg.to_string();
    for s in secrets.iter().filter(|s| s.len() >= 6) {
        out = out.replace(s, "••••");
    }
    out
}

/// La clave de la Web API de Steam son 32 caracteres hexadecimales.
pub fn valid_steam_key(k: &str) -> bool {
    k.len() == 32 && k.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_el_formato_de_la_clave_de_steam() {
        assert!(valid_steam_key("0123456789ABCDEF0123456789abcdef"));
        assert!(!valid_steam_key("corta"));
        assert!(!valid_steam_key("zzzz56789ABCDEF0123456789abcdef"));
    }

    #[test]
    fn los_errores_no_dejan_pasar_la_clave() {
        let m = scrub("fallo en https://x?key=SECRET123456&a=1", &["SECRET123456"]);
        assert!(!m.contains("SECRET123456"));
    }
}
