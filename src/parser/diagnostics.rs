//! Topology-only reachability, terminal reachability, and closed-loop checks.

use super::{END_ID, START_ID};
use crate::model::{EdgeModel, NodeModel};
use std::collections::{HashMap, HashSet, VecDeque};

pub(super) fn reachable_from(
    nodes: &[NodeModel],
    edges: &[EdgeModel],
    entry: Option<&str>,
) -> HashSet<String> {
    let mut reached = HashSet::new();
    let start = if nodes.iter().any(|node| node.id == START_ID) {
        START_ID
    } else if let Some(entry) = entry {
        entry
    } else {
        return reached;
    };
    let mut queue = VecDeque::new();
    reached.insert(start.to_owned());
    queue.push_back(start.to_owned());
    while let Some(current) = queue.pop_front() {
        for edge in edges.iter().filter(|edge| edge.from == current) {
            if reached.insert(edge.to.clone()) {
                queue.push_back(edge.to.clone());
            }
        }
    }
    reached
}

pub(super) fn reachable_to(edges: &[EdgeModel], target: &str) -> HashSet<String> {
    let mut reached = HashSet::new();
    let mut queue = VecDeque::new();
    reached.insert(target.to_owned());
    queue.push_back(target.to_owned());
    while let Some(current) = queue.pop_front() {
        for edge in edges.iter().filter(|edge| edge.to == current) {
            if reached.insert(edge.from.clone()) {
                queue.push_back(edge.from.clone());
            }
        }
    }
    reached
}

pub(super) fn reachable_nodes_from(start: &str, edges: &[EdgeModel]) -> HashSet<String> {
    let mut reached = HashSet::new();
    let mut queue = VecDeque::new();
    reached.insert(start.to_owned());
    queue.push_back(start.to_owned());
    while let Some(current) = queue.pop_front() {
        for edge in edges.iter().filter(|edge| edge.from == current) {
            if reached.insert(edge.to.clone()) {
                queue.push_back(edge.to.clone());
            }
        }
    }
    reached
}

pub(super) fn closed_loop_components(
    nodes: &[NodeModel],
    edges: &[EdgeModel],
    reached: &HashSet<String>,
) -> Vec<Vec<String>> {
    let candidates: Vec<&str> = nodes
        .iter()
        .filter(|node| {
            reached.contains(&node.id)
                && !matches!(node.id.as_str(), START_ID | END_ID)
                && matches!(
                    node.kind.as_str(),
                    "process" | "router" | "tool" | "agent" | "subgraph"
                )
        })
        .map(|node| node.id.as_str())
        .collect();
    let forward: HashMap<&str, HashSet<String>> = candidates
        .iter()
        .map(|node| (*node, reachable_nodes_from(node, edges)))
        .collect();
    let mut visited: HashSet<String> = HashSet::new();
    let mut loops = Vec::new();
    for node in &candidates {
        let node = *node;
        if !visited.insert(node.to_owned()) {
            continue;
        }
        let from_node = &forward[node];
        let mut component: Vec<String> = candidates
            .iter()
            .filter(|candidate| {
                from_node.contains(**candidate)
                    && forward
                        .get(*candidate)
                        .is_some_and(|set| set.contains(node))
            })
            .map(|candidate| (*candidate).to_owned())
            .collect();
        for member in &component {
            visited.insert(member.clone());
        }
        let has_cycle = component.len() > 1
            || edges
                .iter()
                .any(|edge| edge.from == node && edge.to == node);
        if !has_cycle {
            continue;
        }
        let exits = edges.iter().any(|edge| {
            component.iter().any(|member| member == &edge.from)
                && !component.iter().any(|member| member == &edge.to)
        });
        if !exits {
            component.sort();
            loops.push(component);
        }
    }
    loops
}
