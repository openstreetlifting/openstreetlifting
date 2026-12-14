# Canonical data rules

The schema lives in `backend/crates/osl_importer/src/canonical/{competition,entries,validator}.rs` and [CONTRIBUTING_DATA.md](../../../../backend/docs/src/CONTRIBUTING_DATA.md); check them for any field not covered here.

## competition.toml

```toml
event = "MPDS"
sources = ["https://www.instagram.com/p/xxxx/"]

[competition]
name = "Elite"
start_date = "2026-05-15"
end_date = "2026-05-17"
city = "Sevran"
region = "Île-de-France"
country = "FR"
status = "completed"
rank_by = "total"

[federation]
name = "FNSL"
abbreviation = "FNSL"
country = "FR"
```

- Required: competition name, start date, country, `rank_by`, federation name, `sources`. Omit unknown optional fields and `end_date` for one-day events. Add `venue` when the source names it.
- Country codes are ISO 3166-1 alpha-2; regions are ISO 3166-2 subdivision names.
- `name` drops the federation and year (`Dutch Streetlifting Nationals`, `EUROS` from `EUROS 24`) but keeps identifying edition numbers (`Australian Open Event 3`).
- `event` lists contested movements in `MPDS` order: `MPDS`, `PD` (Classic), also `PDS`, `DS`, `M`. Uncontested movement cells stay empty.
- RIS: calculated for `MPDS`. A non-MPDS event ranks by published RIS only with `rank_by = "ris"` and no weight classes anywhere; see [non-MPDS RIS](../../../../backend/docs/src/DATA_REFERENCE.md#ris-for-non-mpds-events).
- `status`: `draft`, `upcoming`, `live`, `completed`, `cancelled`.

**Announcements** get only `competition.toml` with `status = "upcoming"`, and `event` only when stated. Choose the permanent slug now. When results arrive, add `entries.csv` and set `completed`.

## entries.csv

One row per athlete per category:

```csv
Sex,WeightClassKg,FirstName,LastName,Disambiguation,Country,BodyweightKg,ReportedRis,TotalKg,Status,StatusReason,MuscleUp1Kg,MuscleUp2Kg,MuscleUp3Kg,BestMuscleUpKg,PullUp1Kg,PullUp2Kg,PullUp3Kg,BestPullUpKg,Dips1Kg,Dips2Kg,Dips3Kg,BestDipsKg,Squat1Kg,Squat2Kg,Squat3Kg,BestSquatKg
```

| Field | Rule |
| --- | --- |
| `Sex` | `M` or `F`, from the source; a name is no evidence, and a wrong sex moves the athlete into another ranking |
| `CategorySex` | `MX` for a mixed contest; empty follows `Sex` |
| `WeightClassKg` | Category bound as `80` or `101+`, never `-80` or `+101` |
| `FirstName`, `LastName`, `Disambiguation`, `NativeName` | See `athletes.md` |
| `Country` | See [Country](#country) |
| `BodyweightKg` | Source-measured bodyweight, or an estimate with `BodyweightSource=recovered` per [bodyweight recovery](#bodyweight-recovery) |
| `ReportedRis` | Source RIS score, with or without bodyweight; `ReportedRisEdition` only when the formula is established. A column called "Points" is not RIS until shown to be: check it against a RIS edition, IPF GL or Wilks first, because a wrong score in `ReportedRis` is treated as RIS everywhere. A non-RIS score goes in `ReportedScore` only when the contest ranks by it; otherwise leave it out |
| `TotalKg` | Published total; `prepare` fills it only from a complete breakdown |
| `Place` | The place announced in the source results, for competed athletes of a completed competition; see [Place](#place) |
| `Status` | `competed` (or empty), `disqualified`, `no_show` |
| `StatusReason` | Source reason for a disqualification |
| `DisqualifiedFor` | Cause of a disqualification: `bombed` (a movement with no successful lift), `bodyweight` (missed the weight class), `conduct`. Empty when the source gives no cause; never guess, since only `bombed` keeps the other lifts on the boards and in records |

Keep existing provenance columns; `prepare` sets column order.

### Place

- Copy each place from the source's results, ties included, without computing or reordering any. Places are the organiser's official result; the importer checks them against totals, so a copied place surfaces an organiser error while a computed one hides it.
- A completed competition needs a `Place` for every competed athlete with a result. A bombed-out athlete stays unplaced.
- The contest is the one the organiser placed. When the source places men and women apart, or by weight class, the entries match those contests.
- When the source places a lifter recorded as `disqualified`, keep the source's order for the others and renumber from 1.
- When the source publishes no places, stop and ask the user: computing them would invent an official result.
- When the import fails because a place contradicts the source's totals or scores, keep the published place and report the contradiction. The user contacts the organiser and decides the correction. Rules: [Place](../../../../backend/docs/src/DATA_REFERENCE.md#place).

### Country

An athlete already in the archive keeps their archive country (API `athlete.country` or existing entries), whatever the competition type and even when the source lists none or another one; report a differing source country. For athletes new to the archive, use the source-listed country. When the source omits it:

- **Domestic competition** (any event of a national federation or organiser in its own country: nationals, regionals, series, qualifiers, local classics such as FNSL Interrégionales, AESL Ragnarok Battles or SLI Street): default to the host country.
- **International competition** (opens, undergrounds, Euros, Worlds, expo events such as Arnold Classic): leave the cell empty. The host country is not nationality.

Conflicting countries for one athlete block import; when the archive itself is split, ask which is right and update the affected entries together.

### Categories

- Read the class from the source category, not the bodyweight. Keep federation-specific classes. A placeholder such as `D/C` is not a class; resolve it.
- No classes anywhere: omit `WeightClassKg`. Classes in some contests only: keep the column, leave unclassed rows empty.
- `Division` (first column) only for separate contests sharing sex and class, such as Elite and Open; fill it on every row. A meet that is one division needs none. Placings are per division.
- Mixed contests: real `Sex` on every row and `CategorySex=MX`.
- Ranking: set `rank_by = "total"`, `"ris"` or `"score"` under `[competition]` as the source ranked the meet, and under `[competition.divisions."<Division>"]` for a division ranked otherwise. Use `"score"` with `score_name` and a `ReportedScore` column when the organiser ranks by its own formula. Report contests using unsupported ranking before importing. Rules: [DATA_REFERENCE.md](../../../../backend/docs/src/DATA_REFERENCE.md#ranking).

## Attempts and status

| Cell | Meaning |
| --- | --- |
| `100` | Success at 100 kg |
| `100x` | Failure at 100 kg |
| `0` / `0x` | Success / failure with no added weight |
| Empty | Not attempted or unknown |

- Red or crossed-out attempts are failures (`x`). A bodyweight-only `0` on M, P, or D is a real attempt when the federation allows it. FNSL does not allow a successful zero dip: when it indicates no valid dip, mark the athlete disqualified and leave `BestDipsKg` and `TotalKg` empty; keep any evidenced failed attempts.
- **No-show**: a zero squat with no bodyweight and no real lifts, often zeros everywhere. `Status=no_show`, attempt cells empty, no total or positive RIS. Ask when it could be failed attempts instead.
- **Unranked by the organiser**: an athlete with lifts whom the source gives no total (blank or 0) and no place, for example after a band-assisted or 0 kg lift the federation does not count, or a skipped movement: `Status=disqualified`, the organiser's reason in `StatusReason` (`No muscle-up counted`, `Skipped the muscle-up and dips`), attempts kept as written, no total. The organiser decided the athlete has no result, so the archive must not give them one.
- **Bomb-out**: every attempt in a contested movement failed. Keep the attempts, `Status=disqualified`, `DisqualifiedFor=bombed`, leave that best and `TotalKg` empty, keep any published RIS.
- **Missed weight or ruled out**: an athlete outside their weight class, or disqualified for conduct, keeps their attempts as written with `Status=disqualified` and `DisqualifiedFor=bodyweight` or `conduct`, even when every lift succeeded.
- `prepare` derives `Best*` from attempts. Write a best by hand only when the source gives bests without attempts.
- Record a published `TotalKg` alongside known attempts. A value is a total only when the source or user says so.

## Bodyweight recovery

Whenever a source reports RIS and bodyweight is missing, run the Rust `recover-bodyweight` script automatically for eligible results. Establish the source’s RIS edition from evidence or user confirmation. The competition year alone is insufficient: federations adopt new editions at different times, and the wrong edition yields a plausible but wrong bodyweight. From `backend`, preview before writing:

```sh
cargo run -p recover-bodyweight -- --edition <source-edition> --check data/competitions/<path>
cargo run -p recover-bodyweight -- --edition <source-edition> data/competitions/<path>
```

The script requires an MPDS event, a positive published RIS, a complete total, and `Status=competed`. Preserve measured bodyweights and let the script enforce eligibility, plausible weight classes, score reproduction, and its refusal threshold. Report skipped, rejected, or withheld rows; when the edition is unknown, keep the source score and report recovery as unresolved.

Keep `ReportedRis` unchanged. Save accepted estimates with `BodyweightKg`, `BodyweightSource=recovered`, and `ReportedRisEdition`; call them estimated bodyweights. Preserve existing recovery evidence and validate the competition after recovery.
