# Data Reference

OpenStreetlifting stores each competition in two files: `competition.toml` for
its details and `entries.csv` for its results.

You can browse a real example in the
[FinalRep Worlds 2023 folder on GitHub](https://github.com/openstreethub/openstreetlifting/tree/main/backend/data/competitions/finalrep/2023/worlds-2023).

## Competition Location

```text
backend/data/competitions/{federation}/{year}/{slug}/
├── competition.toml
└── entries.csv
```

| Part           | What to enter                                                    |
| -------------- | ---------------------------------------------------------------- |
| `{federation}` | The federation name in lowercase with hyphens.                   |
| `{year}`       | The year the competition started.                                |
| `{slug}`       | A unique competition name such as `worlds-2023`; used in its URL. |

## competition.toml

```toml
event = "MPDS"
sources = ["https://final-rep.com/world-championship/"]

[competition]
name = "Worlds"
series = "finalrep-worlds"
start_date = "2023-09-30"
end_date = "2023-10-01"
city = "Cologne"
country = "DE"
status = "completed"
rank_by = "total"

[federation]
name = "FinalRep"
```

| Field                     | What to enter                                                             |
| ------------------------- | ------------------------------------------------------------------------- |
| `event`                   | See [Event](#event). Required with results.                               |
| `sources`                 | See [Sources](#sources).                                                  |
| `competition.name`        | The competition's name; see [Split meets](#split-meets).                  |
| `competition.series`      | Optional stable identifier shared by editions; see [Editions](#editions). |
| `competition.start_date`  | The first day, as `YYYY-MM-DD`.                                           |
| `competition.end_date`    | The last day; defaults to `start_date` when omitted.                      |
| `competition.venue`       | The venue name, if known; omit it when unknown.                           |
| `competition.city`        | The city, if known.                                                       |
| `competition.region`      | The region or state, if known.                                            |
| `competition.country`     | An ISO 3166-1 alpha-2 country code, such as `FR` or `DE`.                 |
| `competition.rank_by`     | Required. `total`, `ris` or `score`; see [Ranking](#ranking).             |
| `competition.score_name`  | The organiser's score name, when a contest ranks by `score`.              |
| `competition.divisions`   | Optional `rank_by` per division; see [Ranking](#ranking).                 |
| `competition.status`      | See [Status](#status) below.                                              |
| `federation.name`         | The federation's name, written consistently across competitions.          |
| `federation.abbreviation` | Its abbreviation, if used.                                                |
| `federation.country`      | Its ISO 3166-1 alpha-2 country code, if applicable.                       |

### Ranking

Each contest (one division, sex and weight class) is ordered by one metric:

| `rank_by` | Metric                                                                   |
| --------- | ------------------------------------------------------------------------ |
| `total`   | `TotalKg`                                                                |
| `ris`     | RIS. MPDS uses each athlete's own formula when its inputs are available. |
| `score`   | `ReportedScore`, the organiser's own published score.                    |

`rank_by` records how the organiser ranked the contest. Every competition
declares it under `[competition]`. A division ranked another way overrides it;
the key is the `Division` value from `entries.csv`:

```toml
[competition]
rank_by = "ris"

[competition.divisions.Open]
rank_by = "total"
```

Use `score` when the organiser ranks by a formula of its own, such as AESL's
All4 points. Copy each athlete's published score into `ReportedScore` and name
it in `competition.score_name`, for example `score_name = "AESL All4 points"`.
The results page shows the score under that name. When the organiser publishes
places but not the score, leave `ReportedScore` empty. `ReportedScore` is only
allowed in contests ranked by `score`.

Each division key must match a `Division` in the entries. The competition page
shows one results board per division.

OSL never places athletes. The places come from `Place`, so a new RIS edition
or a fix to OSL's scoring never moves them. See [Place](#place).

### Editions

Give editions of the same competition the same `competition.series`, for example
`finalrep-worlds`.

- Lowercase ASCII letters and digits separated by single hyphens.
- Prefixed with the organizer or federation; no years or edition numbers.
- Stable when an edition changes name, venue or organizer.
- Separate contests, such as MPDS and Classic championships, get separate identifiers.

### Event

| `event` | Also called | Movements                       |
| ------- | ----------- | ------------------------------- |
| `MPDS`  |             | Muscle-up, pull-up, dips, squat |
| `PD`    | **Classic** | Pull-up, dips                   |

| Letter | Movement  |
| ------ | --------- |
| `M`    | Muscle-up |
| `P`    | Pull-up   |
| `D`    | Dips      |
| `S`    | Squat     |

Other combinations of these lifts, such as `PDS`, use the same letter order.

### Split meets

When one meet is recorded as several competitions by event, end each
`competition.name` with the suffix for its event:

| `event` | Suffix      | Example                        |
| ------- | ----------- | ------------------------------ |
| `M`     | `Muscle-Up` | `World Championship Muscle-Up` |
| `P`     | `Pull-Up`   | `World Championship Pull-Up`   |
| `D`     | `Dips`      | `World Championship Dips`      |
| `S`     | `Squat`     | `World Championship Squat`     |
| `PD`    | `Classic`   | `World Championship Classic`   |
| `MPDS`  | `All4`      | `World Championship All4`      |

Omit `Classic` when the meet's name already contains it.

### Status

| `status`    | Meaning                                         | Files                         |
| ----------- | ----------------------------------------------- | ----------------------------- |
| `upcoming`  | A planned competition without results.          | `competition.toml` only       |
| `live`      | A competition in progress with partial results. | Both; only published results  |
| `completed` | A competition with final results.               | Both                          |

Change `live` to `completed` when final results are available.

### Sources

Include at least one source link, archived file path, or description in `sources`,
above `[competition]`, for both announcements and results. Include every source
used to compile the results. Empty lists and blank references are rejected.

A link must open for anyone without an account or a token. Link the public page,
not an API endpoint, a signed or expiring file URL, or a page behind a login.
When no public page exists, or a link has gone dead, write a short description
instead, such as `FinalRep app`.

## entries.csv

Each row records one athlete's results in one contest. Use kilograms for weights
and a decimal point for fractions, such as `72.5`.

```csv
Sex,FirstName,LastName,Disambiguation,Country,BodyweightKg,ReportedRis,TotalKg,Place,Status,StatusReason,MuscleUp1Kg,MuscleUp2Kg,MuscleUp3Kg,BestMuscleUpKg,PullUp1Kg,PullUp2Kg,PullUp3Kg,BestPullUpKg,Dips1Kg,Dips2Kg,Dips3Kg,BestDipsKg,Squat1Kg,Squat2Kg,Squat3Kg,BestSquatKg
```

| Header                                                                | Presence                                                  |
| --------------------------------------------------------------------- | --------------------------------------------------------- |
| `Division`                                                            | Optional; first column, when separate divisions are needed. |
| `WeightClassKg`                                                       | Optional; after `Sex`, for competitions with weight classes. |
| `FirstName`, `Disambiguation`, `StatusReason`                         | Optional; `prepare` restores them, keeping existing values. |
| `DisqualifiedFor`                                                     | Optional; after `StatusReason`, when any athlete has a cause. |
| `NativeName`, `CategorySex`, `BodyweightSource`, `ReportedRisEdition`, `ReportedScore` | Optional.                                |
| All other base headers, including `TotalKg` and `Place`               | Required, even when their cells are empty.                |

Keep the columns for every MPDS movement, leaving cells empty for movements
outside the event. Unknown or misspelled headers are rejected.

### Athlete and result columns

| Column               | What to enter                                                                    |
| -------------------- | -------------------------------------------------------------------------------- |
| `Division`           | A separate contest for the same weight class, such as `Open` or `Elite`.         |
| `Sex`                | The athlete's sex: `M` or `F`. `MX` is not an athlete sex.                       |
| `WeightClassKg`      | See [WeightClassKg](#weightclasskg). Leave it out for a meet with none.          |
| `FirstName`          | The athlete's first name. Leave empty for a single name.                         |
| `LastName`           | The surname, or the full name for an athlete known by a single name. Required.   |
| `NativeName`         | The name written in another script, if any.                                      |
| `Disambiguation`     | Leave empty unless different athletes share a name; see [Names](#names).         |
| `Country`            | ISO 3166-1 alpha-2 code; leave empty when the source omits it.                   |
| `CategorySex`        | See [Athlete sex and mixed contests](#athlete-sex-and-mixed-contests).           |
| `BodyweightKg`       | The athlete's bodyweight, if known.                                              |
| `BodyweightSource`   | `reported` (default when bodyweight is supplied) or `recovered`.                 |
| `ReportedRis`        | The source's published RIS score, whether or not bodyweight is known.            |
| `ReportedRisEdition` | The source's formula year, when established.                                     |
| `Age`                | Optional. The athlete's age at the competition, if known.                        |
| `TotalKg`            | Overall total from the source, or filled by `prepare` from a complete breakdown. |
| `ReportedScore`      | The organiser's own score, in contests ranked by `score`.                        |
| `Place`              | The place the organiser announced in the contest. See [Place](#place).           |
| `Status`             | `competed`, `disqualified` or `no_show`. Empty means `competed`.                 |
| `StatusReason`       | A short explanation for `disqualified` or `no_show`. Leave empty for `competed`. |
| `DisqualifiedFor`    | Why a `disqualified` athlete was disqualified; see [Status rules](#status-rules). |

### Place

The place the organiser announced, copied from the source's results.

- A whole number from `1` to `255`, within the contest (division, sex and
  weight class).
- Ties share a place and skip the next ones: `1, 2, 2, 4`.
- Only `competed` athletes have a place. Leave it empty for `disqualified` and
  `no_show`.
- In a `completed` competition, every competed athlete with a result has a
  place. A result is a `TotalKg` in a total contest, a `ReportedRis` or an MPDS
  total and bodyweight in a RIS contest, and a `ReportedScore` or a `TotalKg`
  in a score contest.
- Places may stay empty while the competition is `live`.

Every check fails the import:

| Check                                                              |
| ------------------------------------------------------------------ |
| A result without a place in a `completed` competition              |
| A place on a `disqualified` or `no_show` athlete                   |
| A sequence that does not start at `1`, or a tie that does not skip |
| A better place with a strictly lower metric                        |
| A shared place between different metric values                     |

The metric is `TotalKg` in a total contest, `ReportedRis` in a RIS contest and
`ReportedScore` in a score contest.
Equal values with different places pass, since organisers break ties by
bodyweight, lot number or who reached the total first.

When the source's places contradict its own totals or scores, the import fails.
Ask the organiser, then correct the data from their answer.

### Names

Use the athlete's usual spelling and capitalization, including accents and
hyphens. Use a Latin spelling in `FirstName` and `LastName`.

When different athletes share a name and sex, use `Disambiguation` numbers
starting at `1`.

### Athlete sex and mixed contests

| `CategorySex`     | Contest                  |
| ----------------- | ------------------------ |
| Empty or omitted  | The athlete's `Sex`      |
| `M` or `F`        | Must match `Sex`         |
| `MX`              | Mixed contest            |

A mixed contest follows the [ranking](#ranking) rules like any other.

### WeightClassKg

| Sex   | Standard classes                             |
| ----- | -------------------------------------------- |
| Men   | `66`, `73`, `80`, `87`, `94`, `101`, `101+`  |
| Women | `52`, `57`, `63`, `70`, `70+`                |

Other positive limits are accepted. Record the class used by the competition,
using the same notation.

### Attempts

| Movement  | Attempt columns                             | Best-lift column |
| --------- | ------------------------------------------- | ---------------- |
| Muscle-up | `MuscleUp1Kg`, `MuscleUp2Kg`, `MuscleUp3Kg` | `BestMuscleUpKg` |
| Pull-up   | `PullUp1Kg`, `PullUp2Kg`, `PullUp3Kg`       | `BestPullUpKg`   |
| Dips      | `Dips1Kg`, `Dips2Kg`, `Dips3Kg`             | `BestDipsKg`     |
| Squat     | `Squat1Kg`, `Squat2Kg`, `Squat3Kg`          | `BestSquatKg`    |

| Cell    | Meaning                                    |
| ------- | ------------------------------------------ |
| `100`   | Successful attempt at 100 kg               |
| `100x`  | Missed attempt                             |
| Empty   | Not taken or unknown                       |
| `0`     | A recorded attempt, not a missing value    |

- Best lift: the heaviest successful attempt. May be left empty; if filled, it
  must agree with the attempts.
- If only the best lift is known, fill that column alone.

### Status rules

| `Status`       | Lifts                        | `TotalKg` | `ReportedRis`  | Ranked on total and RIS |
| -------------- | ---------------------------- | --------- | -------------- | ----------------------- |
| `competed`     | Allowed                      | Allowed   | Allowed        | Yes                     |
| `disqualified` | Allowed; must be consistent  | Empty     | Allowed        | No                      |
| `no_show`      | Empty                        | Empty     | Empty or `0`   | No                      |

Mark an athlete who missed every attempt at a movement as `disqualified`, with a
reason such as `Bombed the squat`.

`DisqualifiedFor` says why, and decides whether the successful lifts still count
on the single-movement boards (muscle-up, pull-up, dips, squat) and for records:

| `DisqualifiedFor` | Meaning                                                   | Movement boards and records |
| ----------------- | --------------------------------------------------------- | --------------------------- |
| `bombed`          | Missed every attempt at one or more movements.            | The successful lifts count. |
| `bodyweight`      | Missed the weight class at the weigh-in.                  | Nothing counts.             |
| `conduct`         | Ruled out for behaviour or another breach of the rules.   | Nothing counts.             |
| Empty             | The source gives no cause.                                | Nothing counts.             |

- Use `bombed` only when the attempts show a movement with no successful lift.
  A `bombed` athlete with a successful lift in every movement is rejected.
- Leave it empty rather than guess: the archive does not credit a lift it
  cannot vouch for. Put the source's wording in `StatusReason`.
- It is only allowed on `disqualified` athletes.

This follows USA Streetlifting's rulebook (v7, 2026): a bombed athlete "may
still compete in any remaining movements and set individual lift records"
(2.3 E), while one outside their weight class "will not be included in the
overall rankings or records list" (2.4 H).

### Totals and preparation

- Existing totals must equal the sum of a complete breakdown, or be at least the
  known subtotal when the breakdown is incomplete.
- Negative totals are rejected.
- When both the total and part of the breakdown are unknown, leave them empty.
  Missing lifts are never treated as zero.
- Preserve a published total when available.
- The former `ReportedTotalKg` header is rejected.

| Command                                  | Effect                                                                                                   |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| `osl-import prepare <directory>`         | Fills a missing total when every event movement has a successful best lift, validates, formats the files. |
| `osl-import prepare --check <directory>` | Leaves files unchanged and fails if preparation is needed.                                               |

Import requires a stored total whenever the breakdown is complete; it never
fills one.

### Bodyweight and reported RIS

Enter each value the source provides: `BodyweightKg`, `ReportedRis`, or both.
Leave unknown values empty. The competition year alone does not establish
`ReportedRisEdition`.

- MPDS, complete, `competed`, with bodyweight and `M` or `F`: `ReportedRis` is
  checked against its edition, rounded to two decimal places. A disagreement
  blocks import. An unknown edition or missing result gives a warning.
- `BodyweightSource=recovered` (MPDS only) requires `BodyweightKg`,
  `ReportedRis`, `ReportedRisEdition` and a complete total; the estimate must
  reproduce the original score.
- The former `Ris` header is rejected. Rename it to `ReportedRis`, preserving
  its values.

### RIS for non-MPDS events

A non-MPDS event contests one, two or three movements. Some competitions, such
as FinalRep Underground 3L, rank athletes by a published RIS score across
pull-up, dips and squat. Record the actual event as `PDS`.

A non-MPDS event ranks by RIS only with:

- `rank_by = "ris"` under `[competition]`, supported by the organizer's rules.
- No weight classes anywhere in the competition. Omit `WeightClassKg`; one
  weight-classed contest makes the whole meet ineligible.
- The organizer's published score in `ReportedRis` for each athlete with a RIS.

For a mixed contest, retain each athlete's `Sex` and set `CategorySex=MX`.

A missing score produces a warning and leaves that athlete without a RIS, even
when total and bodyweight are known. OSL does not verify a non-MPDS score
against the MPDS formula or recover bodyweight from it.

## Validation

Errors must be fixed before import. Warnings flag details to review.

Follow [Validate it locally](./CONTRIBUTING_DATA.md#validate-it-locally) to check
your files. A successful check confirms that the format is accepted; compare the
results with the source too.
