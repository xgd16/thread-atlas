# Thread Atlas

Thread Atlas turns Python LangGraph construction code into a project-aware, navigable workflow workbench inside OpenIDEA.

It reads `StateGraph`, `MessageGraph`, and `Graph` definitions, follows imports and builders into nearby project files, expands compiled subgraphs, and shows nodes, direct edges, conditional branches, loops, entry points, terminal points, and the state schema.

Keep a workflow pinned while navigating source, browse an on-demand project catalog, inspect shortest and looping routes, and see resolved/inferred/dynamic coverage. Compare a live graph with a captured or imported snapshot, and overlay a local JSON/JSONL execution trace without running Python or using the network.

Everything runs locally inside the plugin sandbox. No network, clipboard, process, or write capability is requested.

Developer: [xgd16](https://github.com/xgd16)
