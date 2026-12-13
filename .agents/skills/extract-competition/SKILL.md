---
name: extract-competition
description: Import or update Streetlifting competitions in backend/data/competitions (competition.toml, entries.csv) from results pages, PDFs, spreadsheets, FinalRep screenshots, Instagram posts or meet announcements. Use whenever the user wants to add, import, extend or correct a competition or its results, pastes a results, Instagram or FinalRep link, points to an issue asking for a meet, or announces an upcoming meet, even if they never say "extract".
---

# Extract competition data

The archive is a public record that athletes, federations and record lists rely on, so every value written must be traceable to the source or to a default these files state. Guessing silently corrupts rankings in ways nobody notices later. When evidence cannot settle a value, ask, and keep working on the rows that do not depend on the answer.

1. **Read the source** once before creating anything. If it is unreachable or behind a login, stop and ask the user for another form of it (screenshots, an export, a public page); there is nothing to isolate yet.

2. **Locate** the competition, without changing the checkout, both on the latest `origin/main` and in the live archive:

   ```sh
   git fetch origin main
   git ls-tree -r -d --name-only origin/main backend/data/competitions | grep -i <word-from-name>
   curl -s 'https://api.openstreetlifting.org/api/v1/competitions?q=<words+from+name>&page_size=20'
   ```

   An existing competition keeps its directory and slug, because URLs and athlete histories point at it. When the live archive serves the competition but `origin/main` has no files for it, another import is probably in flight: reuse the live slug and report the likely duplicate. A new competition goes in `<federation-slug>/<start-year>/<competition-slug>/`, and the directory name becomes the slug.

3. **Isolate** the work in a worktree so the user's checkout and any other import in progress stay untouched, and every later step happens inside it (paths below are relative to it):

   ```sh
   git worktree add ../osl-import-<competition-slug> -b import/<competition-slug> origin/main
   ```

   Run every `cargo` command of this skill, including those in the references, with `CARGO_TARGET_DIR=<main-checkout>/backend/target`: sharing the main checkout's build directory avoids rebuilding the whole backend from scratch in each new worktree.

4. **Read the rules** before extracting: [references/format.md](references/format.md) always; [references/athletes.md](references/athletes.md) when the source has results; [references/sources.md](references/sources.md) for Instagram carousels, FinalRep screenshots or third-party aggregators.

5. **Extract** each row from the source, keeping failed attempts: they are part of the record and feed attempt statistics. When published RIS is available and bodyweight is missing, follow [bodyweight recovery](references/format.md#bodyweight-recovery) before validating.

6. **Resolve identities** of every athlete the source introduces before writing their name or country, because a spelling variant silently creates a second athlete. Run the lookup on all names at once from the worktree, then apply [references/athletes.md](references/athletes.md):

   ```sh
   .agents/skills/extract-competition/scripts/lookup_athletes.py --file names.txt   # one "First Last" per line
   ```

   Keep `names.txt` outside the repo. The output stays short on purpose; rerun with `--max-partial 20` for one name when its partial matches deserve a closer look.

7. **Merge.** Add rows and fill empty cells; leave existing data outside the source's scope alone, since it may come from a source you have not seen. Explain any correction with its evidence. Append to `sources`, keeping earlier entries.

8. **Validate** from `backend` until there are no errors:

   ```sh
   CARGO_TARGET_DIR=<main-checkout>/backend/target cargo run -p osl_importer --bin import -- prepare data/competitions/<path>
   CARGO_TARGET_DIR=<main-checkout>/backend/target cargo run -p osl_importer --bin import -- competitions data/competitions/<path> --dry-run
   ```

   Keep and report warnings about missing evidence; they tell the user what to chase. The one error to leave in place is a published place that contradicts the source's totals or scores: the organiser has to settle it, so stop iterating once it is the only error, and report it with both values. Because `prepare` stops on that error, it will not fill derived columns such as `Best*`; write those from the source's attempts yourself. A nonempty suppression list needs the existing `OSL_PRIVACY_KEY`. Without it, add `--skip-privacy-check` and report suppression checks as outstanding. Suppressions honour athletes who asked to be removed, and a new key would make every existing record unverifiable, so never generate one or work around a suppression match.

9. **Reconcile** before reporting success:
   - Every source row is imported, already present, or reported as unresolved.
   - Each `TotalKg` matches the source total and any complete breakdown; report mismatches as they are rather than "fixing" them.
   - Each `Place` matches the source's results; report every place that contradicts the source's totals or scores.
   - `git diff --stat origin/main` touches only this competition.

10. **Report** in this order: worktree path and branch; changed files; added categories and athletes; validation and total checks; defaulted or missing countries; declared `rank_by` rules; unresolved evidence and open questions. Import into a database and commit only when asked: the user reviews the data first.

11. **PR, on request:** one PR per competition from `import/<competition-slug>`, with the one-line body `Import [<competition>](<source URL>) (closes #<issue>).`, dropping the closing reference when there is no issue.

12. **Clean up** once the work is pushed (or the PR is open), or the user has said to drop it. From the main checkout:

    ```sh
    git worktree remove ../osl-import-<competition-slug>
    git branch -D import/<competition-slug>   # only if nothing was committed
    ```

    `git worktree remove` refuses when the worktree holds uncommitted changes. That refusal protects work the user has not seen, so ask instead of adding `--force`.
