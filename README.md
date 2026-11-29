# Holdshort

A ground-operations and terminal-airspace ATC simulator built with Tauri (Rust core + React/Canvas frontend). macOS (Apple Silicon) first; Windows later.

Holdshort uses real-world taxiway, runway and gate geometry from OpenStreetMap, A* taxi routing, a ramp/ground/tower clearance state machine, Approach vectoring (heading, altitude, speed) and procedural AI traffic. Arrivals are flown in from a spawn point onto final rather than teleported onto the runway.

Every position the human controller is not working runs on its own AI timer (pushback, taxi, takeoff, approach clearance), so a single-position session still produces a complete, moving traffic flow.

## Features

- **Positions.** Delivery, Ground, Tower, Approach and Center. Legacy Ramp profiles remain loadable as a compatibility alias. On launch you pick an airport and a position.
- **Station-dependent views.** Delivery/Ground use ASDE-X/SMR, SAID reference, or Tower Cab; Tower uses Tower Cab, ASDE-X/SMR, or SAID reference; Approach uses STARS terminal radar or Tower Cab; Center has a wide-range ERAM-style Center radar view. The SAID-style view shows transponder tracks as a non-interactive reference. Center datablocks show filed routes; Center works departures through a 150NM local training area, guides them direct after initial climb, supports vectors, direct-to-airport or published Finnish or Swedish en-route fixes (`DCT <ICAO|FIX>`), and follows filed airway fixes. Procedural traffic uses regional choices from the 201-airport catalog; routes use Finland’s published RNAV network when both endpoints connect within 100NM, then fall back to direct routing. Broader multi-country routes, sector boundaries, and inter-center handoffs remain future work.
- **Scope tooling.** A scope command line, DCB, datablocks, handoff tracking, point-outs and controller messaging.
- **Voice.** Speech-to-text on the mic (whisper.cpp through the Rust backend), a clearance/intent parser, spoken pilot readbacks and ATIS.
- **Training.** The whole app is the training simulator: procedural traffic, runway/taxiway/airborne safety monitoring, pause/resume, replay checkpoints, explainable scoring and exportable debrief reports. There is no separate scenario picker.
- **Plugins.** A read-only plugin SDK: plugins run in a sandboxed `<iframe>` and receive a live feed of traffic, airport and theme data over `postMessage` (see `src/pluginProtocol.ts`). They cannot issue clearances.
- **Auto-update.** Installed copies check for signed updates on launch.

## Airports

Only KBUR ships inside the app. The catalog lists 201 airports across 15 countries; all others are downloaded on demand. The app fetches the catalog and airport files from this repository over GitHub's raw content CDN, so a new airport JSON plus a catalog entry becomes installable without an app release. Run `python3 scripts/generate_coverage_data.py` to regenerate Pages coverage and sync airport coordinates used by Center routes and the world map.

The converter takes an Overpass JSON response plus the airport code, name, and output path:

```bash
python3 tools/convert_airport.py /path/to/overpass-response.json ICAO "Airport name" crates/atc-core/data/icao.json
```

Then add the airport and region to `catalog.json` and run the coverage generator. The converter transforms OpenStreetMap surface data into the engine's graph format; it does not download the Overpass response itself.

## Project layout

```
crates/atc-core/   simulation engine, no Tauri dependency
  src/             graph, pathfinding, aircraft, clearance state machine,
                   scenarios, traffic generator, training/scoring
  data/            airport JSON files and catalog.json
  tests/           clearance and smoke tests
src-tauri/         Tauri shell: commands, sim tick loop, STT, auto-updater
src/               React/TypeScript frontend
  components/      SurfaceDisplay, TowerCabView, ApproachView, ClearancePanel,
                   TrainingPanel, PluginHost, setup and settings dialogs
tools/             convert_airport.py and Node unit tests for the parsers
scripts/           release.sh, resign-local.sh, serve_docs.py, coverage data
docs/              published coverage page (GitHub Pages)
plans/             planning notes
```

## Development

Requires Node.js, a Rust toolchain and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev       # run the app
npm run build           # type-check and build the frontend
cargo test -p atc-core  # engine tests
```

The TypeScript parser and scope tests in `tools/*_test.cjs` are plain Node scripts, e.g. `node tools/intent_parser_test.cjs`.

## Releasing

Releases are built and published by GitHub Actions (`.github/workflows/release.yml`) whenever a `vX.Y.Z` tag is pushed. Commits to `main` do not update installed apps. Each tagged release gets a signed updater bundle plus `latest.json`; installed copies check that endpoint on launch and offer the update. If the app version already matches the latest release, no update banner appears.

```bash
scripts/release.sh 0.34.0
```

This bumps the version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, commits, tags and pushes. Watch the build at https://github.com/ker0s3ner/holdshort/actions. The current app version is in `package.json`.

`.github/workflows/pages.yml` publishes `docs/`.

### Update signing key

Update packages are signed with a minisign keypair generated locally (`.tauri/holdshort.key`, gitignored, **do not commit it**). The public key lives in `src-tauri/tauri.conf.json`. The private key and its password are the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets on the GitHub repo, used only by the release workflow. If the key is lost, generate a new one and update the public key in `tauri.conf.json`; existing installs cannot verify updates signed with a different key and need a one-time manual reinstall.

## Attribution

Airport surface data is derived from OpenStreetMap contributors (ODbL), see the in-app attribution line. Tower Cab satellite imagery is served by Esri World Imagery (Esri, Maxar, Earthstar Geographics).
