//! Command-line client for a running Rumbo server. Made for agents: short commands, short answers.
//! Reads RUMBO_URL (default http://127.0.0.1:5070) and RUMBO_KEY.

use crate::db;
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Map, Value};

const HELP: &str = r#"rumbo: personal planner (days, food, training, habits)

READ
  today | day [DATE]            plan of one day, as text
  week [DATE]                   plan of the week (Monday to Sunday) that holds DATE
  next [N]                      plan of the next N days from today (default 3)
  routines                      the weekly routine
  habits                        habits, with ids
  stats [--days N]              numbers for the last N days (default 30)
  foods                         saved meal options, with ids, kcal and macros
  workouts                      saved workouts, with ids and exercises
  plans                         meal and training plans with their items
  targets                       daily food targets
  catalog                       ready-made meal and training plans; the ones that fit the profile are marked
  catalog show KEY              one ready-made plan, day by day
  profile                       what the app knows about the user (goal, body, training days, diet)
  alternatives ENTRY_ID         other meal options for a planned meal, with the portion that keeps its calories
  shopping [--days N] [--date DATE]   ingredients of the meals planned and not eaten in the next N days (7), added up
  nudge morning|evening         the morning plan or the evening check-in as a short message

WRITE
  add KIND "TITLE" [fields]     KIND: task | event | meal | training
  edit ID [fields]              change an entry
  done ID... | undo ID...       tick or untick entries
  move ID DATE                  move an entry to another day
  rm ID...                      delete entries
  carry [DATE]                  move unfinished one-off tasks of earlier days to DATE (today)
  routine add KIND "TITLE" --days 1,3,5 [fields]    1 = Monday ... 7 = Sunday
  routine edit ID [fields] | routine rm ID | routine pause ID | routine resume ID
  habit add "NAME" [--emoji X] | habit rm ID
  habit check ID [--date DATE] | habit uncheck ID [--date DATE]
  eat FOOD_ID|"TITLE" [--slot S] [--servings N] [--date DATE] [--kcal N ...]
                                log something eaten (saved as done). FOOD_ID comes from: foods
  add meal --food ID [--servings N] [--slot S] [--date DATE]       plan a saved meal
  add training --workout ID [--date DATE] [--start HH:MM]          plan a saved workout
  food add "NAME" [--slot S] --kcal N --protein G --carbs G --fat G [--notes INGREDIENTS]
  food edit ID [fields] | food rm ID | food starter      (starter adds the 84 built-in meals; food starter --refresh 1
                                           also resets built-in meals already saved to the built-in amounts and calories)
  workout add "NAME" [--type strength|cardio|mobility|sport] [--duration MIN] [--intensity I] [--exercises "Squat 3x8\nBench 3x8"]
  workout edit ID [fields] | workout rm ID | workout starter | workout last ID
  targets --kcal N --protein G --carbs G --fat G         set daily targets ("" clears one)
  catalog add KEY [--use 1]                copy a ready-made plan into the user's plans (adds the meals or
                                           workouts it needs); --use 1 also puts it in use
  profile --goal lose|maintain|gain --sex m|f --age N --height CM --weight KG --activity 1.2-1.9
          --train-days N --place gym|home --equipment TEXT --diet any|vegetarian|pescatarian --avoid TEXT --notes TEXT
  lang en|es                               language of the app's ready-made content and Telegram messages
  plan add meal|training "NAME"            a new weekly plan (starts switched off)
  swap ENTRY_ID FOOD_ID [--servings N] [--always 1]      replace a planned meal with another option; without --servings the
                                           portion keeps the calories; --always 1 changes the plan too (every week)
  plan item PLAN_ID --day 1-7 --food ID --slot S [--servings 0.25-4]   add a meal to a plan day
  plan fit PLAN_ID [--kcal N]              set the portions of a meal plan so every day adds up to N kcal (default: the
                                           daily target); amounts in grams are rewritten to match
  plan item PLAN_ID --day 1-7 --workout ID [--start HH:MM]
  plan unitem ITEM_ID | plan rename ID "NAME" | plan rm ID
  plan use ID | plan stop ID               the plan in use fills every week by itself
  log [--date DATE] [--sleep H] [--mood 1-5] [--weight KG] [--water GLASSES] [--note TEXT]

FIELDS
  --date DATE  --start HH:MM  --end HH:MM  --notes TEXT  --priority 0-2
  meals:    --slot breakfast|lunch|snack|dinner  --kcal N  --protein GRAMS  --carbs GRAMS  --fat GRAMS
  training: --duration MINUTES  --intensity easy|medium|hard
  An empty value clears a field: --start ""

DATE is YYYY-MM-DD, today, tomorrow, yesterday, +N, -N, or a weekday (mon ... sun = the next one).
Add --json to any read command for the raw data.
  api METHOD PATH [JSON]        raw request, for anything not covered above
  health                        exit 0 when the server answers
"#;

struct Client {
    url: String,
    key: String,
}

impl Client {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<String, String> {
        let req = ureq::request(method, &format!("{}{path}", self.url))
            .timeout(std::time::Duration::from_secs(20))
            .set("Authorization", &format!("Bearer {}", self.key));
        let res = match body {
            Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
            None => req.call(),
        };
        match res {
            Ok(r) => r.into_string().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(code, r)) => {
                let text = r.into_string().unwrap_or_default();
                let msg = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or(text);
                Err(format!("{code}: {msg}"))
            }
            Err(e) => Err(format!("cannot reach the server: {e}")),
        }
    }
    fn json(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        serde_json::from_str(&self.call(method, path, body)?).map_err(|e| e.to_string())
    }
}

fn tz() -> chrono_tz::Tz {
    std::env::var("RUMBO_TZ").ok().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::Europe::Madrid)
}

fn date(s: &str) -> Result<String, String> {
    let today = db::today(tz());
    let lower = s.to_lowercase();
    let d: Option<NaiveDate> = match lower.as_str() {
        "today" => Some(today),
        "tomorrow" => Some(today + Duration::days(1)),
        "yesterday" => Some(today - Duration::days(1)),
        x if x.starts_with('+') || (x.starts_with('-') && x.len() <= 4) => x.parse::<i64>().ok().map(|n| today + Duration::days(n)),
        x => match ["mon", "tue", "wed", "thu", "fri", "sat", "sun"].iter().position(|w| x.starts_with(w) && x.len() <= 9) {
            Some(i) => {
                let ahead = (i as i64 - today.weekday().num_days_from_monday() as i64).rem_euclid(7);
                Some(today + Duration::days(ahead))
            }
            None => db::parse_date(x),
        },
    };
    d.map(|d| d.to_string()).ok_or(format!("not a date: {s}"))
}

/// Splits arguments into plain words and `--name value` fields.
fn split(args: &[String]) -> Result<(Vec<String>, Map<String, Value>, bool), String> {
    let (mut words, mut fields, mut raw) = (Vec::new(), Map::new(), false);
    let mut i = 0;
    while i < args.len() {
        match args[i].strip_prefix("--") {
            Some("json") => raw = true,
            Some(name) => {
                let v = args.get(i + 1).ok_or(format!("--{name} needs a value"))?;
                let (key, val) = match name {
                    "date" | "start_date" => (name, json!(date(v)?)),
                    "days" => ("weekdays", json!(v)),
                    "day" => ("weekday", json!(v)),
                    "food" => ("food_id", json!(v)),
                    "workout" => ("workout_id", json!(v)),
                    "exercises" => ("exercises", json!(v.replace("\\n", "\n"))),
                    "note" => ("note", json!(v)),
                    _ => (name, json!(v)),
                };
                fields.insert(key.replace('-', "_"), val);
                i += 1;
            }
            None => words.push(args[i].clone()),
        }
        i += 1;
    }
    Ok((words, fields, raw))
}

fn id(words: &[String], at: usize) -> Result<i64, String> {
    words.get(at).and_then(|w| w.trim_start_matches('#').parse().ok()).ok_or("an id (a number) is needed".into())
}

fn show(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn entry_text(e: &Value) -> String {
    let time = e["start"].as_str().map(|t| format!(" {t}")).unwrap_or_default();
    format!("#{} {}{} {}: {}", e["id"], e["date"].as_str().unwrap_or(""), time, e["kind"].as_str().unwrap_or(""), e["title"].as_str().unwrap_or(""))
}

fn routine_text(r: &Value) -> String {
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let days: Vec<&str> = r["weekdays"].as_str().unwrap_or("").split(',').filter_map(|d| d.parse::<usize>().ok()).filter_map(|d| names.get(d - 1).copied()).collect();
    let time = r["start"].as_str().map(|t| format!(" {t}")).unwrap_or_default();
    let paused = if r["active"] == 0 { " (paused)" } else { "" };
    format!("#{} {}{} {}: {}{}", r["id"], days.join(" "), time, r["kind"].as_str().unwrap_or(""), r["title"].as_str().unwrap_or(""), paused)
}

fn macros(v: &Value) -> String {
    let mut m = Vec::new();
    for (k, unit) in [("kcal", " kcal"), ("protein", " g protein"), ("carbs", " g carbs"), ("fat", " g fat")] {
        if let Some(n) = v[k].as_i64() {
            m.push(format!("{n}{unit}"));
        }
    }
    m.join(", ")
}

fn food_text(f: &Value) -> String {
    let slot = f["slot"].as_str().map(|s| format!(" [{s}]")).unwrap_or_default();
    format!("#{} {}{slot}: {}", f["id"], f["name"].as_str().unwrap_or(""), macros(f))
}

fn workout_text(w: &Value) -> String {
    let mut meta: Vec<String> = Vec::new();
    for k in ["type", "intensity"] {
        if let Some(x) = w[k].as_str() {
            meta.push(x.into());
        }
    }
    if let Some(n) = w["duration"].as_i64() {
        meta.push(format!("{n} min"));
    }
    let ex = w["exercises"].as_str().unwrap_or("").replace('\n', "; ");
    format!("#{} {} ({}){}", w["id"], w["name"].as_str().unwrap_or(""), meta.join(", "), if ex.is_empty() { String::new() } else { format!(": {ex}") })
}

fn plan_text(p: &Value) -> String {
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let mut out = format!("#{} {} plan: {}{}\n", p["id"], p["kind"].as_str().unwrap_or(""), p["name"].as_str().unwrap_or(""), if p["active"] == 1 { " (IN USE)" } else { "" });
    let empty = vec![];
    let items = p["items"].as_array().unwrap_or(&empty);
    if items.is_empty() {
        out += "  no items yet\n";
    }
    for (d, name) in names.iter().enumerate() {
        let day: Vec<&Value> = items.iter().filter(|i| i["weekday"] == (d as i64 + 1)).collect();
        if day.is_empty() {
            continue;
        }
        let kcal: i64 = day.iter().map(|i| i["kcal"].as_i64().unwrap_or(0)).sum();
        out += &format!("  {name}{}\n", if kcal > 0 { format!(" ({kcal} kcal)") } else { String::new() });
        for i in day {
            let slot = i["slot"].as_str().or(i["start"].as_str()).map(|s| format!("{s}: ")).unwrap_or_default();
            let portion = match i["servings"].as_f64() {
                Some(f) if (f - 1.0).abs() > 0.01 => format!(" x{f}"),
                _ => String::new(),
            };
            let kcal = i["kcal"].as_i64().map(|k| format!(" ({k} kcal)")).unwrap_or_default();
            out += &format!("    item #{} {slot}{}{portion}{kcal}\n", i["id"], i["name"].as_str().unwrap_or(""));
        }
    }
    out
}

fn each(c: &Client, words: &[String], f: impl Fn(i64) -> Result<String, String>) -> Result<String, String> {
    if words.len() < 2 {
        return Err("an id (a number) is needed".into());
    }
    let _ = c;
    (1..words.len()).map(|i| f(id(words, i)?)).collect::<Result<Vec<_>, _>>().map(|v| v.join("\n"))
}

fn command(c: &Client, args: &[String]) -> Result<String, String> {
    let (words, mut fields, raw) = split(args)?;
    let word = |i: usize| words.get(i).map(String::as_str).unwrap_or("");
    let today = db::today(tz());
    let plan = |from: String, days: i64| -> Result<String, String> {
        if raw {
            let to = db::parse_date(&from).unwrap() + Duration::days(days - 1);
            c.json("GET", &format!("/api/range?from={from}&to={to}"), None).map(|v| show(&v))
        } else {
            c.call("GET", &format!("/api/brief?date={from}&days={days}"), None)
        }
    };
    match word(0) {
        "today" => plan(today.to_string(), 1),
        "day" => plan(date(if word(1).is_empty() { "today" } else { word(1) })?, 1),
        "week" => {
            let d = db::parse_date(&date(if word(1).is_empty() { "today" } else { word(1) })?).unwrap();
            plan((d - Duration::days(d.weekday().num_days_from_monday() as i64)).to_string(), 7)
        }
        "next" => plan(today.to_string(), word(1).parse::<i64>().unwrap_or(3).clamp(1, 31)),
        "stats" => {
            let days = fields.get("weekdays").and_then(Value::as_str).unwrap_or("30").to_string();
            let v = c.json("GET", &format!("/api/stats?days={days}"), None)?;
            if raw {
                return Ok(show(&v));
            }
            let empty = vec![];
            let d = v["days"].as_array().unwrap_or(&empty);
            let sum = |k: &str| d.iter().map(|x| x[k].as_i64().unwrap_or(0)).sum::<i64>();
            let (total, done) = (sum("total"), sum("done"));
            let mut out = format!(
                "{} to {}\nDone: {done}/{total} ({}%)\nTraining: {} sessions, {} min\n",
                v["from"].as_str().unwrap_or(""),
                v["to"].as_str().unwrap_or(""),
                if total > 0 { done * 100 / total } else { 0 },
                sum("train_n"),
                sum("train_min")
            );
            let logs = v["logs"].as_array().unwrap_or(&empty);
            let avg = |k: &str| {
                let xs: Vec<f64> = logs.iter().filter_map(|l| l[k].as_f64()).collect();
                if xs.is_empty() { None } else { Some(xs.iter().sum::<f64>() / xs.len() as f64) }
            };
            if let Some(x) = avg("sleep") {
                out += &format!("Sleep: {x:.1} h average\n");
            }
            if let Some(x) = avg("mood") {
                out += &format!("Mood: {x:.1}/5 average\n");
            }
            if let (Some(a), Some(b)) = (logs.iter().find_map(|l| l["weight"].as_f64()), logs.iter().rev().find_map(|l| l["weight"].as_f64())) {
                out += &format!("Weight: {a} kg to {b} kg\n");
            }
            for h in v["habits"].as_array().unwrap_or(&empty) {
                out += &format!("Habit #{} {}: {} days, streak {}\n", h["id"], h["name"].as_str().unwrap_or(""), h["count"], h["streak"]);
            }
            Ok(out)
        }
        "add" => {
            fields.insert("kind".into(), json!(word(1)));
            if words.len() > 2 || !(fields.contains_key("food_id") || fields.contains_key("workout_id")) {
                fields.insert("title".into(), json!(words[2.min(words.len())..].join(" ")));
            }
            c.json("POST", "/api/entries", Some(&Value::Object(fields))).map(|e| format!("added {}", entry_text(&e)))
        }
        "edit" => {
            if let Some(t) = fields.remove("name") {
                fields.insert("title".into(), t);
            }
            c.json("PATCH", &format!("/api/entries/{}", id(&words, 1)?), Some(&Value::Object(fields))).map(|e| format!("saved {}", entry_text(&e)))
        }
        "done" | "undo" => each(c, &words, |i| {
            c.json("PATCH", &format!("/api/entries/{i}"), Some(&json!({ "done": word(0) == "done" }))).map(|e| format!("{} {}", if word(0) == "done" { "done" } else { "open again" }, entry_text(&e)))
        }),
        "move" => c
            .json("PATCH", &format!("/api/entries/{}", id(&words, 1)?), Some(&json!({ "date": date(word(2))? })))
            .map(|e| format!("moved {}", entry_text(&e))),
        "rm" => each(c, &words, |i| c.call("DELETE", &format!("/api/entries/{i}"), None).map(|_| format!("deleted #{i}"))),
        "carry" => {
            let to = date(if word(1).is_empty() { "today" } else { word(1) })?;
            c.json("POST", "/api/carry", Some(&json!({ "to": to }))).map(|v| format!("moved {} unfinished tasks to {to}", v["moved"]))
        }
        "routines" => {
            let v = c.json("GET", "/api/routines", None)?;
            if raw {
                return Ok(show(&v));
            }
            let list: Vec<String> = v.as_array().map(|a| a.iter().map(routine_text).collect()).unwrap_or_default();
            Ok(if list.is_empty() { "no routine yet".into() } else { list.join("\n") })
        }
        "routine" => match word(1) {
            "add" => {
                fields.insert("kind".into(), json!(word(2)));
                fields.insert("title".into(), json!(words[3.min(words.len())..].join(" ")));
                c.json("POST", "/api/routines", Some(&Value::Object(fields))).map(|r| format!("added {}", routine_text(&r)))
            }
            "edit" => c.json("PATCH", &format!("/api/routines/{}", id(&words, 2)?), Some(&Value::Object(fields))).map(|r| format!("saved {}", routine_text(&r))),
            "pause" | "resume" => c
                .json("PATCH", &format!("/api/routines/{}", id(&words, 2)?), Some(&json!({ "active": word(1) == "resume" })))
                .map(|r| format!("saved {}", routine_text(&r))),
            "rm" => c.call("DELETE", &format!("/api/routines/{}", id(&words, 2)?), None).map(|_| "deleted".into()),
            _ => Err("use: routine add | edit | pause | resume | rm".into()),
        },
        "habits" => {
            let v = c.json("GET", "/api/habits", None)?;
            if raw {
                return Ok(show(&v));
            }
            let list: Vec<String> = v.as_array().map(|a| a.iter().map(|h| format!("#{} {} {}", h["id"], h["emoji"].as_str().unwrap_or(""), h["name"].as_str().unwrap_or(""))).collect()).unwrap_or_default();
            Ok(if list.is_empty() { "no habits yet".into() } else { list.join("\n") })
        }
        "habit" => match word(1) {
            "add" => {
                fields.insert("name".into(), json!(words[2.min(words.len())..].join(" ")));
                c.json("POST", "/api/habits", Some(&Value::Object(fields))).map(|h| format!("added habit #{} {}", h["id"], h["name"].as_str().unwrap_or("")))
            }
            "check" | "uncheck" => {
                fields.insert("on".into(), json!(word(1) == "check"));
                c.json("POST", &format!("/api/habits/{}/toggle", id(&words, 2)?), Some(&Value::Object(fields)))
                    .map(|v| format!("habit #{} {} on {}", v["habit_id"], if v["on"] == true { "ticked" } else { "unticked" }, v["date"].as_str().unwrap_or("")))
            }
            "rm" => c.call("DELETE", &format!("/api/habits/{}", id(&words, 2)?), None).map(|_| "deleted".into()),
            _ => Err("use: habit add | check | uncheck | rm".into()),
        },
        "log" => {
            let d = fields.remove("date").and_then(|v| v.as_str().map(str::to_string)).unwrap_or(today.to_string());
            if let Some(n) = fields.remove("notes") {
                fields.insert("note".into(), n);
            }
            if fields.is_empty() {
                return Err("give at least one of --sleep --mood --weight --water --note".into());
            }
            c.json("PUT", &format!("/api/days/{d}"), Some(&Value::Object(fields))).map(|v| format!("saved log for {d}: {v}"))
        }
        "eat" => {
            if words.len() < 2 {
                return Err("say what was eaten: a meal option id (see: foods) or a title".into());
            }
            match word(1).trim_start_matches('#').parse::<i64>() {
                Ok(n) if words.len() == 2 => fields.insert("food_id".into(), json!(n)),
                _ => fields.insert("title".into(), json!(words[1..].join(" "))),
            };
            fields.insert("kind".into(), json!("meal"));
            fields.insert("done".into(), json!(true));
            c.json("POST", "/api/entries", Some(&Value::Object(fields))).map(|e| format!("logged {} ({})", entry_text(&e), macros(&e)))
        }
        "foods" | "workouts" | "plans" => {
            let v = c.json("GET", &format!("/api/{}", word(0)), None)?;
            if raw {
                return Ok(show(&v));
            }
            let f = match word(0) {
                "foods" => food_text,
                "workouts" => workout_text,
                _ => plan_text,
            };
            let list: Vec<String> = v.as_array().map(|a| a.iter().map(f).collect()).unwrap_or_default();
            Ok(if list.is_empty() { format!("no {} yet", word(0)) } else { list.join("\n") })
        }
        "food" | "workout" => {
            let path = format!("/api/{}s", word(0));
            let text = if word(0) == "food" { food_text } else { workout_text };
            match word(1) {
                "add" => {
                    fields.insert("name".into(), json!(words[2.min(words.len())..].join(" ")));
                    c.json("POST", &path, Some(&Value::Object(fields))).map(|v| format!("added {}", text(&v)))
                }
                "edit" => c.json("PATCH", &format!("{path}/{}", id(&words, 2)?), Some(&Value::Object(fields))).map(|v| format!("saved {}", text(&v))),
                "rm" => c.call("DELETE", &format!("{path}/{}", id(&words, 2)?), None).map(|_| "deleted".into()),
                "starter" => c
                    .json("POST", &format!("{path}/starter{}", if fields.get("refresh").is_some_and(|v| v == "1") { "?refresh=1" } else { "" }), None)
                    .map(|v| format!("added {} starter {}s{}", v["added"], word(0), if v["updated"].as_i64().unwrap_or(0) > 0 { format!(", brought {} back to the built-in amounts", v["updated"]) } else { String::new() })),
                "last" if word(0) == "workout" => c.json("GET", &format!("{path}/{}/last", id(&words, 2)?), None).map(|v| {
                    if v.is_null() { "never done yet".into() } else { format!("last done {}: {}", v["date"].as_str().unwrap_or(""), v["notes"].as_str().unwrap_or("").replace('\n', "; ")) }
                }),
                _ => Err(format!("use: {0} add | edit | rm | starter", word(0))),
            }
        }
        "targets" => {
            let v = if fields.is_empty() { c.json("GET", "/api/targets", None)? } else { c.json("PUT", "/api/targets", Some(&Value::Object(fields)))? };
            let m = macros(&v);
            Ok(if m.is_empty() { "no daily targets set".into() } else { format!("daily targets: {m}") })
        }
        "plan" => match word(1) {
            "add" => c
                .json("POST", "/api/plans", Some(&json!({ "kind": word(2), "name": words[3.min(words.len())..].join(" ") })))
                .map(|p| format!("added {}", plan_text(&p))),
            "item" => c.json("POST", &format!("/api/plans/{}/items", id(&words, 2)?), Some(&Value::Object(fields))).map(|p| plan_text(&p)),
            "unitem" => c.json("DELETE", &format!("/api/plan-items/{}", id(&words, 2)?), None).map(|p| plan_text(&p)),
            "rename" => c
                .json("PATCH", &format!("/api/plans/{}", id(&words, 2)?), Some(&json!({ "name": words[3.min(words.len())..].join(" ") })))
                .map(|p| plan_text(&p)),
            "use" | "stop" => c
                .json("PATCH", &format!("/api/plans/{}", id(&words, 2)?), Some(&json!({ "active": word(1) == "use" })))
                .map(|p| plan_text(&p)),
            "fit" => c
                .json("POST", &format!("/api/plans/{}/fit", id(&words, 2)?), Some(&Value::Object(fields)))
                .map(|p| format!("portions fitted: the days now average {} kcal\n{}", p["average_kcal"], plan_text(&p))),
            "rm" => c.call("DELETE", &format!("/api/plans/{}", id(&words, 2)?), None).map(|_| "deleted".into()),
            _ => Err("use: plan add | item | unitem | rename | fit | use | stop | rm".into()),
        },
        "alternatives" => {
            let v = c.json("GET", &format!("/api/entries/{}/alternatives", id(&words, 1)?), None)?;
            if raw {
                return Ok(show(&v));
            }
            let empty = vec![];
            let lines: Vec<String> = v.as_array().unwrap_or(&empty).iter().take(15).map(|f| {
                format!("food #{} {} x{}: {}\n    {}", f["id"], f["name"].as_str().unwrap_or(""), f["servings"], macros(f), f["notes"].as_str().unwrap_or(""))
            }).collect();
            Ok(if lines.is_empty() { "no other meal options for that time of day (add some with: food starter)".into() } else { lines.join("\n") + "\nSwap with: swap ENTRY_ID FOOD_ID" })
        }
        "swap" => {
            let mut body = fields.clone();
            body.insert("food_id".into(), json!(id(&words, 2)?));
            c.json("POST", &format!("/api/entries/{}/swap", id(&words, 1)?), Some(&Value::Object(body))).map(|e| format!("swapped: {}", entry_text(&e)))
        }
        "shopping" => {
            let days = fields.get("weekdays").and_then(Value::as_str).unwrap_or("7");
            let from = fields.get("date").and_then(Value::as_str).map(|d| format!("&from={d}")).unwrap_or_default();
            let v = c.json("GET", &format!("/api/shopping?days={days}{from}"), None)?;
            if raw {
                return Ok(show(&v));
            }
            let empty = vec![];
            let lines: Vec<&str> = v["items"].as_array().unwrap_or(&empty).iter().filter_map(|i| i["text"].as_str()).collect();
            Ok(if lines.is_empty() { "nothing to buy: no meals with ingredients are planned in those days".into() } else { format!("To buy for {} to {}:\n{}", v["from"].as_str().unwrap_or(""), v["to"].as_str().unwrap_or(""), lines.join("\n")) })
        }
        "catalog" => {
            let day_names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            let head = |p: &Value| {
                let size = if p["kind"] == "meal" { format!("about {} kcal and {} g protein a day", p["kcal"], p["protein"]) } else { format!("{} active days a week", p["sessions"]) };
                format!("{} [{}] {}: {size}{}\n    {}", p["key"].as_str().unwrap_or(""), p["kind"].as_str().unwrap_or(""), p["name"].as_str().unwrap_or(""), if p["recommended"] == true { "  << fits the profile" } else { "" }, p["about"].as_str().unwrap_or(""))
            };
            if word(1) == "add" {
                let body = json!({ "use": fields.get("use").cloned().unwrap_or(json!(false)) });
                return c.json("POST", &format!("/api/catalog/{}", word(2)), Some(&body)).map(|p| format!("added {}", plan_text(&p)));
            }
            let v = c.json("GET", "/api/catalog", None)?;
            if raw {
                return Ok(show(&v));
            }
            let empty = vec![];
            let all = v.as_array().unwrap_or(&empty);
            if word(1) == "show" {
                let p = all.iter().find(|p| p["key"] == word(2)).ok_or("no ready-made plan with that key (see: catalog)")?;
                let mut out = head(p) + "\n";
                for (i, d) in p["days"].as_array().unwrap_or(&empty).iter().enumerate() {
                    let items: Vec<String> = d.as_array().unwrap_or(&empty).iter().map(|x| match x["slot"].as_str() {
                        Some(slot) => format!("{slot}: {} ({} kcal)", x["name"].as_str().unwrap_or(""), x["kcal"]),
                        None => format!("{} ({} min)", x["name"].as_str().unwrap_or(""), x["duration"]),
                    }).collect();
                    out += &format!("  {}: {}\n", day_names[i], if items.is_empty() { "rest".into() } else { items.join("; ") });
                }
                return Ok(out);
            }
            Ok(all.iter().map(head).collect::<Vec<_>>().join("\n") + "\nCopy one with: catalog add KEY --use 1")
        }
        "profile" => {
            let v = if fields.is_empty() { c.json("GET", "/api/profile", None)? } else { c.json("PUT", "/api/profile", Some(&Value::Object(fields)))? };
            let set: Vec<String> = v.as_object().map(|m| m.iter().filter(|(_, x)| !x.is_null()).map(|(k, x)| format!("{k}: {}", x.as_str().map(str::to_string).unwrap_or(x.to_string()))).collect()).unwrap_or_default();
            Ok(if set.is_empty() { "the profile is empty: ask for goal, sex, age, height, weight, training days, gym or home, and diet".into() } else { set.join("\n") })
        }
        "lang" => {
            let v = if word(1).is_empty() { c.json("GET", "/api/prefs", None)? } else { c.json("PUT", "/api/prefs", Some(&json!({ "lang": word(1) })))? };
            Ok(format!("language: {}", v["lang"].as_str().unwrap_or("en (default)")))
        }
        "nudge" => c.call("GET", &format!("/api/nudge?when={}", if word(1).is_empty() { "morning" } else { word(1) }), None),
        "api" => {
            let body = match words.get(3) {
                Some(b) => Some(serde_json::from_str::<Value>(b).map_err(|e| format!("the body is not JSON: {e}"))?),
                None => None,
            };
            c.call(&word(1).to_uppercase(), word(2), body.as_ref())
        }
        "health" => c.call("GET", "/health", None),
        _ => Err(format!("unknown command: {}\n\n{HELP}", word(0))),
    }
}

pub fn run(args: &[String]) -> i32 {
    if args.is_empty() || matches!(args[0].as_str(), "help" | "--help" | "-h") {
        print!("{HELP}");
        return 0;
    }
    let c = Client {
        url: std::env::var("RUMBO_URL").unwrap_or_else(|_| "http://127.0.0.1:5070".into()).trim_end_matches('/').to_string(),
        key: std::env::var("RUMBO_KEY").unwrap_or_default().trim().to_string(),
    };
    match command(&c, args) {
        Ok(out) => {
            println!("{}", out.trim_end());
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}
