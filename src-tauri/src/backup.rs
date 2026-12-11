//! Copia de seguridad: datos (SQLite) e imágenes propias en un único .zip.

use rusqlite::Connection;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

const DB_ENTRY: &str = "ludoteca.db";
const MANIFEST: &str = "manifest.json";
const IMG_PREFIX: &str = "userimages/";

pub fn export(conn: &Connection, images_dir: &Path, dest: &Path, tmp_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(tmp_dir).map_err(|e| e.to_string())?;
    let snap = tmp_dir.join("export-snapshot.db");
    let _ = fs::remove_file(&snap);
    conn.execute_batch(&format!("VACUUM INTO '{}'", snap.to_string_lossy().replace('\'', "''"))).map_err(|e| e.to_string())?;

    let file = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let manifest = serde_json::json!({ "app": "ludoteca", "schema": crate::db::schema_version(), "createdAt": crate::db::library::now_iso() });
    zip.start_file(MANIFEST, opts).map_err(|e| e.to_string())?;
    zip.write_all(manifest.to_string().as_bytes()).map_err(|e| e.to_string())?;
    zip.start_file(DB_ENTRY, opts).map_err(|e| e.to_string())?;
    zip.write_all(&fs::read(&snap).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if let Ok(rd) = fs::read_dir(images_dir) {
        for ent in rd.flatten() {
            if ent.path().is_file() {
                // Las imágenes ya están comprimidas (WebP): se guardan sin recomprimir.
                zip.start_file(format!("{IMG_PREFIX}{}", ent.file_name().to_string_lossy()), zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).map_err(|e| e.to_string())?;
                zip.write_all(&fs::read(ent.path()).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&snap);
    Ok(())
}

/// Entrada de zip segura: solo nombres planos dentro de `userimages/`, sin rutas ni `..`.
pub fn safe_image_name(entry: &str) -> Option<&str> {
    let n = entry.strip_prefix(IMG_PREFIX)?;
    if n.is_empty() || n.contains(['/', '\\', ':']) || n.contains("..") { None } else { Some(n) }
}

#[derive(Debug)]
pub struct Extracted {
    pub db: std::path::PathBuf,
    pub images: usize,
}

/// Valida la copia y la extrae a `work_dir` (base de datos) y `images_dir` (imágenes).
pub fn read_archive(zip_path: &Path, work_dir: &Path, images_dir: &Path) -> Result<Extracted, String> {
    let file = fs::File::open(zip_path).map_err(|_| "No puedo abrir el archivo".to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "El archivo no es una copia de seguridad válida".to_string())?;
    let manifest: serde_json::Value = {
        let mut m = zip.by_name(MANIFEST).map_err(|_| "Falta el manifiesto: no es una copia de Ludoteca".to_string())?;
        let mut s = String::new();
        m.read_to_string(&mut s).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|_| "Manifiesto ilegible".to_string())?
    };
    if manifest["app"] != "ludoteca" {
        return Err("Este archivo no es una copia de Ludoteca".into());
    }
    let schema = manifest["schema"].as_i64().unwrap_or(0);
    if schema > crate::db::schema_version() {
        return Err("La copia es de una versión más nueva de Ludoteca. Actualiza la app primero.".into());
    }
    fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
    let db = work_dir.join("import.db");
    {
        let mut e = zip.by_name(DB_ENTRY).map_err(|_| "La copia no contiene la base de datos".to_string())?;
        let mut out = fs::File::create(&db).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
    }
    {
        // Comprueba que SQLite la considera íntegra antes de tocar nada.
        let c = Connection::open(&db).map_err(|e| e.to_string())?;
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| "La base de la copia está dañada".to_string())?;
        if ok != "ok" {
            return Err("La base de la copia está dañada".into());
        }
    }
    fs::create_dir_all(images_dir).map_err(|e| e.to_string())?;
    let mut images = 0;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
        let Ok(name) = e.name().map(|c| c.into_owned()) else { continue };
        if let Some(n) = safe_image_name(&name) {
            let mut out = fs::File::create(images_dir.join(n)).map_err(|e| e.to_string())?;
            std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
            images += 1;
        }
    }
    Ok(Extracted { db, images })
}

/// Sustituye el contenido de la base abierta por el de `src` con la API de copia de SQLite
/// (no hace falta cerrar la conexión ni reemplazar archivos), y la lleva al esquema actual.
pub fn restore_into(live: &mut Connection, src: &Path) -> Result<(), String> {
    {
        let from = Connection::open(src).map_err(|e| e.to_string())?;
        let backup = rusqlite::backup::Backup::new(&from, live).map_err(|e| e.to_string())?;
        backup.run_to_completion(200, std::time::Duration::from_millis(0), None).map_err(|e| e.to_string())?;
    }
    crate::db::upgrade(live)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn exportar_e_importar_conserva_datos_e_imagenes() {
        let d = tempfile::tempdir().unwrap();
        let c = db::memory();
        let id = db::library::add_local(&c, "Mi juego", "C:\\j.exe").unwrap();
        db::library::save_edit(&c, &id, &serde_json::json!({"notes": "importante", "favorite": true})).unwrap();
        let imgs = d.path().join("imgs");
        fs::create_dir_all(&imgs).unwrap();
        fs::write(imgs.join("a-cover-1.webp"), b"webp").unwrap();
        let zip = d.path().join("copia.zip");
        export(&c, &imgs, &zip, &d.path().join("tmp")).unwrap();

        // Se importa sobre una base distinta (con otro contenido) y queda igual que la original.
        let mut other = db::memory();
        db::library::add_local(&other, "Otro", "C:\\o.exe").unwrap();
        let imgs2 = d.path().join("imgs2");
        let ex = read_archive(&zip, &d.path().join("work"), &imgs2).unwrap();
        assert_eq!(ex.images, 1);
        assert_eq!(fs::read(imgs2.join("a-cover-1.webp")).unwrap(), b"webp");
        restore_into(&mut other, &ex.db).unwrap();
        let lib = db::library::library(&other).unwrap();
        assert_eq!(lib.len(), 1);
        assert_eq!(lib[0].title, "Mi juego");
        assert_eq!(lib[0].notes, "importante");
        assert!(lib[0].favorite);
    }

    #[test]
    fn rechaza_archivos_que_no_son_copias() {
        let d = tempfile::tempdir().unwrap();
        let bad = d.path().join("x.zip");
        fs::write(&bad, "nada").unwrap();
        assert!(read_archive(&bad, &d.path().join("w"), &d.path().join("i")).is_err());
        // Un zip válido pero sin manifiesto.
        let z = d.path().join("y.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
        w.start_file("otra.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
        assert!(read_archive(&z, &d.path().join("w"), &d.path().join("i")).unwrap_err().contains("manifiesto"));
    }

    #[test]
    fn rechaza_copias_de_una_version_futura() {
        let d = tempfile::tempdir().unwrap();
        let z = d.path().join("f.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
        w.start_file(MANIFEST, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(br#"{"app":"ludoteca","schema":999}"#).unwrap();
        w.finish().unwrap();
        assert!(read_archive(&z, &d.path().join("w"), &d.path().join("i")).unwrap_err().contains("más nueva"));
    }

    #[test]
    fn nombres_de_imagen_seguros() {
        assert_eq!(safe_image_name("userimages/a.webp"), Some("a.webp"));
        assert_eq!(safe_image_name("userimages/../evil.dll"), None);
        assert_eq!(safe_image_name("userimages/sub/a.webp"), None);
        assert_eq!(safe_image_name("userimages/C:evil"), None);
        assert_eq!(safe_image_name("otra/a.webp"), None);
        assert_eq!(safe_image_name("userimages/"), None);
    }
}
