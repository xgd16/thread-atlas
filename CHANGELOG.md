## 0.3.0

- Add state-aware reachability checks for integer counters: infer literal initial state and defaults, propagate simple node updates, and report conditional branches whose guards can never be satisfied by any reachable value.
- Parse only top-level keys from returned, yielded, and `.update(...)` mappings so nested message dictionaries no longer appear as unknown state writes.
- Split the parser into responsibility-focused modules for Python syntax/schema parsing, resolution, graph construction, state analysis, diagnostics, and tests.
- Render node-scoped diagnostics directly on graph cards with calm severity rails, compact finding-and-reason labels, full node details, and matching SVG/PNG exports.
- Rework graph layout and edge routing with crossing-reduced layers, distributed node ports, dedicated lanes for skip and return edges, and collision-aware labels so converging routes stay readable.

## 0.2.0

- Add a pinned workflow mode so jumping to source or focusing another editor does not replace the graph being inspected.
- Add an on-demand project workflow catalog with file, variable, graph kind, state, node count, diagnostics, search, and refresh.
- Expand local and imported builder/factory functions with statically known arguments, while labeling inferred nodes.
- Link compiled graphs used as nodes and provide subgraph drill-down with parent navigation.
- Add path exploration for shortest routes, bounded simple routes, and detected loops.
- Add path-aware diagnostics for routes that cannot reach END, closed cycles, and possible undeclared state writes, with certain/possible confidence.
- Show analysis coverage, construction source locations, inferred/unresolved nodes, dynamic routes, and subgraph counts.
- Capture an in-memory snapshot or load a previous analysis JSON to compare nodes, routes, and state fields.
- Import local JSON/JSONL traces to overlay observed nodes, loops, errors, duration, and runtime-only edges without network or execution.
- Keep analysis JSON v1 import compatibility while emitting schema v2 for current analyses.

## 0.1.3

- Adapt the layout for narrow panels: header controls stack cleanly, the workflow picker and search field use the full available width, and the page no longer overflows horizontally.

## 0.1.2

- Expand literal `for` loops over lists, tuples, `enumerate(...)`, and mapping `.items()` into individual `add_node` / `add_edge` calls, so `for name, fn in [("seed", seed), ...]: graph.add_node(name, fn)` produces one node per entry.

## 0.1.1

- Escape source filenames in the diagnostics panel so a crafted file name is rendered as literal text instead of markup.

## 0.1.0

- English and Simplified Chinese support across the manifest, documentation, tool-window UI, diagnostics, and node notes, with host-language detection and an in-window language switch.
- Live discovery of `StateGraph`, `MessageGraph`, and `Graph` workflows in the active Python document.
- Cross-file resolution for imported node and router functions.
- State schema extraction for `TypedDict`, `dataclass`, `MessagesState`, Pydantic-style models, `Annotated` reducers, and defaults.
- Interactive blueprint with drag, pan, zoom, layered auto-layout, search, focus mode, and neighbor highlighting.
- Conditional branch maps and inferred `Literal[...]` targets.
- Static route rehearsal with branch selection, step-back, and step-forward.
- State lens showing node reads and writes for each state field.
- Structural diagnostics for unreachable nodes, dead ends, missing entries, unknown targets, dynamic branches, and idle state fields.
- Save the current map as SVG, PNG, or a portable analysis JSON document.
