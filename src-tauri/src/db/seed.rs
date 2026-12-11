//! Generador de bibliotecas de prueba (rendimiento y pruebas). Datos ficticios y repetibles.
//! Solo se usa en tests y con `LUDOTECA_SEED=N` junto a `LUDOTECA_DATA_DIR` (carpeta de pruebas).

use rusqlite::{Connection, params};

const WORDS: &[&str] = &["Aether", "Bastion", "Cinder", "Dusk", "Ember", "Frost", "Gale", "Hollow", "Iron", "Jade", "Karma", "Lumen", "Mist", "Nova", "Onyx", "Pulse", "Quartz", "Rift", "Shade", "Tide", "Umbra", "Vale", "Wraith", "Xenon", "Yonder", "Zenith"];
const NOUNS: &[&str] = &["Knight", "Odyssey", "Frontier", "Legacy", "Reign", "Quest", "Circuit", "Harbor", "Empire", "Echo", "Garden", "Siege"];
const GENRES: &[&str] = &["Acción", "Aventura", "Rol", "Estrategia", "Indie", "Simulación", "Puzles", "Plataformas"];

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

/// Crea `n` juegos con fuentes, metadatos, sesiones y logros. No hace nada si ya hay juegos.
pub fn seed_demo(conn: &mut Connection, n: usize) -> Result<usize, String> {
    let have: i64 = conn.query_row("SELECT count(*) FROM games", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if have > 0 {
        return Ok(0);
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut r = Lcg(42);
    for i in 0..n {
        let title = format!("{} {} {}", WORDS[r.next() as usize % WORDS.len()], NOUNS[r.next() as usize % NOUNS.len()], i + 1);
        let id = format!("seed-{i}");
        tx.execute("INSERT INTO games(id,title,added_at,hue) VALUES (?1,?2,?3,?4)", params![id, title, "2026-01-01T00:00:00Z", (r.next() % 360) as i64]).map_err(|e| e.to_string())?;
        let genre = GENRES[r.next() as usize % GENRES.len()];
        tx.execute(
            "INSERT INTO metadata(game_id,description,developer,publisher,year,genres,tags) VALUES (?1,?2,?3,?4,?5,?6,'[]')",
            params![id, format!("Juego de prueba número {}.", i + 1), "Estudio Demo", "Editorial Demo", 2005 + (r.next() % 21) as i64, format!("[\"{genre}\"]")],
        )
        .map_err(|e| e.to_string())?;
        let platform = ["steam", "epic", "local"][r.next() as usize % 3];
        let minutes = if r.next().is_multiple_of(4) { 0 } else { (r.next() % 6000) as i64 };
        tx.execute(
            "INSERT INTO sources(game_id,platform,external_id,title,minutes,last_played,installed) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![id, platform, format!("{platform}-{i}"), title, minutes, (minutes > 0).then_some("2026-11-20T18:00:00Z"), (r.next() % 2) as i64],
        )
        .map_err(|e| e.to_string())?;
        if minutes > 0 && platform == "local" {
            tx.execute("INSERT INTO sessions(game_id,platform,start,minutes) VALUES (?1,'local','2026-11-20T18:00:00Z',?2)", params![id, minutes.min(240)]).map_err(|e| e.to_string())?;
        }
        if r.next().is_multiple_of(3) {
            for a in 0..(5 + r.next() % 20) {
                tx.execute(
                    "INSERT INTO achievements(game_id,ach_id,origin,name,rarity,unlocked_at) VALUES (?1,?2,'steam',?3,?4,?5)",
                    params![id, format!("A{a}"), format!("Logro {a}"), (r.next() % 1000) as f64 / 10.0, (r.next().is_multiple_of(2)).then_some("2026-06-01T00:00:00Z")],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::time::Instant;

    #[test]
    fn genera_mil_juegos_y_la_biblioteca_carga_rapido() {
        let mut c = db::memory();
        assert_eq!(seed_demo(&mut c, 1000).unwrap(), 1000);
        assert_eq!(seed_demo(&mut c, 1000).unwrap(), 0, "no duplica");
        let t = Instant::now();
        let lib = db::library::library(&c).unwrap();
        let ms = t.elapsed().as_millis();
        println!("library() con 1000 juegos: {ms} ms");
        assert_eq!(lib.len(), 1000);
        // Margen holgado (compilación de depuración): el objetivo es mucho menor en release.
        assert!(ms < 1500, "library() tardó {ms} ms");
        let t = Instant::now();
        db::stats::activity(&c, chrono::Utc::now()).unwrap();
        assert!(t.elapsed().as_millis() < 500);
    }
}
