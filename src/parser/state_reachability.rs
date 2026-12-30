//! State-aware graph reachability and infeasible conditional-branch detection.

use super::graph_builder::GraphDraft;
use super::python_schema::Unit;
use super::python_syntax::last_name;
use super::resolver::Resolver;
use super::state_domain::{
    EdgeGuard, InfeasibleRoute, IntRange, Predicate, SemanticGraphAnalysis, StateValues,
};
use super::state_router::parse_router_analysis;
use super::state_transfer::{
    NodeTransfer, infer_initial_state, integer_state_fields, parse_node_transfer,
};
use super::{END_ID, START_ID};
use crate::model::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub(super) fn same_source(left: Option<&SourceRef>, right: &SourceRef) -> bool {
    left.is_some_and(|left| {
        left.path == right.path && left.line == right.line && left.column == right.column
    })
}

pub(super) fn filter_state_guards(
    state: &StateValues,
    constraints: &[Predicate],
) -> Result<StateValues, (Predicate, IntRange)> {
    let mut filtered = state.clone();
    for predicate in constraints {
        let current = filtered
            .ints
            .get(&predicate.field)
            .cloned()
            .unwrap_or_else(IntRange::full);
        let next = current.apply_predicate(predicate);
        if next.is_empty() {
            let observed = state
                .ints
                .get(&predicate.field)
                .cloned()
                .unwrap_or_else(IntRange::full);
            return Err((predicate.clone(), observed));
        }
        filtered.ints.insert(predicate.field.clone(), next);
    }
    Ok(filtered)
}

pub(super) fn reachable_with_excluded_edges(
    nodes: &[NodeModel],
    edges: &[EdgeModel],
    entry: Option<&str>,
    excluded_edges: &HashSet<String>,
) -> HashSet<String> {
    let start = if nodes.iter().any(|node| node.id == START_ID) {
        START_ID
    } else if let Some(entry) = entry {
        entry
    } else {
        return HashSet::new();
    };
    let mut reached = HashSet::new();
    let mut queue = VecDeque::new();
    reached.insert(start.to_owned());
    queue.push_back(start.to_owned());
    while let Some(current) = queue.pop_front() {
        for edge in edges
            .iter()
            .filter(|edge| edge.from == current && !excluded_edges.contains(&edge.id))
        {
            if reached.insert(edge.to.clone()) {
                queue.push_back(edge.to.clone());
            }
        }
    }
    reached
}

pub(super) fn reaches_target_with_excluded_edges(
    edges: &[EdgeModel],
    target: &str,
    excluded_edges: &HashSet<String>,
) -> HashSet<String> {
    let mut reaches = HashSet::new();
    let mut queue = VecDeque::new();
    reaches.insert(target.to_owned());
    queue.push_back(target.to_owned());
    while let Some(current) = queue.pop_front() {
        for edge in edges
            .iter()
            .filter(|edge| edge.to == current && !excluded_edges.contains(&edge.id))
        {
            if reaches.insert(edge.from.clone()) {
                queue.push_back(edge.from.clone());
            }
        }
    }
    reaches
}

pub(super) fn analyze_graph_semantics(
    draft: &GraphDraft,
    nodes: &[NodeModel],
    edges: &[EdgeModel],
    unit: &Unit,
    resolver: &mut Resolver<'_>,
    state_fields: &[StateField],
) -> Option<SemanticGraphAnalysis> {
    let tracked_fields = integer_state_fields(state_fields);
    if tracked_fields.is_empty() {
        return None;
    }
    let tracked_set: HashSet<String> = tracked_fields.iter().cloned().collect();
    let initial = infer_initial_state(unit, &draft.compiled, state_fields, &tracked_fields);

    let mut transfers = HashMap::new();
    for node in &draft.nodes {
        if transfers.contains_key(&node.id) {
            continue;
        }
        let model = nodes.iter().find(|model| model.id == node.id);
        let transfer = if model.is_some_and(|model| model.kind == "subgraph") {
            NodeTransfer::clobber_all(&tracked_fields)
        } else if let Some(callable) = &node.callable {
            let resolution = resolver.resolve(unit, callable, 0);
            resolution
                .body
                .as_deref()
                .map(|body| parse_node_transfer(body, state_fields, &tracked_fields))
                .unwrap_or_else(|| NodeTransfer::clobber_all(&tracked_fields))
        } else {
            NodeTransfer::clobber_all(&tracked_fields)
        };
        transfers.insert(node.id.clone(), transfer);
    }

    let mut edge_guards: HashMap<String, EdgeGuard> = HashMap::new();
    for conditional in &draft.conditionals {
        let resolution = resolver.resolve(unit, &conditional.router, 0);
        let Some(body) = resolution.body.as_deref() else {
            continue;
        };
        let Some(analysis) = parse_router_analysis(body, &tracked_set) else {
            continue;
        };
        if !analysis.complete {
            continue;
        }
        let router_display = if resolution.display.is_empty() {
            last_name(&conditional.router)
        } else {
            resolution.display.clone()
        };
        for edge in edges.iter().filter(|edge| {
            edge.kind == "conditional"
                && edge.from == conditional.from
                && edge.router.as_deref() == Some(router_display.as_str())
                && same_source(edge.source.as_ref(), &conditional.source)
        }) {
            let branch_key = edge.label.as_deref().unwrap_or(edge.to.as_str());
            let mut matching = analysis
                .cases
                .iter()
                .filter(|case| case.label == branch_key);
            let Some(case) = matching.next() else {
                continue;
            };
            if matching.next().is_some() {
                continue;
            }
            edge_guards.insert(
                edge.id.clone(),
                EdgeGuard {
                    constraints: case.constraints.clone(),
                },
            );
        }
    }

    let start = if nodes.iter().any(|node| node.id == START_ID) {
        START_ID.to_owned()
    } else {
        draft.entry.clone()?
    };
    let mut state_at: HashMap<String, StateValues> = HashMap::new();
    state_at.insert(start.clone(), initial);
    let mut queue = VecDeque::new();
    queue.push_back(start);
    let mut expansions: HashMap<(String, String), usize> = HashMap::new();
    let mut processed = 0usize;
    let mut exhausted = false;

    while let Some(current) = queue.pop_front() {
        processed += 1;
        if processed > 100_000 {
            exhausted = true;
            break;
        }
        let Some(input) = state_at.get(&current).cloned() else {
            continue;
        };
        let after = transfers
            .get(&current)
            .map(|transfer| transfer.apply(&input))
            .unwrap_or_else(|| input.clone());

        for edge in edges.iter().filter(|edge| edge.from == current) {
            let next_state = if let Some(guard) = edge_guards.get(&edge.id) {
                match filter_state_guards(&after, &guard.constraints) {
                    Ok(filtered) => filtered,
                    Err(_) => continue,
                }
            } else {
                after.clone()
            };

            if let Some(existing) = state_at.get(&edge.to).cloned() {
                let mut widen = false;
                for field in &tracked_fields {
                    let old = existing
                        .ints
                        .get(field)
                        .cloned()
                        .unwrap_or_else(IntRange::full);
                    let incoming = next_state
                        .ints
                        .get(field)
                        .cloned()
                        .unwrap_or_else(|| old.clone());
                    if old.join(&incoming) != old {
                        let count = expansions
                            .entry((edge.to.clone(), field.clone()))
                            .or_default();
                        *count += 1;
                        if *count > 256 {
                            widen = true;
                        }
                    }
                }
                let merged = existing.join(&next_state, widen);
                if merged != existing {
                    state_at.insert(edge.to.clone(), merged);
                    queue.push_back(edge.to.clone());
                }
            } else {
                state_at.insert(edge.to.clone(), next_state);
                queue.push_back(edge.to.clone());
            }
        }
    }
    if exhausted {
        return None;
    }

    let mut infeasible_routes = Vec::new();
    let mut excluded_edges = HashSet::new();
    for edge in edges {
        let Some(guard) = edge_guards.get(&edge.id) else {
            continue;
        };
        let Some(input) = state_at.get(&edge.from) else {
            continue;
        };
        let after = transfers
            .get(&edge.from)
            .map(|transfer| transfer.apply(input))
            .unwrap_or_else(|| input.clone());
        let Err((predicate, observed)) = filter_state_guards(&after, &guard.constraints) else {
            continue;
        };
        excluded_edges.insert(edge.id.clone());
        infeasible_routes.push(InfeasibleRoute {
            edge_id: edge.id.clone(),
            source: edge.from.clone(),
            source_ref: edge
                .source
                .clone()
                .unwrap_or_else(|| draft.constructor.clone()),
            label: edge.label.clone(),
            target: edge.to.clone(),
            guard: guard
                .constraints
                .iter()
                .map(Predicate::display)
                .collect::<Vec<_>>()
                .join(" and "),
            field: predicate.field,
            range: observed.display(),
        });
    }

    let reached =
        reachable_with_excluded_edges(nodes, edges, draft.entry.as_deref(), &excluded_edges);
    let reaches_end = reaches_target_with_excluded_edges(edges, END_ID, &excluded_edges);
    Some(SemanticGraphAnalysis {
        reached,
        reaches_end,
        excluded_edges,
        infeasible_routes,
    })
}
