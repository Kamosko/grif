# Grif

[English](README.en.md) | [Stránka projektu](https://kamosko.github.io/grif/)

Osobný tréner v jednom rozhovore. Číta dáta z Garmin Connect a po každom novom tréningu sám napíše stanovisko: ako dopadol a čo robiť ďalej. Odpovedá cez Claude Code alebo Codex prihlásený tvojím účtom. Hovorí po slovensky aj po anglicky, jazyk zmeníš v Nastaveniach.

![Okno Grifa s vymyslenými dátami](docs/img/grif.png)

Grif nie je lekár, nestanovuje diagnózy a môže sa mýliť. Nie je spojený so spoločnosťami Garmin, Anthropic ani OpenAI.

## Stiahnutie

[Inštalátor pre Mac s čipom Apple](https://github.com/Kamosko/grif/releases/latest/download/Grif-mac-apple-silicon.dmg) otvor a presuň Grifa do Aplikácií. Potrebuješ ešte prihlásený Claude Code alebo Codex a osobný kľúč z Garminu.

## Spustenie zo zdrojového kódu

Treba Node, Rust a prihlásený Claude Code (`claude auth login`) alebo Codex (`codex login`). Skúšané na Macu, Windows a Linux zatiaľ neoverené.

    npm install
    npm run app     # vývoj
    npm run dist    # appka v src-tauri/target/release/bundle

Pri prvom spustení vlož osobný kľúč z https://connect.garmin.com/app/settings/personalApiToken.

## Kam idú dáta

- Databáza je len v počítači (macOS: `~/Library/Application Support/app.grif.desktop/grif.db`) a nie je šifrovaná. Kľúče sú v kľúčenke systému.
- Do Claude alebo Codexu sa posielajú tréningy, spánok, HRV, profil, poznámky a rozhovor. Trasa z GPS nie.
- Podklad mapy sa sťahuje z OpenStreetMap, ktorý tak vidí zobrazenú oblasť.

## Kde čo je

- `src-tauri/src/garmin.rs` prihlásenie, sťahovanie, priebeh tepu z FIT súboru
- `src-tauri/src/db.rs` lokálna databáza, porovnania a pripravenosť
- `src-tauri/src/ai.rs` pokyny pre Grifa a volanie Claude Code alebo Codexu
- `src-tauri/src/lib.rs` kontrola každých 15 minút, stanoviská, príkazy pre okno
- `src/lang.js` jazyk okna; texty v oboch jazykoch stoja pri sebe ako `L('slovensky', 'english')`, v Ruste `tr(…)`
- `src/App.vue` okno, `src/Settings.vue` nastavenia
- `docs/` stránka projektu

## Skúšanie bez kľúča

    npm run mock
    GRIF_GARMIN_URL=http://127.0.0.1:4599 GRIF_GARMIN_KEY=skuska GRIF_DATA_DIR=/tmp/grif npm run app
    curl -X POST http://127.0.0.1:4599/new    # pridá práve odcvičený beh

Testy: `cd src-tauri && cargo test`

## Podpis na Macu

Bez podpisu si macOS po každom zostavení znova pýta prístup do kľúčenky. Ak máš vlastný certifikát, vytvor `src-tauri/tauri.macos.conf.json` (git ho ignoruje):

    { "bundle": { "macOS": { "signingIdentity": "odtlačok alebo názov certifikátu" } } }

## Licencia

[MIT](LICENSE)
