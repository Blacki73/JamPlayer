#!/usr/bin/env python3
"""Sicherheitsmeldungen (H6): Cargo.lock gegen eine lokale Kopie der RustSec-Datenbank.

Aufruf (über `make audit`, das die Datenbank vorher holt):
    tools/audit.py --db ~/.cache/jamplayer-audit/db/advisory-db-main [Cargo.lock]

Eigener kleiner Abgleich statt `cargo audit` (nicht im Container, bräuchte eigene
Abhängigkeiten): je Paket aus Cargo.lock die Meldungen unter `crates/<name>/`, ein Paket ist
betroffen, wenn seine Version unter keine Angabe in `patched` oder `unaffected` fällt.
Zurückgezogene Meldungen (`withdrawn`) zählen nicht. Meldungen mit `informational`
(z. B. „unmaintained“, „unsound“) werden als Hinweis gezeigt, nicht als Fund.

Bewusst ignorierte Meldungen stehen mit Begründung in `tools/audit-ignore.txt`
(eine Kennung je Zeile, `#` für Kommentare).

Exit-Code: 0 ohne Fund, 1 mit Fund, 2 bei Bedienfehlern.
"""

import argparse
import os
import re
import sys
import tomllib

VERSION = re.compile(r"^(\d+)(?:\.(\d+))?(?:\.(\d+))?(?:-([0-9A-Za-z.-]+))?(?:\+.*)?$")


def parse_version(text):
    """`1.2.3-beta.1` → ((1, 2, 3), Vorabteil oder None, Anzahl angegebener Stellen)."""
    m = VERSION.match(text.strip())
    if not m:
        raise ValueError(f"Version nicht lesbar: {text!r}")
    parts = [int(p) if p is not None else 0 for p in m.group(1, 2, 3)]
    given = sum(1 for p in m.group(1, 2, 3) if p is not None)
    return tuple(parts), m.group(4), given


def pre_key(pre):
    """Ordnung der Vorabteile nach SemVer (ohne Vorabteil ist größer)."""
    if pre is None:
        return (1,)
    key = []
    for ident in pre.split("."):
        key.append((0, int(ident), "") if ident.isdigit() else (1, 0, ident))
    return (0, tuple(key))


def cmp(a, b):
    """Vergleicht (Zahlen, Vorabteil)."""
    ka = (a[0], pre_key(a[1]))
    kb = (b[0], pre_key(b[1]))
    return (ka > kb) - (ka < kb)


def caret_upper(nums, given):
    major, minor, patch = nums
    if major > 0 or given == 1:
        return (major + 1, 0, 0)
    if minor > 0 or given == 2:
        return (0, minor + 1, 0)
    return (0, 0, patch + 1)


def tilde_upper(nums, given):
    major, minor, _ = nums
    if given == 1:
        return (major + 1, 0, 0)
    return (major, minor + 1, 0)


def matches_one(version, comparator):
    """Eine Angabe wie `>= 1.2.3`, `^0.4`, `~1.2`, `= 1.0.0` oder `1.2` (wie `^`)."""
    comparator = comparator.strip()
    m = re.match(r"^(>=|<=|>|<|=|\^|~)?\s*(.+)$", comparator)
    op, rest = m.group(1) or "^", m.group(2)
    if rest == "*":
        return True
    nums, pre, given = parse_version(rest)
    bound = (nums, pre)
    c = cmp(version, bound)
    if op == ">=":
        return c >= 0
    if op == ">":
        return c > 0
    if op == "<=":
        return c <= 0
    if op == "<":
        return c < 0
    if op == "=":
        if given < 3:
            upper = caret_upper(nums, given) if given == 1 else tilde_upper(nums, given)
            return c >= 0 and cmp(version, (upper, "0")) < 0
        return c == 0
    upper = caret_upper(nums, given) if op == "^" else tilde_upper(nums, given)
    # Vorabversionen der oberen Grenze liegen außerhalb (`< upper-0`)
    return c >= 0 and cmp(version, (upper, "0")) < 0


def matches(version, requirement):
    """Alle Teile einer durch Kommas getrennten Anforderung müssen passen."""
    return all(matches_one(version, part) for part in requirement.split(",") if part.strip())


def front_matter(path):
    """TOML-Block am Anfang einer Meldung (```toml … ```)."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    m = re.search(r"```toml\n(.*?)\n```", text, re.S)
    if not m:
        return None
    data = tomllib.loads(m.group(1))
    t = re.search(r"^# (.+)$", text[m.end():], re.M)
    data.setdefault("advisory", {}).setdefault("title", t.group(1).strip() if t else "")
    return data


def affected(version, versions):
    for key in ("patched", "unaffected"):
        for req in versions.get(key, []):
            if matches(version, req):
                return False
    return True


def load_ignored(path):
    ids = set()
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            for line in f:
                line = line.split("#", 1)[0].strip()
                if line:
                    ids.add(line)
    return ids


def selftest():
    """Prüft den Versionsabgleich an festen Fällen (ohne Datenbank)."""
    v = lambda s: parse_version(s)[:2]  # noqa: E731
    cases = [
        ("1.2.3", ">= 1.2.0", True),
        ("1.2.3", ">= 1.2.4", False),
        ("1.2.3", "< 1.2.3", False),
        ("0.4.5", "^0.4.2", True),
        ("0.5.0", "^0.4.2", False),
        ("0.0.3", "^0.0.3", True),
        ("0.0.4", "^0.0.3", False),
        ("1.9.0", "^1.2", True),
        ("2.0.0", "^1.2", False),
        ("1.2.9", "~1.2.3", True),
        ("1.3.0", "~1.2.3", False),
        ("0.3.1", ">= 0.2.5, < 0.3.2", True),
        ("0.3.2", ">= 0.2.5, < 0.3.2", False),
        ("1.0.0-beta.2", ">= 1.0.0", False),
        ("1.0.0-beta.2", ">= 1.0.0-beta.1", True),
        ("0.31.0-beta.5", "^0.30", False),
        ("1.4.0", "= 1.4.0", True),
        ("1.4.1", "= 1.4", True),
        ("2.0.0", "1.4", False),
        ("3.0.0", "*", True),
    ]
    bad = [(a, r, w) for a, r, w in cases if matches(v(a), r) != w]
    assert not bad, f"Versionsabgleich falsch: {bad}"
    adv = {"patched": [">= 2.0.1", "^1.9.4"], "unaffected": ["< 1.0.0"]}
    assert affected(v("1.9.3"), adv) and affected(v("2.0.0"), adv)
    assert not affected(v("1.9.5"), adv) and not affected(v("0.9.0"), adv)
    assert not affected(v("2.1.0"), adv)
    print("audit: Selbsttest bestanden")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--selftest", action="store_true", help="nur den Versionsabgleich prüfen")
    ap.add_argument("--db", help="Verzeichnis der advisory-db (mit crates/)")
    ap.add_argument("lock", nargs="?", default="Cargo.lock")
    ap.add_argument(
        "--ignore",
        default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "audit-ignore.txt"),
    )
    args = ap.parse_args()
    if args.selftest:
        selftest()
        return 0
    if not args.db:
        ap.error("--db fehlt")
    crates_dir = os.path.join(args.db, "crates")
    if not os.path.isdir(crates_dir):
        print(f"audit: keine Datenbank unter {args.db}", file=sys.stderr)
        return 2
    with open(args.lock, "rb") as f:
        lock = tomllib.load(f)
    ignored = load_ignored(args.ignore)
    findings, notes, checked = [], [], 0
    for pkg in lock.get("package", []):
        # alle Pakete, auch Pfadabhängigkeiten: `vendor/softbuffer` trägt den Namen und die
        # Version der Vorlage; eigene `jam-*`-Crates haben keine Meldungen
        checked += 1
        name, ver = pkg["name"], pkg["version"]
        version = parse_version(ver)[:2]
        adir = os.path.join(crates_dir, name)
        if not os.path.isdir(adir):
            continue
        for fname in sorted(os.listdir(adir)):
            if not fname.endswith(".md"):
                continue
            data = front_matter(os.path.join(adir, fname))
            if not data:
                continue
            adv = data.get("advisory", {})
            if adv.get("withdrawn"):
                continue
            if not affected(version, data.get("versions", {})):
                continue
            aid = adv.get("id", fname[:-3])
            line = f"{aid}  {name} {ver}  {adv.get('title') or adv.get('url', '')}"
            patched = ", ".join(data.get("versions", {}).get("patched", [])) or "keine"
            line += f"  (behoben: {patched})"
            if aid in ignored:
                notes.append("ignoriert: " + line)
            elif adv.get("informational"):
                notes.append(f"Hinweis ({adv['informational']}): " + line)
            else:
                findings.append(line)
    print(f"audit: {checked} Pakete geprüft ({args.lock})")
    for n in notes:
        print("  " + n)
    for f in findings:
        print("  FUND: " + f)
    if findings:
        print(f"audit: {len(findings)} Fund(e)")
        return 1
    print("audit: keine Funde")
    return 0


if __name__ == "__main__":
    sys.exit(main())
