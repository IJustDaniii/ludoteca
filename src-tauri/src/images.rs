//! Imágenes propias del usuario: se redimensionan a un máximo de 1200 px, se guardan en WebP y
//! nunca cuentan para el presupuesto de la caché ni se borran solas.

use image::ImageReader;
use image::imageops::FilterType;
use std::fs;
use std::path::Path;

pub const MAX_SIDE: u32 = 1200;
const MAX_INPUT_BYTES: u64 = 40 * 1024 * 1024;

pub fn kind_ok(kind: &str) -> bool {
    matches!(kind, "cover" | "banner" | "logo")
}

/// Lee una imagen del disco, la reduce si pasa de `max_side` y la devuelve codificada en WebP.
pub fn to_webp(src: &Path, max_side: u32) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(src).map_err(|_| "No encuentro la imagen".to_string())?;
    if !meta.is_file() || meta.len() > MAX_INPUT_BYTES {
        return Err("La imagen no es válida o pesa más de 40 MB".into());
    }
    let img = ImageReader::open(src)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|_| "Formato de imagen no admitido (usa PNG, JPG, WebP o BMP)".to_string())?;
    encode_webp(img, max_side)
}

pub fn encode_webp(img: image::DynamicImage, max_side: u32) -> Result<Vec<u8>, String> {
    let img = if img.width() > max_side || img.height() > max_side { img.resize(max_side, max_side, FilterType::Lanczos3) } else { img };
    let rgba = img.to_rgba8();
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out)
        .encode(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Guarda una imagen propia para un juego y devuelve el nombre de archivo (dentro de `dir`).
pub fn save_user_image(src: &Path, dir: &Path, game_id: &str, kind: &str) -> Result<String, String> {
    if !kind_ok(kind) {
        return Err("tipo de imagen desconocido".into());
    }
    let bytes = to_webp(src, MAX_SIDE)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let safe: String = game_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let name = format!("{safe}-{kind}-{}.webp", chrono::Utc::now().timestamp_millis());
    fs::write(dir.join(&name), bytes).map_err(|e| e.to_string())?;
    Ok(name)
}

pub fn remove_user_image(dir: &Path, name: &str) {
    // Solo nombres planos: nunca rutas.
    if !name.contains(['/', '\\']) && !name.contains("..") {
        let _ = fs::remove_file(dir.join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(path: &Path, w: u32, h: u32) {
        image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255])).save(path).unwrap();
    }

    #[test]
    fn reduce_a_1200_y_guarda_webp() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("g.png");
        png(&src, 3000, 1500);
        let out = d.path().join("imgs");
        let name = save_user_image(&src, &out, "local-abc", "banner").unwrap();
        assert!(name.ends_with(".webp") && name.starts_with("local-abc-banner-"));
        let saved = image::open(out.join(&name)).unwrap();
        assert_eq!((saved.width(), saved.height()), (1200, 600));
    }

    #[test]
    fn no_agranda_imagenes_pequenas() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("p.png");
        png(&src, 300, 450);
        let name = save_user_image(&src, d.path(), "x", "cover").unwrap();
        let saved = image::open(d.path().join(name)).unwrap();
        assert_eq!((saved.width(), saved.height()), (300, 450));
    }

    #[test]
    fn rechaza_lo_que_no_es_imagen_y_tipos_raros() {
        let d = tempfile::tempdir().unwrap();
        let txt = d.path().join("a.png");
        fs::write(&txt, "no soy una imagen").unwrap();
        assert!(save_user_image(&txt, d.path(), "x", "cover").is_err());
        assert!(save_user_image(&txt, d.path(), "x", "otro").is_err());
        assert!(save_user_image(&d.path().join("no.png"), d.path(), "x", "cover").is_err());
    }

}
