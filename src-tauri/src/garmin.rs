use crate::db::{en, err, tr, Res};
use base64::Engine;
use serde_json::{json, Value};
use std::{io::Read, time::Duration};

const KEYCHAIN: (&str, &str) = ("Grif", "garmin");

/// GRIF_GARMIN_URL a GRIF_GARMIN_KEY slúžia na skúšanie s náhradným serverom.
fn base() -> String {
    std::env::var("GRIF_GARMIN_URL").unwrap_or("https://personal.connectapi.garmin.com".into())
}

/// Na macOS môže čakať na súhlas používateľa, preto sa nesmie volať pri kreslení okna.
pub fn key() -> Res<Option<String>> {
    if let Ok(k) = std::env::var("GRIF_GARMIN_KEY") {
        return Ok(Some(k));
    }
    match keyring::Entry::new(KEYCHAIN.0, KEYCHAIN.1).map_err(err)?.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(tr("Nemám prístup ku kľúču v kľúčenke. Povoľ ho v okne macOS a skús to znova.", "I can’t reach the key in the keychain. Allow access in the macOS dialog and try again.").into()),
    }
}

pub fn save_key(k: &str) -> Res<()> {
    keyring::Entry::new(KEYCHAIN.0, KEYCHAIN.1).map_err(err)?.set_password(k).map_err(err)
}

/// API kľúče k modelom, len ak si ich používateľ zadal.
pub fn secret(name: &str) -> Res<Option<String>> {
    match keyring::Entry::new(KEYCHAIN.0, name).map_err(err)?.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(tr("Nemám prístup ku kľúču v kľúčenke.", "I can’t reach the key in the keychain.").into()),
    }
}

/// Prázdna hodnota kľúč zmaže.
pub fn set_secret(name: &str, value: &str) -> Res<()> {
    let e = keyring::Entry::new(KEYCHAIN.0, name).map_err(err)?;
    if !value.is_empty() {
        return e.set_password(value).map_err(err);
    }
    match e.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(x) => Err(err(x)),
    }
}

pub struct Client {
    agent: ureq::Agent,
    token: String,
    expires: i64,
}

fn explain(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(401 | 403, _) => tr("Garmin kľúč neprijal. Skontroluj, či nevypršal.", "Garmin rejected the key. Check that it hasn’t expired.").into(),
        ureq::Error::Status(429, _) => tr("Garmin hlási priveľa požiadaviek. Skúsim to neskôr.", "Garmin reports too many requests. I’ll try again later.").into(),
        ureq::Error::Status(s @ 500..=599, _) if en() => format!("Garmin is having an outage (error {s}). I’ll try again in 15 minutes."),
        ureq::Error::Status(s @ 500..=599, _) => format!("Garmin má práve výpadok (chyba {s}). Skúsim to znova o 15 minút."),
        ureq::Error::Status(s, r) => format!("{} {s} ({}).", tr("Garmin vrátil chybu", "Garmin returned error"), r.get_url().split('?').next().unwrap_or("")),
        ureq::Error::Transport(_) => tr("Garmin je nedostupný. Skontroluj pripojenie na internet.", "Garmin is unreachable. Check your internet connection.").into(),
    }
}

/// Garmin zamietol prihlásenie, text môže byť v oboch jazykoch.
pub fn rejected(e: &str) -> bool {
    e.contains("neprijal") || e.contains("rejected")
}

/// Chyba, po ktorej má zmysel skúsiť stiahnutie znova.
pub fn temporary(e: &str) -> bool {
    rejected(e) || ["nedostupný", "priveľa", "výpadok", "unreachable", "too many", "outage"].iter().any(|s| e.contains(s))
}

fn expiry(token: &str) -> Option<i64> {
    let p = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?.trim_end_matches('=')).ok()?;
    serde_json::from_slice::<Value>(&p).ok()?["exp"].as_f64().map(|x| x as i64)
}

impl Client {
    pub fn login(key: &str) -> Res<Client> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
        let token = agent
            .post(&format!("{}/personalapitoken-service/personal-api/personal-api-key/token", base()))
            .set("Authorization", &format!("ApiKey {key}"))
            .set("Accept", "*/*")
            .call()
            .map_err(explain)?
            .into_string()
            .map_err(err)?
            .trim()
            .to_string();
        let expires = expiry(&token).ok_or(tr("Garmin nevrátil platné prihlásenie.", "Garmin didn’t return a valid sign-in."))?;
        Ok(Client { agent, token, expires })
    }

    /// Prihlásenie platí 24 hodín, preto prežije aj reštart appky.
    pub fn saved() -> Option<Client> {
        if std::env::var_os("GRIF_GARMIN_KEY").is_some() {
            return None;
        }
        let token = keyring::Entry::new(KEYCHAIN.0, "prihlasenie").ok()?.get_password().ok()?;
        let c = Client { agent: ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build(), expires: expiry(&token)?, token };
        c.fresh().then_some(c)
    }

    pub fn save(&self) {
        if std::env::var_os("GRIF_GARMIN_KEY").is_none() {
            let _ = keyring::Entry::new(KEYCHAIN.0, "prihlasenie").and_then(|e| e.set_password(&self.token));
        }
    }

    pub fn forget() {
        let _ = keyring::Entry::new(KEYCHAIN.0, "prihlasenie").and_then(|e| e.delete_credential());
    }

    pub fn fresh(&self) -> bool {
        self.expires - chrono::Utc::now().timestamp() > 3600
    }

    fn call(&self, path: &str, accept: &str) -> Res<ureq::Response> {
        self.agent.get(&format!("{}{path}", base())).set("Authorization", &format!("Bearer {}", self.token)).set("Accept", accept).call().map_err(explain)
    }

    pub fn get(&self, path: &str) -> Res<Value> {
        let s = self.call(path, "application/json")?.into_string().map_err(err)?;
        if s.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&s).map_err(err)
    }

    pub fn fit(&self, id: i64) -> Res<Vec<u8>> {
        let mut zipped = vec![];
        self.call(&format!("/download-service/files/activity/{id}"), "application/zip, application/x-zip-compressed, application/octet-stream")?.into_reader().take(50_000_000).read_to_end(&mut zipped).map_err(err)?;
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(zipped)).map_err(err)?;
        for i in 0..z.len() {
            let f = z.by_index(i).map_err(err)?;
            if f.name().to_lowercase().ends_with(".fit") {
                let mut out = vec![];
                f.take(100_000_000).read_to_end(&mut out).map_err(err)?;
                return Ok(out);
            }
        }
        Err(tr("V súbore z Garminu nie je záznam tréningu.", "The file from Garmin has no workout record.").into())
    }
}

#[derive(Default, Clone)]
struct Point {
    t: f64,
    d: Option<f64>,
    hr: Option<f64>,
    cad: Option<f64>,
    alt: Option<f64>,
    lat: Option<f64>,
    lon: Option<f64>,
}

/// Z FIT záznamu: tep po kilometroch (bez vzdialenosti po 5 minútach), kilometre a posun tepu voči tempu.
pub fn record(fit: &[u8]) -> Res<Value> {
    let mut pts: Vec<Point> = vec![];
    // hodinky občas zapíšu zlý kontrolný súčet, dáta sú však čitateľné
    let lax = [fitparser::de::DecodeOption::SkipHeaderCrcValidation, fitparser::de::DecodeOption::SkipDataCrcValidation].into_iter().collect();
    for r in fitparser::de::from_bytes_with_options(fit, &lax).map_err(err)? {
        if r.kind() != fitparser::profile::MesgNum::Record {
            continue;
        }
        let (mut p, mut time) = (Point::default(), None);
        for f in r.fields() {
            let n = || f.value().clone().try_into().ok();
            match (f.name(), f.value()) {
                ("timestamp", fitparser::Value::Timestamp(x)) => time = Some(x.timestamp() as f64),
                ("distance", _) => p.d = n(),
                ("heart_rate", _) => p.hr = n(),
                ("position_lat", _) => p.lat = n(),
                ("position_long", _) => p.lon = n(),
                ("cadence", _) => p.cad = n(),
                ("enhanced_altitude" | "altitude", _) => p.alt = n(),
                _ => {}
            }
        }
        if let Some(t) = time {
            p.t = t;
            pts.push(p);
        }
    }
    if pts.is_empty() {
        return Err(tr("záznam je prázdny", "the record is empty").into());
    }
    active_time(&mut pts);
    let by_km = pts.iter().filter_map(|p| p.d).fold(0.0, f64::max) >= 1000.0;
    Ok(json!({"unit": if by_km { "km" } else { "5min" }, "v": buckets(&pts, by_km), "laps": if by_km { laps(&pts) } else { vec![] }, "drift": drift(&pts), "route": route(&pts)}))
}

/// Trasa v stupňoch, zriedená na najviac 400 bodov. FIT ukladá polohu v polkruhoch.
fn route(pts: &[Point]) -> Vec<[f64; 2]> {
    let deg = |v: f64| (v * 180.0 / 2f64.powi(31) * 1e5).round() / 1e5;
    let all: Vec<[f64; 2]> = pts.iter().filter_map(|p| Some([deg(p.lat?), deg(p.lon?)])).filter(|p| p[0].abs() <= 85.0 && *p != [0.0, 0.0]).collect();
    let step = all.len().div_ceil(400).max(1);
    let last = all.last().copied();
    let mut out: Vec<[f64; 2]> = all.into_iter().step_by(step).collect();
    if out.last().copied() != last {
        out.extend(last);
    }
    out
}

/// Dlaždica mapy cez disk, aby sa tá istá z OpenStreetMap nepýtala dvakrát.
pub fn tile(dir: &std::path::Path, z: u32, x: u32, y: u32) -> Res<String> {
    if z > 17 || x >= 1 << z || y >= 1 << z {
        return Err(tr("Neplatná časť mapy.", "Invalid map tile.").into());
    }
    let file = dir.join("mapa").join(format!("{z}-{x}-{y}.png"));
    let png = match std::fs::read(&file) {
        Ok(b) => b,
        Err(_) => {
            let mut b = vec![];
            ureq::get(&format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png"))
                .timeout(Duration::from_secs(20))
                .set("User-Agent", "Grif/0.1 (desktop app)")
                .call()
                .map_err(|_| tr("Mapový podklad je nedostupný.", "The map is unavailable."))?
                .into_reader()
                .take(2_000_000)
                .read_to_end(&mut b)
                .map_err(err)?;
            if !b.starts_with(b"\x89PNG") {
                return Err(tr("Mapový podklad neprišiel ako obrázok.", "The map did not arrive as an image.").into());
            }
            std::fs::create_dir_all(dir.join("mapa")).map_err(err)?;
            std::fs::write(&file, &b).map_err(err)?;
            b
        }
    };
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// Čas bez prestávok: medzera nad 30 sekúnd je pauza.
fn active_time(pts: &mut [Point]) {
    let (mut sum, mut prev) = (0.0, pts[0].t);
    for p in pts {
        let gap = p.t - prev;
        prev = p.t;
        if (0.0..=30.0).contains(&gap) {
            sum += gap;
        }
        p.t = sum;
    }
}

fn avg(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (s, n) = v.fold((0.0, 0.0), |(s, n), x| (s + x, n + 1.0));
    (n > 0.0).then(|| s / n)
}

fn buckets(pts: &[Point], by_km: bool) -> Vec<i64> {
    let mut b: std::collections::BTreeMap<usize, (f64, f64)> = Default::default();
    for p in pts {
        let (Some(h), Some(i)) = (p.hr, if by_km { p.d.map(|d| d / 1000.0) } else { Some(p.t / 300.0) }) else { continue };
        let e = b.entry(i as usize).or_default();
        e.0 += h;
        e.1 += 1.0;
    }
    // pár vzoriek za posledným celým kilometrom nie je samostatný úsek
    let most = b.values().map(|x| x.1).fold(0.0, f64::max);
    b.values().filter(|x| x.1 >= most * 0.1).map(|(s, n)| (s / n).round() as i64).collect()
}

fn laps(pts: &[Point]) -> Vec<Value> {
    let p: Vec<&Point> = pts.iter().filter(|p| p.d.is_some()).collect();
    let (mut out, mut from) = (vec![], 0);
    for i in 1..p.len() {
        let (a, b) = (p[from], p[i]);
        let m = b.d.unwrap() - a.d.unwrap();
        let done = b.d.unwrap() >= (out.len() as f64 + 1.0) * 1000.0;
        if !done && !(i == p.len() - 1 && m >= 100.0) {
            continue;
        }
        let part = &p[from..=i];
        out.push(json!({"m": m.round(), "pace": ((b.t - a.t) / m * 1000.0).round(), "hr": avg(part.iter().filter_map(|x| x.hr)).map(f64::round),
            "cad": avg(part.iter().filter_map(|x| x.cad).filter(|c| *c > 0.0)).map(|c| (c * 2.0).round()), "up": a.alt.zip(b.alt).map(|(a, b)| (b - a).round())}));
        from = i;
    }
    out
}

/// O koľko percent klesol pomer rýchlosti k tepu v druhej polovici; má zmysel až od 20 minút.
fn drift(pts: &[Point]) -> Option<f64> {
    let p: Vec<&Point> = pts.iter().filter(|p| p.d.is_some() && p.hr.is_some_and(|h| h > 0.0)).collect();
    let total = p.last()?.t - p[0].t;
    if total < 1200.0 {
        return None;
    }
    let mid = p.iter().position(|x| x.t - p[0].t >= total / 2.0)?;
    let eff = |s: &[&Point]| Some((s.last()?.d? - s[0].d?) / (s.last()?.t - s[0].t) / avg(s.iter().filter_map(|x| x.hr))?);
    let (a, b) = (eff(&p[..=mid])?, eff(&p[mid..])?);
    (b > 0.0 && (a / b).is_finite()).then(|| ((a / b - 1.0) * 1000.0).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heart_per_km_and_per_five_minutes() {
        let p = [(0.0, 0.0, 100.0), (10.0, 500.0, 120.0), (400.0, 1500.0, 140.0)].map(|(t, d, h)| Point { t, d: Some(d), hr: Some(h), ..Default::default() });
        assert_eq!(buckets(&p, true), [110, 140]);
        assert_eq!(buckets(&p, false), [110, 140]);
    }

    #[test]
    fn laps_skip_pauses_and_drift_shows_tired_second_half() {
        // 2,5 km po 5 s, druhá polovica s rovnakým tempom a tepom o 10 % vyšším, uprostred desaťminútová pauza
        let mut p: Vec<Point> = (0..=250).map(|i| Point { t: i as f64 * 5.0 + if i > 100 { 600.0 } else { 0.0 }, d: Some(i as f64 * 10.0), hr: Some(if i < 125 { 130.0 } else { 143.0 }), cad: Some(85.0), alt: Some(i as f64 / 10.0), ..Default::default() }).collect();
        active_time(&mut p);
        let l = laps(&p);
        assert_eq!((l.len(), l[0]["pace"].as_f64(), l[1]["pace"].as_f64(), l[2]["m"].as_f64()), (3, Some(500.0), Some(495.0), Some(500.0)));
        assert_eq!((l[0]["cad"].as_f64(), l[0]["up"].as_f64()), (Some(170.0), Some(10.0)));
        assert!((9.0..11.0).contains(&drift(&p).unwrap()));
    }

    #[test]
    fn route_is_in_degrees_thinned_and_keeps_the_finish() {
        let k = 2f64.powi(31) / 180.0;
        let p: Vec<Point> = (0..1000).map(|i| Point { lat: Some((48.0 + i as f64 / 1e4) * k), lon: Some(17.0 * k), ..Default::default() }).collect();
        let r = route(&p);
        assert!(r.len() <= 401);
        assert_eq!((r[0], r[r.len() - 1]), ([48.0, 17.0], [48.0999, 17.0]));
        assert!(route(&[Point::default()]).is_empty());
    }

    #[test]
    fn errors_are_recognised_in_both_languages() {
        assert!(rejected("Garmin kľúč neprijal.") && rejected("Garmin rejected the key."));
        assert!(temporary("Garmin je nedostupný.") && temporary("Garmin is unreachable.") && !temporary("Garmin vrátil chybu 404"));
    }

    #[test]
    fn reads_token_expiry() {
        let b = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"exp":123}"#);
        assert_eq!(expiry(&format!("a.{b}.c")), Some(123));
        assert_eq!(expiry("nezmysel"), None);
    }

    /// Potrebuje bežiaci `npm run mock` a kľúčenku: GRIF_GARMIN_URL=http://127.0.0.1:4599 cargo test -- --ignored
    #[test]
    #[ignore]
    fn login_and_keychain() {
        assert!(Client::login("zly").err().unwrap().contains("neprijal"));
        let c = Client::login("dobry").unwrap();
        assert!(c.fresh());
        assert_eq!(record(&c.fit(1000).unwrap()).unwrap()["laps"].as_array().unwrap().len(), 7);
        let e = keyring::Entry::new("Grif-test", "garmin").unwrap();
        e.set_password("skuska").unwrap();
        assert_eq!(e.get_password().unwrap(), "skuska");
        e.delete_credential().unwrap();
    }
}
