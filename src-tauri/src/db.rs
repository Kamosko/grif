use rusqlite::{params, types::ValueRef, Connection};
use serde_json::{json, Map, Value};
use std::{path::Path, sync::atomic::{AtomicBool, Ordering}};

pub type Res<T> = Result<T, String>;

/// Jazyk hlásení. Je jeden pre celú appku, nastavuje sa pri štarte a v Nastaveniach.
static EN: AtomicBool = AtomicBool::new(false);

pub fn set_lang(v: &str) {
    EN.store(v == "en", Ordering::Relaxed);
}

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

pub fn tr<'a>(sk: &'a str, english: &'a str) -> &'a str {
    if en() { english } else { sk }
}

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn open(dir: &Path) -> Res<Connection> {
    std::fs::create_dir_all(dir).map_err(err)?;
    let file = dir.join("grif.db");
    let c = Connection::open(&file).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).map_err(err)?;
    }
    init(&c)?;
    Ok(c)
}

pub fn init(c: &Connection) -> Res<()> {
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS days(date TEXT PRIMARY KEY, hrv INT, hrv_low INT, hrv_high INT, rhr INT, sleep INT, sleep_score INT, bb_min INT, bb_max INT, stress INT);
        CREATE TABLE IF NOT EXISTS activities(id INTEGER PRIMARY KEY, start TEXT NOT NULL, type TEXT, name TEXT, distance REAL, duration REAL, avg_hr REAL, max_hr REAL, load REAL, effect REAL, zones TEXT, hr TEXT,
            pending INT NOT NULL DEFAULT 0, attempts INT NOT NULL DEFAULT 0, verdict TEXT, why TEXT, next TEXT, feel TEXT);
        CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY, ts TEXT NOT NULL, role TEXT NOT NULL, text TEXT NOT NULL, activity_id INT);
        CREATE TABLE IF NOT EXISTS facts(id INTEGER PRIMARY KEY, created TEXT NOT NULL, text TEXT NOT NULL UNIQUE);
        CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
    .map_err(err)?;
    for col in ["deep", "light", "rem", "awake"] {
        if c.prepare(&format!("SELECT {col} FROM days")).is_err() {
            c.execute_batch(&format!("ALTER TABLE days ADD COLUMN {col} INT")).map_err(err)?;
        }
    }
    for col in ["workout", "more", "route"] {
        if c.prepare(&format!("SELECT {col} FROM activities")).is_err() {
            c.execute_batch(&format!("ALTER TABLE activities ADD COLUMN {col} TEXT")).map_err(err)?;
        }
    }
    Ok(())
}

/// Tepové zóny nastavené v Garmine; bežecké majú prednosť pred všeobecnými.
pub fn zones(c: &Connection) -> Value {
    let all: Vec<Value> = get(c, "zones").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let Some(z) = all.iter().find(|z| z["sport"] == "RUNNING").or(all.iter().find(|z| z["sport"] == "DEFAULT")).or(all.first()) else { return Value::Null };
    let f: Vec<i64> = (1..=5).filter_map(|i| z[format!("zone{i}Floor")].as_i64()).collect();
    let max = z["maxHeartRateUsed"].as_i64();
    if f.len() < 5 {
        return Value::Null;
    }
    let list: Vec<Value> = (0..5).map(|i| json!({"from": f[i], "to": if i < 4 { Some(f[i + 1] - 1) } else { max.filter(|m| *m >= f[4]) }})).collect();
    json!({"list": list, "max": max, "rest": z["restingHeartRateUsed"], "threshold": z["lactateThresholdHeartRateUsed"], "method": z["trainingMethod"], "running": z["sport"] == "RUNNING"})
}

/// Kroky predpísaného tréningu slovami; Garmin udáva tempo v m/s a tep ako úder + 100 alebo percento maxima.
pub fn steps(v: &Value) -> Vec<String> {
    let pace = |ms: f64| {
        let s = (1000.0 / ms).round() as i64;
        format!("{}:{:02}", s / 60, s % 60)
    };
    let bpm = |x: f64| if x > 100.0 { format!("{:.0}", x - 100.0) } else { format!("{x:.0} % {}", tr("maxima", "of max")) };
    v.as_array().into_iter().flatten().map(|s| {
        let (n, kind) = (s["durationValue"].as_f64().unwrap_or(0.0), s["durationType"].as_str().unwrap_or(""));
        let (target, lo, hi) = (s["targetValue"].as_f64().unwrap_or(0.0), s["targetValueLow"].as_f64(), s["targetValueHigh"].as_f64());
        if kind == "REPEAT_UNTIL_STEPS_CMPLT" {
            let from = n as i64 + 1;
            return if en() { format!("repeat from step {from}, {target:.0}× in total") } else { format!("kroky od {from}. opakovať, spolu {target:.0}×") };
        }
        let what = match s["intensity"].as_str().unwrap_or("") { "WARMUP" => tr("rozcvička", "warm-up"), "COOLDOWN" => tr("vyklusanie", "cool-down"), "REST" | "RECOVERY" => tr("oddych", "rest"), _ => tr("beh", "run") };
        let what = s["exerciseName"].as_str().or(s["name"].as_str()).unwrap_or(what);
        let long = match kind {
            "TIME" if n < 60.0 || n % 60.0 != 0.0 => format!(" {n:.0} s"),
            "TIME" => format!(" {:.0} min", n / 60.0),
            "DISTANCE" if n >= 1000.0 => format!(" {} km", n / 1000.0),
            "DISTANCE" => format!(" {n:.0} m"),
            "REPS" => format!(" {n:.0} {}", tr("opakovaní", "reps")),
            _ => String::new(),
        };
        let goal = match (s["targetType"].as_str().unwrap_or(""), lo, hi) {
            ("SPEED", Some(l), Some(h)) if target == 0.0 && l > 0.0 && h > 0.0 => format!(", {} {} {} {} /km", tr("tempo", "pace"), pace(h), tr("až", "to"), pace(l)),
            ("HEART_RATE", Some(l), Some(h)) if target == 0.0 => format!(", {} {} {} {}", tr("tep", "heart rate"), bpm(l), tr("až", "to"), bpm(h)),
            ("HEART_RATE", ..) if target > 0.0 => format!(", {} {target:.0}", tr("tep v zóne", "heart rate in zone")),
            _ => String::new(),
        };
        format!("{what}{long}{goal}")
    }).collect()
}

/// Osobný kľúč kalendár ani knižnicu tréningov nečíta, preto sa zoznam skladá z predpisov pri odcvičených aktivitách.
pub fn workouts(c: &Connection) -> Res<Vec<Value>> {
    let mut out: Vec<Value> = vec![];
    for r in rows(c, "SELECT start,workout FROM activities WHERE workout LIKE '[{%' ORDER BY start DESC", [])? {
        let list: Vec<Value> = serde_json::from_str(r["workout"].as_str().unwrap_or("[]")).unwrap_or_default();
        for w in list {
            let name = w["workoutName"].as_str().unwrap_or("").trim().to_string();
            if name.is_empty() {
                continue;
            }
            match out.iter_mut().find(|o| o["name"] == name.as_str()) {
                Some(o) => o["count"] = json!(o["count"].as_i64().unwrap_or(0) + 1),
                None => out.push(json!({"name":name,"last":r["start"],"count":1,"steps":steps(&w["steps"])})),
            }
        }
    }
    Ok(out)
}

pub fn rows(c: &Connection, sql: &str, p: impl rusqlite::Params) -> Res<Vec<Value>> {
    let mut st = c.prepare(sql).map_err(err)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let out = st
        .query_map(p, |r| {
            let mut m = Map::new();
            for (i, n) in names.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(x) => json!(x),
                    ValueRef::Real(x) => json!(x),
                    ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                    ValueRef::Blob(_) => Value::Null,
                };
                m.insert(n.clone(), v);
            }
            Ok(Value::Object(m))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(out)
}

pub fn get(c: &Connection, key: &str) -> Option<String> {
    c.query_row("SELECT value FROM settings WHERE key=?", [key], |r| r.get(0)).ok()
}

pub fn set(c: &Connection, key: &str, value: &str) -> Res<()> {
    c.execute("INSERT INTO settings VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", [key, value]).map(|_| ()).map_err(err)
}

pub fn say(c: &Connection, role: &str, text: &str, activity: Option<i64>) -> Res<()> {
    let ts = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    c.execute("INSERT INTO messages(ts,role,text,activity_id) VALUES(?,?,?,?)", params![ts, role, text, activity]).map(|_| ()).map_err(err)
}

pub fn store_hrv(c: &Connection, v: &Value) -> Res<()> {
    for x in v["hrvSummaries"].as_array().into_iter().flatten() {
        let Some(d) = x["calendarDate"].as_str() else { continue };
        c.execute(
            "INSERT INTO days(date,hrv,hrv_low,hrv_high) VALUES(?1,?2,?3,?4) ON CONFLICT(date) DO UPDATE SET hrv=?2,hrv_low=?3,hrv_high=?4",
            params![d, x["lastNightAvg"].as_i64(), x["baseline"]["balancedLow"].as_i64(), x["baseline"]["balancedUpper"].as_i64()],
        )
        .map_err(err)?;
    }
    Ok(())
}

pub fn store_sleep(c: &Connection, v: &Value) -> Res<()> {
    for x in v.as_array().into_iter().flatten() {
        let Some(d) = x["calendarDate"].as_str() else { continue };
        c.execute(
            "INSERT INTO days(date,sleep,sleep_score,deep,light,rem,awake) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(date) DO UPDATE SET sleep=?2,sleep_score=?3,deep=?4,light=?5,rem=?6,awake=?7",
            params![d, x["sleepTimeSeconds"].as_i64(), x["sleepScores"]["overall"]["value"].as_i64(), x["deepSleepSeconds"].as_i64(),
                x["lightSleepSeconds"].as_i64(), x["remSleepSeconds"].as_i64(), x["awakeSleepSeconds"].as_i64()],
        )
        .map_err(err)?;
    }
    Ok(())
}

pub fn store_summaries(c: &Connection, v: &Value) -> Res<()> {
    for x in v["data"].as_array().into_iter().flatten() {
        let Some(d) = x["calendarDate"].as_str() else { continue };
        c.execute(
            "INSERT INTO days(date,rhr,bb_min,bb_max,stress) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(date) DO UPDATE SET rhr=?2,bb_min=COALESCE(?3,bb_min),bb_max=COALESCE(?4,bb_max),stress=?5",
            params![d, x["heartRate"]["restingValue"].as_i64(), x["bodyBattery"]["minValue"].as_i64(), x["bodyBattery"]["maxValue"].as_i64(), x["stress"]["avgLevel"].as_i64()],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// Denné súhrny Body Battery pri niektorých hodinkách neobsahujú, preto sa rozsah ráta z priebehu dňa.
pub fn store_battery(c: &Connection, v: &Value) -> Res<()> {
    for x in v.as_array().into_iter().flatten() {
        let Some(d) = x["date"].as_str() else { continue };
        let level = x["bodyBatteryValueDescriptorDTOList"].as_array().into_iter().flatten()
            .find(|k| k["bodyBatteryValueDescriptorKey"].as_str().is_some_and(|s| s.to_lowercase().contains("level")))
            .and_then(|k| k["bodyBatteryValueDescriptorIndex"].as_u64()).unwrap_or(1) as usize;
        let vals: Vec<i64> = x["bodyBatteryValuesArray"].as_array().into_iter().flatten().filter_map(|p| p[level].as_i64()).filter(|n| (0..=100).contains(n)).collect();
        if let (Some(lo), Some(hi)) = (vals.iter().min(), vals.iter().max()) {
            c.execute("INSERT INTO days(date,bb_min,bb_max) VALUES(?1,?2,?3) ON CONFLICT(date) DO UPDATE SET bb_min=?2,bb_max=?3", params![d, lo, hi]).map_err(err)?;
        }
    }
    Ok(())
}

/// Z tréningu sa ukladajú len merania, nie poloha ani údaje o účte.
const MORE: [&str; 29] = ["calories", "steps", "elevationGain", "elevationLoss", "movingDuration", "maxSpeed", "avgGradeAdjustedSpeed", "averageRunningCadenceInStepsPerMinute", "maxRunningCadenceInStepsPerMinute",
    "avgStrideLength", "avgVerticalOscillation", "avgVerticalRatio", "avgGroundContactTime", "avgGroundContactBalance", "avgPower", "normPower", "aerobicTrainingEffect", "anaerobicTrainingEffect", "vO2MaxValue",
    "avgRespirationRate", "minTemperature", "maxTemperature", "waterEstimated", "differenceBodyBattery", "fastestSplit_1000", "fastestSplit_1609", "fastestSplit_5000", "fastestSplit_10000", "trainingEffectLabel"];

/// Uloží tréningy. Nové čakajú na stanovisko; pri prvom sťahovaní histórie len ten najnovší.
pub fn store_activities(c: &Connection, list: &[Value], first: bool) -> Res<()> {
    let newest = list.iter().filter_map(|x| x["startTimeLocal"].as_str()).max().unwrap_or("").to_string();
    for x in list {
        let (Some(id), Some(start)) = (x["activityId"].as_i64(), x["startTimeLocal"].as_str()) else { continue };
        let zones: Vec<f64> = (1..=5).map(|i| x[format!("hrTimeInZone_{i}")].as_f64().unwrap_or(0.0)).collect();
        let more: Map<String, Value> = MORE.iter().filter(|k| !x[**k].is_null()).map(|k| (k.to_string(), x[*k].clone())).collect();
        let pending = !first || start == newest;
        c.execute(
            "INSERT INTO activities(id,start,type,name,distance,duration,avg_hr,max_hr,load,effect,zones,pending,more) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET start=?2,type=?3,name=?4,distance=?5,duration=?6,avg_hr=?7,max_hr=?8,load=?9,effect=?10,zones=?11,more=?13",
            params![id, start, x["activityType"]["typeKey"].as_str(), x["activityName"].as_str(), x["distance"].as_f64(), x["duration"].as_f64(), x["averageHR"].as_f64(),
                x["maxHR"].as_f64(), x["activityTrainingLoad"].as_f64(), x["aerobicTrainingEffect"].as_f64(), json!(zones).to_string(), pending, json!(more).to_string()],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// Ranný odhad pripravenosti 0 až 100. Nie je to číslo z Garminu, to osobný kľúč neposiela.
/// ponytail: váhy sú môj odhad, nie kalibrácia; keď bude dosť zapísaných pocitov z tréningov, dajú sa podľa nich doladiť.
pub fn readiness(c: &Connection) -> Res<std::collections::BTreeMap<String, Value>> {
    let days = rows(c, "SELECT date,hrv,hrv_low,hrv_high,rhr,sleep_score FROM days ORDER BY date", [])?;
    let load: std::collections::HashMap<String, f64> = rows(c, "SELECT date(start) d, SUM(COALESCE(load,duration/60.0)) l FROM activities GROUP BY 1", [])?
        .iter().filter_map(|r| Some((r["d"].as_str()?.to_string(), r["l"].as_f64()?))).collect();
    let first = load.keys().min().and_then(|d| d.parse::<chrono::NaiveDate>().ok());
    let mut out = std::collections::BTreeMap::new();
    for (i, d) in days.iter().enumerate() {
        let Some(date) = d["date"].as_str() else { continue };
        let Ok(day) = date.parse::<chrono::NaiveDate>() else { continue };
        let mut parts: Vec<(&str, f64, f64)> = vec![];
        if let Some(s) = d["sleep_score"].as_f64() {
            let before: Vec<f64> = days[i.saturating_sub(3)..i].iter().filter_map(|x| x["sleep_score"].as_f64()).collect();
            parts.push((tr("Spánok", "Sleep"), 0.3, if before.is_empty() { s } else { s * 0.7 + mean(&before) * 0.3 }));
        }
        if let (Some(v), Some(l), Some(h)) = (d["hrv"].as_f64(), d["hrv_low"].as_f64(), d["hrv_high"].as_f64()) {
            let half = ((h - l) / 2.0).max(1.0);
            parts.push(("HRV", 0.3, 80.0 + 20.0 * (v - (l + h) / 2.0) / half));
        }
        let past: Vec<f64> = days[i.saturating_sub(30)..i].iter().filter_map(|x| x["rhr"].as_f64()).collect();
        if let (Some(v), true) = (d["rhr"].as_f64(), past.len() >= 7) {
            let (lo, hi) = spread(&past);
            parts.push((tr("Pokojový tep", "Resting HR"), 0.15, 80.0 - 15.0 * (v - mean(&past)) / ((hi - lo) / 2.0).max(1.5)));
        }
        // čerstvá záťaž oproti dlhodobej; dnešný tréning do rannej pripravenosti nepatrí
        if first.is_some_and(|f| (day - f).num_days() >= 21) {
            let sum = |tau: f64| (1..=60).map(|n| load.get(&(day - chrono::Duration::days(n)).to_string()).unwrap_or(&0.0) * (-(n as f64) / tau).exp()).sum::<f64>() / (1..=60).map(|n| (-(n as f64) / tau).exp()).sum::<f64>();
            let long = sum(21.0);
            if long > 0.0 {
                parts.push((tr("Čerstvá záťaž", "Recent load"), 0.25, 80.0 - 50.0 * (sum(3.0) / long - 1.0)));
            }
        }
        if parts.len() < 3 {
            continue;
        }
        for p in parts.iter_mut() {
            p.2 = p.2.clamp(0.0, 100.0);
        }
        let score = parts.iter().map(|p| p.1 * p.2).sum::<f64>() / parts.iter().map(|p| p.1).sum::<f64>();
        out.insert(date.to_string(), json!({"score": score.round(), "parts": parts.iter().map(|p| json!({"name": p.0, "v": p.2.round()})).collect::<Vec<_>>()}));
    }
    Ok(out)
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn spread(v: &[f64]) -> (f64, f64) {
    let m = mean(v);
    let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    (m - sd, m + sd)
}

/// Porovnania pri stanovisku počíta appka, nie model, aby čísla sedeli.
pub fn compare(c: &Connection, id: i64) -> Res<Vec<Value>> {
    let a = rows(c, "SELECT * FROM activities WHERE id=?", [id])?.pop().ok_or(tr("Tréning sa nenašiel.", "Workout not found."))?;
    let start = a["start"].as_str().unwrap_or("").to_string();
    let day = start.get(..10).unwrap_or("").to_string();
    let mut out = vec![];
    let (dist, dur, hr) = (a["distance"].as_f64().unwrap_or(0.0), a["duration"].as_f64().unwrap_or(0.0), a["avg_hr"].as_f64().unwrap_or(0.0));
    if dist > 500.0 && dur > 0.0 && hr > 0.0 {
        let speed = dist / dur;
        let v: Vec<f64> = rows(
            c,
            "SELECT avg_hr FROM activities WHERE type=?1 AND start<?2 AND start>=date(?2,'-90 day') AND avg_hr>0 AND duration>0 AND distance/duration BETWEEN ?3 AND ?4",
            params![a["type"].as_str(), start, speed * 0.95, speed * 1.05],
        )?
        .iter()
        .filter_map(|r| r["avg_hr"].as_f64())
        .collect();
        if v.len() >= 3 {
            let (lo, hi) = spread(&v);
            out.push(json!({"key":"hr","name":tr("Tep pri podobnom tempe", "Heart rate at this pace"),"value":hr,"low":lo,"high":hi,"count":v.len()}));
        }
    }
    let minutes = |from: i64, to: i64| -> Res<f64> {
        c.query_row(
            "SELECT COALESCE(SUM(duration),0)/60.0 FROM activities WHERE date(start)>date(?1,?2) AND date(start)<=date(?1,?3) AND start<=?4",
            params![day, format!("-{from} day"), format!("-{to} day"), start],
            |r| r.get(0),
        )
        .map_err(err)
    };
    let weeks = (1..=6).map(|w| minutes(w * 7 + 7, w * 7)).collect::<Res<Vec<f64>>>()?.into_iter().filter(|m| *m > 0.0).collect::<Vec<_>>();
    if weeks.len() >= 3 {
        let (lo, hi) = spread(&weeks);
        out.push(json!({"key":"load","name":tr("Tréning za 7 dní", "Training in 7 days"),"value":minutes(7, 0)?,"low":lo.max(0.0),"high":hi}));
    }
    if let Some(d) = rows(c, "SELECT hrv,hrv_low,hrv_high FROM days WHERE date=?", [&day])?.pop() {
        if let (Some(v), Some(l), Some(h)) = (d["hrv"].as_f64(), d["hrv_low"].as_f64(), d["hrv_high"].as_f64()) {
            out.push(json!({"key":"hrv","name":tr("HRV v noci", "Overnight HRV"),"value":v,"low":l,"high":h}));
        }
    }
    let sleep = |sql: &str| -> Res<Vec<f64>> { Ok(rows(c, sql, [&day])?.iter().filter_map(|r| r["sleep"].as_f64()).collect()) };
    let (now, before) = (sleep("SELECT sleep FROM days WHERE date=? AND sleep>0")?, sleep("SELECT sleep FROM days WHERE date<?1 AND date>=date(?1,'-30 day') AND sleep>0")?);
    if let (Some(v), true) = (now.first(), before.len() >= 7) {
        let (lo, hi) = spread(&before);
        out.push(json!({"key":"sleep","name":tr("Spánok", "Sleep"),"value":v / 60.0,"low":lo / 60.0,"high":hi / 60.0}));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(id: i64, start: &str, hr: f64) -> Value {
        json!({"activityId":id,"startTimeLocal":start,"activityType":{"typeKey":"running"},"activityName":"Beh","distance":6000.0,"duration":2400.0,"averageHR":hr})
    }

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        init(&c).unwrap();
        c
    }

    fn pending(c: &Connection) -> Vec<i64> {
        rows(c, "SELECT id FROM activities WHERE pending=1 ORDER BY id", []).unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect()
    }

    #[test]
    fn history_waits_only_for_newest_then_every_new_one() {
        let c = db();
        store_activities(&c, &[act(2, "2026-12-13 10:00:00", 140.0), act(1, "2026-12-10 10:00:00", 140.0)], true).unwrap();
        assert_eq!(pending(&c), [2]);
        c.execute("UPDATE activities SET pending=0, verdict='ok'", []).unwrap();
        store_activities(&c, &[act(2, "2026-12-13 10:00:00", 141.0), act(3, "2026-12-15 08:00:00", 136.0)], false).unwrap();
        assert_eq!(pending(&c), [3]);
        assert_eq!(rows(&c, "SELECT verdict FROM activities WHERE id=2", []).unwrap()[0]["verdict"], "ok");
    }

    #[test]
    fn compares_with_similar_pace_and_ignores_future() {
        let c = db();
        let l: Vec<Value> = (1..=4).map(|i| act(i, &format!("2026-12-0{i} 10:00:00"), 130.0)).chain([act(5, "2026-12-05 10:00:00", 140.0), act(6, "2026-12-06 10:00:00", 200.0)]).collect();
        store_activities(&c, &l, true).unwrap();
        let r = compare(&c, 5).unwrap();
        assert_eq!((r[0]["low"].as_f64(), r[0]["count"].as_i64()), (Some(130.0), Some(4)));
    }

    #[test]
    fn readiness_drops_after_bad_night_and_ignores_todays_training() {
        let c = db();
        let l: Vec<Value> = (1..=29).step_by(2).map(|i| act(i, &format!("2026-11-{i:02} 10:00:00"), 130.0)).collect();
        store_activities(&c, &l, true).unwrap();
        let day = |d: &str, hrv: i64, rhr: i64, sleep: i64| c.execute("INSERT INTO days(date,hrv,hrv_low,hrv_high,rhr,sleep_score) VALUES(?1,?2,52,64,?3,?4)", params![d, hrv, rhr, sleep]).unwrap();
        for i in 1..=28 { day(&format!("2026-11-{i:02}"), 58, 48, 82); }
        day("2026-11-29", 58, 48, 82);
        day("2026-11-30", 41, 55, 50);
        let s = |r: &std::collections::BTreeMap<String, Value>, d: &str| r[d]["score"].as_f64().unwrap();
        let r = readiness(&c).unwrap();
        assert!((70.0..90.0).contains(&s(&r, "2026-11-29")), "{}", s(&r, "2026-11-29"));
        assert!(s(&r, "2026-11-30") < 50.0, "{}", s(&r, "2026-11-30"));
        store_activities(&c, &[act(99, "2026-11-30 18:00:00", 170.0)], false).unwrap();
        assert_eq!(s(&r, "2026-11-30"), s(&readiness(&c).unwrap(), "2026-11-30"));
        assert!(!r.contains_key("2026-11-01"));
    }

    #[test]
    fn zones_prefer_running_and_close_the_gaps() {
        let c = db();
        assert!(zones(&c).is_null());
        let z = |s: &str, a: i64| json!({"sport":s,"zone1Floor":a,"zone2Floor":a+20,"zone3Floor":a+40,"zone4Floor":a+60,"zone5Floor":a+80,"maxHeartRateUsed":190});
        set(&c, "zones", &json!([z("DEFAULT", 90), z("RUNNING", 100)]).to_string()).unwrap();
        let r = zones(&c);
        assert_eq!((r["list"][0]["from"].as_i64(), r["list"][0]["to"].as_i64(), r["list"][4]["to"].as_i64()), (Some(100), Some(119), Some(190)));
    }

    #[test]
    fn steps_read_like_a_workout() {
        let s = json!([
            {"durationType":"TIME","durationValue":2400.0,"intensity":"ACTIVE","targetType":"SPEED","targetValue":0.0,"targetValueLow":2.222,"targetValueHigh":2.632},
            {"durationType":"TIME","durationValue":180.0,"intensity":"REST","targetType":"OPEN"},
            {"durationType":"REPEAT_UNTIL_STEPS_CMPLT","durationValue":1.0,"targetValue":7.0},
            {"durationType":"DISTANCE","durationValue":800.0,"intensity":"INTERVAL","targetType":"HEART_RATE","targetValue":0.0,"targetValueLow":250.0,"targetValueHigh":270.0}]);
        assert_eq!(steps(&s), ["beh 40 min, tempo 6:20 až 7:30 /km", "oddych 3 min", "kroky od 2. opakovať, spolu 7×", "beh 800 m, tep 150 až 170"]);
    }

    #[test]
    fn workouts_are_grouped_by_name() {
        let c = db();
        store_activities(&c, &[act(1, "2026-12-01 10:00:00", 130.0), act(2, "2026-12-08 10:00:00", 130.0)], true).unwrap();
        init(&c).unwrap();
        c.execute("UPDATE activities SET workout='[{\"workoutName\":\"Intervaly\",\"steps\":[]}]'", []).unwrap();
        let w = workouts(&c).unwrap();
        assert_eq!((w.len(), w[0]["count"].as_i64(), w[0]["last"].as_str()), (1, Some(2), Some("2026-12-08 10:00:00")));
    }

    #[test]
    fn days_merge_from_three_sources() {
        let c = db();
        store_hrv(&c, &json!({"hrvSummaries":[{"calendarDate":"2026-12-15","lastNightAvg":41,"baseline":{"balancedLow":52,"balancedUpper":64}}]})).unwrap();
        store_sleep(&c, &json!([{"calendarDate":"2026-12-15","sleepTimeSeconds":20880,"deepSleepSeconds":3600,"sleepScores":{"overall":{"value":84}}}])).unwrap();
        store_summaries(&c, &json!({"data":[{"calendarDate":"2026-12-15","heartRate":{"restingValue":54},"bodyBattery":{"minValue":41,"maxValue":46}}]})).unwrap();
        store_battery(&c, &json!([{"date":"2026-12-15","bodyBatteryValueDescriptorDTOList":[{"bodyBatteryValueDescriptorIndex":0,"bodyBatteryValueDescriptorKey":"bodyBatteryTimestamp"},{"bodyBatteryValueDescriptorIndex":1,"bodyBatteryValueDescriptorKey":"bodyBatteryLevel"}],"bodyBatteryValuesArray":[[1788213678000i64,30],[1788213679000i64,71]]}])).unwrap();
        store_summaries(&c, &json!({"data":[{"calendarDate":"2026-12-15","heartRate":{"restingValue":54}}]})).unwrap();
        let d = &rows(&c, "SELECT * FROM days", []).unwrap()[0];
        assert_eq!((d["sleep_score"].as_i64(), d["deep"].as_i64()), (Some(84), Some(3600)));
        assert_eq!((d["hrv"].as_i64(), d["sleep"].as_i64(), d["rhr"].as_i64(), d["bb_max"].as_i64()), (Some(41), Some(20880), Some(54), Some(71)));
    }
}
