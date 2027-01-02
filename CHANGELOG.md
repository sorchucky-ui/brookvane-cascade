# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0] - 2027-01-02

### Added

- Schema v2 (`schema_version: 2`) with four independent verdict axes (`physical_consistency`, `data_quality`, `regulatory_applicability`, `economics`) and mandatory `not_a_legal_assessment: true`.
- Wet/dry mass basis decomposition (`mass_basis`, `moisture`), node opening/closing stocks (`node.stock` with optional `components` for elemental accounting), and explicit internal recirculation (`recycle`).
- Independent chemical elemental balances, oxide/phase conversion registry, and composition feasibility checks (`remaining_mass`).
- Evidence registry with SHA-256 checksums, ISO date validation, calculation lineage, and structured descendant diffs (`diff_reports`).
- Scenario economics (`compare_scenarios`, `Money` on `i128` micro-units, netback revenue, breakeven thresholds, CSV-injection-safe export).
- Official CBR RF display-only FX conversion (`RU -> RUB`, `EN -> USD`, `ZH -> CNY`) without mutating base RUB amounts.
- Standalone offline executive HTML dashboard in RustyFiles (GPUI/Zed) style with SVG Sankey, 5 KPI cards, 4 axes, evidence inspector, Ctrl+K palette, light/dark themes, and RU/EN/ZH localization.
- Rebrand of user-facing UI, CLI v2 outputs, and documentation to **Provena Cascade by Brookvane**.

### Fixed

- `assumed` evidence status is no longer counted as confirmed (`measured`/`contract`) in `confirmed_mass_share`, `EvidenceCoverage`, or `DataQualityStatus::Complete`; added `documented_flows_share`.
- `compare_scenarios` validates nonnegative costs, discounts, OPEX, and disposal savings, rejects `Sold` streams without `unit_price`, and rejects non-finite or negative `matrix_tonnes` / `payable_tonnes`.
- 100% moisture on `dry` mass basis is rejected during validation regardless of flow quantity (preventing `0.0 * inf = NaN`).
- Node stocks are accounted for in elemental balances (exact when `stock.components` is provided, or `Incomplete` on non-zero stock change without composition).
- Exact `i128` formatting in `Money::format_millions`, bounded `decimals` in `format_money_for_language`, and ISO date validation in `FxRate::rub_per_unit`.
- CSV formula neutralization handles leading whitespace before `=`, `+`, `-`, `@`; HTML report JSON escapes `<` as `\u003c`; UI `fmtNum` respects `kg/h` (`t/h`) and localizes EN/ZH base-currency and inspector labels.

### Previously staged under Unreleased

### Added

- Schema v2 with optional flow classifications, hazard data, waste codes, element
  components, radioactivity, moisture, evidence, node kinds, facilities and
  profile selections.
- `convert --to-schema 1|2`, preserving values and adding no flows or metadata when upgrading v1 to v2.
- Embedded versioned profiles for Russia, China, the EU, the United States,
  generic mode and six sectors, with `profiles list`, `profiles show`,
  `--jurisdiction` and `--sector`.
- International voluntary standards GRI 306 and IFRS S1/S2 listed for every
  jurisdiction except `generic` and for every sector.
- Regulations missing from the EU, US and China profiles: Waste Framework
  Directive 2008/98/EC with Directive (EU) 2025/1892, Extractive Waste Directive
  2006/21/EC, WEEE Directive 2012/19/EU, RCRA biennial report, Bevill exclusion,
  40 CFR Part 192, FTC Green Guides, Oregon SB 582, MEE Order No. 26, Guo Fa
  [2025] No. 14, traction battery recycling measures (Order No. 73), Decree
  No. 551, Circular Economy Promotion Law, EPR plan and pilot, and the 2027
  export licence catalogue.
- JSON Schema support for both v1 and v2; `schema --schema 1|2` prints either version.

### Changed

- The default `schema` command now prints a combined v1/v2 schema; use
  `schema --schema 1` for the original v1 schema.
- Rust library users constructing `Model`, `Node` or `Flow` literals must set
  the new optional fields (use `None` for v1 models).

## [0.2.1] - 2027-01-02

### Added

- Release workflow publishes the crate to crates.io using Trusted Publishing after the GitHub Release succeeds.

### Fixed

- CSV balance reports now include `effective_tolerance` and `relative_tolerance` for every process and the network boundary, explaining verdicts when relative tolerance is enabled.
- Positive quantities, uncertainties and lower bounds that become zero when converted to canonical units are rejected as invalid input (exit code 2).

### Documentation

- Both English and Russian READMEs describe installation from crates.io.

### Compatibility

- The two new CSV columns are appended after `verdict`. Existing column positions and meanings are unchanged; `tolerance` remains the absolute tolerance.
- Input schema v1, JSON reports and the `flows-csv` export are unchanged.

## [0.2.0] - 2027-01-02

### Added

- CSV input for flow tables exported from spreadsheets, with comma, semicolon or tab delimiters.
- `convert` command to turn CSV or JSON input into a validated JSON model.
- `validate` command to check a model independently of its balance verdict.
- `schema` command to print the embedded input schema.
- Graphviz DOT and Mermaid graph exports, colored and labeled by process verdict.
- `flows-csv` export of original and normalized flow values.
- Optional relative tolerance for networks containing processes of different scales.
- `--output` option that writes to a new file without overwriting existing data.
- CI on Linux, macOS and Windows, including the minimum supported Rust version, formatting, Clippy and dependency checks.
- Release workflow publishing binary archives and SHA-256 checksums.

### Changed

- Text output and graph labels display values rounded to 12 significant digits. JSON and CSV exports retain full precision.
- Cycle errors list processes in or downstream of cycles.
- Closed output pipes no longer replace the audit exit code with an I/O error.
- JSON parsing uses correctly rounded floating-point conversion.
- Leading UTF-8 byte order marks are accepted.

### Fixed

- JSON models, processes and flows must be objects, as required by the published schema. Positional arrays are now rejected.

### Compatibility

- Existing schema v1 JSON models and the original CLI command syntax remain valid.
- Rust library users constructing `Model` literals must initialize the new `relative_tolerance` field. `Report` and `Balance` gain additional fields.

## [0.1.0] - 2026-12-31

- Initial open-source release: mass and mass-rate audit, interval uncertainty, text, JSON and CSV reports.

[Unreleased]: https://github.com/sorchucky-ui/brookvane-cascade/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/sorchucky-ui/brookvane-cascade/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/sorchucky-ui/brookvane-cascade/releases/tag/v0.2.1
[0.2.0]: https://github.com/sorchucky-ui/brookvane-cascade/releases/tag/v0.2.0
[0.1.0]: https://github.com/sorchucky-ui/brookvane-cascade/commit/2d10048b18ccee000a7ef04d1cd3e79ecccc9b4a
