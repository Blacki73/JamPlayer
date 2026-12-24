# Entwurf: Fehlerbericht an Symphonia (nicht gesendet)

Gefunden mit der eigenen Fuzzing-Harness (H1, `make fuzz`, Ziel `decoder`), im Projekt als
BUG-052 geführt. Abgefangen im Programm an der Aufrufstelle (`jam_audio::FileDecoder`,
`jam_core::guard`). Versand entscheidet der Projektinhaber. Die auslösenden Eingaben sind
mutierte, selbst erzeugte Dateien (`testdata/own/fuzz/decoder-panic-cd1297b4.case`,
`decoder-panic-fa779cef.case`; erste Zeile = Endung, danach die Datei).

- Projekt: https://github.com/pdeljanov/Symphonia (Lizenz MPL-2.0)
- Versionen: symphonia-format-riff 0.6.1, symphonia-bundle-flac 0.6.1
- Art: arithmetische Überläufe (Panik im Debug-Bau / mit `overflow-checks`; im Release-Bau
  Umbruch: falsche Paketgröße bzw. falsche Samples, keine Panik)

---

**Title:** Integer overflows on malformed input in `FormatPcm::make_packet_info` (riff) and
`decorrelate_mid_side` (flac)

**1. `symphonia-format-riff` `src/common.rs:215`**

```
panicked at symphonia-format-riff-0.6.1/src/common.rs:215:25:
attempt to multiply with overflow
  3: FormatPcm::make_packet_info   (src/common.rs:215)
  4: aiff::chunks::CommonChunk::packet_info (src/aiff/chunks.rs:185)
  5: AiffReader::try_new           (src/aiff/mod.rs:211)
  ...
  9: Probe::probe                  (symphonia-core src/formats/probe.rs:457)
```

`(self.bits_per_sample / 8) * num_channels` is computed in `u16`. An AIFF `COMM` chunk with
e.g. 32 bits per sample and a large channel count overflows. Reproduction (verified): a
minimal AIFF with `COMM` = 0x4000 channels, 4 frames, 32 bits, 44100 Hz and a 72-byte `SSND`
chunk; probe it in a debug build. Suggested fix: compute in `u32` (`u32::from(bits / 8) *
u32::from(num_channels)`) and/or reject channel counts the `Channels` type cannot represent.

**2. `symphonia-bundle-flac` `src/decoder.rs:73`**

```
panicked at symphonia-bundle-flac-0.6.1/src/decoder.rs:73:14:
attempt to add with overflow
```

In `decorrelate_mid_side`, `(mid + side) >> 1` overflows `i32` when a corrupt subframe
yields extreme samples (found with FLAC in Matroska, mutated file; a minimal reproduction
was not derived – the input is attached as is). Suggested fix: `wrapping_add`/`wrapping_sub`
(the reference decoder's behaviour on such input is unspecified anyway), or compute in `i64`.
The same pattern exists in `decorrelate_left_side` / `decorrelate_right_side`
(`*s += *r` etc.).
