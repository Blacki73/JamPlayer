# Build & Test

Alle Abläufe laufen über das `Makefile`.

| Ziel | Zweck |
|---|---|
| `make build` | Debug-Build des gesamten Workspaces |
| `make release` | Release-Build |
| `make test` | Alle Tests |
| `make lint` | `rustfmt --check` + `clippy -D warnings` |
| `make ci` | lint + test (wie CI) |
| `make run` | Player starten |
| `make editor` | Skin-Editor starten |
| `make container-ci` | `make ci` im Container (`Containerfile`, podman/docker via `CONTAINER=`) |

## Voraussetzungen

- Rust stable (siehe `rust-toolchain.toml`), MSRV in `Cargo.toml`
- Systempakete: siehe `Containerfile` (einzige gepflegte Liste)

Das Makefile ergänzt `~/.cargo/bin` im `PATH`, falls rustup dort installiert ist.
