# Thread Atlas

Thread Atlas turns Python LangGraph construction code into a live, navigable workflow map inside OpenIDEA.

It reads `StateGraph`, `MessageGraph`, and `Graph` definitions, follows imports into nearby project files, and shows nodes, direct edges, conditional branches, loops, entry points, terminal points, and the state schema.

Unlike a static diagram, Thread Atlas keeps a **state lens** for each field, shows which resolved node functions read or write it, lets you **rehearse a route** from Start to End without executing Python, and reports structural issues such as unreachable nodes, dead ends, missing entries, unknown targets, and unused state fields.

Everything runs locally inside the plugin sandbox. No network, clipboard, process, or write capability is requested.

Developer: [xgd16](https://github.com/xgd16)
