# Provena Cascade by Brookvane

> **Provena Cascade** is part of the Provena product line by [Brookvane](https://brookvane.ru). The Rust crate and CLI binary currently remain `brookvane-cascade` to preserve 0.2.1 compatibility; the next release is also planned under `provena-cascade`.

[![CI](https://github.com/sorchucky-ui/brookvane-cascade/actions/workflows/ci.yml/badge.svg)](https://github.com/sorchucky-ui/brookvane-cascade/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Version 0.3.0** (schema v2, profiles, economics, FX, and executive UI — see [Changelog](CHANGELOG.md)) · [Русская документация](README.ru.md) · [Changelog](CHANGELOG.md)

Provena Cascade is a small, auditable Rust tool for checking mass balances in
circular-economy material-flow diagrams. Each process and stream is explicit;
the CLI normalizes mass units, validates the graph, checks process-level and
external boundary balances, and exports results for a spreadsheet, an audit or
a diagram. The included data are invented exclusively to exercise the tool.

This is generic accounting software, not a plant model, a process recipe, a
claim about any Brookvane installation, a life-cycle assessment, or a method
for estimating actual recovery rates.

## Why it matters

In material flow analysis (MFA), errors in different processes can cancel out
at the boundary of the whole system. Provena Cascade checks every process
separately, keeps measurement bounds visible, and produces deterministic reports
that another person can reproduce. It runs offline, so users can audit internal
data without sending it to a service.

Intended users include:

- **MFA analysts and auditors**, to locate inconsistent inputs, outputs and residues before interpreting a material-flow study.
- **Teams preparing circular-economy reports**, to check recorded quantities of products, secondary materials and waste before reporting.
- **Producers and producer responsibility organizations handling extended producer responsibility (EPR)**, to cross-check mass records from sorting and treatment stages.
- **Recyclers**, to compare recorded inputs and outputs of cascaded processing stages and flag unexplained differences.
- **Researchers, teachers and students in industrial ecology**, to share reproducible examples and add automated checks to research pipelines.

These are intended applications; no adoption or production validation is claimed.
The tool does not certify compliance with any reporting or EPR regulation.

## Open formats, standards and data

| Context | Relationship to Provena Cascade |
| --- | --- |
| [JSON Schema 2020-12](https://json-schema.org/draft/2020-12) | The input format is published as a [machine-readable schema](docs/model.schema.json) and can be printed with `brookvane-cascade schema`. |
| CSV / [RFC 4180](https://www.rfc-editor.org/rfc/rfc4180) | Flow tables can be imported from spreadsheets; balances and normalized flows can be exported for Python, R or spreadsheet analysis. |
| [Graphviz DOT](https://graphviz.org/doc/info/lang.html) and [Mermaid](https://mermaid.js.org/syntax/flowchart.html) | Diagrams preserve individual streams and show the balance verdict of each process. |
| [UN System of Environmental-Economic Accounting](https://seea.un.org/content/seea-central-framework), [Eurostat circular economy data](https://ec.europa.eu/eurostat/web/circular-economy), [UNEP International Resource Panel data](https://www.resourcepanel.org/global-material-flows-database) | Public methodological frameworks and statistics that can inform a study. Users can manually map selected subsets to the input; there is no direct importer or bundled dataset. |
| [ISO 59020:2024](https://www.iso.org/standard/80650.html) on measuring circularity performance and [GRI standards](https://www.globalreporting.org/), including GRI 306 on waste | Reporting contexts in which a preliminary mass-balance check may help. Provena Cascade does not implement or certify conformity with these standards. |

When adapting public data, keep a record of its source, license, accounting
period and transformations. Only acyclic static snapshots are supported.

## Install

Install from [crates.io](https://crates.io/crates/brookvane-cascade) with Rust
1.85 or later. Library documentation is on
[docs.rs](https://docs.rs/brookvane-cascade).

```sh
cargo install --locked brookvane-cascade
```

Alternatively, download an archive for Linux (x86_64, static musl), macOS (Intel or Apple
Silicon) or Windows (x86_64) from
[GitHub Releases](https://github.com/sorchucky-ui/brookvane-cascade/releases).
Verify the download against the `SHA256SUMS` file attached to the same release:

```sh
sha256sum --ignore-missing -c SHA256SUMS
```

On macOS use `shasum -a 256 <file>`; on Windows PowerShell use
`Get-FileHash <file> -Algorithm SHA256`. The binaries are not code-signed.

Or build from source with Rust 1.85 or later:

```sh
cargo build --locked --release
cargo install --locked --path .
```

Offline builds are possible once the versions in `Cargo.lock` are cached:
use `--offline --locked`.

## Try it

```sh
cargo run --locked -- audit examples/synthetic.json
```

`examples/synthetic.json` describes an invented two-stage cascade:

```mermaid
flowchart LR
    feed([external supply]) -->|1000 kg| sort[sort]
    sort -->|700 kg| a([product A])
    sort -->|300 kg| recover[recover]
    recover -->|250 kg| b([product B])
    recover -->|50 kg| r([explicit residue])
```

Actual output (exit code 0):

<!-- output: audit examples/synthetic.json -->
```text
Brookvane Cascade — static mass audit
Basis: kg | tolerance: 0.1 | overall: balanced
sort: in=1000 out=1000 residual=0 bounds=[0,0] balanced
recover: in=300 out=300 residual=0 bounds=[0,0] balanced
__network__: in=1000 out=1000 residual=0 bounds=[0,0] balanced
```

`examples/uncertain.json` is a deliberately inconclusive example with
input 100 kg/h ±1 and output 98.5 kg/h ±1 (exit code 3):

<!-- output: audit examples/uncertain.json -->
```text
Brookvane Cascade — static mass audit
Basis: kg/h | tolerance: 0.1 | overall: possible_balance
separate: in=100 out=98.5 residual=1.5 bounds=[-0.5,3.5] possible_balance
__network__: in=100 out=98.5 residual=1.5 bounds=[-0.5,3.5] possible_balance
```

CSV output for the synthetic example appends the tolerance actually applied
to each process and to the network boundary:

<!-- output: audit examples/synthetic.json --format csv --relative-tolerance 0.02 -->
```text
scope,id,unit,tolerance,input_nominal,input_lower,input_upper,output_nominal,output_lower,output_upper,residual_nominal,residual_lower,residual_upper,verdict,effective_tolerance,relative_tolerance
node,sort,kg,0.1,1000,1000,1000,1000,1000,1000,0,0,0,balanced,20.1,0.02
node,recover,kg,0.1,300,300,300,300,300,300,0,0,0,balanced,6.1,0.02
network,__network__,kg,0.1,1000,1000,1000,1000,1000,1000,0,0,0,balanced,20.1,0.02
```

Text output and diagram labels round values to 12 significant digits for
readability. Calculations use the unrounded values, which JSON and CSV exports retain.

## Export and automate

With `brookvane-cascade` installed or built (`target/release/brookvane-cascade`):

```sh
brookvane-cascade audit examples/synthetic.json --format json --output report.json
brookvane-cascade audit examples/synthetic.json --format csv --output balances.csv
brookvane-cascade audit examples/synthetic.json --format flows-csv --output flows.csv
brookvane-cascade audit examples/synthetic.json --format dot --output graph.dot
dot -Tsvg graph.dot -o graph.svg
brookvane-cascade audit examples/synthetic.json --format mermaid --output graph.mmd
brookvane-cascade validate examples/synthetic.json
brookvane-cascade schema
```

`--output` creates a new file and refuses to overwrite an existing one.
Diagrams label each process with its residual and verdict and use colors:
green for balanced, yellow for possible balance and red for unbalanced.
Every external stream has its own boundary endpoint.

The executable can also read stdin:

```sh
brookvane-cascade audit - < examples/synthetic.json
```

## Import from a spreadsheet

Save a flow table as UTF-8 CSV. Required columns are `id,from,to,quantity,unit`;
`uncertainty` is optional. An empty endpoint means an external boundary.
Processes are inferred from the flow endpoints. Comma, semicolon and tab
delimiters are detected from the header; numbers use a decimal point.

An equivalent CSV example is available in [examples/synthetic.csv](examples/synthetic.csv):

```csv
id,from,to,quantity,unit,uncertainty
feed,,sort,1,t,
product_a,sort,,700,kg,
intermediate,sort,recover,300000,g,
product_b,recover,,250,kg,
residual,recover,,50,kg,
```

```sh
brookvane-cascade audit examples/synthetic.csv --input csv --basis mass --tolerance 0.1
brookvane-cascade convert examples/synthetic.csv --input csv --basis mass --tolerance 0.1 --output model.json
```

The input format defaults to JSON regardless of file extension.
CSV input requires an explicit basis and tolerance.

## Model contract (base rules for v1 and v2)

The rules below apply to schema v1 and schema v2 files.

- One basis per file: `mass` represents a single common accounting period or
  batch (canonical unit **kg**); `mass_rate` represents a common steady-state
  rate basis (canonical unit **kg/h**). Do not combine quantities from
  different periods. The program does not estimate period or residence time.
- Supported mass units: `g`, `kg`, `t` (metric tonne, 1000 kg).
- Supported rate units: `g/h`, `kg/h`, `t/h`, `kg/d`, `t/d` (day = 24 h).
- `tolerance` is an explicit, nonnegative **absolute** tolerance in canonical
  units, applied separately to each process and external network.
- Optional `relative_tolerance` is a nonnegative fraction (default 0;
  0.01 means 1%). When greater than zero, each balance uses
  `T = tolerance + relative_tolerance × max(input, output)`, based on nominal
  totals. JSON reports then include the effective tolerance of each balance.
  The CLI option `--relative-tolerance` overrides this field for either input format.
- Each process has a unique ID. Each flow has a unique ID, explicit `from`
  and `to` IDs (JSON `null` indicates an external endpoint), nonnegative finite
  `quantity`, unit, and optional nonnegative absolute `uncertainty` in that
  unit (default zero). Uncertainty cannot exceed quantity.
- If a positive quantity, uncertainty or lower bound (`quantity − uncertainty`)
  becomes zero when converted to canonical units, or if a normalized value is
  not finite, the whole model is rejected with exit code 2. Explicit zero
  values and nonzero subnormal values remain accepted.
- IDs use 1–64 ASCII letters, digits, dot, underscore or hyphen, with an
  alphanumeric first character. Unknown JSON fields are rejected.
- The graph must be acyclic; every process needs input and output and the
  network needs at least one external supply and destination. Model losses,
  products, and residues explicitly as outputs. Recycling loops, storage,
  transient behavior, and unreported emissions are not inferred.
- A machine-readable schema is available at `docs/model.schema.json`.
  Graph integrity, cross-references, and uncertainty arithmetic are validated
  by the CLI, not solely by the JSON Schema.

## Schema v2 and regulatory profiles

Set `"schema_version": 2` to add optional flow metadata: `class`, `hazard`,
`codes`, `components`, `radioactivity`, `moisture` and `evidence`, plus node
kinds, `facilities` and `profiles`. See
[the synthetic v2 example](examples/synthetic-v2.json).
All new fields are optional. A missing or null value means unspecified; unknown
element content is not treated as zero. Moisture is stored separately: quantities
remain as-is masses, as required for ESRS E5 (AR 5).

Schema v1 files keep their previous reports and exit codes. No jurisdiction is
inferred from a file.
`convert <model> --to-schema 2` changes only the schema version.

```sh
brookvane-cascade profiles list
brookvane-cascade profiles show --jurisdiction eu --sector mining
brookvane-cascade audit examples/synthetic-v2.json --jurisdiction eu --sector mining
brookvane-cascade convert examples/synthetic.json --to-schema 2 --output model-v2.json
brookvane-cascade schema --schema 2
```

Embedded versioned profiles cover Russia, China, the EU, the United States and
a generic mode without regulations, plus six sectors: mining, precious metals,
rare earth and critical raw materials, metallurgy, batteries and electronics,
and ash/slag, construction waste and plastics
([profile data](profiles/README.md)). The snapshot date is 2027-01-02.
The Russian profile is the first one scheduled for in-depth verification; the China,
EU and United States profiles are marked as preliminary verification.
The international voluntary standards GRI 306 and IFRS S1/S2 are listed for every
jurisdiction except `generic` and for every sector.
Each regulation has a status and a source link. Payment rate entries contain no
default values.

With `audit` or `validate`, explicit profile options write the list of
regulations to standard error and leave standard output and the balance exit
code unchanged. The `profiles` field in a schema v2 file is validated and kept as
model metadata, but it does not activate regulation output in `audit` or `validate`
without explicit `--jurisdiction` or `--sector` options. Combined jurisdiction and sector selections list general
reporting rules and sector-specific rules for that jurisdiction. Profiles store
descriptions of regulations; this version still calculates only the existing
mass balance.

> Provena Cascade by Brookvane checks the consistency of the input data and does not provide a legal assessment of compliance. The calculation is not a recommendation of equipment or suppliers, is illustrative, and does not guarantee reduced payments or revenue. The company checks and submits final reports to the competent authorities.

## Calculation

For a flow with nominal quantity q, nonnegative absolute uncertainty u,
and unit conversion factor f, its interval is [f(q−u), f(q+u)]. Sum bounds
additively; residual = inputs − outputs, with conservative interval
[sum(input lower)−sum(output upper), sum(input upper)−sum(output lower)].
The nominal residual is the nominal input total minus the nominal output total.

With tolerance T:

- **balanced**: the entire residual interval lies within [−T, +T];
- **possible_balance**: it intersects that range, but is not wholly within it;
- **unbalanced**: the interval is wholly outside the tolerance range.

An overall status is the most severe process or network status. Internal
flows cancel in network accounting; however, cancelling errors across two
processes never hides them. JSON export includes original and normalized
flow quantities, topological order, all balances, and the tolerance.
CSV export provides summary balances suitable for read-only inspection or
import. In each process row (`scope=node`) and the network boundary row
(`scope=network`), `tolerance` is the input absolute tolerance,
`effective_tolerance` is the tolerance used for that row's verdict, and
`relative_tolerance` is the input fraction. Both additional columns appear after
`verdict`. Without relative tolerance, `effective_tolerance` equals `tolerance`
and `relative_tolerance` is `0`. Existing CSV columns keep their positions and
meanings; consumers that require an exact column count must accept the two new
columns. The separate `flows-csv` export is unchanged. Text shows the same summary. Reports are stable under input
node/flow reordering, with no network calls or dates inserted.

The interval interpretation is conservative, not a probability, confidence
interval, or simultaneous flow feasibility solver. Shared flow errors may
be correlated across processes, and feasible per-process intervals do not
prove a globally feasible solution. Input quantities and tolerances must
come from an appropriate accounting method. Floating-point arithmetic is
used and bounds are not formally rounded outwards; choose a reasonable
absolute tolerance consistent with numerical and measurement precision.
These are static snapshots, not a time-dependent simulation of recycle flows.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | All intervals wholly within tolerance |
| 1 | At least one interval outside tolerance |
| 2 | Invalid input, argument or I/O error |
| 3 | At least one inconclusive interval, no proven imbalance |

The CLI emits a complete report for codes 0, 1 and 3. Input is limited to
4 MiB UTF-8 JSON or CSV. Only argument-specified local files or standard input
are read; it does not fetch models, open databases, or send telemetry.

## Development

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo audit --file Cargo.lock
cargo deny --locked check advisories bans licenses sources
```

## Scope, contributions and status

Issues and pull requests are welcome. This is an early release; no adoption or
production validation is claimed. The declared Rust minimum is 1.85.
[CI](.github/workflows/ci.yml) builds and tests on Linux, macOS and Windows,
and checks the minimum supported version on Linux.
Dependency declarations: [DEPENDENCIES.md](docs/DEPENDENCIES.md). The code is deliberately
small enough for review without a large app or runtime. Candidate future
contributions: decimal arithmetic or rational quantities; stratified
measurement uncertainty; a separate audited solver for recycle networks;
component/species accounting; public reference datasets with provenance.

## About the author

Provena Cascade by Brookvane was created by Andrey Shevchenko, whose
[ORCID profile](https://orcid.org/0000-0002-3185-0249) describes his research and
work on industrial waste valorization and the circular economy.

- Co-inventor, [RU2720613C1](https://patents.google.com/patent/RU2720613C1/en) (2020), a patent on wastewater treatment and disinfection.
- Co-inventor, published patent application [RU2018119353A](https://patents.google.com/patent/RU2018119353A/en) (2019), on wastewater treatment at domestic and industrial waste disposal sites.
- Co-author, publications on eco-industrial parks in wastewater treatment and waste recycling ([2019, doi:10.22227/1997-0935.2019.8.1057-1073](https://doi.org/10.22227/1997-0935.2019.8.1057-1073)) and on resource- and energy-efficient waste disposal sites ([2017, doi:10.1007/978-3-319-70987-1_137](https://doi.org/10.1007/978-3-319-70987-1_137)).

These references provide background on the author only. This software does not
implement or disclose any patented process.

## License and contributions

Released under the [MIT License](LICENSE). Contributions are welcome; please read
[CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).
Russian documentation: [README.ru.md](README.ru.md).
