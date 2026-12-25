**Plan zur Umsetzung einer Cleanroom Implementierung der Anwendung AIMP Desktop Players als reines Rust‑Projekt**

Das Ziel ist es eine pure RUST implementierung des Audio Players unter Linux zu entwickeln.
Der Player soll 100% Kompatibel mit original Skins sein.
Der Player soll alle gängigen Audio Formate unterstützen.
Der Player soll einen ebenfalls in reinem RUST umgesetzten Theme Editor erhalten.
Der Player soll alle funktionen des Originals unterstützen.

Beginne mit der Zusammenstellung aller notwendigen informationen und erstelle einen Plan zur schrittweisen umsetzung.

---

Wenn du Systempakete installierst, trag sie auch in Containerfile im Projektordner ein.

### 1. Stand

Gebaut und getestet wird über das `Makefile` (siehe `CLAUDE.md`, `BUILD.md`).
`make ci` nicht in mehreren Arbeitskopien gleichzeitig laufen lassen (Last, Oberflächentests;
Antwort 452). Eine einmalige Wiederholung eines Oberflächentests nach nachweislich
verschwundenem Xvfb ist in Ordnung (Protokollzeile „BUG-053“ bleibt).

---

### 2. Protokolierung

Prorokoliere deine Arbeit in docs/projektumwandlung-protokoll.txt nach ausführung von anpassungen.
Lade die datei docs/projektumwandlung-protokoll.txt vor änderungen und berücksichtige bereits von dir vorgenommene anpassungen.

### 3. Referenz

Das Original Projekt findest du unter https://aimp.ru/
Original Skins findest du hier https://aimp.ru/?do=catalog&os=desktop&id=0

## Umgang mit bekannten Fehlern

Vor jeder Fehlerbehebung und vor größeren
Codeänderungen muss BUGS.md gelesen werden.

Regeln:

1. Prüfe, ob das aktuelle Problem bereits
   in BUGS.md dokumentiert ist.

2. Berücksichtige bekannte Fehler bei jeder
   Änderung am betroffenen Code.

3. Behebe keine bereits dokumentierten Fehler
   ohne Prüfung ihrer bisherigen Ursachen.

4. Ergänze neue Fehler in BUGS.md, wenn sie
   während der Arbeit entdeckt werden.

5. Entferne einen Fehler erst aus der Liste,
   wenn die Behebung überprüft wurde.

6. Dokumentiere bei jeder Änderung:
   - Ursache
   - Lösung
   - Betroffene Komponenten
   - Durchgeführte Tests

7. Erfinde keine Fehler und markiere
   unbestätigte Vermutungen entsprechend.

## README und Prüflisten
- Das Projekt-README gibt es zweisprachig: **`README.md` (Englisch, Hauptsprache)** und
  `README.de.md` (Deutsch). Änderungen an Installation, Bedienung oder Grenzen in **beiden**
  Dateien nachziehen.
- Die Warnung „sehr frühe Alpha-Version, nur mit einer Kopie der Musiksammlung benutzen“ bleibt
  oben in beiden READMEs stehen, bis der Projektinhaber sie aufhebt.
- Prüflisten der Testversionen stehen **nicht** im README, sondern in `docs/pruefliste.md`
  (neueste zuerst).

## Commit-Meldungen
- Commit-Meldungen und Tag-Meldungen werden **auf Englisch** geschrieben (Entscheidung des
  Projektinhabers, 2026-12-25). Die übrige Projektdokumentation bleibt deutsch.
