# Contributing

Thanks for helping with Liriko.

1. Branch from **`dev`**, not `main`.
2. Keep changes focused. One feature or fix per pull request.
3. Make sure it builds: `cd src-tauri && cargo build` (CI builds Windows and macOS for every push).
4. Open the pull request against `dev`.

`main` only receives tested changes from `dev`, and releases are tagged from `main`.

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for how the app is put together.
