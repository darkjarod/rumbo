//! The web app and its JSON API. One user. A browser signs in with the password and keeps a
//! session cookie; an agent sends `Authorization: Bearer <key>`.

use crate::{catalog, db};
use rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use chrono::{Duration, NaiveDate, Utc};
use rusqlite::types::Value as Sql;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

struct App {
    db: Mutex<Connection>,
    data_dir: String,
    /// One hash per agent key, so an agent can lose its access without touching the others.
    agent_hashes: Vec<String>,
    tz: chrono_tz::Tz,
    secure: bool,
    fails: Mutex<Vec<Instant>>,
}

type Ctx = State<Arc<App>>;
type Body_ = Json<Map<String, Value>>;
type Res = Result<Json<Value>, Response>;

impl App {
    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn today(&self) -> NaiveDate {
        db::today(self.tz)
    }
}

fn fail(code: StatusCode, msg: impl ToString) -> Response {
    (code, Json(json!({ "error": msg.to_string() }))).into_response()
}
fn bad(msg: impl ToString) -> Response {
    fail(StatusCode::BAD_REQUEST, msg)
}
fn oops(e: rusqlite::Error) -> Response {
    eprintln!("database error: {e}");
    fail(StatusCode::INTERNAL_SERVER_ERROR, "database error")
}
fn missing() -> Response {
    fail(StatusCode::NOT_FOUND, "not found")
}

fn sha(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn token() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash_password(pw: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(pw.as_bytes(), &salt).expect("hash").to_string()
}

fn setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key=?", [key], |r| r.get(0)).ok()
}

fn date_arg(q: &HashMap<String, String>, key: &str, default: NaiveDate) -> Result<NaiveDate, Response> {
    match q.get(key) {
        None => Ok(default),
        Some(v) => db::parse_date(v).ok_or_else(|| bad(format!("{key} must be YYYY-MM-DD"))),
    }
}

// ---------- sign in ----------

fn cookie(app: &App, value: &str, max_age: i64) -> HeaderValue {
    let secure = if app.secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!("rumbo_s={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}")).unwrap()
}

fn session_of(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|p| p.trim().strip_prefix("rumbo_s=")).map(str::to_string)
}

fn signed_in(app: &App, headers: &HeaderMap) -> bool {
    if let Some(key) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) {
        return app.agent_hashes.contains(&sha(key.trim()));
    }
    let Some(tok) = session_of(headers) else { return false };
    app.db()
        .query_row("SELECT 1 FROM sessions WHERE token_hash=? AND expires_at>?", params![sha(&tok), db::now()], |_| Ok(()))
        .is_ok()
}

async fn guard(State(app): Ctx, req: Request, next: Next) -> Response {
    if signed_in(&app, req.headers()) {
        next.run(req).await
    } else {
        fail(StatusCode::UNAUTHORIZED, "sign in first")
    }
}

async fn login(State(app): Ctx, Json(body): Body_) -> Response {
    {
        let mut fails = app.fails.lock().unwrap_or_else(|e| e.into_inner());
        fails.retain(|t| t.elapsed().as_secs() < 900);
        if fails.len() >= 8 {
            return fail(StatusCode::TOO_MANY_REQUESTS, "too many attempts, wait 15 minutes");
        }
    }
    let pw = body.get("password").and_then(Value::as_str).unwrap_or("").to_string();
    let stored = setting(&app.db(), "password").unwrap_or_default();
    let ok = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&stored).map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok()).unwrap_or(false)
    })
    .await
    .unwrap_or(false);
    if !ok {
        app.fails.lock().unwrap_or_else(|e| e.into_inner()).push(Instant::now());
        return fail(StatusCode::UNAUTHORIZED, "wrong password");
    }
    let tok = token();
    let expires = (Utc::now() + Duration::days(90)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let db = app.db();
    let _ = db.execute("DELETE FROM sessions WHERE expires_at<?", [db::now()]);
    if let Err(e) = db.execute("INSERT INTO sessions(token_hash,expires_at) VALUES(?,?)", params![sha(&tok), expires]) {
        return oops(e);
    }
    let mut res = Json(json!({ "ok": true })).into_response();
    res.headers_mut().insert(header::SET_COOKIE, cookie(&app, &tok, 90 * 86400));
    res
}

async fn logout(State(app): Ctx, headers: HeaderMap) -> Response {
    if let Some(tok) = session_of(&headers) {
        let _ = app.db().execute("DELETE FROM sessions WHERE token_hash=?", [sha(&tok)]);
    }
    let mut res = Json(json!({ "ok": true })).into_response();
    res.headers_mut().insert(header::SET_COOKIE, cookie(&app, "", 0));
    res
}

async fn change_password(State(app): Ctx, headers: HeaderMap, Json(body): Body_) -> Res {
    let current = body.get("current").and_then(Value::as_str).unwrap_or("");
    let new = body.get("new").and_then(Value::as_str).unwrap_or("");
    if new.chars().count() < 10 {
        return Err(bad("the new password needs at least 10 characters"));
    }
    let stored = setting(&app.db(), "password").unwrap_or_default();
    let ok = PasswordHash::new(&stored).map(|h| Argon2::default().verify_password(current.as_bytes(), &h).is_ok()).unwrap_or(false);
    if !ok {
        return Err(fail(StatusCode::FORBIDDEN, "the current password is wrong"));
    }
    let keep = session_of(&headers).map(|t| sha(&t)).unwrap_or_default();
    let db = app.db();
    db.execute("INSERT OR REPLACE INTO settings(key,value) VALUES('password',?)", [hash_password(new)]).map_err(oops)?;
    db.execute("DELETE FROM sessions WHERE token_hash<>?", [keep]).map_err(oops)?;
    let _ = std::fs::remove_file(format!("{}/initial-password.txt", app.data_dir));
    Ok(Json(json!({ "ok": true })))
}

// ---------- reading ----------

async fn range(State(app): Ctx, Query(q): Query<HashMap<String, String>>) -> Res {
    let today = app.today();
    let from = date_arg(&q, "from", today)?;
    let to = date_arg(&q, "to", from)?;
    if to < from || (to - from).num_days() > 100 {
        return Err(bad("the range must be 1 to 100 days"));
    }
    db::range(&app.db(), from, to, today).map(Json).map_err(oops)
}

async fn brief(State(app): Ctx, Query(q): Query<HashMap<String, String>>) -> Result<String, Response> {
    let today = app.today();
    let from = date_arg(&q, "date", today)?;
    let days = q.get("days").and_then(|d| d.parse::<i64>().ok()).unwrap_or(1).clamp(1, 31);
    db::brief(&app.db(), from, days, today).map_err(oops)
}

async fn stats(State(app): Ctx, Query(q): Query<HashMap<String, String>>) -> Res {
    let days = q.get("days").and_then(|d| d.parse::<i64>().ok()).unwrap_or(30).clamp(7, 366);
    db::stats(&app.db(), days, app.today()).map(Json).map_err(oops)
}

fn one(conn: &Connection, table: &str, id: i64) -> Res {
    db::rows(conn, &format!("SELECT * FROM {table} WHERE id=?"), [id])
        .map_err(oops)?
        .into_iter()
        .next()
        .map(Json)
        .ok_or_else(missing)
}

// ---------- entries ----------

/// `food_id` (with `servings`) or `workout_id` fills an entry from the library; fields sent
/// alongside win over the library values.
fn from_library(conn: &Connection, body: &mut Map<String, Value>) -> Result<Option<i64>, Response> {
    let wanted = |v: &Value| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    let servings = match body.remove("servings") {
        Some(v) => number(&v, 0.1, 20.0, "servings")?.unwrap_or(1.0),
        None => 1.0,
    };
    let food = body.remove("food_id");
    let workout = body.remove("workout_id");
    let mut put = |k: &str, v: Value| {
        if !v.is_null() && !body.contains_key(k) {
            body.insert(k.into(), v);
        }
    };
    if let Some(v) = food {
        let id = wanted(&v).ok_or_else(|| bad("food_id must be a number"))?;
        let f = db::rows(conn, "SELECT * FROM foods WHERE id=?", [id]).map_err(oops)?.into_iter().next().ok_or_else(|| bad(format!("there is no meal option #{id}")))?;
        let name = f["name"].as_str().unwrap_or("");
        put("kind", json!("meal"));
        put("title", if servings == 1.0 { json!(name) } else { json!(format!("{name} ×{servings}")) });
        put("slot", f["slot"].clone());
        put("notes", f["notes"].as_str().map(|n| json!(db::scale_text(n, servings))).unwrap_or(Value::Null));
        for k in db::MACROS {
            put(k, f[k].as_f64().map(|x| json!((x * servings).round() as i64)).unwrap_or(Value::Null));
        }
        return Ok(None);
    }
    if let Some(v) = workout {
        let id = wanted(&v).ok_or_else(|| bad("workout_id must be a number"))?;
        let w = db::rows(conn, "SELECT * FROM workouts WHERE id=?", [id]).map_err(oops)?.into_iter().next().ok_or_else(|| bad(format!("there is no workout #{id}")))?;
        put("kind", json!("training"));
        put("title", w["name"].clone());
        put("duration", w["duration"].clone());
        put("intensity", w["intensity"].clone());
        put("notes", w["exercises"].clone());
        return Ok(Some(id));
    }
    Ok(None)
}

async fn entry_create(State(app): Ctx, Json(mut body): Body_) -> Res {
    if !body.contains_key("date") {
        body.insert("date".into(), json!(app.today().to_string()));
    }
    let db = app.db();
    let workout = from_library(&db, &mut body)?;
    for need in ["kind", "title"] {
        if !body.contains_key(need) {
            return Err(bad(format!("{need} is required")));
        }
    }
    let mut cols = db::collect(&body, &db::ENTRY_FIELDS).map_err(bad)?;
    if let Some(w) = workout {
        cols.push(("workout_id".into(), Sql::Integer(w)));
    }
    let id = db::insert(&db, "entries", cols).map_err(oops)?;
    one(&db, "entries", id)
}

async fn entry_update(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let cols = db::collect(&body, &db::ENTRY_FIELDS).map_err(bad)?;
    let db = app.db();
    if db::update(&db, "entries", id, cols).map_err(oops)? == 0 {
        return Err(missing());
    }
    one(&db, "entries", id)
}

/// The portion of a meal option that comes closest to `kcal`, in quarters.
fn matching_portion(food: &Value, kcal: Option<f64>) -> f64 {
    match (kcal, food["kcal"].as_f64()) {
        (Some(want), Some(has)) if want > 0.0 && has > 0.0 => ((want / has * 4.0).round() / 4.0).clamp(0.5, 2.5),
        _ => 1.0,
    }
}

fn meal_entry(conn: &Connection, id: i64) -> Result<Value, Response> {
    let e = db::rows(conn, "SELECT * FROM entries WHERE id=?", [id]).map_err(oops)?.into_iter().next().ok_or_else(missing)?;
    if e["kind"] != "meal" {
        return Err(bad("only a meal can be swapped for another"));
    }
    Ok(e)
}

/// Other meal options for the same time of day, each with the portion that keeps the calories.
async fn entry_alternatives(State(app): Ctx, Path(id): Path<i64>) -> Res {
    let db = app.db();
    let e = meal_entry(&db, id)?;
    let want = e["kcal"].as_f64();
    let foods = db::rows(&db, "SELECT * FROM foods WHERE (?1 IS NULL OR slot=?1) AND name<>?2", params![e["slot"].as_str(), e["title"].as_str()]).map_err(oops)?;
    let mut out: Vec<Value> = foods
        .iter()
        .map(|f| {
            let s = matching_portion(f, want);
            let m = |k: &str| f[k].as_f64().map(|x| json!((x * s).round() as i64)).unwrap_or(Value::Null);
            json!({ "id": f["id"], "name": f["name"], "servings": s, "kcal": m("kcal"), "protein": m("protein"), "carbs": m("carbs"), "fat": m("fat"),
                    "notes": f["notes"].as_str().map(|n| db::scale_text(n, s)) })
        })
        .collect();
    let gap = |v: &Value| (v["kcal"].as_f64().unwrap_or(0.0) - want.unwrap_or(0.0)).abs() as i64;
    out.sort_by_key(|v| (gap(v), -v["protein"].as_i64().unwrap_or(0)));
    Ok(Json(json!(out)))
}

/// Replaces a meal with another option. Without `servings` the portion keeps the calories of
/// the meal it replaces. With `always`, the plan the meal came from changes too.
async fn entry_swap(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let db = app.db();
    let e = meal_entry(&db, id)?;
    let fid = body.get("food_id").and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))).ok_or_else(|| bad("food_id is required"))?;
    let f = db::rows(&db, "SELECT * FROM foods WHERE id=?", [fid]).map_err(oops)?.into_iter().next().ok_or_else(|| bad(format!("there is no meal option #{fid}")))?;
    let s = match body.get("servings") {
        Some(v) => number(v, 0.25, 4.0, "servings")?.unwrap_or(1.0),
        None => matching_portion(&f, e["kcal"].as_f64()),
    };
    let m = |k: &str| f[k].as_f64().map(|x| (x * s).round() as i64);
    db.execute(
        "UPDATE entries SET title=?, kcal=?, protein=?, carbs=?, fat=?, notes=?, updated_at=? WHERE id=?",
        params![f["name"].as_str(), m("kcal"), m("protein"), m("carbs"), m("fat"), f["notes"].as_str().map(|n| db::scale_text(n, s)), db::now(), id],
    )
    .map_err(oops)?;
    let always = body.get("always").is_some_and(|v| v == &json!(true) || v == &json!(1) || v == &json!("true") || v == &json!("1"));
    if let (true, Some(plan), Some(date)) = (always, e["plan_id"].as_i64(), e["date"].as_str().and_then(db::parse_date)) {
        let changed = db
            .execute(
                "UPDATE plan_items SET food_id=?1, servings=?2 WHERE id=(SELECT i.id FROM plan_items i JOIN foods f ON f.id=i.food_id WHERE i.plan_id=?3 AND i.weekday=?4 AND f.name=?5 LIMIT 1)",
                params![fid, s, plan, chrono::Datelike::weekday(&date).number_from_monday(), e["title"].as_str()],
            )
            .map_err(oops)?;
        if changed > 0 {
            // Later weeks are rebuilt from the plan; this day already has the new meal.
            db.execute("DELETE FROM entries WHERE plan_id=?1 AND done=0 AND date>?2 AND title=?3", params![plan, e["date"].as_str(), e["title"].as_str()]).map_err(oops)?;
            db.execute("DELETE FROM plan_days WHERE plan_id=? AND date>?", params![plan, e["date"].as_str()]).map_err(oops)?;
        }
    }
    one(&db, "entries", id)
}

/// What to buy for the meals planned from a day on, added up.
async fn shopping(State(app): Ctx, Query(q): Query<HashMap<String, String>>) -> Res {
    let today = app.today();
    let from = date_arg(&q, "from", today)?;
    let days = q.get("days").and_then(|d| d.parse::<i64>().ok()).unwrap_or(7).clamp(1, 31);
    let to = from + Duration::days(days - 1);
    let db = app.db();
    db::materialize(&db, from, to).map_err(oops)?;
    let list = db::shopping(&db, from, to).map_err(oops)?;
    let amount = |x: f64| if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x:.1}") };
    let line = |(name, n, unit): &(String, f64, String)| match unit.as_str() {
        "x" => name.clone(),
        "" => format!("{name}: {}", amount(*n)),
        u if *n >= 1000.0 => format!("{name}: {} {}", amount((*n / 100.0).round() / 10.0), if u == "g" { "kg" } else { "l" }),
        u => format!("{name}: {} {u}", amount(*n)),
    };
    let items: Vec<Value> = list.iter().map(|i| json!({ "name": i.0, "amount": if i.2 == "x" { Value::Null } else { json!(i.1) }, "unit": if i.2 == "x" { "" } else { i.2.as_str() }, "text": line(i) })).collect();
    Ok(Json(json!({ "from": from.to_string(), "to": to.to_string(), "items": items })))
}

async fn entry_delete(State(app): Ctx, Path(id): Path<i64>) -> Res {
    match app.db().execute("DELETE FROM entries WHERE id=?", [id]).map_err(oops)? {
        0 => Err(missing()),
        _ => Ok(Json(json!({ "ok": true }))),
    }
}

/// Moves unfinished one-off tasks from the last 30 days to the given day (today by default).
async fn carry(State(app): Ctx, Json(body): Body_) -> Res {
    let today = app.today();
    let to = match body.get("to").and_then(Value::as_str) {
        Some(s) => db::parse_date(s).ok_or_else(|| bad("to must be YYYY-MM-DD"))?,
        None => today,
    };
    let moved = app
        .db()
        .execute(
            "UPDATE entries SET date=?1, updated_at=?2 WHERE kind='task' AND done=0 AND routine_id IS NULL AND date<?3 AND date>=?4",
            params![to.to_string(), db::now(), today.to_string(), (today - Duration::days(30)).to_string()],
        )
        .map_err(oops)?;
    Ok(Json(json!({ "moved": moved, "to": to.to_string() })))
}

// ---------- meal options and workouts ----------

/// Plans that use a library item are rebuilt from today on when the item changes.
fn reset_plans_using(app: &App, conn: &Connection, table: &str, id: i64) -> rusqlite::Result<()> {
    let col = if table == "foods" { "food_id" } else { "workout_id" };
    for p in db::rows(conn, &format!("SELECT DISTINCT plan_id FROM plan_items WHERE {col}=?"), [id])? {
        db::reset_plan(conn, p["plan_id"].as_i64().unwrap_or(0), app.today())?;
    }
    Ok(())
}

fn lib_fields(table: &str) -> &'static [&'static str] {
    if table == "foods" { &db::FOOD_FIELDS } else { &db::WORKOUT_FIELDS }
}

async fn lib_list(app: Arc<App>, table: &'static str) -> Res {
    db::rows(&app.db(), &format!("SELECT * FROM {table} ORDER BY name COLLATE NOCASE"), []).map(|r| Json(json!(r))).map_err(oops)
}

async fn lib_create(app: Arc<App>, table: &'static str, body: Map<String, Value>) -> Res {
    if !body.contains_key("name") {
        return Err(bad("name is required"));
    }
    let cols = db::collect(&body, lib_fields(table)).map_err(bad)?;
    let db = app.db();
    let id = db::insert(&db, table, cols).map_err(oops)?;
    one(&db, table, id)
}

async fn lib_update(app: Arc<App>, table: &'static str, id: i64, body: Map<String, Value>) -> Res {
    let cols = db::collect(&body, lib_fields(table)).map_err(bad)?;
    let db = app.db();
    if db::update(&db, table, id, cols).map_err(oops)? == 0 {
        return Err(missing());
    }
    reset_plans_using(&app, &db, table, id).map_err(oops)?;
    one(&db, table, id)
}

async fn lib_delete(app: Arc<App>, table: &'static str, id: i64) -> Res {
    let db = app.db();
    reset_plans_using(&app, &db, table, id).map_err(oops)?;
    if table == "foods" {
        db.execute("DELETE FROM plan_items WHERE food_id=?", [id]).map_err(oops)?;
    } else {
        db.execute("DELETE FROM plan_items WHERE workout_id=?", [id]).map_err(oops)?;
        db.execute("UPDATE entries SET workout_id=NULL WHERE workout_id=?", [id]).map_err(oops)?;
    }
    match db.execute(&format!("DELETE FROM {table} WHERE id=?"), [id]).map_err(oops)? {
        0 => Err(missing()),
        _ => Ok(Json(json!({ "ok": true }))),
    }
}

async fn lib_starter(app: Arc<App>, table: &'static str, q: HashMap<String, String>) -> Res {
    let db = app.db();
    let updated = if table == "foods" && q.get("refresh").is_some_and(|v| v == "1") { catalog::refresh_foods(&db).map_err(oops)? } else { 0 };
    catalog::add_starters(&db, table).map(|n| Json(json!({ "added": n, "updated": updated }))).map_err(oops)
}

/// The last finished session of a workout before a day, to see what to beat.
async fn workout_last(State(app): Ctx, Path(id): Path<i64>, Query(q): Query<HashMap<String, String>>) -> Res {
    let before = date_arg(&q, "before", app.today() + Duration::days(1))?;
    let found = db::rows(
        &app.db(),
        "SELECT id, date, notes, duration, intensity FROM entries WHERE workout_id=? AND done=1 AND date<? ORDER BY date DESC, id DESC LIMIT 1",
        params![id, before.to_string()],
    )
    .map_err(oops)?;
    Ok(Json(found.into_iter().next().unwrap_or(Value::Null)))
}

async fn targets_get(State(app): Ctx) -> Res {
    Ok(Json(db::targets(&app.db())))
}

async fn targets_put(State(app): Ctx, Json(body): Body_) -> Res {
    db::set_targets(&app.db(), &body).map(Json).map_err(bad)
}

// ---------- language, profile and ready-made plans ----------

async fn prefs_get(State(app): Ctx) -> Res {
    let db = app.db();
    let chosen = setting(&db, "lang");
    Ok(Json(json!({ "lang": chosen })))
}

async fn prefs_put(State(app): Ctx, Json(body): Body_) -> Res {
    let lang = body.get("lang").and_then(Value::as_str).unwrap_or("");
    catalog::set_lang(&app.db(), lang).map_err(bad)?;
    Ok(Json(json!({ "lang": lang })))
}

async fn profile_get(State(app): Ctx) -> Res {
    Ok(Json(catalog::profile(&app.db())))
}

async fn profile_put(State(app): Ctx, Json(body): Body_) -> Res {
    catalog::set_profile(&app.db(), &body).map(Json).map_err(bad)
}

async fn catalog_list(State(app): Ctx) -> Res {
    Ok(Json(catalog::list(&app.db())))
}

/// Copies a ready-made plan into the user's plans; `use: true` also puts it in use.
async fn catalog_apply(State(app): Ctx, Path(key): Path<String>, body: Option<Json<Map<String, Value>>>) -> Res {
    let db = app.db();
    let id = catalog::apply(&db, &key).map_err(bad)?;
    let on = body.and_then(|b| b.get("use").cloned()).is_some_and(|v| v == json!(true) || v == json!(1) || v == json!("true") || v == json!("1"));
    if on {
        plan_switch(&app, &db, id, true).map_err(oops)?;
    }
    plan_of(&db, id)
}

// ---------- meal and training plans ----------

fn plan_of(conn: &Connection, id: i64) -> Res {
    db::plans(conn).map_err(oops)?.into_iter().find(|p| p["id"] == id).map(Json).ok_or_else(missing)
}

/// Only one plan of each kind fills the calendar at a time.
fn plan_switch(app: &App, conn: &Connection, id: i64, on: bool) -> rusqlite::Result<()> {
    let today = app.today();
    if on {
        for p in db::rows(conn, "SELECT id FROM plans WHERE active=1 AND id<>?1 AND kind=(SELECT kind FROM plans WHERE id=?1)", [id])? {
            let other = p["id"].as_i64().unwrap_or(0);
            conn.execute("UPDATE plans SET active=0 WHERE id=?", [other])?;
            db::reset_plan(conn, other, today)?;
        }
        conn.execute("UPDATE plans SET active=1, active_from=? WHERE id=? AND active=0", params![today.to_string(), id])?;
    } else {
        conn.execute("UPDATE plans SET active=0 WHERE id=?", [id])?;
        db::reset_plan(conn, id, today)?;
    }
    Ok(())
}

async fn plan_list(State(app): Ctx) -> Res {
    db::plans(&app.db()).map(|p| Json(json!(p))).map_err(oops)
}

async fn plan_create(State(app): Ctx, Json(body): Body_) -> Res {
    let kind = body.get("kind").and_then(Value::as_str).unwrap_or("");
    if !db::PLAN_KINDS.contains(&kind) {
        return Err(bad("kind must be meal or training"));
    }
    let name = body.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(bad("name must be 1 to 120 characters"));
    }
    let db = app.db();
    let id = db::insert(&db, "plans", vec![("kind".into(), Sql::Text(kind.into())), ("name".into(), Sql::Text(name))]).map_err(oops)?;
    if body.get("active").is_some_and(|v| v == &json!(true) || v == &json!(1) || v == &json!("true") || v == &json!("1")) {
        plan_switch(&app, &db, id, true).map_err(oops)?;
    }
    plan_of(&db, id)
}

async fn plan_update(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let db = app.db();
    let _ = plan_of(&db, id)?;
    for (k, v) in &body {
        match k.as_str() {
            "name" => {
                let name = v.as_str().unwrap_or("").trim();
                if name.is_empty() || name.chars().count() > 120 {
                    return Err(bad("name must be 1 to 120 characters"));
                }
                db.execute("UPDATE plans SET name=? WHERE id=?", params![name, id]).map_err(oops)?;
            }
            "active" => {
                let on = v == &json!(true) || v == &json!(1) || v == &json!("true") || v == &json!("1");
                plan_switch(&app, &db, id, on).map_err(oops)?;
            }
            _ => return Err(bad(format!("unknown field: {k}"))),
        }
    }
    plan_of(&db, id)
}

/// Fits the portions of a meal plan to a calorie target (the saved one when none is given).
async fn plan_fit(State(app): Ctx, Path(id): Path<i64>, body: Option<Json<Map<String, Value>>>) -> Res {
    let db = app.db();
    let plan = plan_of(&db, id)?.0;
    if plan["kind"] != "meal" {
        return Err(bad("only a meal plan has portions to fit"));
    }
    let kcal = match body.as_ref().and_then(|b| b.get("kcal")) {
        Some(v) => number(v, 800.0, 6000.0, "kcal")?.map(|n| n.round() as i64),
        None => None,
    };
    let average = catalog::fit(&db, id, kcal).map_err(bad)?;
    db::reset_plan(&db, id, app.today()).map_err(oops)?;
    let mut out = plan_of(&db, id)?.0;
    out["average_kcal"] = json!(average);
    Ok(Json(out))
}

async fn plan_delete(State(app): Ctx, Path(id): Path<i64>) -> Res {
    let db = app.db();
    let _ = plan_of(&db, id)?;
    db::reset_plan(&db, id, app.today()).map_err(oops)?;
    db.execute("DELETE FROM plan_items WHERE plan_id=?", [id]).map_err(oops)?;
    db.execute("DELETE FROM plan_days WHERE plan_id=?", [id]).map_err(oops)?;
    db.execute("DELETE FROM plans WHERE id=?", [id]).map_err(oops)?;
    Ok(Json(json!({ "ok": true })))
}

async fn item_create(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let db = app.db();
    let plan = plan_of(&db, id)?.0;
    let meal = plan["kind"] == "meal";
    let (need, other, table) = if meal { ("food_id", "workout_id", "foods") } else { ("workout_id", "food_id", "workouts") };
    if !body.contains_key("weekday") || !body.contains_key(need) || body.contains_key(other) {
        return Err(bad(format!("a {} plan item needs weekday and {need}", plan["kind"].as_str().unwrap_or(""))));
    }
    let mut cols = db::collect(&body, &db::ITEM_FIELDS).map_err(bad)?;
    let lib = cols.iter().find(|(k, _)| k == need).map(|(_, v)| v.clone()).unwrap_or(Sql::Null);
    let known: i64 = db.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE id=?"), [&lib], |r| r.get(0)).map_err(oops)?;
    if known == 0 {
        return Err(bad(format!("{need} does not exist")));
    }
    cols.push(("plan_id".into(), Sql::Integer(id)));
    db::insert(&db, "plan_items", cols).map_err(oops)?;
    db::reset_plan(&db, id, app.today()).map_err(oops)?;
    plan_of(&db, id)
}

async fn item_delete(State(app): Ctx, Path(id): Path<i64>) -> Res {
    let db = app.db();
    let plan: i64 = db.query_row("SELECT plan_id FROM plan_items WHERE id=?", [id], |r| r.get(0)).map_err(|_| missing())?;
    db.execute("DELETE FROM plan_items WHERE id=?", [id]).map_err(oops)?;
    db::reset_plan(&db, plan, app.today()).map_err(oops)?;
    plan_of(&db, plan)
}

async fn nudge(State(app): Ctx, Query(q): Query<HashMap<String, String>>) -> Result<String, Response> {
    let evening = match q.get("when").map(String::as_str) {
        Some("evening") => true,
        Some("morning") | None => false,
        _ => return Err(bad("when must be morning or evening")),
    };
    db::nudge(&app.db(), evening, app.today()).map_err(oops)
}

// ---------- weekly routine ----------

async fn routine_list(State(app): Ctx) -> Res {
    db::rows(&app.db(), "SELECT * FROM routines ORDER BY kind, start IS NULL, start, id", []).map(|r| Json(json!(r))).map_err(oops)
}

async fn routine_create(State(app): Ctx, Json(mut body): Body_) -> Res {
    if !body.contains_key("start_date") {
        body.insert("start_date".into(), json!(app.today().to_string()));
    }
    for need in ["kind", "title", "weekdays"] {
        if !body.contains_key(need) {
            return Err(bad(format!("{need} is required")));
        }
    }
    let cols = db::collect(&body, &db::ROUTINE_FIELDS).map_err(bad)?;
    let db = app.db();
    let id = db::insert(&db, "routines", cols).map_err(oops)?;
    one(&db, "routines", id)
}

async fn routine_update(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let cols = db::collect(&body, &db::ROUTINE_FIELDS).map_err(bad)?;
    let db = app.db();
    if db::update(&db, "routines", id, cols).map_err(oops)? == 0 {
        return Err(missing());
    }
    db::reset_routine(&db, id, app.today()).map_err(oops)?;
    one(&db, "routines", id)
}

async fn routine_delete(State(app): Ctx, Path(id): Path<i64>) -> Res {
    let db = app.db();
    db::reset_routine(&db, id, app.today()).map_err(oops)?;
    db.execute("DELETE FROM routine_days WHERE routine_id=?", [id]).map_err(oops)?;
    match db.execute("DELETE FROM routines WHERE id=?", [id]).map_err(oops)? {
        0 => Err(missing()),
        _ => Ok(Json(json!({ "ok": true }))),
    }
}

// ---------- habits and the daily log ----------

fn habit_fields(body: &Map<String, Value>) -> Result<Vec<(String, Sql)>, Response> {
    let mut cols = Vec::new();
    for (k, v) in body {
        let val = match k.as_str() {
            "name" => {
                let s = v.as_str().unwrap_or("").trim().to_string();
                if s.is_empty() || s.chars().count() > 60 {
                    return Err(bad("name must be 1 to 60 characters"));
                }
                Sql::Text(s)
            }
            "emoji" => Sql::Text(v.as_str().unwrap_or("").trim().chars().take(8).collect()),
            "active" => Sql::Integer((v.as_bool().unwrap_or(v.as_i64() == Some(1))) as i64),
            _ => return Err(bad(format!("unknown field: {k}"))),
        };
        cols.push((k.clone(), val));
    }
    Ok(cols)
}

async fn habit_list(State(app): Ctx) -> Res {
    db::rows(&app.db(), "SELECT * FROM habits ORDER BY id", []).map(|r| Json(json!(r))).map_err(oops)
}

async fn habit_create(State(app): Ctx, Json(body): Body_) -> Res {
    if !body.contains_key("name") {
        return Err(bad("name is required"));
    }
    let cols = habit_fields(&body)?;
    let db = app.db();
    let id = db::insert(&db, "habits", cols).map_err(oops)?;
    one(&db, "habits", id)
}

async fn habit_update(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let cols = habit_fields(&body)?;
    let db = app.db();
    if db::update(&db, "habits", id, cols).map_err(oops)? == 0 {
        return Err(missing());
    }
    one(&db, "habits", id)
}

async fn habit_delete(State(app): Ctx, Path(id): Path<i64>) -> Res {
    let db = app.db();
    db.execute("DELETE FROM habit_log WHERE habit_id=?", [id]).map_err(oops)?;
    match db.execute("DELETE FROM habits WHERE id=?", [id]).map_err(oops)? {
        0 => Err(missing()),
        _ => Ok(Json(json!({ "ok": true }))),
    }
}

/// Ticks a habit for a day. `on` sets it explicitly; without it the tick is flipped.
async fn habit_toggle(State(app): Ctx, Path(id): Path<i64>, Json(body): Body_) -> Res {
    let date = match body.get("date").and_then(Value::as_str) {
        Some(s) => db::parse_date(s).ok_or_else(|| bad("date must be YYYY-MM-DD"))?,
        None => app.today(),
    }
    .to_string();
    let db = app.db();
    let exists: i64 = db.query_row("SELECT COUNT(*) FROM habits WHERE id=?", [id], |r| r.get(0)).map_err(oops)?;
    if exists == 0 {
        return Err(missing());
    }
    let was: i64 = db.query_row("SELECT COUNT(*) FROM habit_log WHERE habit_id=? AND date=?", params![id, date], |r| r.get(0)).map_err(oops)?;
    let on = body.get("on").and_then(Value::as_bool).unwrap_or(was == 0);
    if on {
        db.execute("INSERT OR IGNORE INTO habit_log(habit_id,date) VALUES(?,?)", params![id, date]).map_err(oops)?;
    } else {
        db.execute("DELETE FROM habit_log WHERE habit_id=? AND date=?", params![id, date]).map_err(oops)?;
    }
    Ok(Json(json!({ "habit_id": id, "date": date, "on": on })))
}

fn number(v: &Value, min: f64, max: f64, what: &str) -> Result<Option<f64>, Response> {
    if v.is_null() || v.as_str() == Some("") {
        return Ok(None);
    }
    let n = v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse().ok()));
    match n {
        Some(n) if n >= min && n <= max => Ok(Some(n)),
        _ => Err(bad(format!("{what} must be between {min} and {max}"))),
    }
}

async fn day_put(State(app): Ctx, Path(date): Path<String>, Json(body): Body_) -> Res {
    db::parse_date(&date).ok_or_else(|| bad("date must be YYYY-MM-DD"))?;
    let mut cols: Vec<(&str, Sql)> = Vec::new();
    for (k, v) in &body {
        let real = |n: Option<f64>| n.map(Sql::Real).unwrap_or(Sql::Null);
        let whole = |n: Option<f64>| n.map(|x| Sql::Integer(x.round() as i64)).unwrap_or(Sql::Null);
        cols.push(match k.as_str() {
            "note" => {
                let s = v.as_str().unwrap_or("");
                if s.chars().count() > 4000 {
                    return Err(bad("note is too long (max 4000)"));
                }
                ("note", Sql::Text(s.to_string()))
            }
            "mood" => ("mood", whole(number(v, 1.0, 5.0, "mood")?)),
            "sleep" => ("sleep", real(number(v, 0.0, 24.0, "sleep")?)),
            "weight" => ("weight", real(number(v, 20.0, 400.0, "weight")?)),
            "water" => ("water", whole(number(v, 0.0, 40.0, "water")?)),
            _ => return Err(bad(format!("unknown field: {k}"))),
        });
    }
    let db = app.db();
    db.execute("INSERT OR IGNORE INTO day_log(date) VALUES(?)", [&date]).map_err(oops)?;
    for (k, v) in cols {
        db.execute(&format!("UPDATE day_log SET {k}=? WHERE date=?"), params![v, date]).map_err(oops)?;
    }
    db::rows(&db, "SELECT * FROM day_log WHERE date=?", [&date]).map_err(oops)?.into_iter().next().map(Json).ok_or_else(missing)
}

// ---------- the app itself ----------

fn asset(kind: &'static str, cache: &'static str, body: impl Into<Body>) -> Response {
    Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(header::CACHE_CONTROL, cache)
        .body(body.into())
        .unwrap()
}

const FRESH: &str = "no-cache";
const KEEP: &str = "public, max-age=2592000";

async fn secure_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert("content-security-policy", HeaderValue::from_static("default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    res
}

fn backup(app: &App) {
    let dir = format!("{}/backups", app.data_dir);
    let _ = std::fs::create_dir_all(&dir);
    let file = format!("{dir}/rumbo-{}.sqlite", app.today());
    if std::path::Path::new(&file).exists() {
        return;
    }
    match app.db().execute("VACUUM INTO ?", [&file]) {
        Ok(_) => println!("backup written: {file}"),
        Err(e) => eprintln!("backup failed: {e}"),
    }
    let mut old: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sqlite")).collect();
    old.sort();
    let extra = old.len().saturating_sub(14);
    for p in old.into_iter().take(extra) {
        let _ = std::fs::remove_file(p);
    }
}

pub fn run() {
    let env = |k: &str, d: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string());
    let data_dir = env("RUMBO_DATA", "./data");
    std::fs::create_dir_all(&data_dir).expect("cannot create the data folder");
    let conn = db::open(&format!("{data_dir}/rumbo.sqlite")).expect("cannot open the database");
    if setting(&conn, "password").is_none() {
        let pw = std::env::var("RUMBO_PASSWORD").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| {
            let pw = token()[..20].to_string();
            let file = format!("{data_dir}/initial-password.txt");
            std::fs::write(&file, format!("{pw}\n")).expect("cannot write the first password");
            println!("first password written to {file}; change it in the app");
            pw
        });
        conn.execute("INSERT INTO settings(key,value) VALUES('password',?)", [hash_password(&pw)]).expect("cannot store the password");
    }
    // RUMBO_AGENT_KEY and any RUMBO_AGENT_KEY_<NAME> each open the API for one agent.
    let agent_hashes: Vec<String> = std::env::vars().filter(|(k, v)| (k == "RUMBO_AGENT_KEY" || k.starts_with("RUMBO_AGENT_KEY_")) && v.trim().len() >= 32).map(|(_, v)| sha(v.trim())).collect();
    if agent_hashes.is_empty() {
        println!("no RUMBO_AGENT_KEY (32+ characters): agent access is off");
    }
    let app = Arc::new(App {
        db: Mutex::new(conn),
        data_dir,
        agent_hashes,
        tz: env("RUMBO_TZ", "Europe/Madrid").parse().expect("RUMBO_TZ is not a known time zone"),
        secure: env("RUMBO_SECURE", "0") == "1",
        fails: Mutex::new(Vec::new()),
    });

    let api = Router::new()
        .route("/me", get(|| async { Json(json!({ "ok": true })) }))
        .route("/logout", post(logout))
        .route("/password", post(change_password))
        .route("/range", get(range))
        .route("/brief", get(brief))
        .route("/stats", get(stats))
        .route("/entries", post(entry_create))
        .route("/entries/{id}", patch(entry_update).delete(entry_delete))
        .route("/entries/{id}/alternatives", get(entry_alternatives))
        .route("/entries/{id}/swap", post(entry_swap))
        .route("/shopping", get(shopping))
        .route("/carry", post(carry))
        .route("/routines", get(routine_list).post(routine_create))
        .route("/routines/{id}", patch(routine_update).delete(routine_delete))
        .route("/habits", get(habit_list).post(habit_create))
        .route("/habits/{id}", patch(habit_update).delete(habit_delete))
        .route("/habits/{id}/toggle", post(habit_toggle))
        .route("/days/{date}", put(day_put))
        .route("/nudge", get(nudge))
        .route("/prefs", get(prefs_get).put(prefs_put))
        .route("/profile", get(profile_get).put(profile_put))
        .route("/catalog", get(catalog_list))
        .route("/catalog/{key}", post(catalog_apply))
        .route("/targets", get(targets_get).put(targets_put))
        .route("/foods", get(|State(a): Ctx| lib_list(a, "foods")).post(|State(a): Ctx, Json(b): Body_| lib_create(a, "foods", b)))
        .route("/foods/starter", post(|State(a): Ctx, Query(q): Query<HashMap<String, String>>| lib_starter(a, "foods", q)))
        .route("/foods/{id}", patch(|State(a): Ctx, Path(id): Path<i64>, Json(b): Body_| lib_update(a, "foods", id, b)).delete(|State(a): Ctx, Path(id): Path<i64>| lib_delete(a, "foods", id)))
        .route("/workouts", get(|State(a): Ctx| lib_list(a, "workouts")).post(|State(a): Ctx, Json(b): Body_| lib_create(a, "workouts", b)))
        .route("/workouts/starter", post(|State(a): Ctx, Query(q): Query<HashMap<String, String>>| lib_starter(a, "workouts", q)))
        .route("/workouts/{id}", patch(|State(a): Ctx, Path(id): Path<i64>, Json(b): Body_| lib_update(a, "workouts", id, b)).delete(|State(a): Ctx, Path(id): Path<i64>| lib_delete(a, "workouts", id)))
        .route("/workouts/{id}/last", get(workout_last))
        .route("/plans", get(plan_list).post(plan_create))
        .route("/plans/{id}", patch(plan_update).delete(plan_delete))
        .route("/plans/{id}/items", post(item_create))
        .route("/plans/{id}/fit", post(plan_fit))
        .route("/plan-items/{id}", axum::routing::delete(item_delete))
        .fallback(|| async { missing() })
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .route("/login", post(login));

    let router = Router::new()
        .route("/", get(|| async { asset("text/html; charset=utf-8", FRESH, include_str!("../web/index.html")) }))
        .route("/app.js", get(|| async { asset("text/javascript; charset=utf-8", FRESH, include_str!("../web/app.js")) }))
        .route("/es.js", get(|| async { asset("text/javascript; charset=utf-8", FRESH, include_str!("../web/es.js")) }))
        .route("/app.css", get(|| async { asset("text/css; charset=utf-8", FRESH, include_str!("../web/app.css")) }))
        .route("/sw.js", get(|| async { asset("text/javascript; charset=utf-8", FRESH, include_str!("../web/sw.js")) }))
        .route("/manifest.webmanifest", get(|| async { asset("application/manifest+json", FRESH, include_str!("../web/manifest.webmanifest")) }))
        .route("/icon.svg", get(|| async { asset("image/svg+xml", KEEP, include_str!("../web/icon.svg")) }))
        .route("/icon-192.png", get(|| async { asset("image/png", KEEP, &include_bytes!("../web/icon-192.png")[..]) }))
        .route("/icon-512.png", get(|| async { asset("image/png", KEEP, &include_bytes!("../web/icon-512.png")[..]) }))
        .route("/fonts/Geist.woff2", get(|| async { asset("font/woff2", KEEP, &include_bytes!("../web/fonts/Geist.woff2")[..]) }))
        .route("/health", get(|| async { "ok" }))
        .nest("/api", api)
        .layer(middleware::from_fn(secure_headers))
        .with_state(app.clone());

    let bind = env("RUMBO_BIND", "127.0.0.1:5070");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    rt.block_on(async move {
        let keeper = app.clone();
        tokio::spawn(async move {
            loop {
                let a = keeper.clone();
                let _ = tokio::task::spawn_blocking(move || backup(&a)).await;
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            }
        });
        let listener = tokio::net::TcpListener::bind(&bind).await.unwrap_or_else(|e| panic!("cannot listen on {bind}: {e}"));
        println!("rumbo is listening on http://{bind}");
        let stop = async {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal");
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
        };
        axum::serve(listener, router).with_graceful_shutdown(stop).await.expect("server");
    });
}
