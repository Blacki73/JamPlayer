# softbuffer 0.4.8 (angepasst für JamPlayer)

Unveränderte Kopie von `softbuffer` 0.4.8 (crates.io, Lizenz MIT OR Apache-2.0, siehe
`LICENSE-MIT`, `LICENSE-APACHE`) mit genau einer Änderung:

- `src/backends/wayland/buffer.rs`: `wl_shm::Format::Xrgb8888` → `wl_shm::Format::Argb8888`
  (zweimal). JamPlayer liefert vormultiplizierte Pixel `0xAARRGGBB`, wie Wayland sie für
  `argb8888` erwartet; durchsichtige Skin-Bereiche sind damit auch unter Wayland durchsichtig
  (BUG-013, Rückfrage 147).

Entfernt gegenüber dem Paket: Benchmarks und Dev-Abhängigkeiten (in `Cargo.toml`), da sie
für den Bau nicht gebraucht werden.

Eingebunden über `[patch.crates-io]` im Workspace-`Cargo.toml`. Sobald eine softbuffer-Version
Alpha unter Wayland selbst anbietet, entfällt die Kopie.
