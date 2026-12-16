# Grif

[Slovensky](README.md) | [Project page](https://kamosko.github.io/grif/en/)

A personal coach in one conversation. It reads your Garmin Connect data and reviews every new workout on its own: how it went and what to do next. It answers through Claude Code or Codex, signed in with your account.

The app speaks English and Slovak. New installs follow the system language where possible; you can switch on the first screen or in Settings. Code comments are in Slovak.

![The Grif window with made-up data](docs/img/grif-en.png)

Grif is not a doctor, does not diagnose and can be wrong. It is not affiliated with Garmin, Anthropic or OpenAI.

## Download

Open the [installer for Macs with an Apple chip](https://github.com/Kamosko/grif/releases/latest/download/Grif-mac-apple-silicon.dmg) and drag Grif to Applications. You also need a signed-in Claude Code or Codex and a personal Garmin key.

## Running from source

You need Node, Rust and a signed-in Claude Code (`claude auth login`) or Codex (`codex login`). Tried on a Mac; Windows and Linux are not checked yet.

    npm install
    npm run app     # development
    npm run dist    # the app lands in src-tauri/target/release/bundle

On first launch, paste your personal key from https://connect.garmin.com/app/settings/personalApiToken.

## Where your data goes

- The database stays on your computer (macOS: `~/Library/Application Support/app.grif.desktop/grif.db`) and is not encrypted. Keys are kept in the system keychain.
- Workouts, sleep, HRV, your profile, notes and the conversation are sent to Claude or Codex. Your GPS route is not.
- Map images come from OpenStreetMap, which can therefore see the area you are viewing.

## Trying it without a key

    npm run mock
    GRIF_GARMIN_URL=http://127.0.0.1:4599 GRIF_GARMIN_KEY=skuska GRIF_DATA_DIR=/tmp/grif npm run app
    curl -X POST http://127.0.0.1:4599/new    # adds a run that just finished

Tests: `cd src-tauri && cargo test`

## Signing on a Mac

Without a signature, macOS asks for keychain access again after every build. If you have a certificate, create `src-tauri/tauri.macos.conf.json` (ignored by git):

    { "bundle": { "macOS": { "signingIdentity": "certificate fingerprint or name" } } }

## Licence

[MIT](LICENSE)
