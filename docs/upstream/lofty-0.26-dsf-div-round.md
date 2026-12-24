# Entwurf: Fehlerbericht an lofty-rs (nicht gesendet)

Gefunden mit der eigenen Fuzzing-Harness (H1, `make fuzz`, Ziel `tags-file`), im Projekt als
BUG-051 geführt. Abgefangen im Programm an der Aufrufstelle (`jam_tags::fileinfo::read`,
`jam_core::guard`). Versand entscheidet der Projektinhaber.

- Projekt: https://github.com/Serial-ATA/lofty-rs (Lizenz MIT OR Apache-2.0)
- Version: lofty 0.26.0
- Art: arithmetischer Überlauf (Panik im Debug-Bau / mit `overflow-checks`; im Release-Bau
  Umbruch und dadurch eine falsche `overall_bitrate`)

---

**Title:** DSF: integer overflow in `div_round` when the file-size field is huge
(`dsf/properties.rs:191`)

**Description**

Reading a DSF file whose header `total file size` field (bytes 12..20 of the `DSD ` chunk) is
very large panics with `attempt to add with overflow` in builds with overflow checks:

```
panicked at lofty-0.26.0/src/util/math.rs:26:1:
attempt to add with overflow
  3: div_round                       (src/util/math.rs:19)
  4: dsf::properties::read_properties (src/dsf/properties.rs:191)
  5: dsf::read::read_from            (src/dsf/read.rs:91)
  ...
  8: Probe::read                     (src/probe.rs:468)
```

`total_file_size.saturating_mul(8)` saturates to `u64::MAX`, and `div_round` then computes
`self + (rhs >> 1)`, which overflows for any `millis >= 2`. In release builds the addition
wraps and `overall_bitrate` becomes a small wrong value.

**Reproduction** (self-made file, no third-party data)

1. Take any valid DSF file (e.g. 2 channels, 1000 samples, written by any DSF writer).
2. Set bytes 12..20 (little-endian `u64`, total file size) to `0x5555_5555_5555_5555`.
3. `lofty::probe::Probe::open(path)?.guess_file_type()?.read()` with default options in a
   debug build → panic.

**Suggested fix**

Use checked/saturating arithmetic in `div_round` (e.g. `self / rhs + u64::from(self % rhs >=
rhs.div_ceil(2))`), or clamp `total_file_size` to the real stream length before computing the
bitrate. The same helper is used for other formats, so a fix in `div_round` covers all callers.
