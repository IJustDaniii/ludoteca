//! Epic Games Store (hito 6). De momento solo el lanzamiento por el launcher de Epic.

/// URL de protocolo para lanzar un juego instalado con el launcher de Epic.
pub fn launch_url(app_name: &str) -> Result<String, String> {
    if app_name.is_empty() || !app_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err("Identificador de Epic no válido".into());
    }
    Ok(format!("com.epicgames.launcher://apps/{app_name}?action=launch&silent=true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_de_lanzamiento_valida_el_identificador() {
        assert!(launch_url("Sugar").unwrap().starts_with("com.epicgames.launcher://apps/Sugar?"));
        assert!(launch_url("a/b").is_err());
        assert!(launch_url("a b&x=1").is_err());
        assert!(launch_url("").is_err());
    }
}
