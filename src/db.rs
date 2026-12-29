//! Storage and the rules that do not depend on HTTP: schema, field validation,
//! routine materialisation, the plain-text brief and the statistics.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Utc};
use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{params, params_from_iter, Connection};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS entries(
  id INTEGER PRIMARY KEY,
  date TEXT NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  start TEXT,
  "end" TEXT,
  notes TEXT NOT NULL DEFAULT '',
  done INTEGER NOT NULL DEFAULT 0,
  done_at TEXT,
  slot TEXT,
  kcal INTEGER,
  protein INTEGER,
  duration INTEGER,
  intensity TEXT,
  priority INTEGER NOT NULL DEFAULT 0,
  routine_id INTEGER,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS entries_date ON entries(date);
CREATE TABLE IF NOT EXISTS routines(
  id INTEGER PRIMARY KEY,
  weekdays TEXT NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  start TEXT,
  "end" TEXT,
  notes TEXT NOT NULL DEFAULT '',
  slot TEXT,
  kcal INTEGER,
  protein INTEGER,
  duration INTEGER,
  intensity TEXT,
  active INTEGER NOT NULL DEFAULT 1,
  start_date TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS routine_days(
  routine_id INTEGER NOT NULL,
  date TEXT NOT NULL,
  PRIMARY KEY(routine_id, date)
);
CREATE TABLE IF NOT EXISTS habits(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  emoji TEXT NOT NULL DEFAULT '',
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS habit_log(
  habit_id INTEGER NOT NULL,
  date TEXT NOT NULL,
  PRIMARY KEY(habit_id, date)
);
CREATE TABLE IF NOT EXISTS day_log(
  date TEXT PRIMARY KEY,
  note TEXT NOT NULL DEFAULT '',
  mood INTEGER,
  sleep REAL,
  weight REAL,
  water INTEGER
);
CREATE TABLE IF NOT EXISTS sessions(
  token_hash TEXT PRIMARY KEY,
  expires_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS foods(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  slot TEXT,
  kcal INTEGER,
  protein INTEGER,
  carbs INTEGER,
  fat INTEGER,
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS workouts(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  type TEXT,
  duration INTEGER,
  intensity TEXT,
  exercises TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS plans(
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL,
  name TEXT NOT NULL,
  active INTEGER NOT NULL DEFAULT 0,
  active_from TEXT,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS plan_items(
  id INTEGER PRIMARY KEY,
  plan_id INTEGER NOT NULL,
  weekday INTEGER NOT NULL,
  slot TEXT,
  start TEXT,
  food_id INTEGER,
  workout_id INTEGER
);
CREATE TABLE IF NOT EXISTS plan_days(
  plan_id INTEGER NOT NULL,
  date TEXT NOT NULL,
  PRIMARY KEY(plan_id, date)
);
"#;

/// Columns added after the first release.
const ADDED: [(&str, &str, &str); 7] = [
    ("plan_items", "servings", "REAL"),
    ("entries", "carbs", "INTEGER"),
    ("entries", "fat", "INTEGER"),
    ("entries", "workout_id", "INTEGER"),
    ("entries", "plan_id", "INTEGER"),
    ("routines", "carbs", "INTEGER"),
    ("routines", "fat", "INTEGER"),
];

pub const KINDS: [&str; 4] = ["task", "event", "meal", "training"];
const SLOTS: [&str; 4] = ["breakfast", "lunch", "snack", "dinner"];
const INTENSITIES: [&str; 3] = ["easy", "medium", "hard"];
const WORKOUT_TYPES: [&str; 4] = ["strength", "cardio", "mobility", "sport"];
pub const PLAN_KINDS: [&str; 2] = ["meal", "training"];
pub const MACROS: [&str; 4] = ["kcal", "protein", "carbs", "fat"];

pub const ENTRY_FIELDS: [&str; 15] = [
    "date", "kind", "title", "start", "end", "notes", "done", "slot", "kcal", "protein", "carbs",
    "fat", "duration", "intensity", "priority",
];
pub const ROUTINE_FIELDS: [&str; 15] = [
    "weekdays", "kind", "title", "start", "end", "notes", "slot", "kcal", "protein", "carbs", "fat",
    "duration", "intensity", "active", "start_date",
];
pub const FOOD_FIELDS: [&str; 7] = ["name", "slot", "kcal", "protein", "carbs", "fat", "notes"];
pub const WORKOUT_FIELDS: [&str; 5] = ["name", "type", "duration", "intensity", "exercises"];
pub const ITEM_FIELDS: [&str; 6] = ["weekday", "slot", "start", "food_id", "workout_id", "servings"];

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch(SCHEMA)?;
    for (table, col, kind) in ADDED {
        let has: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_table_info(?) WHERE name=?", [table, col], |r| r.get(0))?;
        if has == 0 {
            conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {col} {kind}"))?;
        }
    }
    Ok(conn)
}

pub fn now() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn today(tz: chrono_tz::Tz) -> NaiveDate {
    Utc::now().with_timezone(&tz).date_naive()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    if s.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// Every row as a JSON object keyed by column name.
pub fn rows(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> rusqlite::Result<Vec<Value>> {
    let mut st = conn.prepare(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let it = st.query_map(p, |r| {
        let mut m = Map::new();
        for (i, n) in names.iter().enumerate() {
            let v = match r.get_ref(i)? {
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                ValueRef::Integer(x) => json!(x),
                ValueRef::Real(x) => json!(x),
                ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
            };
            m.insert(n.clone(), v);
        }
        Ok(Value::Object(m))
    })?;
    it.collect()
}

fn text(v: &Value, max: usize, what: &str) -> Result<String, String> {
    let s = v.as_str().ok_or(format!("{what} must be text"))?.trim().to_string();
    if s.chars().count() > max {
        return Err(format!("{what} is too long (max {max})"));
    }
    Ok(s)
}

fn one_of(v: &Value, set: &[&str], what: &str) -> Result<Sql, String> {
    if v.is_null() || v.as_str() == Some("") {
        return Ok(Sql::Null);
    }
    match v.as_str() {
        Some(s) if set.contains(&s) => Ok(Sql::Text(s.into())),
        _ => Err(format!("{what} must be one of: {}", set.join(", "))),
    }
}

fn int(v: &Value, max: i64, what: &str) -> Result<Sql, String> {
    if v.is_null() || v.as_str() == Some("") {
        return Ok(Sql::Null);
    }
    let n = v
        .as_i64()
        .or_else(|| v.as_f64().map(|f| f.round() as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        .ok_or(format!("{what} must be a number"))?;
    if !(0..=max).contains(&n) {
        return Err(format!("{what} must be between 0 and {max}"));
    }
    Ok(Sql::Integer(n))
}

fn flag(v: &Value, what: &str) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Number(n) => Ok(n.as_i64() != Some(0)),
        Value::String(s) if s == "true" || s == "1" => Ok(true),
        Value::String(s) if s == "false" || s == "0" => Ok(false),
        _ => Err(format!("{what} must be true or false")),
    }
}

fn clean(key: &str, v: &Value) -> Result<Sql, String> {
    Ok(match key {
        "date" | "start_date" => {
            let s = v.as_str().unwrap_or("");
            parse_date(s).ok_or(format!("{key} must be YYYY-MM-DD"))?;
            Sql::Text(s.into())
        }
        "kind" => match one_of(v, &KINDS, "kind")? {
            Sql::Null => return Err("kind is required".into()),
            x => x,
        },
        "title" => {
            let s = text(v, 200, "title")?;
            if s.is_empty() {
                return Err("title is required".into());
            }
            Sql::Text(s)
        }
        "start" | "end" => {
            if v.is_null() || v.as_str() == Some("") {
                Sql::Null
            } else {
                let s = v.as_str().unwrap_or("");
                let t = NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| format!("{key} must be HH:MM"))?;
                Sql::Text(t.format("%H:%M").to_string())
            }
        }
        "notes" | "exercises" => Sql::Text(text(v, 4000, key)?),
        "name" => {
            let s = text(v, 120, "name")?;
            if s.is_empty() {
                return Err("name is required".into());
            }
            Sql::Text(s)
        }
        "type" => one_of(v, &WORKOUT_TYPES, "type")?,
        "carbs" | "fat" => int(v, 2000, key)?,
        "food_id" | "workout_id" => int(v, i64::MAX, key)?,
        "servings" => {
            if v.is_null() || v.as_str() == Some("") {
                Sql::Null
            } else {
                match v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse().ok())) {
                    Some(n) if (0.25..=4.0).contains(&n) => Sql::Real(n),
                    _ => return Err("servings must be between 0.25 and 4".into()),
                }
            }
        }
        "weekday" => match int(v, 7, "weekday")? {
            Sql::Integer(n) if n >= 1 => Sql::Integer(n),
            _ => return Err("weekday must be 1-7 (1 = Monday)".into()),
        },
        "done" | "active" => Sql::Integer(flag(v, key)? as i64),
        "slot" => one_of(v, &SLOTS, "slot")?,
        "intensity" => one_of(v, &INTENSITIES, "intensity")?,
        "kcal" => int(v, 20000, "kcal")?,
        "protein" => int(v, 2000, "protein")?,
        "duration" => int(v, 1440, "duration")?,
        "priority" => match int(v, 2, "priority")? {
            Sql::Null => Sql::Integer(0),
            x => x,
        },
        "weekdays" => {
            let mut days: Vec<i64> = match v {
                Value::Array(a) => a.iter().filter_map(Value::as_i64).collect(),
                Value::String(s) => s.split(',').filter_map(|x| x.trim().parse().ok()).collect(),
                _ => vec![],
            };
            days.retain(|d| (1..=7).contains(d));
            days.sort_unstable();
            days.dedup();
            if days.is_empty() {
                return Err("weekdays must list days 1-7 (1 = Monday)".into());
            }
            Sql::Text(days.iter().map(i64::to_string).collect::<Vec<_>>().join(","))
        }
        _ => return Err(format!("unknown field: {key}")),
    })
}

/// Validates a JSON body against the allowed fields. Nothing is written if any field is wrong.
pub fn collect(body: &Map<String, Value>, allowed: &[&str]) -> Result<Vec<(String, Sql)>, String> {
    let mut out = Vec::new();
    for (k, v) in body {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("unknown field: {k}"));
        }
        out.push((k.clone(), clean(k, v)?));
    }
    if let (Some(Value::String(s)), Some(Value::String(e))) = (body.get("start"), body.get("end")) {
        if !s.is_empty() && !e.is_empty() && e < s {
            return Err("end must not be before start".into());
        }
    }
    Ok(out)
}

pub fn insert(conn: &Connection, table: &str, mut cols: Vec<(String, Sql)>) -> rusqlite::Result<i64> {
    let t = now();
    if table != "plan_items" {
        cols.push(("created_at".into(), Sql::Text(t.clone())));
    }
    if table == "entries" {
        cols.push(("updated_at".into(), Sql::Text(t.clone())));
        if cols.iter().any(|(k, v)| k == "done" && *v == Sql::Integer(1)) {
            cols.push(("done_at".into(), Sql::Text(t)));
        }
    }
    let names: Vec<String> = cols.iter().map(|(k, _)| format!("\"{k}\"")).collect();
    let marks = vec!["?"; cols.len()].join(",");
    conn.execute(
        &format!("INSERT INTO {table}({}) VALUES({marks})", names.join(",")),
        params_from_iter(cols.into_iter().map(|(_, v)| v)),
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(conn: &Connection, table: &str, id: i64, mut cols: Vec<(String, Sql)>) -> rusqlite::Result<usize> {
    if table == "entries" {
        let t = now();
        if let Some((_, v)) = cols.iter().find(|(k, _)| k == "done") {
            let at = if *v == Sql::Integer(1) { Sql::Text(t.clone()) } else { Sql::Null };
            cols.push(("done_at".into(), at));
        }
        cols.push(("updated_at".into(), Sql::Text(t)));
    }
    if cols.is_empty() {
        return conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE id=?"), [id], |r| r.get(0));
    }
    let sets: Vec<String> = cols.iter().map(|(k, _)| format!("\"{k}\"=?")).collect();
    let mut vals: Vec<Sql> = cols.into_iter().map(|(_, v)| v).collect();
    vals.push(Sql::Integer(id));
    conn.execute(&format!("UPDATE {table} SET {} WHERE id=?", sets.join(",")), params_from_iter(vals))
}

/// Turns the weekly routine and the active meal and training plans into real entries for the
/// days asked for. Each one is copied to a day once only, so deleting or changing a copied entry
/// is never undone.
pub fn materialize(conn: &Connection, from: NaiveDate, to: NaiveDate) -> rusqlite::Result<()> {
    if (to - from).num_days() > 100 {
        return Ok(());
    }
    let routines = rows(conn, "SELECT id, weekdays, start_date FROM routines WHERE active=1", [])?;
    let plans = rows(conn, "SELECT id, kind, active_from FROM plans WHERE active=1", [])?;
    if routines.is_empty() && plans.is_empty() {
        return Ok(());
    }
    let t = now();
    let mut d = from;
    while d <= to {
        let wd = d.weekday().number_from_monday().to_string();
        let ds = d.to_string();
        for r in &routines {
            let on_day = r["weekdays"].as_str().unwrap_or("").split(',').any(|x| x == wd);
            if !on_day || ds.as_str() < r["start_date"].as_str().unwrap_or("") {
                continue;
            }
            let id = r["id"].as_i64();
            let fresh = conn.execute("INSERT OR IGNORE INTO routine_days(routine_id,date) VALUES(?,?)", params![id, ds])?;
            if fresh == 1 {
                conn.execute(
                    r#"INSERT INTO entries(date,kind,title,start,"end",notes,slot,kcal,protein,carbs,fat,duration,intensity,routine_id,created_at,updated_at)
                       SELECT ?1,kind,title,start,"end",notes,slot,kcal,protein,carbs,fat,duration,intensity,id,?2,?2 FROM routines WHERE id=?3"#,
                    params![ds, t, id],
                )?;
            }
        }
        for p in &plans {
            if ds.as_str() < p["active_from"].as_str().unwrap_or("") {
                continue;
            }
            let id = p["id"].as_i64();
            if conn.execute("INSERT OR IGNORE INTO plan_days(plan_id,date) VALUES(?,?)", params![id, ds])? == 0 {
                continue;
            }
            // Copies that are already there (done ones survive a plan change) are not repeated.
            if p["kind"] == "meal" {
                let items = rows(
                    conn,
                    "SELECT f.name, i.slot, f.kcal, f.protein, f.carbs, f.fat, f.notes, COALESCE(i.servings, 1.0) AS servings
                     FROM plan_items i JOIN foods f ON f.id=i.food_id WHERE i.plan_id=?1 AND i.weekday=?2
                       AND NOT EXISTS(SELECT 1 FROM entries e WHERE e.date=?3 AND e.plan_id=i.plan_id AND e.title=f.name)
                     ORDER BY i.id",
                    params![id, wd, ds],
                )?;
                for it in items {
                    let f = it["servings"].as_f64().unwrap_or(1.0);
                    let m = |k: &str| it[k].as_f64().map(|x| (x * f).round() as i64);
                    conn.execute(
                        "INSERT INTO entries(date,kind,title,slot,kcal,protein,carbs,fat,notes,plan_id,created_at,updated_at) VALUES(?,'meal',?,?,?,?,?,?,?,?,?,?)",
                        params![ds, it["name"].as_str(), it["slot"].as_str(), m("kcal"), m("protein"), m("carbs"), m("fat"), it["notes"].as_str().map(|s| scale_text(s, f)), id, t, t],
                    )?;
                }
            } else {
                conn.execute(
                    "INSERT INTO entries(date,kind,title,start,duration,intensity,notes,workout_id,plan_id,created_at,updated_at)
                     SELECT ?1,'training',w.name,i.start,w.duration,w.intensity,w.exercises,w.id,i.plan_id,?2,?2
                     FROM plan_items i JOIN workouts w ON w.id=i.workout_id WHERE i.plan_id=?3 AND i.weekday=?4
                       AND NOT EXISTS(SELECT 1 FROM entries e WHERE e.date=?1 AND e.plan_id=i.plan_id AND e.title=w.name)
                     ORDER BY i.id",
                    params![ds, t, id, wd],
                )?;
            }
        }
        d += Duration::days(1);
    }
    Ok(())
}

/// Rewrites the amounts of an ingredient list for a different portion:
/// "150 g chicken, 2 eggs" at 1.2 becomes "180 g chicken, 2 eggs". Only parts that start with a
/// number change. Grams round to 5, single items to halves.
pub fn scale_text(text: &str, f: f64) -> String {
    if (f - 1.0).abs() < 0.01 {
        return text.to_string();
    }
    let one = |part: &str| -> String {
        let digits = part.chars().take_while(char::is_ascii_digit).count();
        let rest = &part[digits..];
        if digits == 0 || digits > 4 || !rest.starts_with(' ') {
            return part.to_string();
        }
        let n: f64 = part[..digits].parse().unwrap_or(0.0);
        let x = n * f;
        let unit = rest[1..].split(' ').next().unwrap_or("");
        if matches!(unit, "g" | "ml" | "kg" | "l") {
            let step = if unit == "ml" && x >= 100.0 { 10.0 } else if x >= 20.0 { 5.0 } else { 1.0 };
            return format!("{}{rest}", ((x / step).round() * step).max(1.0) as i64);
        }
        if n >= 2.0 {
            let k = (x.round() as i64).max(1);
            // "2 eggs" that become one lose the plural.
            let word = rest[1..].split(' ').next().unwrap_or("");
            if k == 1 && word.len() > 3 && word.ends_with('s') {
                return format!("1 {}{}", &word[..word.len() - 1], &rest[1 + word.len()..]);
            }
            return format!("{k}{rest}");
        }
        let halves = ((x * 2.0).round() as i64).max(1);
        match (halves / 2, halves % 2) {
            (0, _) => format!("½{rest}"),
            (w, 0) => format!("{w}{rest}"),
            (w, _) => format!("{w}½{rest}"),
        }
    };
    text.split(", ").map(one).collect::<Vec<_>>().join(", ")
}

/// The ingredients of the meals planned and not eaten yet in a range of days, added up:
/// (name, amount, unit). Parts without an amount come last with how many meals use them.
pub fn shopping(conn: &Connection, from: NaiveDate, to: NaiveDate) -> rusqlite::Result<Vec<(String, f64, String)>> {
    let notes = rows(conn, "SELECT notes FROM entries WHERE kind='meal' AND done=0 AND date>=? AND date<=? AND notes IS NOT NULL", params![from.to_string(), to.to_string()])?;
    let mut order: Vec<String> = Vec::new();
    let mut sums: HashMap<String, (String, f64, String)> = HashMap::new();
    for n in &notes {
        for part in n["notes"].as_str().unwrap_or("").split([',', '\n']).map(str::trim).filter(|p| !p.is_empty() && p.chars().count() <= 80) {
            let digits = part.chars().take_while(char::is_ascii_digit).count();
            let half = part[digits..].starts_with('½');
            let mut rest = part[digits + if half { '½'.len_utf8() } else { 0 }..].trim_start();
            let mut amount = part[..digits].parse::<f64>().unwrap_or(0.0) + if half { 0.5 } else { 0.0 };
            let mut unit = "";
            if amount > 0.0 {
                for u in ["g", "ml", "kg", "l"] {
                    if let Some(r) = rest.strip_prefix(u).filter(|r| r.starts_with(' ')) {
                        unit = if u == "kg" { "g" } else if u == "l" { "ml" } else { u };
                        if u == "kg" || u == "l" {
                            amount *= 1000.0;
                        }
                        rest = r.trim_start();
                        break;
                    }
                }
                rest = rest.strip_prefix("de ").unwrap_or(rest);
            } else {
                rest = part;
            }
            // "2 eggs" and "1 egg" are the same thing to buy.
            let mut words = rest.split(' ');
            let first = words.next().unwrap_or("").to_lowercase();
            let stem = if first.chars().count() > 3 { first.trim_end_matches('s').to_string() } else { first };
            let key = format!("{unit}|{stem} {}", words.collect::<Vec<_>>().join(" ").to_lowercase());
            let e = sums.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                (rest.to_string(), 0.0, unit.to_string())
            });
            if amount >= 2.0 && unit.is_empty() {
                e.0 = rest.to_string();
            }
            e.1 += if amount > 0.0 { amount } else { 1.0 };
            if amount == 0.0 {
                e.2 = "x".into();
            }
        }
    }
    let mut out: Vec<(String, f64, String)> = order.into_iter().filter_map(|k| sums.remove(&k)).collect();
    out.sort_by(|a, b| (a.2 == "x").cmp(&(b.2 == "x")).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    Ok(out)
}

/// After a plan changes, stops or goes away: drop its copies that are still ahead and not done.
pub fn reset_plan(conn: &Connection, id: i64, today: NaiveDate) -> rusqlite::Result<()> {
    let t = today.to_string();
    conn.execute("DELETE FROM entries WHERE plan_id=? AND done=0 AND date>=?", params![id, t])?;
    conn.execute("DELETE FROM plan_days WHERE plan_id=? AND date>=?", params![id, t])?;
    Ok(())
}

/// The daily food targets, each one a number or null.
pub fn targets(conn: &Connection) -> Value {
    let raw: Option<String> = conn.query_row("SELECT value FROM settings WHERE key='targets'", [], |r| r.get(0)).ok();
    let saved: Value = raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let mut m = Map::new();
    for k in MACROS {
        m.insert(k.into(), saved.get(k).filter(|v| v.is_i64()).cloned().unwrap_or(Value::Null));
    }
    Value::Object(m)
}

pub fn set_targets(conn: &Connection, body: &Map<String, Value>) -> Result<Value, String> {
    let mut cur = targets(conn);
    for (k, v) in body {
        if !MACROS.contains(&k.as_str()) {
            return Err(format!("unknown field: {k}"));
        }
        cur[k.as_str()] = match int(v, 20000, k)? {
            Sql::Integer(n) => json!(n),
            _ => Value::Null,
        };
    }
    conn.execute("INSERT OR REPLACE INTO settings(key,value) VALUES('targets',?)", [cur.to_string()]).map_err(|e| e.to_string())?;
    Ok(cur)
}

pub const ITEMS_SQL: &str = "SELECT i.id, i.plan_id, i.weekday, i.slot, i.start, i.food_id, i.workout_id,
    COALESCE(i.servings, 1.0) AS servings, COALESCE(f.name, w.name) AS name,
    CAST(ROUND(f.kcal*COALESCE(i.servings,1)) AS INTEGER) AS kcal, CAST(ROUND(f.protein*COALESCE(i.servings,1)) AS INTEGER) AS protein,
    CAST(ROUND(f.carbs*COALESCE(i.servings,1)) AS INTEGER) AS carbs, CAST(ROUND(f.fat*COALESCE(i.servings,1)) AS INTEGER) AS fat, w.duration, w.intensity
  FROM plan_items i LEFT JOIN foods f ON f.id=i.food_id LEFT JOIN workouts w ON w.id=i.workout_id";

/// Every plan with its items.
pub fn plans(conn: &Connection) -> rusqlite::Result<Vec<Value>> {
    let mut plans = rows(conn, "SELECT * FROM plans ORDER BY kind, active DESC, id", [])?;
    let items = rows(
        conn,
        &format!("{ITEMS_SQL} ORDER BY i.weekday, CASE i.slot WHEN 'breakfast' THEN 1 WHEN 'lunch' THEN 2 WHEN 'snack' THEN 3 WHEN 'dinner' THEN 4 ELSE 5 END, i.start, i.id"),
        [],
    )?;
    for p in &mut plans {
        let mine: Vec<Value> = items.iter().filter(|i| i["plan_id"] == p["id"]).cloned().collect();
        p["items"] = json!(mine);
    }
    Ok(plans)
}

/// After a routine changes or goes away: drop its copies that are still ahead and not done,
/// so the next read rebuilds them from the new definition.
pub fn reset_routine(conn: &Connection, id: i64, today: NaiveDate) -> rusqlite::Result<()> {
    let t = today.to_string();
    conn.execute("DELETE FROM entries WHERE routine_id=? AND done=0 AND date>=?", params![id, t])?;
    conn.execute(
        "DELETE FROM routine_days WHERE routine_id=?1 AND date>=?2 AND NOT EXISTS
           (SELECT 1 FROM entries e WHERE e.routine_id=?1 AND e.date=routine_days.date)",
        params![id, t],
    )?;
    Ok(())
}

pub const ENTRY_ORDER: &str = "ORDER BY date, start IS NOT NULL, start, CASE slot WHEN 'breakfast' THEN 1 WHEN 'lunch' THEN 2 WHEN 'snack' THEN 3 WHEN 'dinner' THEN 4 ELSE 0 END, priority DESC, id";

pub fn range(conn: &Connection, from: NaiveDate, to: NaiveDate, today: NaiveDate) -> rusqlite::Result<Value> {
    materialize(conn, from, to)?;
    let (f, t) = (from.to_string(), to.to_string());
    let overdue: i64 = conn.query_row(
        "SELECT COUNT(*) FROM entries WHERE kind='task' AND done=0 AND routine_id IS NULL AND date<?1 AND date>=?2",
        params![today.to_string(), (today - Duration::days(30)).to_string()],
        |r| r.get(0),
    )?;
    Ok(json!({
        "from": f, "to": t, "today": today.to_string(), "overdue": overdue,
        "entries": rows(conn, &format!("SELECT * FROM entries WHERE date BETWEEN ? AND ? {ENTRY_ORDER}"), params![f, t])?,
        "habits": rows(conn, "SELECT * FROM habits WHERE active=1 ORDER BY id", [])?,
        "habit_log": rows(conn, "SELECT habit_id, date FROM habit_log WHERE date BETWEEN ? AND ?", params![f, t])?,
        "days": rows(conn, "SELECT * FROM day_log WHERE date BETWEEN ? AND ?", params![f, t])?,
        "targets": targets(conn),
    }))
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn entry_line(e: &Value) -> String {
    let mut line = format!("  [{}] #{} ", if e["done"] == 1 { "x" } else { " " }, e["id"]);
    if !s(e, "start").is_empty() {
        line += s(e, "start");
        if !s(e, "end").is_empty() {
            line += &format!("-{}", s(e, "end"));
        }
        line.push(' ');
    }
    line += s(e, "kind");
    if !s(e, "slot").is_empty() {
        line += &format!("/{}", s(e, "slot"));
    }
    line += &format!(": {}", s(e, "title"));
    let mut meta = Vec::new();
    if let Some(n) = e["duration"].as_i64() {
        meta.push(format!("{n} min"));
    }
    if !s(e, "intensity").is_empty() {
        meta.push(s(e, "intensity").to_string());
    }
    if let Some(n) = e["kcal"].as_i64() {
        meta.push(format!("{n} kcal"));
    }
    if let Some(n) = e["protein"].as_i64() {
        meta.push(format!("{n} g protein"));
    }
    if let Some(n) = e["carbs"].as_i64() {
        meta.push(format!("{n} g carbs"));
    }
    if let Some(n) = e["fat"].as_i64() {
        meta.push(format!("{n} g fat"));
    }
    if e["priority"].as_i64().unwrap_or(0) > 0 {
        meta.push("priority".into());
    }
    if e["routine_id"].is_i64() {
        meta.push("routine".into());
    }
    if e["plan_id"].is_i64() {
        meta.push("plan".into());
    }
    if !meta.is_empty() {
        line += &format!(" ({})", meta.join(", "));
    }
    let notes = s(e, "notes").replace('\n', " ");
    if !notes.is_empty() {
        let short: String = notes.chars().take(140).collect();
        line += &format!(" — {short}");
    }
    line
}

/// "Food: eaten 1200 of 2100 kcal planned (target 2200), protein 80 of 150 g (target 160)".
fn food_line(day: &[&Value], targets: &Value) -> Option<String> {
    let meals: Vec<&&Value> = day.iter().filter(|e| s(e, "kind") == "meal").collect();
    let sum = |k: &str, only_done: bool| meals.iter().filter(|e| !only_done || e["done"] == 1).map(|e| e[k].as_i64().unwrap_or(0)).sum::<i64>();
    let target = |k: &str, unit: &str| targets[k].as_i64().map(|t| format!(" (target {t}{unit})")).unwrap_or_default();
    if meals.is_empty() {
        return None;
    }
    let mut line = format!("Food: eaten {} of {} kcal planned{}", sum("kcal", true), sum("kcal", false), target("kcal", ""));
    line += &format!(", protein {} of {} g{}", sum("protein", true), sum("protein", false), target("protein", " g"));
    if sum("carbs", false) > 0 || sum("fat", false) > 0 {
        line += &format!(", carbs {} of {} g, fat {} of {} g", sum("carbs", true), sum("carbs", false), sum("fat", true), sum("fat", false));
    }
    Some(line)
}

fn short_line(e: &Value, es: bool) -> String {
    let time = if s(e, "start").is_empty() { String::new() } else { format!("{} ", s(e, "start")) };
    let extra = match s(e, "kind") {
        "meal" => e["kcal"].as_i64().map(|k| format!(" ({k} kcal)")).unwrap_or_default(),
        "training" => e["duration"].as_i64().map(|k| format!(" ({k} min)")).unwrap_or_default(),
        _ => String::new(),
    };
    let what = match s(e, "kind") {
        "meal" if !s(e, "slot").is_empty() => s(e, "slot"),
        k => k,
    };
    let what = if !es {
        what
    } else {
        match what {
            "breakfast" => "desayuno",
            "lunch" => "comida",
            "snack" => "merienda",
            "dinner" => "cena",
            "meal" => "comida",
            "training" => "entreno",
            "task" => "tarea",
            "event" => "cita",
            x => x,
        }
    };
    format!("  • {time}{}{extra} [{what}]", s(e, "title"))
}

/// The morning plan or the evening check-in, as a short message for a chat, in the app's language.
pub fn nudge(conn: &Connection, evening: bool, today: NaiveDate) -> rusqlite::Result<String> {
    let es = crate::catalog::lang(conn) == "es";
    let data = range(conn, today, today + Duration::days(1), today)?;
    let empty = vec![];
    let all = data["entries"].as_array().unwrap_or(&empty);
    let ts = today.to_string();
    let day: Vec<&Value> = all.iter().filter(|e| s(e, "date") == ts).collect();
    let next = all.iter().filter(|e| s(e, "date") != ts).count();
    let open: Vec<&&Value> = day.iter().filter(|e| e["done"] != 1).collect();
    let date = if es {
        let wd = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"][today.weekday().num_days_from_monday() as usize];
        let mo = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"][today.month0() as usize];
        format!("{wd} {} de {mo}", today.day())
    } else {
        today.format("%A %-d %B").to_string()
    };
    let meals: Vec<&&Value> = day.iter().filter(|e| s(e, "kind") == "meal").collect();
    let sum = |k: &str, only_done: bool| meals.iter().filter(|e| !only_done || e["done"] == 1).map(|e| e[k].as_i64().unwrap_or(0)).sum::<i64>();
    let goal = |k: &str| data["targets"][k].as_i64();
    let aim = |k: &str| goal(k).map(|t| if es { format!(" (objetivo {t})") } else { format!(" (target {t})") }).unwrap_or_default();
    let mut out = String::new();
    let mut line = |text: String| {
        out += &text;
        out.push('\n');
    };
    if !evening {
        line(if es { format!("Buenos días. Hoy es {date}") } else { format!("Good morning. {date}") });
        if day.is_empty() {
            line(if es { "No hay nada planeado para hoy. Dime qué tienes y lo apunto.".into() } else { "Nothing is planned for today. Tell me what you have on and I will add it.".into() });
        } else {
            line(if es { format!("Plan de hoy ({} cosas):", day.len()) } else { format!("Today's plan ({} things):", day.len()) });
            for e in &day {
                line(short_line(e, es));
            }
        }
        if sum("kcal", false) > 0 {
            line(if es {
                format!("Comida planeada: {} kcal{}, {} g de proteína{}", sum("kcal", false), aim("kcal"), sum("protein", false), aim("protein"))
            } else {
                format!("Food planned: {} kcal{}, {} g protein{}", sum("kcal", false), aim("kcal"), sum("protein", false), aim("protein"))
            });
        } else if let Some(t) = goal("kcal") {
            line(if es { format!("Aún no hay comidas planeadas. Objetivo: {t} kcal.") } else { format!("No meals planned yet. Target: {t} kcal.") });
        }
        let overdue = data["overdue"].as_i64().unwrap_or(0);
        if overdue > 0 {
            line(if es {
                format!("{overdue} tareas sin terminar de días anteriores. Di «tráelas a hoy» y las muevo.")
            } else {
                format!("{overdue} unfinished tasks from earlier days. Say \"carry them over\" to bring them to today.")
            });
        }
    } else {
        line(if es { format!("Repaso de la tarde. {date}") } else { format!("Evening check-in. {date}") });
        if day.is_empty() {
            line(if es { "Hoy no había nada planeado.".into() } else { "Nothing was planned today.".into() });
        } else if es {
            line(format!("Hecho {} de {}.", day.len() - open.len(), day.len()));
        } else {
            line(format!("Done {} of {}.", day.len() - open.len(), day.len()));
        }
        if !open.is_empty() {
            line(if es { "Queda pendiente:".into() } else { "Still open:".into() });
            for e in &open {
                line(short_line(e, es));
            }
        }
        if !meals.is_empty() {
            line(if es {
                format!("Comida: {} kcal comidas de {} planeadas{}, proteína {} de {} g{}", sum("kcal", true), sum("kcal", false), aim("kcal"), sum("protein", true), sum("protein", false), aim("protein"))
            } else {
                format!("Food: eaten {} of {} kcal planned{}, protein {} of {} g{}", sum("kcal", true), sum("kcal", false), aim("kcal"), sum("protein", true), sum("protein", false), aim("protein"))
            });
        }
        let checked: HashSet<i64> = data["habit_log"].as_array().unwrap_or(&empty).iter().filter(|l| s(l, "date") == ts).filter_map(|l| l["habit_id"].as_i64()).collect();
        let left: Vec<&str> = data["habits"].as_array().unwrap_or(&empty).iter().filter(|h| !checked.contains(&h["id"].as_i64().unwrap_or(0))).map(|h| s(h, "name")).collect();
        if !left.is_empty() {
            line(format!("{}: {}", if es { "Hábitos sin marcar" } else { "Habits not ticked" }, left.join(", ")));
        }
        let log = data["days"].as_array().unwrap_or(&empty).iter().find(|l| s(l, "date") == ts);
        let names = if es { ["sueño", "ánimo", "peso"] } else { ["sleep", "mood", "weight"] };
        let missing: Vec<&str> = ["sleep", "mood", "weight"].iter().zip(names).filter(|(k, _)| log.map_or(true, |l| l[**k].is_null())).map(|(_, n)| n).collect();
        if !missing.is_empty() {
            line(format!("{}: {}", if es { "Sin registrar" } else { "Not logged yet" }, missing.join(", ")));
        }
        line(match (next, es) {
            (0, true) => "Mañana aún no tiene nada planeado.".into(),
            (0, false) => "Tomorrow has nothing planned yet.".into(),
            (n, true) => format!("Mañana: {n} cosas planeadas."),
            (n, false) => format!("Tomorrow: {n} things planned."),
        });
        line(if es { "Cuéntame cómo ha ido el día y lo actualizo.".into() } else { "Reply with how the day went and I will update it.".into() });
    }
    Ok(out)
}

/// A compact plain-text plan of one or more days, written for people and agents alike.
pub fn brief(conn: &Connection, from: NaiveDate, days: i64, today: NaiveDate) -> rusqlite::Result<String> {
    let to = from + Duration::days(days - 1);
    let data = range(conn, from, to, today)?;
    let empty = vec![];
    let entries = data["entries"].as_array().unwrap_or(&empty);
    let habits = data["habits"].as_array().unwrap_or(&empty);
    let checked: HashSet<(i64, &str)> = data["habit_log"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|l| (l["habit_id"].as_i64().unwrap_or(0), s(l, "date")))
        .collect();
    let mut out = String::new();
    let mut d = from;
    while d <= to {
        let ds = d.to_string();
        let day: Vec<&Value> = entries.iter().filter(|e| s(e, "date") == ds).collect();
        let done = day.iter().filter(|e| e["done"] == 1).count();
        let tag = if d == today { " (today)" } else { "" };
        out += &format!("{}{tag} — {done}/{} done\n", d.format("%a %-d %b %Y"), day.len());
        if day.is_empty() {
            out += "  nothing planned\n";
        }
        for e in &day {
            out += &entry_line(e);
            out.push('\n');
        }
        if let Some(line) = food_line(&day, &data["targets"]) {
            out += &format!("  {line}\n");
        }
        if !habits.is_empty() && d <= today {
            let list: Vec<String> = habits
                .iter()
                .map(|h| {
                    let on = checked.contains(&(h["id"].as_i64().unwrap_or(0), ds.as_str()));
                    format!("[{}] #{} {}", if on { "x" } else { " " }, h["id"], s(h, "name"))
                })
                .collect();
            out += &format!("  Habits: {}\n", list.join("  "));
        }
        if let Some(l) = data["days"].as_array().unwrap_or(&empty).iter().find(|l| s(l, "date") == ds) {
            let mut log = Vec::new();
            if let Some(x) = l["sleep"].as_f64() {
                log.push(format!("sleep {x} h"));
            }
            if let Some(x) = l["mood"].as_i64() {
                log.push(format!("mood {x}/5"));
            }
            if let Some(x) = l["weight"].as_f64() {
                log.push(format!("weight {x} kg"));
            }
            if let Some(x) = l["water"].as_i64() {
                log.push(format!("water {x} glasses"));
            }
            if !log.is_empty() {
                out += &format!("  Log: {}\n", log.join(", "));
            }
            if !s(l, "note").is_empty() {
                out += &format!("  Note: {}\n", s(l, "note").replace('\n', " "));
            }
        }
        d += Duration::days(1);
    }
    let overdue = data["overdue"].as_i64().unwrap_or(0);
    if overdue > 0 {
        out += &format!("Unfinished tasks from earlier days: {overdue} (carry them over with: carry)\n");
    }
    Ok(out)
}

pub fn stats(conn: &Connection, days: i64, today: NaiveDate) -> rusqlite::Result<Value> {
    let from = today - Duration::days(days - 1);
    let (f, t) = (from.to_string(), today.to_string());
    let per_day = rows(
        conn,
        "SELECT date, COUNT(*) AS total, SUM(done) AS done,
           SUM(CASE WHEN kind='training' AND done=1 THEN 1 ELSE 0 END) AS train_n,
           SUM(CASE WHEN kind='training' AND done=1 THEN COALESCE(duration,0) ELSE 0 END) AS train_min,
           SUM(CASE WHEN kind='meal' AND done=1 THEN COALESCE(kcal,0) ELSE 0 END) AS kcal,
           SUM(CASE WHEN kind='meal' AND done=1 THEN COALESCE(protein,0) ELSE 0 END) AS protein
         FROM entries WHERE date BETWEEN ? AND ? GROUP BY date ORDER BY date",
        params![f, t],
    )?;
    let mut by_habit: HashMap<i64, HashSet<String>> = HashMap::new();
    {
        let mut st = conn.prepare("SELECT habit_id, date FROM habit_log WHERE date<=?")?;
        let it = st.query_map([&t], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for row in it {
            let (h, d) = row?;
            by_habit.entry(h).or_default().insert(d);
        }
    }
    let mut habits = rows(conn, "SELECT id, name, emoji FROM habits WHERE active=1 ORDER BY id", [])?;
    for h in &mut habits {
        let none = HashSet::new();
        let dates = by_habit.get(&h["id"].as_i64().unwrap_or(0)).unwrap_or(&none);
        // A streak is still alive if today is simply not ticked yet.
        let mut d = if dates.contains(&t) { today } else { today - Duration::days(1) };
        let mut streak = 0;
        while dates.contains(&d.to_string()) {
            streak += 1;
            d -= Duration::days(1);
        }
        let mut in_range: Vec<&String> = dates.iter().filter(|d| d.as_str() >= f.as_str()).collect();
        in_range.sort();
        h["streak"] = json!(streak);
        h["count"] = json!(in_range.len());
        h["dates"] = json!(in_range);
    }
    Ok(json!({
        "from": f, "to": t, "days": per_day, "habits": habits,
        "logs": rows(conn, "SELECT * FROM day_log WHERE date BETWEEN ? AND ? ORDER BY date", params![f, t])?,
    }))
}
