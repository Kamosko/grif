mod ai;
mod db;
mod garmin;

use chrono::{Duration as Days, Local, NaiveDate};
use db::{err, rows, tr, Res};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::{Mutex, MutexGuard}, time::Duration};
use tauri::{menu::{Menu, MenuItem}, tray::TrayIconBuilder, AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_notification::NotificationExt;

const EVERY: Duration = Duration::from_secs(15 * 60);
const HISTORY: i64 = 90;

struct Grif {
    db: Mutex<Connection>,
    dir: PathBuf,
    client: Mutex<Option<garmin::Client>>,
    busy: Mutex<()>,
    status: Mutex<Value>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn status(app: &AppHandle, key: &str, v: Value) {
    lock(&app.state::<Grif>().status)[key] = v;
    let _ = app.emit("changed", ());
}

fn connected(c: &Connection) -> bool {
    std::env::var_os("GRIF_GARMIN_KEY").is_some() || db::get(c, "connected").or_else(|| db::get(c, "last_sync")).is_some_and(|v| v != "nie")
}

fn sync(app: &AppHandle) -> Res<()> {
    let g = app.state::<Grif>();
    let Ok(_busy) = g.busy.try_lock() else { return Ok(()) };
    if !connected(&lock(&g.db)) {
        return Ok(());
    }
    status(app, "syncing", json!(true));
    let r = pull(&g).and_then(|w| judge_pending(app).map(|_| w));
    status(app, "syncing", json!(false));
    status(app, "error", match &r {
        Err(e) => json!(e),
        Ok(w) => json!(w),
    });
    r.map(|_| ())
}

/// Stiahne nové dáta. Výpadok časti zdravotných dát tréningy nezastaví, vráti sa ako upozornenie.
fn pull(g: &Grif) -> Res<Option<String>> {
    let mut slot = lock(&g.client);
    if slot.is_none() {
        *slot = garmin::Client::saved();
    }
    if !slot.as_ref().is_some_and(|c| c.fresh()) {
        let Some(key) = garmin::key()? else {
            db::set(&lock(&g.db), "connected", "nie")?;
            return Err(tr("Kľúč z Garminu chýba, vlož ho znova.", "The Garmin key is missing, paste it again.").into());
        };
        let c = garmin::Client::login(&key)?;
        c.save();
        *slot = Some(c);
    }
    let cl = slot.as_ref().unwrap();
    let today = Local::now().date_naive();
    let since = |k: &str, back: i64| {
        let floor = today - Days::days(HISTORY);
        db::get(&lock(&g.db), k).and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()).map_or(floor, |d| (d - Days::days(back)).max(floor))
    };

    let mut warn = None;
    {
        // prvá verzia Body Battery nesťahovala, história sa jednorazovo načíta znova
        let c = lock(&g.db);
        if db::get(&c, "battery").is_none() {
            c.execute("DELETE FROM settings WHERE key='wellness_until'", []).map_err(err)?;
            c.execute("UPDATE activities SET hr=NULL WHERE hr LIKE '%\"v\":[]%'", []).map_err(err)?;
            db::set(&c, "battery", "ano")?;
        }
        // pribudli podrobné štatistiky, história sa kvôli nim raz stiahne znova
        if db::get(&c, "stages").is_none() {
            c.execute("DELETE FROM settings WHERE key='wellness_until'", []).map_err(err)?;
            db::set(&c, "stages", "ano")?;
        }
        if db::get(&c, "more").is_none() {
            c.execute("DELETE FROM settings WHERE key='activities_until'", []).map_err(err)?;
            db::set(&c, "more", "ano")?;
        }
    }
    let mut from = since("wellness_until", 2);
    while from <= today && warn.is_none() {
        let to = (from + Days::days(27)).min(today);
        let range = format!("startDate={from}&endDate={to}");
        let parts: [(String, fn(&Connection, &Value) -> Res<()>); 4] = [
            (format!("/hrv-service/hrv/daily/{from}/{to}"), db::store_hrv),
            (format!("/sleep-service/sleep/dailySleepSummariesByDate?{range}"), db::store_sleep),
            (format!("/usersummary-service/v2/dailysummaries?{range}"), db::store_summaries),
            (format!("/wellness-service/wellness/bodyBattery/reports/daily?{range}"), db::store_battery),
        ];
        for (path, store) in parts {
            match cl.get(&path) {
                Ok(v) => store(&lock(&g.db), &v)?,
                Err(e) => warn = Some(e),
            }
        }
        if warn.is_none() {
            db::set(&lock(&g.db), "wellness_until", &to.to_string())?;
        }
        from = to + Days::days(1);
    }

    // dva príkazy zámerne: zámok z prvého sa musí uvoľniť skôr, než si ho vypýta since
    let first = db::get(&lock(&g.db), "activities_until").is_none();
    let from = since("activities_until", 7);
    let mut all = vec![];
    loop {
        let v = cl.get(&format!("/activitylist-service/activities/search/activities?start={}&limit=100&startDate={from}&endDate={today}", all.len()));
        let page = match v {
            Ok(v) => v.as_array().cloned().unwrap_or_default(),
            Err(e) => {
                // zrušené prihlásenie sa nesmie načítať znova
                if garmin::rejected(&e) {
                    garmin::Client::forget();
                }
                *slot = None;
                return Err(e);
            }
        };
        let n = page.len();
        all.extend(page);
        if n < 100 {
            break;
        }
    }
    {
        let c = lock(&g.db);
        db::store_activities(&c, &all, first)?;
        db::set(&c, "activities_until", &today.to_string())?;
        db::set(&c, "last_sync", &Local::now().format("%Y-%m-%dT%H:%M:%S").to_string())?;
    }
    let empty = rows(&lock(&g.db), "SELECT date FROM days WHERE bb_max IS NULL AND date>=date('now','-30 day') ORDER BY date DESC", [])?;
    for d in empty.iter().filter_map(|r| r["date"].as_str()) {
        let v = cl.get(&format!("/usersummary-service/usersummary/daily?calendarDate={d}")).unwrap_or(Value::Null);
        // keď ju hodinky nemerajú, nemá zmysel pýtať sa na ďalšie dni
        let (Some(lo), Some(hi)) = (v["bodyBatteryLowestValue"].as_i64(), v["bodyBatteryHighestValue"].as_i64()) else { break };
        lock(&g.db).execute("UPDATE days SET bb_min=?, bb_max=? WHERE date=?", params![lo, hi, d]).map_err(err)?;
    }
    let need = rows(&lock(&g.db), "SELECT id FROM activities WHERE route IS NULL OR hr IS NULL OR hr NOT LIKE '%\"laps\"%' ORDER BY start DESC LIMIT 60", [])?;
    for id in need.iter().filter_map(|r| r["id"].as_i64()) {
        // bez priebehu tepu sa dá tréning vyhodnotiť tiež, preto chyba nič nezastaví
        let mut hr = cl.fit(id).and_then(|f| garmin::record(&f)).unwrap_or_else(|e| {
            // bez "laps" sa súbor skúsi stiahnuť znova, trvalú chybu netreba opakovať
            if garmin::temporary(&e) { json!({"v":[],"err":e}) } else { json!({"v":[],"laps":[],"err":e}) }
        });
        // trasa ide do vlastného stĺpca, aby sa nikdy nedostala do podkladov pre model
        let route = hr.as_object_mut().and_then(|o| o.remove("route")).unwrap_or(json!([]));
        lock(&g.db).execute("UPDATE activities SET hr=?, route=? WHERE id=?", params![hr.to_string(), route.to_string(), id]).map_err(err)?;
    }
    if let Ok(v) = cl.get("/biometric-service/heartRateZones/v2") {
        if v.as_array().is_some_and(|a| !a.is_empty()) {
            db::set(&lock(&g.db), "zones", &v.to_string())?;
        }
    }
    let need = rows(&lock(&g.db), "SELECT id FROM activities WHERE workout IS NULL ORDER BY start DESC LIMIT 60", [])?;
    for id in need.iter().filter_map(|r| r["id"].as_i64()) {
        match cl.get(&format!("/activity-service/activity/{id}/workouts")) {
            Ok(v) => lock(&g.db).execute("UPDATE activities SET workout=? WHERE id=?", params![if v.is_array() { v.to_string() } else { "[]".into() }, id]).map_err(err)?,
            // zvyšok sa skúsi pri ďalšej kontrole
            Err(_) => break,
        };
    }
    Ok(warn)
}

fn judge_pending(app: &AppHandle) -> Res<()> {
    let g = app.state::<Grif>();
    let ids = {
        let c = lock(&g.db);
        c.execute("UPDATE activities SET pending=0 WHERE pending=1 AND start<date('now','-7 day') AND id<>(SELECT id FROM activities ORDER BY start DESC LIMIT 1)", []).map_err(err)?;
        rows(&c, "SELECT id FROM activities WHERE pending=1 AND attempts<5 ORDER BY start", [])?
    };
    for id in ids.iter().filter_map(|r| r["id"].as_i64()) {
        judge_one(app, id)?;
    }
    Ok(())
}

fn judge_one(app: &AppHandle, id: i64) -> Res<()> {
    let g = app.state::<Grif>();
    let (cfg, input) = {
        let c = lock(&g.db);
        c.execute("UPDATE activities SET attempts=attempts+1 WHERE id=?", [id]).map_err(err)?;
        (ai::Cfg::load(&c), ai::verdict_input(&c, id)?)
    };
    status(app, "thinking", json!(true));
    let v = ai::verdict(&g.dir, &cfg, &input);
    status(app, "thinking", json!(false));
    let v = v?;
    let t = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    {
        let mut c = lock(&g.db);
        let tx = c.transaction().map_err(err)?;
        tx.execute("UPDATE activities SET pending=0, attempts=0, verdict=?, why=?, next=? WHERE id=?", params![t("verdict"), t("why"), t("next"), id]).map_err(err)?;
        tx.execute("DELETE FROM messages WHERE role='verdict' AND activity_id=?", [id]).map_err(err)?;
        db::say(&tx, "verdict", &format!("{} {} {}", t("verdict"), t("why"), t("next")), Some(id))?;
        tx.commit().map_err(err)?;
    }
    let _ = app.emit("changed", ());
    let _ = app.notification().builder().title(t("verdict")).body(t("next")).show();
    Ok(())
}

#[tauri::command(async)]
fn load(g: State<Grif>) -> Res<Value> {
    let c = lock(&g.db);
    let ready = db::readiness(&c)?;
    let mut days = rows(&c, "SELECT * FROM days ORDER BY date", [])?;
    for d in days.iter_mut() {
        d["ready"] = d["date"].as_str().and_then(|k| ready.get(k)).cloned().unwrap_or(Value::Null);
    }
    let mut acts = rows(&c, "SELECT * FROM activities ORDER BY start DESC", [])?;
    for a in acts.iter_mut() {
        for k in ["zones", "hr", "workout", "more"] {
            a[k] = a[k].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
        }
        a["route"] = json!(a["route"].as_str().is_some_and(|r| r.len() > 2));
        if !a["verdict"].is_null() {
            a["compare"] = json!(db::compare(&c, a["id"].as_i64().unwrap_or(0))?);
        }
    }
    Ok(json!({
        "connected": connected(&c), "lang": db::get(&c, "lang"), "claude": ai::find("claude").is_some(), "status": lock(&g.status).clone(),
        "days": days, "activities": acts,
        "messages": rows(&c, "SELECT * FROM (SELECT * FROM messages ORDER BY id DESC LIMIT 300) ORDER BY id", [])?,
        "facts": rows(&c, "SELECT * FROM facts ORDER BY id DESC", [])?,
        "zones": db::zones(&c), "settings": {"profile": ai::profile(&c), "ai": db::get(&c, "ai").unwrap_or("claude".into()), "model": db::get(&c, "model").unwrap_or_default(), "voice": db::get(&c, "voice").unwrap_or("prisny".into()), "style": db::get(&c, "style").unwrap_or_default(),
            "anthropic": db::get(&c, "has_anthropic").is_some_and(|v| v == "ano"), "openai": db::get(&c, "has_openai").is_some_and(|v| v == "ano")},
        "workouts": db::workouts(&c)?, "plan": db::get(&c, "plan").unwrap_or_default(), "lastSync": db::get(&c, "last_sync"),
    }))
}

#[tauri::command(async)]
fn connect(app: AppHandle, key: String) -> Res<()> {
    let key = key.trim();
    if key.is_empty() {
        return Err(tr("Vlož kľúč z Garmin Connect.", "Paste the key from Garmin Connect.").into());
    }
    let client = garmin::Client::login(key)?;
    garmin::save_key(key)?;
    client.save();
    db::set(&lock(&app.state::<Grif>().db), "connected", "ano")?;
    *lock(&app.state::<Grif>().client) = Some(client);
    std::thread::spawn(move || sync(&app));
    Ok(())
}

#[tauri::command(async)]
fn save_setting(app: AppHandle, g: State<Grif>, key: String, value: String) -> Res<()> {
    let ok = match key.as_str() {
        "ai" => ["claude", "codex", "claude_key", "openai_key"].contains(&value.as_str()),
        "model" => ["", "opus", "sonnet", "haiku"].contains(&value.as_str()),
        "voice" => ["prisny", "vecny", "povzbudivy"].contains(&value.as_str()),
        "lang" => ["sk", "en"].contains(&value.as_str()),
        "style" => value.chars().count() <= 1000,
        "profile" => value.len() < 4000 && serde_json::from_str::<Value>(&value).is_ok_and(|v| v.is_object()),
        _ => false,
    };
    if !ok {
        return Err(tr("Neplatné nastavenie.", "Invalid setting.").into());
    }
    db::set(&lock(&g.db), &key, &value)?;
    if key == "lang" {
        db::set_lang(&value);
        if let Some(t) = app.tray_by_id("grif") {
            t.set_menu(Some(tray_menu(&app).map_err(err)?)).map_err(err)?;
        }
    }
    Ok(())
}

#[tauri::command(async)]
fn save_secret(g: State<Grif>, name: String, value: String) -> Res<()> {
    if !["anthropic", "openai"].contains(&name.as_str()) {
        return Err(tr("Neplatné nastavenie.", "Invalid setting.").into());
    }
    garmin::set_secret(&name, value.trim())?;
    db::set(&lock(&g.db), &format!("has_{name}"), if value.trim().is_empty() { "nie" } else { "ano" })
}

#[tauri::command(async)]
fn accounts() -> Value {
    ai::accounts()
}

#[tauri::command(async)]
fn test_ai(g: State<Grif>) -> Res<String> {
    let cfg = ai::Cfg::load(&lock(&g.db));
    ai::test(&g.dir, &cfg)
}

/// Odpojí Garmin, stiahnuté dáta ostávajú.
#[tauri::command(async)]
fn disconnect(g: State<Grif>) -> Res<()> {
    garmin::set_secret("garmin", "")?;
    garmin::Client::forget();
    *lock(&g.client) = None;
    db::set(&lock(&g.db), "connected", "nie")
}

#[tauri::command(async)]
fn sync_now(app: AppHandle) -> Res<()> {
    sync(&app)
}

#[tauri::command(async)]
fn judge(app: AppHandle, id: i64) -> Res<()> {
    let g = app.state::<Grif>();
    let _busy = g.busy.try_lock().map_err(|_| tr("Práve pracujem na inom tréningu, skús to o chvíľu.", "I’m working on another workout, try again in a moment."))?;
    judge_one(&app, id)
}

fn answer(app: &AppHandle) -> Res<()> {
    let g = app.state::<Grif>();
    let (cfg, input) = {
        let c = lock(&g.db);
        (ai::Cfg::load(&c), ai::chat_input(&c)?)
    };
    let v = ai::chat(&g.dir, &cfg, &input)?;
    let c = lock(&g.db);
    db::say(&c, "grif", v["reply"].as_str().unwrap_or("").trim(), None)?;
    let today = Local::now().format("%Y-%m-%d").to_string();
    for f in v["remember"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(str::trim).filter(|f| !f.is_empty()) {
        c.execute("INSERT OR IGNORE INTO facts(created,text) VALUES(?,?)", [&today, f]).map_err(err)?;
    }
    Ok(())
}

#[tauri::command(async)]
fn send(app: AppHandle, text: String) -> Res<()> {
    db::say(&lock(&app.state::<Grif>().db), "ja", text.trim(), None)?;
    let _ = app.emit("changed", ());
    let r = answer(&app);
    let _ = app.emit("changed", ());
    r
}

#[tauri::command(async)]
fn retry(app: AppHandle) -> Res<()> {
    let r = answer(&app);
    let _ = app.emit("changed", ());
    r
}

#[tauri::command(async)]
fn feel(app: AppHandle, id: i64, feel: String) -> Res<()> {
    let name = {
        let g = app.state::<Grif>();
        let c = lock(&g.db);
        c.execute("UPDATE activities SET feel=? WHERE id=?", params![feel, id]).map_err(err)?;
        c.query_row("SELECT COALESCE(name,'Garmin')||' ('||substr(start,1,10)||')' FROM activities WHERE id=?", [id], |r| r.get::<_, String>(0)).map_err(err)?
    };
    send(app, if db::en() {
        let how = match feel.as_str() { "Ľahko" => "easy", "Ťažko" => "hard", _ => "normal" };
        format!("{name}: it felt {how}.")
    } else {
        format!("{name}: cítil som sa pri tom {}.", feel.to_lowercase())
    })
}

#[tauri::command(async)]
fn route(g: State<Grif>, id: i64) -> Res<Value> {
    let r: Option<String> = lock(&g.db).query_row("SELECT route FROM activities WHERE id=?", [id], |r| r.get(0)).map_err(err)?;
    Ok(r.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!([])))
}

#[tauri::command(async)]
fn tile(g: State<Grif>, z: u32, x: u32, y: u32) -> Res<String> {
    garmin::tile(&g.dir, z, x, y)
}

#[tauri::command(async)]
fn save_plan(g: State<Grif>, text: String) -> Res<()> {
    db::set(&lock(&g.db), "plan", &text)
}

#[tauri::command(async)]
fn add_fact(g: State<Grif>, text: String) -> Res<()> {
    let today = Local::now().format("%Y-%m-%d").to_string();
    lock(&g.db).execute("INSERT OR IGNORE INTO facts(created,text) VALUES(?,?)", [today.as_str(), text.trim()]).map(|_| ()).map_err(err)
}

#[tauri::command(async)]
fn forget(g: State<Grif>, id: i64) -> Res<()> {
    lock(&g.db).execute("DELETE FROM facts WHERE id=?", [id]).map(|_| ()).map_err(err)
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(app, &[&MenuItem::with_id(app, "open", tr("Otvoriť Grifa", "Open Grif"), true, None::<&str>)?, &MenuItem::with_id(app, "quit", tr("Ukončiť", "Quit"), true, None::<&str>)?])
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let dir = std::env::var_os("GRIF_DATA_DIR").map(PathBuf::from).map_or_else(|| app.path().app_data_dir(), Ok)?;
            let db = db::open(&dir)?;
            db::set_lang(&db::get(&db, "lang").unwrap_or_default());
            app.manage(Grif { db: Mutex::new(db), dir, client: Mutex::new(None), busy: Mutex::new(()), status: Mutex::new(json!({"syncing":false,"thinking":false,"error":null})) });
            let menu = tray_menu(app.handle())?;
            TrayIconBuilder::with_id("grif")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "quit" => app.exit(0),
                    _ => show(app),
                })
                .build(app)?;
            let h = app.handle().clone();
            std::thread::spawn(move || loop {
                let _ = sync(&h);
                std::thread::sleep(EVERY);
            });
            Ok(())
        })
        // zavreté okno beží ďalej v lište, inak by stanoviská neprichádzali samy
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![load, connect, save_setting, save_secret, accounts, test_ai, disconnect, sync_now, judge, send, retry, feel, route, tile, save_plan, add_fact, forget])
        .build(tauri::generate_context!())
        .expect("Grif sa nespustil")
        .run(|_app, _e| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _e {
                show(_app);
            }
        });
}
