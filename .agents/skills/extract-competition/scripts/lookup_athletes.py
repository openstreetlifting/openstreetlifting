#!/usr/bin/env python3
"""Find archive athletes whose names resemble the ones a source introduces.

Rows matching every name part come first; rows matching only some (marked ~)
are listed only when nothing matched fully (or with --partial-always), capped by
--max-partial. API hits are listed only when they match every
part. Searches every backend/data/competitions/**/entries.csv (complete, including
unranked and non-MPDS athletes) and, unless --no-api is given, the public
rankings API. Each name part is matched on its own, accent- and case-folded and with a small
spelling tolerance, so swapped names, accent variants and near-misspellings
(Chevilard / Chevillard) still surface; a human decides which are the same person.

Usage (from anywhere inside the repo or a worktree of it):
  scripts/lookup_athletes.py "Aubin Chevillard" "Clement D'Almeida"
  scripts/lookup_athletes.py --no-api --file names.txt   # one name per line
"""

import argparse
import csv
import difflib
import json
import subprocess
import sys
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
from collections import defaultdict
from pathlib import Path

API = "https://api.openstreetlifting.org/api/v1/rankings"


def fold(text):
    text = unicodedata.normalize("NFKD", text or "")
    text = "".join(c for c in text if not unicodedata.combining(c))
    return "".join(c if c.isalnum() else " " for c in text.lower()).split()


def close(part, token):
    if part == token:
        return True
    if min(len(part), len(token)) < 5 or abs(len(part) - len(token)) > 2:
        return False
    return difflib.SequenceMatcher(None, part, token).ratio() >= 0.85


def score_of(tokens, parts):
    return sum(any(close(part, token) for token in tokens) for part in parts)


def repo_data_dir():
    root = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
    ).stdout.strip()
    path = Path(root or ".") / "backend" / "data" / "competitions"
    if not path.is_dir():
        sys.exit(f"cannot find {path}; pass --data-dir")
    return path


def search_local(data_dir, parts):
    hits = defaultdict(lambda: {"countries": set(), "competitions": set(), "score": 0})
    for entries in data_dir.rglob("entries.csv"):
        with entries.open(newline="", encoding="utf-8") as handle:
            for row in csv.DictReader(handle):
                tokens = set(fold(row.get("FirstName")) + fold(row.get("LastName")))
                score = score_of(tokens, parts)
                if not score:
                    continue
                key = (
                    row.get("FirstName", ""),
                    row.get("LastName", ""),
                    row.get("Sex", ""),
                    row.get("Disambiguation", ""),
                )
                hits[key]["score"] = score
                hits[key]["countries"].add(row.get("Country") or "-")
                hits[key]["competitions"].add(str(entries.parent.relative_to(data_dir)))
    return hits


API_CACHE = {}


def fetch(url, attempts=5):
    """GET JSON, backing off on rate limits (the API answers 429 or 403 when hammered)."""
    request = urllib.request.Request(url, headers={"User-Agent": "osl-lookup-athletes/1.0"})
    delay = 1.0
    for attempt in range(attempts):
        try:
            with urllib.request.urlopen(request, timeout=20) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            if error.code not in (403, 429) or attempt == attempts - 1:
                raise
            time.sleep(delay)
            delay *= 2


def search_api_part(part):
    """All athletes the rankings API returns for one name part, cached across names."""
    if part in API_CACHE:
        return API_CACHE[part]
    found, page = {}, 1
    while True:
        query = urllib.parse.urlencode({"q": part, "page_size": 100, "page": page})
        body = fetch(f"{API}?{query}")
        for row in body.get("data", []):
            found[row["athlete"]["athlete_id"]] = row["athlete"]
        if page >= body.get("pagination", {}).get("total_pages", 1):
            break
        page += 1
        time.sleep(0.2)
    API_CACHE[part] = found
    time.sleep(0.2)
    return found


def search_api(parts):
    found, errors = {}, []
    for part in sorted(parts):
        try:
            found.update(search_api_part(part))
        except Exception as error:  # report, never guess
            errors.append(f"{part}: {error}")
    return found, errors


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("names", nargs="*", help='full names as the source writes them')
    parser.add_argument("--file", type=Path, help="file with one name per line")
    parser.add_argument("--data-dir", type=Path, help="backend/data/competitions")
    parser.add_argument("--no-api", action="store_true", help="search local data only")
    parser.add_argument("--partial-always", action="store_true", help="list partial matches even after a full match")
    parser.add_argument("--max-partial", type=int, default=3, help="partial matches to show per name (default 3)")
    args = parser.parse_args()

    names = list(args.names)
    if args.file:
        names += [line.strip() for line in args.file.read_text().splitlines() if line.strip()]
    if not names:
        parser.error("give at least one name")
    data_dir = args.data_dir or repo_data_dir()

    print("rows: first | last | sex | disambiguation | countries | competitions; ~ = partial; api: first | last | sex | country | slug | id\n")
    for name in names:
        parts = set(fold(name))
        local = search_local(data_dir, parts)
        if local:
            ranked = sorted(local.items(), key=lambda item: (-item[1]["score"], item[0]))
            full = [item for item in ranked if item[1]["score"] == len(parts)]
            partial = [item for item in ranked if item[1]["score"] < len(parts)]
            print(f"## {name}: {len(full)} full, {len(partial)} partial")
            # A full match already answers the question; partials then add mostly noise
            # (people sharing a first name), so only show them when nothing matched fully
            # or when asked for with --max-partial.
            limit = args.max_partial if (not full or args.partial_always) else 0
            shown_rows = full + partial[:limit]
            if len(partial) > limit and not full:
                print(f"  ({len(partial) - limit} more partial matches; raise --max-partial to list them)")
            for (first, last, sex, dis), info in shown_rows:
                marker = "" if info["score"] == len(parts) else "~ "
                comps = sorted(info["competitions"])
                shown = ", ".join(comps[:2]) + (f" (+{len(comps) - 2})" if len(comps) > 2 else "")
                print(f"  {marker}{first} | {last} | {sex} | {dis or '-'} | {','.join(sorted(info['countries']))} | {shown}")
        else:
            print(f"## {name}: no match in the repo's entries (API matches, if any, follow)")
        if not args.no_api:
            api, errors = search_api(parts)
            matches = [a for a in api.values() if score_of(set(fold(a["first_name"]) + fold(a["last_name"])), parts) == len(parts)]
            for athlete in sorted(matches, key=lambda a: (a["last_name"], a["first_name"])):
                print(
                    f"  api: {athlete['first_name']} | {athlete['last_name']} | {athlete.get('gender')} | "
                    f"{athlete.get('country') or '-'} | {athlete['slug']} | {athlete['athlete_id']}"
                )
            for error in errors:
                print(f"  api unreachable for {error}: report as an unresolved check")
        print()


if __name__ == "__main__":
    main()
