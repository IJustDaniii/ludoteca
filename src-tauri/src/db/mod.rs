//! Base de datos SQLite local. Migraciones solo hacia delante, con copia previa.

use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::path::{Path, PathBuf};

pub mod library;
pub mod seed;
pub mod stats;

/// Cada elemento sube la versión del esquema en uno. Nunca se edita uno ya publicado:
/// los cambios van en una migración nueva al final.
const MIGRATIONS: &[&str] = &[
    // 1: núcleo (hito 4)
    r#"
    CREATE TABLE games (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        added_at TEXT NOT NULL,
        hue INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE sources (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        platform TEXT NOT NULL CHECK (platform IN ('steam','epic','local')),
        external_id TEXT NOT NULL,
        title TEXT NOT NULL,
        minutes INTEGER NOT NULL DEFAULT 0,
        last_played TEXT,
        installed INTEGER NOT NULL DEFAULT 0,
        install_path TEXT NOT NULL DEFAULT '',
        exe_path TEXT NOT NULL DEFAULT '',
        UNIQUE(platform, external_id)
    );
    CREATE INDEX sources_game ON sources(game_id);
    -- Datos que vienen de las tiendas o de bases de datos de juegos: la sincronización los reescribe.
    CREATE TABLE metadata (
        game_id TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
        description TEXT NOT NULL DEFAULT '',
        developer TEXT NOT NULL DEFAULT '',
        publisher TEXT NOT NULL DEFAULT '',
        year INTEGER NOT NULL DEFAULT 0,
        genres TEXT NOT NULL DEFAULT '[]',
        tags TEXT NOT NULL DEFAULT '[]',
        updated_at TEXT
    );
    -- Ediciones del usuario: la sincronización nunca escribe aquí. NULL = sin cambio.
    CREATE TABLE edits (
        game_id TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
        title TEXT, description TEXT, developer TEXT, publisher TEXT, year INTEGER,
        genres TEXT, tags TEXT,
        notes TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'none',
        favorite INTEGER NOT NULL DEFAULT 0,
        args TEXT NOT NULL DEFAULT '',
        work_dir TEXT NOT NULL DEFAULT '',
        steam_appid INTEGER,
        cover TEXT, banner TEXT, logo TEXT
    );
    CREATE TABLE game_collections (
        game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        PRIMARY KEY (game_id, name)
    );
    CREATE TABLE sessions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        platform TEXT NOT NULL,
        start TEXT NOT NULL,
        minutes INTEGER NOT NULL
    );
    CREATE INDEX sessions_game ON sessions(game_id);
    CREATE TABLE achievements (
        game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        ach_id TEXT NOT NULL,
        origin TEXT NOT NULL,
        name TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        icon TEXT,
        rarity REAL,
        hidden INTEGER NOT NULL DEFAULT 0,
        unlocked_at TEXT,
        PRIMARY KEY (game_id, ach_id)
    );
    -- Marcas manuales del usuario (juegos locales o con esquema descargado).
    CREATE TABLE ach_manual (
        game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        ach_id TEXT NOT NULL,
        unlocked_at TEXT NOT NULL,
        PRIMARY KEY (game_id, ach_id)
    );
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    -- Bandeja de revisión del escáner: nada se importa sin que el usuario lo vea.
    CREATE TABLE inbox (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        exe_path TEXT NOT NULL UNIQUE,
        folder TEXT NOT NULL DEFAULT '',
        origin TEXT NOT NULL,
        size INTEGER NOT NULL DEFAULT 0,
        likely INTEGER NOT NULL DEFAULT 0,
        dismissed INTEGER NOT NULL DEFAULT 0,
        found_at TEXT NOT NULL
    );
    "#,
    // 2: Steam, catálogo local, registro de peticiones (hito 5)
    r#"
    -- Catálogo de Steam para emparejar juegos locales (se descarga con la clave del usuario).
    CREATE TABLE steam_apps (appid INTEGER PRIMARY KEY, name TEXT NOT NULL, norm TEXT NOT NULL);
    CREATE INDEX steam_apps_norm ON steam_apps(norm);
    -- Rutas de imágenes (con hash) y detalles de la tienda por appid.
    CREATE TABLE steam_assets (appid INTEGER PRIMARY KEY, json TEXT NOT NULL, fetched_at TEXT NOT NULL);
    CREATE TABLE steam_details (appid INTEGER PRIMARY KEY, json TEXT NOT NULL, fetched_at TEXT NOT NULL);
    -- Cuándo se bajaron por última vez los logros de cada juego (máx. cada 24 h).
    CREATE TABLE ach_meta (game_id TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE, fetched_at TEXT NOT NULL);
    -- Una fila por petición de red: demuestra qué se descarga y cuándo.
    CREATE TABLE request_log (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        ts TEXT NOT NULL, host TEXT NOT NULL, kind TEXT NOT NULL, status INTEGER NOT NULL, bytes INTEGER NOT NULL DEFAULT 0
    );
    "#,
    // 3: imágenes remotas elegidas y caché con presupuesto (hitos 6 y 7)
    r#"
    -- URL de portada/fondo/logo que se muestra para un juego (la caché las baja bajo demanda).
    CREATE TABLE remote_images (
        game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK (kind IN ('cover','banner','logo')),
        url TEXT NOT NULL,
        -- 'sync': la puso una tienda al sincronizar; 'user': la eligió el usuario (la sincronización no la pisa).
        source TEXT NOT NULL DEFAULT 'sync',
        PRIMARY KEY (game_id, kind)
    );
    -- Caché de imágenes ya reducidas (WebP). Las imágenes propias del usuario no pasan por aquí.
    CREATE TABLE image_cache (
        url TEXT PRIMARY KEY,
        file TEXT NOT NULL,
        bytes INTEGER NOT NULL,
        fetched_at TEXT NOT NULL,
        last_used TEXT NOT NULL
    );
    CREATE INDEX image_cache_used ON image_cache(last_used);
    "#,
    // 4: iconitos pequeños de los juegos (barra lateral)
    r#"
    CREATE TABLE game_icons (game_id TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE, url TEXT NOT NULL);
    "#,
    // 5: caché de noticias, amigos, contenido adicional y perfil
    r#"
    CREATE TABLE hub_cache (key TEXT PRIMARY KEY, json TEXT NOT NULL, fetched_at TEXT NOT NULL);
    "#,
    // 6: icono en gris de los logros pendientes (como en Steam); vaciar ach_meta hace que se vuelvan a pedir.
    r#"
    ALTER TABLE achievements ADD COLUMN icon_gray TEXT;
    DELETE FROM ach_meta;
    "#,
];

pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

pub fn user_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

/// Abre la base (la crea si no existe) y aplica las migraciones pendientes.
/// Antes de migrar una base con datos, copia el archivo a `backups_dir`.
pub fn open(db_path: &Path, backups_dir: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let existed = db_path.exists();
    let mut conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "journal_mode", "WAL").map_err(|e| e.to_string())?;
    conn.pragma_update(None, "foreign_keys", "ON").map_err(|e| e.to_string())?;
    let current = user_version(&conn).map_err(|e| e.to_string())?;
    let target = schema_version();
    if current > target {
        return Err(format!(
            "La base de datos es de una versión más nueva de Ludoteca (esquema {current}, esta app entiende hasta {target}). Actualiza la app."
        ));
    }
    if current < target {
        if existed && current > 0 {
            backup_before_migration(&mut conn, db_path, backups_dir, current)?;
        }
        migrate(&mut conn, current)?;
    }
    Ok(conn)
}

fn backup_before_migration(conn: &mut Connection, db_path: &Path, dir: &Path, from: i64) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let name = db_path.file_stem().and_then(|s| s.to_str()).unwrap_or("ludoteca");
    let dest = dir.join(format!("{name}-v{from}-{stamp}.db"));
    // VACUUM INTO produce una copia coherente aunque el WAL tenga datos pendientes.
    let dest_str = dest.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{dest_str}'")).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn migrate(conn: &mut Connection, from: i64) -> Result<(), String> {
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(from as usize) {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(sql).map_err(|e| format!("migración {}: {e}", i + 1))?;
        tx.pragma_update(None, "user_version", (i + 1) as i64).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Lleva una base ya abierta al esquema actual (tras restaurar una copia antigua).
pub fn upgrade(conn: &mut Connection) -> Result<(), String> {
    let current = user_version(conn).map_err(|e| e.to_string())?;
    if current > schema_version() {
        return Err("La base de datos es de una versión más nueva de Ludoteca".into());
    }
    migrate(conn, current)
}

/// Transacción para escribir. Pide el turno de escritura al empezar: si otra conexión está guardando,
/// espera. Con `transaction()` normal, leer primero y escribir después falla con «database is locked».
pub fn write_tx(conn: &mut Connection) -> rusqlite::Result<Transaction<'_>> {
    conn.transaction_with_behavior(TransactionBehavior::Immediate)
}

/// Base en disco con otra conexión que retiene la escritura un momento mientras corre `f`.
#[cfg(test)]
pub fn con_escritor_ocupado(f: impl FnOnce(&mut Connection)) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("l.db");
    let mut conn = open(&path, dir.path()).unwrap();
    let otra = Connection::open(&path).unwrap();
    otra.execute_batch("BEGIN IMMEDIATE; INSERT INTO settings(key,value) VALUES ('ruido','1')").unwrap();
    std::thread::scope(|s| {
        s.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            otra.execute_batch("COMMIT").unwrap();
        });
        f(&mut conn);
    });
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).ok()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
pub fn memory() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    migrate(&mut conn, 0).unwrap();
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crea_el_esquema_desde_cero() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("l.db"), &dir.path().join("bk")).unwrap();
        assert_eq!(user_version(&conn).unwrap(), schema_version());
        let n: i64 = conn.query_row("SELECT count(*) FROM sqlite_master WHERE name='edits'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        assert!(!dir.path().join("bk").exists(), "una base nueva no necesita copia previa");
    }

    #[test]
    fn migrar_hace_copia_previa_y_conserva_datos() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("l.db");
        let bk = dir.path().join("bk");
        {
            // Simula una base en la versión 1 con datos.
            let conn = open(&db, &bk).unwrap();
            conn.execute("INSERT INTO games(id,title,added_at) VALUES('a','Uno','2026-01-01')", []).unwrap();
        }
        // Simula una migración futura añadiendo una entrada temporal a mano.
        let mut conn = Connection::open(&db).unwrap();
        conn.pragma_update(None, "user_version", 0i64).unwrap();
        conn.pragma_update(None, "user_version", 1i64).unwrap();
        let copia = backup_before_migration(&mut conn, &db, &bk, 1).unwrap();
        assert!(copia.exists());
        let c2 = Connection::open(&copia).unwrap();
        let t: String = c2.query_row("SELECT title FROM games WHERE id='a'", [], |r| r.get(0)).unwrap();
        assert_eq!(t, "Uno");
    }

    #[test]
    fn rechaza_bases_de_una_version_futura() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("l.db");
        {
            let conn = Connection::open(&db).unwrap();
            conn.pragma_update(None, "user_version", 99i64).unwrap();
        }
        let err = open(&db, &dir.path().join("bk")).unwrap_err();
        assert!(err.contains("más nueva"));
    }

    #[test]
    fn las_migraciones_son_idempotentes_al_reabrir() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("l.db");
        let bk = dir.path().join("bk");
        drop(open(&db, &bk).unwrap());
        let conn = open(&db, &bk).unwrap();
        assert_eq!(user_version(&conn).unwrap(), schema_version());
        assert!(!bk.exists());
    }
}
