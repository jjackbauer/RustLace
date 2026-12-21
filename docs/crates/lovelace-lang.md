# `lovelace-lang`

The Lovelace scripting language: values, lexer, parser, tree-walking interpreter, builtins, static
library families, MathIR, complex arithmetic and SVG plotting.

See [symbolic analysis](../symbolic-interaction.md) for structural dependencies, sparse differentiation and Boolean interaction rank.
See [symbolic caching](../symbolic-cache.md) for common subexpressions, entry limits and benchmarks.

## Purpose

"Rendering is the contract: every value renders with its documented display form and reports a kind,
and the engine reports errors as a message plus a UTF-16 position into the source"
(`lovelace-lang/src/lib.rs`). Everything above this crate — the runner, the corpus gate, the
knowledge graph, the desktop — talks to the engine through `Engine`, and nothing re-implements
language behaviour.

## Inputs

### Public surface

- `Engine` and its methods: `new` (all 138 builtins), `eval`, `eval_with_output`,
  `eval_with_budget`, `set_precision`/`precision`,
  `set_display_precision`/`display_precision`, `set_plot_dir`, `set_cancel_after`/`set_cancel_flag`,
  `set_progress_sink`, `format`/`format_typed`, `variables`/`variable_values`, `functions`,
  `capture_state`, `take_output`, `last_plot`, `revision`, `set_variable`/`try_get_variable`.
- `Value` with `kind_name`, `display`, `typed`, `display_unicode`, `is_numeric`.
- `LangError { message, position, code, category, signature, suggestions, hints, registry_size }` and
  `ErrorSignature`.
- `registry` — the data table of builtin descriptors (`registry::BUILTINS`, `registry::find`;
  every entry is available on `Engine::new()`, and `module` is a browsing label only).
- `cancel` (re-export of `lovelace_symbolics::cancel`), `progress`, `plot_surface`, `mathir`,
  `complex`, `structured`, `help`, `diagnostic`.

### Dependencies

`lovelace-nat`, `lovelace-int`, `lovelace-real`, `lovelace-array`, `lovelace-json`,
`lovelace-symbolics`.

### Exact digit access

The Core builtins [digit and digits](../language/builtins.md#exact-decimal-access) accept
exact numeric values or integer operands supplied separately. `digit` returns a Natural.
`digits` returns Text to retain leading zeros.

## Outputs

`eval` returns `Result<Value, LangError>`; `eval_with_budget` returns the same type under a time
budget, and `eval_with_output` writes the script's `print` output to a caller-supplied writer and
returns the value. `format` and `format_typed` return the rendered string with and without the kind.
`Value` answers `kind_name`, `display`, `typed`, `display_unicode` and `is_numeric`. The session
surface returns state: `variables` returns `(name, display)` pairs and `variable_values` the
`(name, Value)` pairs behind them, `functions` lists builtin names and parameter names,
`capture_state` returns a `StateSnapshot`, `take_output` drains the print buffer, `last_plot` returns
the last `PlotCapture`, and `revision` advances on every state change. A failed call returns a
`LangError` whose fields are the published wire payload.

## Precision behaviour

The engine has two bounds. The default computation precision is 1000 decimal places and the default
display precision is 100; `set_precision(n)` moves both and marks the precision explicit, while
`set_display_precision(n)` pins only the rendering bound. That separation matters: a host that asks
for 1 100 stored digits can still render 100, and the structured projection keeps publishing every
digit the value stores, so the two bounds cannot make one value cross as two different payloads. A
value is exact when its representation is exact (integers, terminating or recurring decimals) and
precision-limited when it is computed to the requested places; an `inexact` marker is provenance, not
an error bound. Positions are UTF-16 code-unit offsets into the source text.

The [precision planner](../lazy-precision.md) defers selected pure expressions inside
`evalf`, `digit` and `digits`. It uses the same call boundary and precision settings as
ordinary evaluation. User functions and calls observed by a progress sink retain the
ordinary evaluation path.

## Errors

Failures are `LangError`s built with `LangError::coded(message, position, code, category)`: the
message is a complete sentence ending with a period, `position` is a UTF-16 code-unit offset, and the
code is stable. The seven categories are frozen: `ParseError`, `DomainError`, `UnsupportedOperation`,
`BudgetExceeded`, `NoSolution`, `TypeMismatch`, `InternalInvariantFailure`. Argument refusals are
`InvalidArgument` / `TypeMismatch`, carry the declared signature, and are enforced at one call site
from the registry declaration. An unresolved name is `UnknownFunction` / `UnsupportedOperation` with
`suggestions`, `hints` and `registry_size` filled in. A cancellation or budget exhaustion is
`BudgetExceeded` with the structured `Cancelled` code, and the partial output and variables are still
published by the runner.

## Limitations

- **No external crates (ADR-001).** The engine and its dependencies are workspace-only; a feature
  that needs a crate registry cannot be added here.
- **It is a tree-walking interpreter.** There is no bytecode, JIT or native code generation; the
  interpreter evaluates the parsed tree directly.
- **One engine, one mutable driver.** Every evaluation method takes `&mut self`, so a host serialises
  access to an engine rather than sharing one across threads.
- **Cancellation is cooperative.** `set_cancel_after`/`set_cancel_flag` stop a run only where a
  kernel polls (`cancel::poll`/`check`); a deadline cannot interrupt arbitrary code.
- **One static registry.** `Engine::new()` exposes all 138 builtins; the registry descriptor's
  `module` label groups a function for discovery and is never consulted by the dispatcher. There is
  no loader, no enabled-family set and no run-time registration.
- **Builtin-level caps remain.** `evalf` stops at 1000 decimal places and `pi`/`e` stop at the engine
  computation precision; those are refusals, not silent clamps.
- **Plots are files.** `plot` writes an SVG and returns its path, so the engine needs a writable plot
  directory (`set_plot_dir`); there is no in-memory plot value.

## Examples

### How to use it

```rust
use lovelace_lang::Engine;

let mut engine = Engine::new();
engine.set_precision(30);
let value = engine.eval("1 / 3").expect("evaluates");
assert_eq!(engine.format_typed(&value), "0.(3) (Real)");
```

The same engine backs the CLI and the desktop. A host never constructs a reduced engine: every
builtin family is compiled in, so `Engine::new()` is the one entry point.

### Tests

1742 `#[test]` functions in `src/`, organised as parity rounds (`suite_parity_batch.rs`,
`roundNN_*.rs`), the falsification harness (`falsification_round46/`) and focused suites for
printing, cancellation, complex arithmetic, DSP, MathIR and the panic sweep.
