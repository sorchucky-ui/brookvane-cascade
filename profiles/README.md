# Versioned regulatory profiles

Snapshot: 2027-01-02. All profiles are embedded in the binary and work offline.

- `jurisdictions/`: Russia (`ru`), China (`cn`), European Union (`eu`),
  United States (`us`) and `generic` (no regulations).
- `sectors/`: six industry profiles. List them with `brookvane-cascade profiles list`.

Each regulation records its identifier, title, citation, status, effective date
(when established), source links, verification date, required indicators and
related flow classes. Sector profiles refer to regulations owned by jurisdiction
profiles to avoid duplicating definitions. International voluntary standards are
stored in the mining and precious-metals sector profiles.

When both a jurisdiction and a sector are selected, the CLI lists that
jurisdiction's sector-related regulations and its general cross-industry
reporting rules, together with international standards owned by the selected
sector.

`pending_regulatory` contains drafts, unverified items and future events with
unknown outcomes. These items are never listed as current regulations.
Payment rates have a structure and source link only; their `value` is always null.

One entry, the Russian 7-FZ provisions on environmental payment coefficients,
links to the legal-database copy used during verification and is marked with
`source_note`, because no official URL was recorded for those provisions.

The SHA-256 hash of each profile is calculated over the exact JSON file bytes.
When updating a profile, update its `version`, `as_of` date and the verification
dates of rechecked regulations.

> Brookvane Cascade checks the consistency of the input data and does not provide a legal assessment of compliance. The calculation is not a recommendation of equipment or suppliers, is illustrative, and does not guarantee reduced payments or revenue. The company checks and submits final reports to the competent authorities.
