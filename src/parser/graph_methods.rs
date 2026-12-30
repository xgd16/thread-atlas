//! LangGraph builder method-chain interpretation and edge/node construction calls.

use super::graph_builder::{ConditionalDraft, EdgeDraft, GraphDraft, GraphDraftNote, NodeDraft};
use super::python_schema::ImportTable;
use super::python_syntax::{
    ArgList, find_matching_paren, is_ident_char, is_identifier, last_name, parse_string_literal,
    split_top_level, top_level_positions, unwrap_expr, word_at,
};
use super::{END_ID, START_ID};
use crate::model::SourceRef;

pub(super) fn find_graph_constructor(
    rhs: &str,
) -> Option<(&'static str, Option<String>, usize, usize)> {
    let rhs = rhs.trim_start();
    for kind in ["StateGraph", "MessageGraph", "Graph"] {
        let positions = top_level_positions(rhs);
        for pos in positions {
            if !word_at(rhs, pos, kind) {
                continue;
            }
            let mut after = pos + kind.len();
            while let Some(c) = rhs[after..].chars().next() {
                if c.is_whitespace() {
                    after += c.len_utf8();
                } else {
                    break;
                }
            }
            if !rhs[after..].starts_with('(') {
                continue;
            }
            let close = find_matching_paren(rhs, after)?;
            let args = ArgList::parse(&rhs[after + 1..close]);
            let state_expr = if kind == "MessageGraph" {
                Some("MessagesState".into())
            } else if kind == "Graph" {
                args.get(0, &["state_schema"])
                    .or_else(|| args.get(1, &["state_schema"]))
                    .map(str::to_owned)
            } else {
                args.get(0, &["state_schema"]).map(str::to_owned)
            };
            return Some((kind, state_expr, after, close));
        }
    }
    None
}

pub(super) fn scan_method_chain(
    chain: &str,
    graph_idx: usize,
    assignment_name: Option<&str>,
    source: &SourceRef,
    imports: &ImportTable,
    graphs: &mut [GraphDraft],
) {
    let mut pos = 0;
    loop {
        let rest = chain[pos..].trim_start();
        pos = chain.len() - rest.len();
        if !rest.starts_with('.') {
            break;
        }
        pos += 1;
        while pos < chain.len() {
            let c = chain[pos..].chars().next().unwrap();
            if c.is_whitespace() {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        let name_start = pos;
        while pos < chain.len() {
            let c = chain[pos..].chars().next().unwrap();
            if is_ident_char(c) {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        if pos == name_start {
            break;
        }
        let method = &chain[name_start..pos];
        while pos < chain.len() {
            let c = chain[pos..].chars().next().unwrap();
            if c.is_whitespace() {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        if !chain[pos..].starts_with('(') {
            break;
        }
        let Some(close) = find_matching_paren(chain, pos) else {
            break;
        };
        let args = ArgList::parse(&chain[pos + 1..close]);
        apply_graph_method(
            &mut graphs[graph_idx],
            method,
            &args,
            assignment_name,
            source,
            imports,
        );
        pos = close + 1;
    }
}

pub(super) fn apply_graph_method(
    graph: &mut GraphDraft,
    method: &str,
    args: &ArgList,
    assignment_name: Option<&str>,
    source: &SourceRef,
    imports: &ImportTable,
) {
    match method {
        "add_node" => {
            let Some(first) = args.get(0, &["node"]) else {
                return;
            };
            let action = args.get(1, &["action"]).map(str::to_owned);
            let (id, callable) = if let Some(name) = parse_string_literal(first) {
                (name, action)
            } else if let Some(action) = action {
                (
                    node_id_from_callable(first),
                    Some(format!("{first}.{action}")),
                )
            } else {
                (node_id_from_callable(first), Some(first.to_owned()))
            };
            if graph.nodes.iter().any(|node| node.id == id) {
                graph.notes.push(GraphDraftNote::DuplicateNode(id.clone()));
            }
            graph.nodes.push(NodeDraft {
                id,
                callable,
                subgraph_index: None,
                inferred: false,
                source: source.clone(),
            });
        }
        "add_edge" => {
            let from = args
                .get(0, &["start_key", "source", "start"])
                .map(|arg| endpoint_id(arg, imports));
            let to = args
                .get(1, &["end_key", "target", "end"])
                .map(|arg| endpoint_id(arg, imports));
            if let (Some(from), Some(to)) = (from, to) {
                graph.edges.push(EdgeDraft {
                    from,
                    to,
                    source: source.clone(),
                });
            }
        }
        "add_conditional_edges" => {
            let Some(from_expr) = args.get(0, &["source", "start_key"]) else {
                return;
            };
            let Some(router) = args.get(1, &["path", "router"]) else {
                return;
            };
            let path_map = args
                .get(2, &["path_map"])
                .or_else(|| args.named.get("path_map").map(String::as_str))
                .map(str::to_owned);
            graph.conditionals.push(ConditionalDraft {
                from: endpoint_id(from_expr, imports),
                router: router.trim().to_owned(),
                path_map,
                source: source.clone(),
            });
        }
        "set_entry_point" => {
            if let Some(arg) = args.get(0, &["key", "node", "start_key"]) {
                graph.entry = Some(endpoint_id(arg, imports));
            }
        }
        "set_finish_point" => {
            if let Some(arg) = args.get(0, &["key", "node", "end_key"]) {
                let from = endpoint_id(arg, imports);
                graph.edges.push(EdgeDraft {
                    from,
                    to: END_ID.into(),
                    source: source.clone(),
                });
            }
        }
        "add_sequence" => {
            let Some(raw) = args.get(0, &["nodes"]) else {
                return;
            };
            let trimmed = raw.trim();
            let inner = trimmed
                .strip_prefix('[')
                .and_then(|s| s.strip_suffix(']'))
                .or_else(|| trimmed.strip_prefix('(').and_then(|s| s.strip_suffix(')')));
            let Some(inner) = inner else {
                return;
            };
            let mut sequence = Vec::new();
            for item in split_top_level(inner, ',') {
                if item.trim().is_empty() {
                    continue;
                }
                let item = item.trim();
                let (id, callable) = if item.starts_with('(') && item.ends_with(')') {
                    let parts = split_top_level(&item[1..item.len() - 1], ',');
                    if parts.len() >= 2 {
                        let id = parse_string_literal(&parts[0])
                            .unwrap_or_else(|| node_id_from_callable(&parts[0]));
                        (id, Some(parts[1].trim().to_owned()))
                    } else {
                        let id = node_id_from_callable(&parts[0]);
                        (id, Some(parts[0].trim().to_owned()))
                    }
                } else {
                    let id = node_id_from_callable(item);
                    (id.clone(), Some(item.to_owned()))
                };
                graph.nodes.push(NodeDraft {
                    id: id.clone(),
                    callable,
                    subgraph_index: None,
                    inferred: false,
                    source: source.clone(),
                });
                sequence.push(id);
            }
            if let Some((first, rest)) = sequence.split_first() {
                if graph.entry.is_none() {
                    graph.entry = Some(first.clone());
                }
                for pair in rest.iter().zip(sequence.iter().skip(1)) {
                    let _ = pair;
                }
                for pair in sequence.windows(2) {
                    graph.edges.push(EdgeDraft {
                        from: pair[0].clone(),
                        to: pair[1].clone(),
                        source: source.clone(),
                    });
                }
            }
        }
        "compile" => {
            if let Some(target) = assignment_name {
                if !graph.compiled.iter().any(|existing| existing == target) {
                    graph.compiled.push(target.to_owned());
                }
            }
        }
        _ => {}
    }
}

pub(super) fn node_id_from_callable(expr: &str) -> String {
    let name = last_name(expr);
    if name.is_empty() { "node".into() } else { name }
}

pub(super) fn endpoint_id(expr: &str, imports: &ImportTable) -> String {
    let expr = unwrap_expr(expr);
    if let Some(literal) = parse_string_literal(expr) {
        return match literal.as_str() {
            "__start__" | "START" => START_ID.into(),
            "__end__" | "END" => END_ID.into(),
            _ => literal,
        };
    }
    if expr == "START" || expr.ends_with(".START") {
        return START_ID.into();
    }
    if expr == "END" || expr.ends_with(".END") {
        return END_ID.into();
    }
    if is_identifier(expr) {
        if let Some(import) = imports.symbols.get(expr) {
            if import.original == "START" {
                return START_ID.into();
            }
            if import.original == "END" {
                return END_ID.into();
            }
        }
        // A variable that is not a literal is kept as a readable placeholder.
        return expr.to_owned();
    }
    expr.to_owned()
}
