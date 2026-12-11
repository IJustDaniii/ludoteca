//! Estadísticas calculadas en la base de datos: actividad por semana y mes (sesiones), logros más raros.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use rusqlite::Connection;
use serde::Serialize;

type Res<T> = Result<T, String>;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    /// Semana: fecha (YYYY-MM-DD) del lunes. Mes: YYYY-MM.
    pub key: String,
    pub minutes: i64,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rare {
    pub game_id: String,
    pub game_title: String,
    pub name: String,
    pub rarity: f64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub weeks: Vec<Bucket>,
    pub months: Vec<Bucket>,
    pub rarest: Vec<Rare>,
}

fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// 8 últimas semanas y 6 últimos meses de sesiones (medidas o añadidas a mano). Steam no da sesiones sueltas.
pub fn activity(conn: &Connection, now: DateTime<Utc>) -> Res<Activity> {
    let today = now.date_naive();
    let this_monday = monday(today);
    let mut weeks: Vec<Bucket> = (0..8).rev().map(|i| Bucket { key: (this_monday - Duration::weeks(i)).to_string(), minutes: 0 }).collect();
    let mut months: Vec<Bucket> = (0..6)
        .rev()
        .map(|i| {
            let total = today.year() * 12 + today.month0() as i32 - i;
            Bucket { key: format!("{:04}-{:02}", total.div_euclid(12), total.rem_euclid(12) + 1), minutes: 0 }
        })
        .collect();
    let mut st = conn.prepare("SELECT start, minutes FROM sessions WHERE start >= ?1").map_err(|e| e.to_string())?;
    let since = (today - Duration::days(200)).to_string();
    let rows = st.query_map([since], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map_err(|e| e.to_string())?;
    for r in rows {
        let (start, minutes) = r.map_err(|e| e.to_string())?;
        let Ok(d) = DateTime::parse_from_rfc3339(&start) else { continue };
        let day = d.with_timezone(&Utc).date_naive();
        let wk = monday(day).to_string();
        if let Some(b) = weeks.iter_mut().find(|b| b.key == wk) {
            b.minutes += minutes;
        }
        let mk = format!("{:04}-{:02}", day.year(), day.month());
        if let Some(b) = months.iter_mut().find(|b| b.key == mk) {
            b.minutes += minutes;
        }
    }
    let mut st = conn
        .prepare(
            "SELECT a.game_id, COALESCE(e.title, g.title), a.name, a.rarity
             FROM achievements a JOIN games g ON g.id = a.game_id
             LEFT JOIN edits e ON e.game_id = a.game_id
             LEFT JOIN ach_manual m ON m.game_id = a.game_id AND m.ach_id = a.ach_id
             WHERE COALESCE(m.unlocked_at, a.unlocked_at) IS NOT NULL AND a.rarity IS NOT NULL
             ORDER BY a.rarity ASC LIMIT 8",
        )
        .map_err(|e| e.to_string())?;
    let rarest = st
        .query_map([], |r| Ok(Rare { game_id: r.get(0)?, game_title: r.get(1)?, name: r.get(2)?, rarity: r.get(3)? }))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(Activity { weeks, months, rarest })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::db::library as lib;

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn agrupa_sesiones_por_semana_y_mes() {
        let c = db::memory();
        let id = lib::add_local(&c, "Juego", "C:\\a.exe").unwrap();
        // 2026-12-11 es viernes; su lunes es 2026-12-07.
        lib::record_session(&c, &id, "local", "2026-12-08T10:00:00Z", 60).unwrap();
        lib::record_session(&c, &id, "local", "2026-12-01T10:00:00Z", 30).unwrap();
        lib::record_session(&c, &id, "local", "2026-07-02T10:00:00Z", 45).unwrap();
        let a = activity(&c, at("2026-12-11T12:00:00Z")).unwrap();
        assert_eq!(a.weeks.len(), 8);
        assert_eq!(a.weeks.last().unwrap(), &Bucket { key: "2026-12-07".into(), minutes: 60 });
        assert_eq!(a.weeks[6], Bucket { key: "2026-11-30".into(), minutes: 30 });
        assert_eq!(a.months.len(), 6);
        assert_eq!(a.months.last().unwrap(), &Bucket { key: "2026-12".into(), minutes: 90 });
        assert_eq!(a.months[0].key, "2026-07");
        assert_eq!(a.months[0].minutes, 45);
    }

    #[test]
    fn los_meses_cruzan_el_cambio_de_ano() {
        let c = db::memory();
        let a = activity(&c, at("2027-02-10T00:00:00Z")).unwrap();
        let keys: Vec<&str> = a.months.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["2026-09", "2026-10", "2026-11", "2026-12", "2027-01", "2027-02"]);
    }

    #[test]
    fn logros_mas_raros_solo_desbloqueados_y_con_rareza() {
        let mut c = db::memory();
        let id = lib::add_local(&c, "Juego", "C:\\a.exe").unwrap();
        for (a, r, un) in [("A", 5.0, true), ("B", 1.0, false), ("C", 20.0, true)] {
            c.execute("INSERT INTO achievements(game_id,ach_id,origin,name,rarity,unlocked_at) VALUES (?1,?2,'steam',?2,?3,?4)", rusqlite::params![id, a, r, un.then_some("2026-01-01T00:00:00Z")]).unwrap();
        }
        let _ = &mut c;
        let a = activity(&c, at("2026-12-11T00:00:00Z")).unwrap();
        assert_eq!(a.rarest.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["A", "C"]);
    }
}
