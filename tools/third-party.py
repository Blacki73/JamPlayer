#!/usr/bin/env python3
"""Lizenzhinweise der eingebundenen Rust-Bibliotheken erzeugen bzw. prüfen (F7).

    tools/third-party.py write   # packaging/common/licenses/THIRD-PARTY-LICENSES-<prog>.txt
    tools/third-party.py check   # Liste der Crates gegen `cargo tree` (make dist / check-dist)

Grundlage ist `cargo tree -e normal` je Programm (jamplayer, jam-skin-editor) für
x86_64-unknown-linux-gnu, also alle Bibliotheken, die in das Programm gebaut werden (dazu die
prozeduralen Makros, die nur beim Bauen laufen – lieber zu viel als zu wenig). Je Crate
stehen Name, Version, Lizenzangabe (SPDX) und Autoren in der Datei, dazu alle mitgelieferten
Lizenz- und Hinweisdateien (`LICENSE*`, `LICENCE*`, `COPYING*`, `NOTICE*`, `COPYRIGHT*`),
gleiche Texte nur einmal. Liefert ein Crate keine Datei, gilt der Standardtext seiner Lizenz
aus dem Anhang. Die Quellen liegen nach `cargo fetch` unter `$CARGO_HOME/registry/src`.
"""

import hashlib
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'packaging', 'common', 'licenses')
PROGRAMS = ['jamplayer', 'jam-skin-editor']
TARGET = 'x86_64-unknown-linux-gnu'
NAMES = re.compile(r'^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)', re.I)


def cargo(*args):
    return subprocess.run(['cargo', *args], cwd=ROOT, check=True, capture_output=True,
                          text=True).stdout


def crates(prog):
    """(Name, Version) aller fremden Crates des Programms, sortiert."""
    out = cargo('tree', '-p', prog, '-e', 'normal', '--prefix', 'none', '--target', TARGET,
                '--format', '{p}')
    seen = set()
    for line in out.splitlines():
        line = line.replace(' (*)', '').strip()
        if not line or '(/' in line or '(proc-macro)' == line:
            # Pfad-Abhängigkeiten (eigene Crates des Workspace)
            continue
        parts = line.split()
        name, ver = parts[0], parts[1].lstrip('v')
        seen.add((name, ver))
    return sorted(seen)


def metadata():
    m = json.loads(cargo('metadata', '--format-version', '1', '--locked',
                         '--filter-platform', TARGET))
    return {(p['name'], p['version']): p for p in m['packages']}


def license_files(pkg):
    d = os.path.dirname(pkg['manifest_path'])
    files = []
    for f in sorted(os.listdir(d)):
        p = os.path.join(d, f)
        if os.path.isfile(p) and NAMES.match(f):
            files.append(p)
    lf = pkg.get('license_file')
    if lf:
        p = os.path.join(d, lf)
        if os.path.isfile(p) and p not in files:
            files.append(p)
    return files


def render(prog, meta):
    head = f'''JamPlayer – Lizenzhinweise der eingebundenen Bibliotheken ({prog})
{'=' * (60 + len(prog))}

Das Programm `{prog}` (GPL-3.0-or-later) enthält, in ausführbarer Form hineingebunden, die
folgenden Rust-Bibliotheken Dritter. Ihre Lizenzen (MIT, BSD, Apache-2.0, ISC, Zlib,
MPL-2.0 u. a.) verlangen, dass Urheberrechtsvermerk und Lizenztext der Weitergabe beiliegen;
das leistet diese Datei. Bei mehreren Lizenzen zur Wahl („A OR B“) nutzt JamPlayer eine mit der
GPL-3.0-or-later verträgliche. Quelltext: unverändert auf crates.io
(https://crates.io/crates/<name>/<version>). Erzeugt mit tools/third-party.py.

'''
    lines = [head, 'Bibliotheken\n------------\n\n']
    texts = {}  # hash → (Text, [crate])
    missing = []
    for name, ver in crates(prog):
        pkg = meta[(name, ver)]
        lic = pkg.get('license') or '(siehe Lizenzdatei)'
        authors = ', '.join(pkg.get('authors') or []) or '–'
        files = license_files(pkg)
        refs = []
        for f in files:
            t = open(f, encoding='utf-8', errors='replace').read().strip()
            h = hashlib.sha256(t.encode()).hexdigest()[:12]
            texts.setdefault(h, (t, []))[1].append(f'{name} {ver} ({os.path.basename(f)})')
            refs.append(h)
        if not files:
            missing.append(f'{name} {ver}')
        lines.append(f'{name} {ver}\n  Lizenz: {lic}\n  Autoren: {authors}\n')
        lines.append('  Texte: ' + (', '.join(f'[{r}]' for r in refs) if refs
                                    else 'MIT-Text im Anhang (keine Datei im Paket)') + '\n\n')
    lines.append('\nLizenztexte\n-----------\n\n')
    for h, (t, who) in sorted(texts.items(), key=lambda x: x[1][1][0]):
        lines.append(f'[{h}] für: ' + '; '.join(who) + '\n\n' + t + '\n\n' + '-' * 72 + '\n\n')
    if missing:
        lines.append('Anhang: Standardtexte\n---------------------\n\n'
                     'Folgende Crates liefern keine eigene Lizenzdatei. Alle bieten MIT an '
                     '(sonst bricht die Erzeugung ab); es gilt der MIT-Text mit den Autoren aus '
                     'Cargo.toml als Urhebern:\n\n')
        for c in missing:
            pkg = meta[tuple(c.split())]
            lic = pkg.get('license') or ''
            if 'MIT' not in lic:
                raise SystemExit(f'third-party: {c}: keine Lizenzdatei und kein MIT ({lic})')
            who = ', '.join(pkg.get('authors') or []) or f'die Autoren von {pkg["name"]}'
            lines.append(f'{c}\n\n' + MIT.format(who=who) + '\n' + '-' * 72 + '\n\n')
    return ''.join(lines)


MIT = """MIT License

Copyright (c) {who}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""


def path(prog):
    return os.path.join(OUT, f'THIRD-PARTY-LICENSES-{prog}.txt')


def listed(text):
    """Crates aus dem Abschnitt „Bibliotheken“ einer erzeugten Datei."""
    body = text.split('Bibliotheken\n------------\n', 1)[1].split('\nLizenztexte\n', 1)[0]
    return sorted(tuple(l.split()[:2]) for l in body.splitlines()
                  if l and not l.startswith(' '))


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else 'check'
    if mode == 'write':
        meta = metadata()
        for prog in PROGRAMS:
            with open(path(prog), 'w', encoding='utf-8') as f:
                f.write(render(prog, meta))
            print(f'third-party: {path(prog)}')
        return 0
    bad = 0
    for prog in PROGRAMS:
        want = crates(prog)
        try:
            have = listed(open(path(prog), encoding='utf-8').read())
        except FileNotFoundError:
            have = []
        if have != want:
            extra = sorted(set(want) - set(have))
            print(f'third-party: {prog}: Liste veraltet, fehlen {extra[:10]}…; '
                  'neu erzeugen mit tools/third-party.py write', file=sys.stderr)
            bad = 1
        else:
            print(f'third-party: {prog}: {len(want)} Crates mit Lizenzhinweis')
    return bad


if __name__ == '__main__':
    sys.exit(main())
