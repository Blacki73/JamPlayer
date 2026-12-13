# Referenzumgebung des Spec-Teams (AIMP unter Wine)

Entscheidung des Projektinhabers vom 2026-12-11: Das Spec-Team darf Wine und die offiziellen
AIMP-Downloads verwenden, in einem **eigenen Container** (nicht im Build-Container).

## Zweck
Offene Punkte der Specs ([UNBESTÄTIGT]) durch **Benutzen und Beobachten** klären: Darstellung von
Skins (Zeichenarten, Einzelbilder, Ränder, DPI-Auswahl), Verhalten von Skripten und Bindings,
Menüs, Tastenkürzel. Außerdem eigene Test-Skins mit dem offiziellen Skin Editor erstellen und
deren Dateien als Daten analysieren.

## Regeln (Ergänzung zur Grundregel in `PROCESS.md`)
- Erlaubt: Programme starten und bedienen, Bildschirmfotos, Messungen am sichtbaren/hörbaren
  Verhalten, selbst erstellte Dateien (Skins, Playlists, Einstellungen) als Daten analysieren.
- Verboten: Debugger (auch `winedbg`), Wine-Ablaufverfolgung (`WINEDEBUG` bleibt `-all`; keine
  Relay-/API-Traces), Speicherabbilder, Hooks/DLL-Overrides zum Mitschneiden, Lesen oder
  Extrahieren von Ressourcen aus EXE/DLL-Dateien, Disassemblieren/Dekompilieren.
- Die AIMP-Dateien werden nicht ins Image gebaut und nicht eingecheckt; sie liegen nur im Volume.
- Nur Mitglieder des Spec-Teams nutzen die Umgebung; das Implementierungs-Team nicht.
- Jede Beobachtung, die in eine Spec einfließt, nennt Programmversion, DPI-Einstellung, Datum
  und ggf. den Namen des Bildschirmfotos.

## Versionen (Downloads von aimp.ru, Stand 2026-12-11)
| Datei | Quelle | SHA-256 |
|---|---|---|
| `aimp_5.40.2731_w64_no-installer.zip` | `https://aimp.ru/?do=download.file&id=31` | `46eefcf1…7b681` (beim ersten Abruf ermittelt) |
| `aimp_se_5.40.1435_w64.zip` (Skin Editor) | `https://aimp.ru/?do=download.file&id=28` | `a6ff51c1…270bb` (laut Downloadseite) |

## Benutzung
```sh
make spec-ref-image                      # Image bauen (podman)
make spec-ref-run                        # AIMP starten, VNC auf localhost:5900
make spec-ref-run REF_DPI=144            # mit 150 % Skalierung
make spec-ref-run REF_MODE=editor        # Skin Editor
podman exec -it jam-spec-ref shot.sh name   # Bildschirmfoto nach ./spec-ref/shots/name.png
```
### Variante ohne Container-Laufzeit (unshare + chroot)
In Umgebungen ohne `CAP_SYS_ADMIN` (z. B. Agenten-Sandbox), wo podman zwar Images laden, aber
keine Container starten kann (`/proc` nicht einhängbar), gilt dieselbe Umgebung als
Debian-Root-Dateisystem unter `/var/lib/jam-spec-ref/rootfs` (außerhalb des Repos):
```sh
make spec-ref-chroot-setup               # Rootfs aus debian:bookworm-slim + setup.sh (einmalig)
make spec-ref-chroot-run [REF_DPI=…] [REF_MODE=…]
containers/spec-reference/chroot.sh shot.sh name     # Bildschirmfoto
containers/spec-reference/chroot.sh xdotool …         # Bedienung
make spec-ref-chroot-stop
```
Paketinstallation läuft per einfachem `chroot` (voller UID-Bereich für dpkg), der Betrieb per
`unshare -Urm` mit Bind-Mounts von `/proc`, `/sys`, `/dev` und dem Volume. Containerfile und
chroot-Variante nutzen dasselbe `setup.sh`. Erstinbetriebnahme am 2026-12-12 in der
Agenten-Sandbox: Prüfsummen beider Downloads OK, AIMP 5.40.2731 startet (Hauptfenster und
Ersteinrichtungsdialog sichtbar). In der Sandbox dafür installiert (nicht Teil des
Build-Containers): `podman`, `uidmap`.

Das Volume `./spec-ref/` (Wine-Präfix, Downloads, Bildschirmfotos) ist in `.gitignore`.
Bildschirmfotos werden nicht eingecheckt; Specs beschreiben das Beobachtete in Worten/Maßen.

## Schriften (seit 2026-12-13)
Die Referenzumgebung hat einen festen Schriftsatz: `fonts-dejavu-core`, `fonts-liberation` und
`fonts-wine` (in `setup.sh`). `run.sh` kopiert die Wine-Schriften zusätzlich in
`C:\windows\Fonts` des Präfixes. Ohne diesen Schritt ersetzt Wine `Tahoma` durch
`Liberation Sans` (beobachtet). Referenzfotos von vor diesem Datum zeigen Tahoma-Text deshalb
in Liberation Sans. Sie wurden neu aufgenommen; die alten liegen unter `shots/ref-old/`.
Begründung und Ersatztabelle: `docs/spec/skin-text.md` §3.
