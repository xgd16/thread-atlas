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
