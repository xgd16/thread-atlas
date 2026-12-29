# Thread Atlas

[简体中文](README.md) · [English](README.en.md)

Thread Atlas is a LangGraph workflow explorer for [OpenIDEA](https://github.com/l0ng-ai/openidea). It parses Python LangGraph construction code into an interactive route map and adds a state lens, static route rehearsal, structural diagnostics, and source navigation.

- **Developer**: [xgd16](https://github.com/xgd16)
- **Languages**: English / Simplified Chinese
- **License**: MIT

## Highlights

- **Automatic English and Chinese**: Manifest commands, menus, status bar items, documentation, and the tool window support both languages. The plugin follows the OpenIDEA language by default and also provides an immediate `EN / 中文` switch in the tool window.
- **Live workflow discovery**: Analyzes the active Python editor, including unsaved changes and conditional branches.
- **Cross-file resolution**: Follows imports such as `from workers import node_fn` to locate real node and router functions.
- **Graph types**: Supports `StateGraph`, `MessageGraph`, and `Graph`.
- **Construction APIs**: Recognizes `add_node`, `add_edge`, `add_conditional_edges`, `set_entry_point`, `set_finish_point`, `add_sequence`, and `compile`.
- **Loop-based graph construction**: Expands `for` loops over literal lists, tuples, or mapping `.items()` (and `enumerate`) so `add_node` / `add_edge` calls in the loop body become individual nodes and edges.
- **Conditional branches**: Supports `path_map` dictionaries, target lists, `Send` / `Command(goto=...)`, and inferred targets from `Literal[...]` return types or `return "node"` statements.
- **State schemas**: Parses `TypedDict`, `dataclass`, `MessagesState`, and Pydantic-style models, including inheritance, defaults, and `Annotated[type, reducer]`.
- **Static state access analysis**: Detects `state["field"]`, `state.get("field")`, `state.field`, and fields in returned update dictionaries.
- **Interactive canvas**: Drag, pan, zoom, layered auto-layout, focus mode, kind filters, and search.
- **State lens**: Highlights only the nodes and edges that read or write a selected state field.
- **Route rehearsal**: Walks the static graph without executing Python, allowing conditional branch selection, step-forward, step-back, and reset.
- **Structural checks**: Reports unreachable nodes, dead ends, missing entry points, unknown targets, dynamic branches, external callables, and idle state fields.
- **Focus profile**: Inspects node callables, docstrings, definition file/line, neighbors, state reads/writes, and notes.
- **Export**: Saves the map as SVG, 2× PNG, or portable analysis JSON.
- **Theme support**: Follows OpenIDEA light/dark themes and supports keyboard focus and `prefers-reduced-motion`.

## Screenshots and visual direction

![Thread Atlas light theme](media/preview-light.png)

![Thread Atlas dark theme](media/preview-dark.png)

The interface follows a “blueprint drafting room / transit map” concept:

- cool mist surfaces, a teal main route, amber conditional branches, and rose loop edges;
- adaptive horizontal or vertical layout with numbered station cards showing node-kind glyphs and state read/write summaries;
- dashed conditional edges with branch labels and loopback paths routed around the sides;
- a right-hand Focus / State / Checks inspector and a bottom route rehearsal strip;
- separate light and dark palettes.

## Build and development

### Requirements

- OpenIDEA `0.1.63` (plugin API `1.26`)
- Rust `1.101.0` (pinned by `rust-toolchain.toml`)
- `wasm32-wasip2`
- `openidea-plugin 0.1.63`

### Get the source

```sh
git clone https://github.com/xgd16/thread-atlas.git
cd thread-atlas
```

### Install the plugin tool

```sh
cargo install --locked --git https://github.com/l0ng-ai/openidea \
  --tag v0.1.63 ide-host --bin openidea-plugin
```

Skip this step if `0.1.63` is already installed.

### Build, test, and link

```sh
cargo test
openidea-plugin build
openidea-plugin check
openidea-plugin link
```

`openidea-plugin link` adds this directory to OpenIDEA's linked plugin list. Then:

1. Open **Settings › Plugins**;
2. Find **Thread Atlas** under linked plugins;
3. Click **Permissions…** and allow `editor.read` and `project.read`;
4. Open `samples/support_studio.py`;
5. Run **Open LangGraph Workflow Map with Thread Atlas**, or click **LangGraph Map** in the status bar.

After each change, run `openidea-plugin build` and reload the plugin from disk.

### Install directly from the source directory

In OpenIDEA, open **Settings › Plugins**, use the gear menu, choose **Install Plugin from Disk…**, and select this directory. You can also pack it first:

```sh
openidea-plugin pack . --out dist/xgd16.thread-atlas-0.1.3.oiplugin
```

Build artifacts under `dist/` (`plugin.wasm`, `.oiplugin` packages) are not committed and are ignored by `.gitignore`.

You can also download the `.oiplugin` asset attached to a GitHub Release and install it directly.

### Automated releases

The repository ships [`.github/workflows/release.yml`](.github/workflows/release.yml). When a GitHub Release is published, the workflow automatically:

1. checks out the release tag and installs the Rust toolchain plus `openidea-plugin 0.1.63`;
2. runs `cargo test`, `node --check`, `openidea-plugin build`, and `openidea-plugin check`;
3. verifies that the tag matches the version in `plugin.toml` (tags use `v<version>`, for example `v0.1.3`);
4. signs the package with the publisher key stored in the repository's `OPENIDEA_SIGNING_KEY` secret (recorded in `SIGNATURE.json`);
5. packs `<id>-<version>.oiplugin` with `SHA256SUMS` and uploads both to the Release.

You can also run the **Release** workflow manually from the Actions tab with an existing tag to rebuild its assets.

## Usage

### Open the explorer

- **Status bar**: click **LangGraph Map** in the bottom-right corner.
- **Command palette**: run **Open LangGraph Workflow Map with Thread Atlas**.
- **Python editor context menu**: **Open LangGraph Workflow Map with Thread Atlas**.
- **Project view context menu on a Python file**: **Open LangGraph Workflow Map with Thread Atlas**.
- **Default shortcut**: macOS `⌘⌥G`; Windows/Linux `Ctrl+Alt+G`.

The explorer polls the active editor in the current window, so switching Python tabs or continuing to type refreshes the map automatically. While the graph structure stays the same, zoom, pan, manual node positions, and the selected node are preserved.

### Canvas

| Action | Effect |
|---|---|
| Drag a node | Move the node manually |
| Drag empty space | Pan the canvas |
| Scroll wheel | Zoom around the pointer |
| Re-layout | Recompute the layered layout |
| Fit | Fit the whole graph back into the viewport |
| Focus | Keep only the selected node and its one-hop neighbors |
| Click a node | Open the focus profile |
| Double-click a node / “Jump to function definition” | Open the file and line in OpenIDEA |
| `⌘F` / `Ctrl+F` | Focus the search box |
| `Enter` (in search) | Jump to the next matching node |
| `Esc` | Clear search, menus, or selection |

### State lens

Open the **State** tab and click **State lens** on any field:

- nodes that read the field get an indigo outline;
- nodes that write the field get an amber outline;
- other nodes and related edges fade out;
- click again or press **Clear state lens** to restore the full graph.

This feature is based on static source scanning. It helps locate state reads and writes quickly, but it does not replace Python runtime analysis.

### Route rehearsal

The bottom **Route rehearsal** strip walks the graph without executing code:

1. Click **Start**;
2. Click **Step forward** when there is a single outgoing edge;
3. Choose a branch from the buttons when there are multiple conditional edges;
4. Use **Back** or click a route node to return to an earlier step;
5. Click **Reset** to return to the entry point.

The rehearsed route is highlighted in rose, but it only means “if this branch is chosen” and does not represent real runtime decisions.

### Export

- **SVG**: scalable vector output for documentation.
- **PNG**: 2× canvas for sharing.
- **JSON**: the complete static analysis result for debugging the parser or further processing.

Exports go through OpenIDEA's `saveFile` dialog; the plugin never chooses a save path on its own.

## Supported LangGraph patterns

### Graphs and nodes

```python
graph = StateGraph(State)
graph.add_node("agent", agent_node)
graph.add_node("tools", ToolNode(tools))
graph.add_node("helper", action=helper_node)
```

Also supported:

- `MessageGraph()`
- `Graph(state_schema=State)`
- `add_sequence([first, second, ("third", third_fn)])`
- `add_node(my_node)` with only a callable; the node name is the callable's tail name

### Direct edges and entry/finish points

```python
graph.add_edge(START, "agent")
graph.add_edge("tools", "agent")
graph.add_edge("agent", END)
graph.set_entry_point("agent")
graph.set_finish_point("agent")
```

`"__start__"` / `"__end__"` are also mapped to Start / End.

### Conditional edges

```python
graph.add_conditional_edges(
    "agent",
    should_continue,
    {
        "continue": "tools",
        "finish": END,
    },
)
```

When `path_map` is omitted, Thread Atlas tries to:

- read `Literal["tool", "done"]` from the router's return type;
- infer targets from `return "tool"` / `return "done"` in the router body;
- otherwise show a dynamic node labeled `runtime target`.

### State

```python
class State(TypedDict):
    messages: Annotated[list[BaseMessage], add_messages]
    query: str
```

Inheritance from existing state classes is supported, as well as:

```python
@dataclass
class Draft:
    topic: str
    score: int = 0
```

`class State(MessagesState)` and `MessageGraph()` include the built-in `messages` field and `add_messages` reducer.

### Loop-based node and edge registration

The parser expands `for` loops over literal collections so graph calls in the loop body become individual nodes and edges:

```python
for name, fn in [("seed", seed), ("revise", revise), ("drop", drop)]:
    b.add_node(name, fn)
```

Tuples, sets, `{"seed": seed, "revise": revise}.items()`, `enumerate(...)`, and `add_edge(source, target)` / `add_conditional_edges` calls inside the loop are supported as well. Constant lists or dicts defined at module level are also resolved.

### Multi-file resolution

```python
from workers import researcher, writer

graph = StateGraph(State)
graph.add_node("researcher", researcher)
graph.add_node("writer", writer)
```

The parser looks for `workers.py` or `workers/__init__.py` under the project root and the current file's directory, and recursively resolves package re-exports. Node source locations and function bodies bind to the actual file.

## Permissions

Thread Atlas requests only two low-risk capabilities:

| Capability | Purpose |
|---|---|
| `editor.read` | Reads the active editor, including unsaved text, path, and language |
| `project.read` | Resolves imported Python files and opens source locations |

It does not request:

- `process:*`: no Python or external programs are executed;
- `net:*`: no network access;
- `project.write` / `fs.write:*`: project files are never modified;
- `clipboard`: no clipboard access;
- `secrets`: no credentials are stored.

## Accuracy boundaries

Thread Atlas is a lightweight structural parser for LangGraph construction code, not a Python runtime:

- supports common literals, calls, imports, inheritance, and simple local references;
- dynamically constructed node names, runtime-generated route graphs, and rebinding may appear only as dynamic nodes or notes;
- static state access detection is pattern-based and can occasionally produce a false positive;
- route rehearsal traverses the static graph and does not evaluate router conditions or execute LangGraph.

These limits are surfaced in node notes and structural checks instead of being presented as runtime results.

## Project layout

```text
thread-atlas/
├─ plugin.toml                  # OpenIDEA manifest, permissions, contributions
├─ locales/zh-CN.json           # Chinese manifest translations
├─ Cargo.toml / Cargo.lock      # WASM plugin project
├─ rust-toolchain.toml          # Pins Rust 1.101.0 and wasm32-wasip2
├─ src/
│  ├─ lib.rs                    # Commands, view messages, source navigation, locale handling
│  ├─ model.rs                  # Analysis model sent to the web view
│  └─ parser.rs                 # LangGraph parser, cross-file resolution, diagnostics
├─ web/
│  ├─ index.html                # Tool window structure and accessibility labels
│  ├─ i18n.js                   # English and Chinese UI catalogs
│  ├─ app.css                   # Blueprint theme, light/dark, responsive layout
│  └─ app.js                    # Layout, interaction, locale switch, lens, rehearsal, export
├─ icons/                       # Plugin, command, and view icons
├─ media/                       # Light and dark UI previews
├─ samples/                     # Original LangGraph samples
├─ examples/dump_analysis.rs    # Local utility to dump parser output
└─ dist/                        # Build output (ignored; generated by openidea-plugin build)
```

## Tests

```sh
cargo test
node --check web/i18n.js
node --check web/app.js
openidea-plugin check
```

Coverage includes:

- state fields, reducers, defaults, and inheritance;
- nodes, direct edges, conditional edges, and `compile()`;
- `Literal[...]` route inference;
- `MessageGraph`, `set_entry_point`, and `set_finish_point`;
- `dataclass` + `add_sequence`;
- multi-file import resolution and source locations;
- literal `for` loop expansion (nodes, edges, and mapping `.items()`);
- English and Chinese UI, node notes, diagnostics, and host-language switching;
- MockHost view messages and project file navigation boundaries.

Debug parser output:

```sh
cargo run --example dump_analysis -- samples/support_studio.py
cargo run --example dump_analysis -- samples/multi_file/main.py samples/multi_file
```

## Publishing to the marketplace

The plugin is published under the publisher id `xgd16` with the plugin id `xgd16.thread-atlas`, following the OpenIDEA [packaging and signing](https://openidea.sh/en/plugins/publishing/packaging) and [marketplace publishing](https://openidea.sh/en/plugins/publishing/marketplace) guides:

1. **Publisher key**: `xgd16.key` is generated once with `openidea-plugin keygen` and kept locally and in the repository's `OPENIDEA_SIGNING_KEY` Actions secret — never committed. The public key is listed in the community registry's `publishers/xgd16.toml`.
2. **Build and sign**:

   ```sh
   openidea-plugin build
   openidea-plugin pack . --key xgd16.key --publisher xgd16
   shasum -a 256 xgd16.thread-atlas-0.1.3.oiplugin
   ```

3. **Automated release**: publishing a GitHub Release for a `v<version>` tag triggers `.github/workflows/release.yml`, which builds, signs with `OPENIDEA_SIGNING_KEY`, and uploads `xgd16.thread-atlas-<version>.oiplugin` plus `SHA256SUMS`.
4. **Marketplace listing**: open a pull request to [`l0ng-ai/openidea-plugins`](https://github.com/l0ng-ai/openidea-plugins) adding `publishers/xgd16.toml` (first time) and `plugins/xgd16.thread-atlas.toml`:

   ```toml
   repository = "https://github.com/xgd16/thread-atlas"

   [[versions]]
   version = "0.1.3"
   package = "https://github.com/xgd16/thread-atlas/releases/download/v0.1.3/xgd16.thread-atlas-0.1.3.oiplugin"
   sha256 = "<sha-256 of the package file>"
   ```

   Add a new `[[versions]]` table and open another pull request for each release.

## Roadmap

- Import runtime traces exported from LangGraph Platform and overlay them on the static graph;
- Read checkpoints from `flywheel`/platform APIs and display state snapshots;
- Support more dynamic routing patterns, such as custom reducers and runtime-registered nodes;
- Multi-graph references, collapsed subgraphs, and cross-file graph composition;
- An optional runtime debugging bridge (still gated behind explicit `process:` permission and disabled by default).

## License

[MIT](LICENSE)
