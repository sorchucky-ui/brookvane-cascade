# Brookvane Cascade

**Version 0.1.0 — initial open-source release.**

Brookvane Cascade is a small, auditable Rust tool for checking mass balances in
circular-economy material-flow diagrams. Each process and stream is explicit;
the CLI normalizes mass units, validates the graph, checks process-level and
external boundary balances, and exports results for a spreadsheet or audit.
The included data are invented exclusively to exercise the tool.

This is generic accounting software, not a plant model, a process recipe, a
claim about any Brookvane installation, a life-cycle assessment, or a method
for estimating actual recovery rates.

## Try it

With Rust/Cargo installed:

```sh
cargo build --locked --release
cargo run --locked -- audit examples/synthetic.json
cargo run --locked -- audit examples/synthetic.json --format json > report.json
cargo run --locked -- audit examples/synthetic.json --format csv > report.csv
cargo test --locked
```

Offline builds are possible once the versions in `Cargo.lock` are cached:
use `--offline --locked`. The built executable can read a file or stdin:

```sh
cat examples/synthetic.json | target/release/brookvane-cascade audit -
```

Expected synthetic example: 1000 kg enters, 700 kg is one output, 300 kg
continues to a second process which yields 250 kg and 50 kg of explicit
residue. Both process residuals and the boundary residual are zero. No
historical or measured plant data are represented.

`examples/uncertain.json` is a second, deliberately inconclusive example with
input 100 kg/h ±1 and output 98.5 kg/h ±1. The residual is 1.5 kg/h with bounds
[−0.5, 3.5]; the tolerance is 0.1 kg/h and status is `possible_balance`.

## Model contract (schema v1)

- One basis per file: `mass` represents a single common accounting period or
  batch (canonical unit **kg**); `mass_rate` represents a common steady-state
  rate basis (canonical unit **kg/h**). Do not combine quantities from
  different periods. The program does not estimate period or residence time.
- Supported mass units: `g`, `kg`, `t` (metric tonne, 1000 kg).
- Supported rate units: `g/h`, `kg/h`, `t/h`, `kg/d`, `t/d` (day = 24 h).
- `tolerance` is an explicit, nonnegative **absolute** tolerance in canonical
  units, applied separately to each process and external network.
- Each process has a unique ID. Each flow has a unique ID, explicit `from`
  and `to` IDs (JSON `null` indicates an external endpoint), nonnegative finite
  `quantity`, unit, and optional nonnegative absolute `uncertainty` in that
  unit (default zero). Uncertainty cannot exceed quantity.
- IDs use 1–64 ASCII letters, digits, dot, underscore or hyphen, with an
  alphanumeric first character. Unknown JSON fields are rejected.
- The graph must be acyclic; every process needs input and output and the
  network needs at least one external supply and destination. Model losses,
  products, and residues explicitly as outputs. Recycling loops, storage,
  transient behavior, and unreported emissions are not inferred.
- A machine-readable schema is available at `docs/model.schema.json`.
  Graph integrity, cross-references, and uncertainty arithmetic are validated
  by the CLI, not solely by the JSON Schema.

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
import. Text shows the same summary. Reports are stable under input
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
4 MiB UTF-8 JSON. Only argument-specified local files or standard input
are read; it does not fetch models, open databases, or send telemetry.

## Scope, contributions and status

Issues and pull requests are welcome. This is the initial release; no adoption or production validation is claimed. The declared Rust
minimum is 1.85; only the installed Rust 1.100.1 on Apple Silicon was
actually tested. Dependency declarations: [DEPENDENCIES.md](docs/DEPENDENCIES.md). The code is deliberately
small enough for review without a large app or runtime. Candidate future
contributions: Decimal arithmetic or rational quantities; stratified
measurement uncertainty; a separate audited solver for recycle networks;
component/species accounting; public reference datasets with provenance.

Released under the [MIT License](LICENSE). Contributions are welcome; please read [CONTRIBUTING.md](CONTRIBUTING.md).
Russian documentation: [README.ru.md](README.ru.md).
