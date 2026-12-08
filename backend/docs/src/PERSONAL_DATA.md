# Personal Data

The [privacy notice](https://openstreetlifting.org/privacy) identifies the
controller and sets out the data held, the legal basis, retention and your GDPR
rights. This page describes how requests are handled.

## Request a correction or removal

Email [contact@openstreetlifting.org](mailto:contact@openstreetlifting.org) with
your athlete-page link or enough competition details to identify the record.
Say whether you want a correction, removal of a social link, removal of your
name, restriction, or erasure. You do not need to give a reason to use
the voluntary name-removal procedure.

Use email to keep the request private. A public issue, pull request, or Discord
message can expose the information you want removed.

Requests are normally free and receive a response within one month. A complex
request may take up to two additional months, with an explanation within the
first month
(GDPR Article 12(3) and 12(5)). Identity evidence is requested only when
reasonably needed (Article 12(6)).

## What the removal tool does

The importer replaces matching names in current result files with a numbered
label such as `Redacted Athlete #7`. It clears the original-script name and
removes matching Instagram entries. Importing the changed files and pruning the
old database records updates the website, API, and repository and removes the
old named profile.

The tool preserves competition details, sex category, country, age, bodyweight,
attempts, scores, and placings. Those details can still identify someone when
compared with source results or earlier copies. This is pseudonymisation, not
anonymisation or erasure.

A public removal record holds a keyed fingerprint of the name, matching fields,
and the replacement number. The secret key is kept outside the repository. The
record is used to detect later imports of matching names; changed spellings or
identity fields may need additional checks.

For commands and file formats, see the
[athlete-data README](https://github.com/openstreetlifting/openstreetlifting/blob/main/backend/data/athletes/README.md).

## Earlier copies

The tool does not rewrite Git history, remove source result sheets, recall
copies, or submit search-engine removal requests. Requests affecting those copies
are assessed separately.

For reuse of the data by third parties, see
[CC0 and personal data](./LICENSING.md#cc0-and-personal-data).
