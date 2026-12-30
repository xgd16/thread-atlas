//! Parser, resolver, graph-construction, and diagnostic regression tests.

use super::*;

fn analyze_one(path: &str, text: &str) -> Analysis {
    let document = SourceDocument {
        path: path.into(),
        language: "python".into(),
        version: 7,
        text: text.into(),
    };
    analyze(document, Some("/workspace".into()), &mut |_| None)
}

#[test]
fn parses_state_nodes_conditionals_and_compile() {
    let text = r#"
from typing import Annotated, Literal, TypedDict
from langgraph.graph import END, START, StateGraph
from langgraph.graph.message import add_messages

class State(TypedDict):
    messages: Annotated[list[str], add_messages]
    query: str
    cache: str

def planner(state: State):
    """Decide the next step from the incoming question."""
    question = state["query"]
    return {"messages": [question]}

def worker(state: State):
    return {"cache": state.get("query", "")}

def done(state: State):
    return {}

def choose_next(state: State) -> Literal["worker", "done"]:
    if state["cache"]:
        return "done"
    return "worker"

graph = StateGraph(State)
graph.add_node("planner", planner)
graph.add_node("worker", worker)
graph.add_node("done", done)
graph.add_conditional_edges("planner", choose_next, {"work": "worker", "finish": "done"})
graph.add_edge(START, "planner")
graph.add_edge("worker", "planner")
graph.add_edge("done", END)
app = graph.compile()
"#;
    let analysis = analyze_one("/workspace/app.py", text);
    assert!(analysis.graphs.len() == 1, "{:?}", analysis.diagnostics);
    let graph = &analysis.graphs[0];
    assert_eq!(graph.kind, "StateGraph");
    assert_eq!(graph.state.as_deref(), Some("State"));
    assert_eq!(graph.entry_point.as_deref(), Some("planner"));
    assert_eq!(graph.compiled_variables, ["app"]);
    assert!(
        graph
            .nodes
            .iter()
            .any(|n| n.id == START_ID && n.kind == "entry")
    );
    assert!(
        graph
            .nodes
            .iter()
            .any(|n| n.id == END_ID && n.kind == "exit")
    );
    let planner = graph.nodes.iter().find(|n| n.id == "planner").unwrap();
    assert_eq!(planner.kind, "router");
    assert_eq!(planner.reads, ["query"]);
    assert_eq!(planner.writes, ["messages"]);
    assert_eq!(
        planner.doc.as_deref(),
        Some("Decide the next step from the incoming question.")
    );
    assert_eq!(planner.source.as_ref().unwrap().line, 10);

    let worker_edges: Vec<_> = graph
        .edges
        .iter()
        .filter(|edge| edge.from == "planner" && edge.kind == "conditional")
        .collect();
    assert_eq!(worker_edges.len(), 2);
    assert!(
        worker_edges
            .iter()
            .any(|e| e.label.as_deref() == Some("work") && e.to == "worker")
    );
    assert!(
        worker_edges
            .iter()
            .all(|e| e.router.as_deref() == Some("choose_next"))
    );

    let state = analysis.states.iter().find(|s| s.name == "State").unwrap();
    assert_eq!(state.fields.len(), 3);
    let messages = state.fields.iter().find(|f| f.name == "messages").unwrap();
    assert_eq!(messages.reducer.as_deref(), Some("add_messages"));
    assert_eq!(messages.base_type.as_deref(), Some("list[str]"));
}

#[test]
fn infers_literal_router_targets_when_path_map_is_omitted() {
    let text = r#"
from typing import Literal, TypedDict
from langgraph.graph import END, START, StateGraph

class S(TypedDict):
    value: str

def research(state: S):
    return {"value": "r"}

def write(state: S):
    return {"value": "w"}

def route(state: S) -> Literal["research", "write"]:
    return "research"

workflow = StateGraph(S)
workflow.add_node("research", research)
workflow.add_node("write", write)
workflow.add_edge(START, "research")
workflow.add_conditional_edges("research", route)
workflow.add_edge("write", END)
"#;
    let analysis = analyze_one("/p/main.py", text);
    let graph = &analysis.graphs[0];
    let conditional: Vec<_> = graph
        .edges
        .iter()
        .filter(|e| e.kind == "conditional")
        .collect();
    assert_eq!(conditional.len(), 2);
    assert!(conditional.iter().any(|edge| edge.to == "research"));
    assert!(conditional.iter().any(|edge| edge.to == "write"));
    assert!(conditional.iter().all(|edge| edge.label.is_none()));
}

#[test]
fn resolves_imported_node_and_router_definitions() {
    let main = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph
from team import researcher, writer, choose_worker

class Brief(TypedDict):
    topic: str
    notes: list[str]

graph = StateGraph(Brief)
graph.add_node("researcher", researcher)
graph.add_node("writer", writer)
graph.add_edge(START, "researcher")
graph.add_conditional_edges("researcher", choose_worker)
graph.add_edge("writer", END)
"#;
    let workers = r#"
from typing import Literal

def researcher(state):
    topic = state["topic"]
    return {"notes": [topic]}

def writer(state):
    return {"notes": state.get("notes", [])}

def choose_worker(state) -> Literal["researcher", "writer"]:
    return "writer"
"#;
    let mut files = HashMap::new();
    files.insert("/workspace/team.py".to_owned(), workers.to_owned());
    let analysis = analyze(
        SourceDocument {
            path: "/workspace/main.py".into(),
            language: "python".into(),
            version: 1,
            text: main.into(),
        },
        Some("/workspace".into()),
        &mut |path| files.get(path).cloned(),
    );
    let graph = &analysis.graphs[0];
    let researcher = graph.nodes.iter().find(|n| n.id == "researcher").unwrap();
    assert_eq!(
        researcher.source.as_ref().unwrap().path,
        "/workspace/team.py"
    );
    assert_eq!(researcher.reads, ["topic"]);
    assert_eq!(researcher.writes, ["notes"]);
    let conditional: Vec<_> = graph
        .edges
        .iter()
        .filter(|e| e.kind == "conditional")
        .collect();
    assert_eq!(conditional.len(), 2);
    assert!(
        conditional
            .iter()
            .all(|e| e.router.as_deref() == Some("choose_worker"))
    );
}

#[test]
fn parses_dataclass_state_and_sequences() {
    let text = r#"
from dataclasses import dataclass
from langgraph.graph import END, StateGraph

@dataclass
class Draft:
    topic: str
    score: int = 0

def gather(state: Draft):
    return {"score": 1}

def publish(state: Draft):
    return {"score": 2}

flow = StateGraph(Draft)
flow.add_sequence([gather, publish])
flow.add_edge("publish", END)
"#;
    let analysis = analyze_one("/pipeline.py", text);
    let state = analysis.states.iter().find(|s| s.name == "Draft").unwrap();
    assert_eq!(state.style, "dataclass");
    assert_eq!(state.fields.len(), 2);
    assert_eq!(state.fields[1].default.as_deref(), Some("0"));
    let graph = &analysis.graphs[0];
    assert_eq!(graph.entry_point.as_deref(), Some("gather"));
    assert!(
        graph
            .edges
            .iter()
            .any(|e| e.from == START_ID && e.to == "gather")
    );
    assert!(
        graph
            .edges
            .iter()
            .any(|e| e.from == "gather" && e.to == "publish")
    );
    assert!(
        graph
            .edges
            .iter()
            .any(|e| e.from == "publish" && e.to == END_ID)
    );
}

#[test]
fn reports_missing_graph_without_failing() {
    let analysis = analyze_one("/empty.py", "print('hello')\n");
    assert!(analysis.graphs.is_empty());
    assert!(analysis.diagnostics.iter().any(|d| d.code == "no_graph"));
}

#[test]
fn parses_message_graph_and_set_finish_point() {
    let text = r#"
from langgraph.graph import MessageGraph

def echo(state):
    return state

flow = MessageGraph()
flow.add_node("echo", echo)
flow.set_entry_point("echo")
flow.set_finish_point("echo")
"#;
    let analysis = analyze_one("/message_graph.py", text);
    let graph = &analysis.graphs[0];
    assert_eq!(graph.kind, "MessageGraph");
    assert_eq!(graph.state.as_deref(), Some("MessagesState"));
    assert!(graph.implemented_state);
    assert_eq!(
        graph
            .state_fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        ["messages"]
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "entry")
            .count(),
        1
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "exit")
            .count(),
        1
    );
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.from == START_ID && edge.to == "echo")
    );
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.from == "echo" && edge.to == END_ID)
    );
}

#[test]
fn expands_literal_node_loops() {
    let text = r#"
from typing import Annotated, TypedDict
from langgraph.graph import StateGraph
from langgraph.graph.message import add_messages

class State(TypedDict):
    messages: Annotated[list, add_messages]

def seed(state: State):
    return {"messages": []}

def revise(state: State):
    return {"messages": []}

def drop(state: State):
    return {"messages": []}

b = StateGraph(state_schema=State)

for name, fn in [("seed", seed), ("revise", revise), ("drop", drop)]:
    b.add_node(name, fn)
"#;
    let analysis = analyze_one("/loop_nodes.py", text);
    assert_eq!(analysis.graphs.len(), 1);
    let graph = &analysis.graphs[0];
    let nodes: Vec<_> = graph
        .nodes
        .iter()
        .filter(|node| !matches!(node.kind.as_str(), "entry" | "exit"))
        .collect();
    assert_eq!(
        nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["seed", "revise", "drop"]
    );
    assert_eq!(
        nodes
            .iter()
            .map(|node| node.callable.as_deref())
            .collect::<Vec<_>>(),
        [Some("seed"), Some("revise"), Some("drop")]
    );
    assert!(nodes.iter().all(|node| node.kind == "process"));
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|d| d.code == "external_callable")
    );
    assert!(!analysis.diagnostics.iter().any(|d| d.code == "empty_graph"));
}

#[test]
fn expands_literal_loops_for_edges_and_mapping_items() {
    let text = r#"
from langgraph.graph import END, START, StateGraph

def a(state):
    return {}

def b(state):
    return {}

MAPPING = {"alpha": a, "beta": b}
graph = StateGraph(dict)
for name, fn in MAPPING.items():
    graph.add_node(name, fn)
graph.add_edge(START, "alpha")
for source, target in [("alpha", "beta"), ("beta", END)]:
    graph.add_edge(source, target)
"#;
    let analysis = analyze_one("/loop_edges.py", text);
    assert_eq!(analysis.graphs.len(), 1);
    let graph = &analysis.graphs[0];
    let ids: Vec<_> = graph
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .filter(|id| !matches!(*id, START_ID | END_ID))
        .collect();
    assert_eq!(ids, ["alpha", "beta"]);
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.from == "alpha" && edge.to == "beta")
    );
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.from == "beta" && edge.to == END_ID)
    );
    assert_eq!(graph.entry_point.as_deref(), Some("alpha"));
}

#[test]
fn resolves_inherited_state_fields_and_multiple_graphs() {
    let text = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class Base(TypedDict):
    user_id: str

class Detailed(Base):
    score: int = 4

alpha = StateGraph(Detailed)
alpha.add_node("only", lambda state: state)
alpha.add_edge(START, "only")
alpha.add_edge("only", END)

beta = StateGraph(Detailed)
beta.add_node("other", lambda state: state)
beta.set_entry_point("other")
beta.set_finish_point("other")
"#;
    let analysis = analyze_one("/multi.py", text);
    assert_eq!(analysis.graphs.len(), 2);
    assert_eq!(analysis.graphs[0].variable, "alpha");
    assert_eq!(analysis.graphs[1].variable, "beta");
    let fields = &analysis.graphs[0].state_fields;
    assert_eq!(
        fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        ["user_id", "score"]
    );
    assert_eq!(fields[1].default.as_deref(), Some("4"));
}

#[test]
fn expands_local_builder_functions_without_leaking_templates() {
    let text = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class State(TypedDict):
    query: str

def intake(state: State):
    return {"query": state["query"]}

def finish(state: State):
    return {}

def make_pair(first_name, first_fn, second_name, second_fn):
    graph = StateGraph(State)
    graph.add_node(first_name, first_fn)
    graph.add_node(second_name, second_fn)
    graph.add_edge(START, first_name)
    graph.add_edge(first_name, second_name)
    graph.add_edge(second_name, END)
    return graph.compile()

brief_app = make_pair("intake", intake, "finish", finish)
"#;
    let analysis = analyze_one("/builders.py", text);
    assert_eq!(analysis.graphs.len(), 1, "{:?}", analysis.diagnostics);
    let graph = &analysis.graphs[0];
    assert_eq!(graph.variable, "brief_app");
    assert_eq!(graph.builder.as_deref(), Some("make_pair"));
    assert_eq!(graph.compiled_variables, ["brief_app"]);
    let nodes: Vec<_> = graph
        .nodes
        .iter()
        .filter(|node| !matches!(node.kind.as_str(), "entry" | "exit"))
        .collect();
    assert_eq!(
        nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["intake", "finish"]
    );
    assert_eq!(
        nodes
            .iter()
            .map(|node| node.callable.as_deref())
            .collect::<Vec<_>>(),
        [Some("intake"), Some("finish")]
    );
    assert!(nodes.iter().all(|node| node.resolution == "inferred"));
    assert!(analysis.coverage.inferred_nodes >= 2);
}

#[test]
fn expands_imported_builder_functions_with_caller_arguments() {
    let main = r#"
from langgraph.graph import END, StateGraph
from builders import build_flow

def work(state):
    return state

app = build_flow("work", work)
"#;
    let builders = r#"
from langgraph.graph import END, START, StateGraph

def build_flow(node_name, node_fn):
    graph = StateGraph(dict)
    graph.add_node(node_name, node_fn)
    graph.add_edge(START, node_name)
    graph.add_edge(node_name, END)
    return graph.compile()
"#;
    let mut read_file = |path: &str| (path == "/workspace/builders.py").then(|| builders.into());
    let analysis = analyze(
        SourceDocument {
            path: "/workspace/main.py".into(),
            language: "python".into(),
            version: 1,
            text: main.into(),
        },
        Some("/workspace".into()),
        &mut read_file,
    );
    assert_eq!(analysis.graphs.len(), 1, "{:?}", analysis.diagnostics);
    let graph = &analysis.graphs[0];
    assert_eq!(graph.variable, "app");
    assert_eq!(graph.builder.as_deref(), Some("build_flow"));
    assert_eq!(graph.compiled_variables, ["app"]);
    let work = graph.nodes.iter().find(|node| node.id == "work").unwrap();
    assert_eq!(work.callable.as_deref(), Some("work"));
    assert_eq!(work.resolution, "inferred");
    assert_eq!(
        graph
            .edges
            .iter()
            .filter(|edge| edge.from == "work" && edge.to == END_ID)
            .count(),
        1
    );
}

#[test]
fn links_compiled_graphs_as_expandable_subgraphs() {
    let text = r#"
from langgraph.graph import END, START, StateGraph

def leaf(state):
    return state

def parent(state):
    return state

child = StateGraph(dict)
child.add_node("leaf", leaf)
child.add_edge(START, "leaf")
child.add_edge("leaf", END)
child_app = child.compile()

root = StateGraph(dict)
root.add_node("child", child_app)
root.add_node("after", parent)
root.add_edge(START, "child")
root.add_edge("child", "after")
root.add_edge("after", END)
root_app = root.compile()
"#;
    let analysis = analyze_one("/nested.py", text);
    assert_eq!(analysis.graphs.len(), 2);
    let child = &analysis.graphs[0];
    let root = &analysis.graphs[1];
    let bridge = root.nodes.iter().find(|node| node.id == "child").unwrap();
    assert_eq!(bridge.kind, "subgraph");
    assert_eq!(bridge.subgraph.as_ref().unwrap().graph_id, child.id);
    assert_eq!(bridge.subgraph.as_ref().unwrap().variable, "child");
    assert_eq!(child.parent_graph_id.as_deref(), Some(root.id.as_str()));
    assert_eq!(root.child_graph_ids, [child.id.clone()]);
    assert_eq!(root.coverage.subgraphs, 1);
    assert_eq!(analysis.coverage.subgraphs, 1);
}

#[test]
fn reports_closed_loops_and_possible_unknown_state_writes() {
    let text = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class State(TypedDict):
    query: str

def first(state: State):
    return {"result": state["query"]}

def second(state: State):
    return {}

def done(state: State):
    return {}

graph = StateGraph(State)
graph.add_node("first", first)
graph.add_node("second", second)
graph.add_node("done", done)
graph.add_edge(START, "first")
graph.add_edge("first", "second")
graph.add_edge("second", "first")
graph.add_edge("done", END)
"#;
    let analysis = analyze_one("/diagnostics.py", text);
    let graph = &analysis.graphs[0];
    let closed = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "closed_loop")
        .expect("closed loop diagnostic");
    assert_eq!(closed.graph_id.as_deref(), Some(graph.id.as_str()));
    assert_eq!(closed.certainty, "certain");
    assert!(closed.related_node_ids.iter().any(|node| node == "first"));
    assert!(closed.related_node_ids.iter().any(|node| node == "second"));
    assert!(
        analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cannot_reach_end")
    );
    let unknown = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "state_write_unknown")
        .expect("possible unknown state write");
    assert_eq!(unknown.certainty, "possible");
    assert_eq!(unknown.node_id.as_deref(), Some("first"));
}

#[test]
fn ignores_nested_mapping_keys_in_node_state_updates() {
    let text = r#"
from typing import Annotated, TypedDict
from langgraph.graph import END, START, StateGraph
from langgraph.graph.message import add_messages

class State(TypedDict):
    messages: Annotated[list, add_messages]
    role: str
    content: str

def chat(state: State) -> dict[str, list[dict[str, str]]]:
    text = state["messages"][-1].content
    return {
        "messages": [
            {"role": "assistant", "content": f"[echo] {text}"},
        ],
        "trace": {"role": "nested", "content": "debug"},
    }

def update_messages(state: State):
    state.update({
        "messages": [
            {"role": "user", "content": "updated"},
        ]
    })
    return {}

graph = StateGraph(State)
graph.add_node("chat", chat)
graph.add_node("update_messages", update_messages)
graph.add_edge(START, "chat")
graph.add_edge("chat", "update_messages")
graph.add_edge("update_messages", END)
app = graph.compile()
"#;
    let analysis = analyze_one("/nested_mapping.py", text);
    let graph = &analysis.graphs[0];
    let chat = graph.nodes.iter().find(|node| node.id == "chat").unwrap();
    assert_eq!(chat.writes, ["messages"]);
    let update = graph
        .nodes
        .iter()
        .find(|node| node.id == "update_messages")
        .unwrap();
    assert_eq!(update.writes, ["messages"]);

    let unknown: Vec<_> = analysis
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "state_write_unknown")
        .collect();
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert!(unknown[0].message.contains("`trace`"));
    assert_eq!(unknown[0].node_id.as_deref(), Some("chat"));
}

#[test]
fn detects_conditional_branches_that_state_evolution_can_never_reach() {
    let original = r#"
from typing import Annotated, TypedDict
from langgraph.graph import END, START, StateGraph
from langgraph.graph.message import add_messages

class State(TypedDict):
    messages: Annotated[list[str], add_messages]
    turn: int

def human_node(state: State):
    t = state.get("turn") + 1
    return {"messages": [f"human {t}"], "turn": t}

def bot_node(state: State):
    return {"messages": ["bot"]}

def revise_node(state: State):
    return {"messages": ["revised"]}

def drop_node(state: State):
    return {"messages": []}

def bot_route(state: State):
    if state["turn"] < 2:
        return "human"
    elif state["turn"] == 2:
        return "revise"
    else:
        return "drop"

b = StateGraph(State)
b.add_node("human", human_node)
b.add_node("bot", bot_node)
b.add_node("revise", revise_node)
b.add_node("drop", drop_node)
b.add_edge(START, "human")
b.add_edge("human", "bot")
b.add_conditional_edges(
    "bot",
    bot_route,
    {"human": "human", "revise": "revise", "drop": "drop"},
)
b.add_edge("drop", END)
app = b.compile()

for item in app.stream({"messages": [], "turn": 0}):
    print(item)
"#;
    let original_analysis = analyze_one("/branch.py", original);
    let graph = &original_analysis.graphs[0];
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.from == "bot" && edge.to == "drop")
    );
    let branch = original_analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "unreachable_branch")
        .expect("infeasible branch diagnostic");
    assert_eq!(branch.certainty, "certain");
    assert_eq!(branch.node_id.as_deref(), Some("bot"));
    assert!(branch.edge_id.is_some());
    assert!(branch.message.contains("turn"));
    assert!(branch.message.contains("drop"));
    assert!(branch.message.contains("[1, 2]"));
    assert!(original_analysis.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "unreachable_node" && diagnostic.node_id.as_deref() == Some("drop")
    }));
    let localized = analyze_localized(
        SourceDocument {
            path: "/branch.py".into(),
            language: "python".into(),
            version: 1,
            text: original.into(),
        },
        Some("/workspace".into()),
        &mut |_| None,
        "zh-CN",
    );
    assert!(localized.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "unreachable_branch" && diagnostic.message.contains("永远不会被选中")
    }));

    let fixed = format!("{original}\nb.add_edge(\"revise\", \"drop\")\n");
    let fixed_analysis = analyze_one("/branch_fixed.py", &fixed);
    assert!(
        fixed_analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unreachable_branch")
    );
    assert!(!fixed_analysis.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "unreachable_node" && diagnostic.node_id.as_deref() == Some("drop")
    }));
    assert!(
        !fixed_analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "no_terminal_path")
    );
}

#[test]
fn keeps_branch_reachability_unknown_without_an_initial_counter_value() {
    let text = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class State(TypedDict):
    turn: int

def human(state: State):
    return {"turn": state["turn"] + 1}

def bot(state: State):
    return {}

def route(state: State) -> str:
    if state["turn"] > 2:
        return "drop"
    return "human"

graph = StateGraph(State)
graph.add_node("human", human)
graph.add_node("bot", bot)
graph.add_node("drop", lambda state: {})
graph.add_edge(START, "human")
graph.add_edge("human", "bot")
graph.add_conditional_edges("bot", route, {"drop": "drop", "human": "human"})
graph.add_edge("drop", END)
"#;
    let analysis = analyze_one("/unknown_initial.py", text);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unreachable_branch")
    );

    let unknown_payload_with_default = text.replace("turn: int", "turn: int = 0").replace(
        "graph.add_edge(\"drop\", END)",
        "graph.add_edge(\"drop\", END)\napp = graph.compile()\napp.invoke(payload)",
    );
    let analysis = analyze_one("/unknown_payload.py", &unknown_payload_with_default);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unreachable_branch")
    );
}

#[test]
fn uses_state_defaults_and_local_compound_updates_for_branch_reachability() {
    let text = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class State(TypedDict):
    turn: int = 0

def human(state: State):
    t = state.get("turn")
    t += 1
    return {"turn": t}

def bot(state: State):
    return {}

def revise(state: State):
    return {}

def drop(state: State):
    return {}

def route(state: State):
    if state["turn"] < 2:
        return "human"
    elif state["turn"] == 2:
        return "revise"
    else:
        return "drop"

graph = StateGraph(State)
graph.add_node("human", human)
graph.add_node("bot", bot)
graph.add_node("revise", revise)
graph.add_node("drop", drop)
graph.add_edge(START, "human")
graph.add_edge("human", "bot")
graph.add_conditional_edges(
    "bot",
    route,
    {"human": "human", "revise": "revise", "drop": "drop"},
)
graph.add_edge("revise", "drop")
graph.add_edge("drop", END)
"#;
    let analysis = analyze_one("/defaults.py", text);
    assert!(
        analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unreachable_branch")
    );
}

#[test]
fn does_not_claim_a_branch_is_impossible_when_node_updates_are_opaque() {
    let nested_return = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class State(TypedDict):
    turn: int
    jump: bool

def human(state: State):
    if state.get("jump"):
        return {"turn": state["turn"] + 5}
    return {"turn": state["turn"]}

def bot(state: State):
    return {}

def drop(state: State):
    return {}

def route(state: State):
    if state["turn"] > 2:
        return "drop"
    return "human"

graph = StateGraph(State)
graph.add_node("human", human)
graph.add_node("bot", bot)
graph.add_node("drop", drop)
graph.add_edge(START, "human")
graph.add_edge("human", "bot")
graph.add_conditional_edges("bot", route, {"drop": "drop", "human": "human"})
graph.add_edge("drop", END)
app = graph.compile()
app.invoke({"turn": 0, "jump": False})
"#;
    let direct_mutation = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph

class State(TypedDict):
    turn: int

def human(state: State):
    state["turn"] += 5
    return {"turn": state["turn"]}

def bot(state: State):
    return {}

def drop(state: State):
    return {}

def route(state: State):
    if state["turn"] > 2:
        return "drop"
    return "human"

graph = StateGraph(State)
graph.add_node("human", human)
graph.add_node("bot", bot)
graph.add_node("drop", drop)
graph.add_edge(START, "human")
graph.add_edge("human", "bot")
graph.add_conditional_edges("bot", route, {"drop": "drop", "human": "human"})
graph.add_edge("drop", END)
app = graph.compile()
app.invoke({"turn": 0})
"#;
    for text in [nested_return, direct_mutation] {
        let analysis = analyze_one("/opaque.py", text);
        assert!(
            !analysis
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unreachable_branch")
        );
    }
}
