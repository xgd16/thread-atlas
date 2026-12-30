//! Conditional target resolution from path maps, dotted expressions, and returns.

use super::graph_builder::ConditionalDraft;
use super::python_schema::Unit;
use super::python_syntax::{
    ArgList, collapse_ws, first_call_open, is_identifier, parse_string_literal,
    split_once_top_level, split_top_level, unwrap_expr,
};
use super::resolver::Resolution;
use super::{END_ID, START_ID};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub(super) struct BranchDraft {
    pub(super) label: Option<String>,
    pub(super) target: String,
}

pub(super) fn resolve_conditional_branches(
    conditional: &ConditionalDraft,
    unit: &Unit,
    router: &Resolution,
    known_nodes: &HashSet<String>,
    _graph_id: &str,
) -> Vec<BranchDraft> {
    let map = conditional.path_map.as_deref().and_then(|raw| {
        let raw = raw.trim();
        if let Some(value) = unit.named_values.get(raw) {
            Some(value.clone())
        } else {
            Some(raw.to_owned())
        }
    });
    let mut branches = Vec::new();
    if let Some(map) = map {
        let map = map.trim();
        if map.starts_with('{') && map.ends_with('}') {
            let inner = &map[1..map.len() - 1];
            for entry in split_top_level(inner, ',') {
                if entry.trim().is_empty() {
                    continue;
                }
                let Some((key, value)) = split_once_top_level(&entry, ':') else {
                    continue;
                };
                let label = parse_string_literal(key).unwrap_or_else(|| key.trim().to_owned());
                let value = value.trim();
                for target_expr in expand_target_expr(value) {
                    if let Some(target) = resolve_target_expr(&target_expr, unit, known_nodes) {
                        branches.push(BranchDraft {
                            label: Some(label.clone()),
                            target,
                        });
                    } else if !target_expr.trim().is_empty() {
                        branches.push(BranchDraft {
                            label: Some(label.clone()),
                            target: collapse_ws(&target_expr),
                        });
                    }
                }
            }
        } else if map.starts_with('[') || map.starts_with('(') || map.starts_with("set(") {
            let inner = map
                .strip_prefix("set(")
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(map)
                .trim()
                .trim_start_matches(['[', '('])
                .trim_end_matches([']', ')']);
            for item in split_top_level(inner, ',') {
                if item.trim().is_empty() {
                    continue;
                }
                let target = resolve_target_expr(&item, unit, known_nodes)
                    .unwrap_or_else(|| collapse_ws(&item));
                branches.push(BranchDraft {
                    label: None,
                    target,
                });
            }
        }
    }
    if branches.is_empty() {
        let mut inferred = infer_router_targets(router, known_nodes);
        inferred.sort();
        inferred.dedup();
        branches.extend(inferred.into_iter().map(|target| BranchDraft {
            label: None,
            target,
        }));
    }
    branches
}

pub(super) fn expand_target_expr(expr: &str) -> Vec<String> {
    let expr = expr.trim();
    if expr.starts_with('[') && expr.ends_with(']') {
        return split_top_level(&expr[1..expr.len() - 1], ',')
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
    }
    vec![expr.to_owned()]
}

pub(super) fn resolve_target_expr(
    expr: &str,
    unit: &Unit,
    known_nodes: &HashSet<String>,
) -> Option<String> {
    let expr = unwrap_expr(expr).trim();
    if let Some(literal) = parse_string_literal(expr) {
        return Some(match literal.as_str() {
            "__start__" | "START" => START_ID.into(),
            "__end__" | "END" => END_ID.into(),
            _ => literal,
        });
    }
    if expr == "START" || expr.ends_with(".START") {
        return Some(START_ID.into());
    }
    if expr == "END" || expr.ends_with(".END") {
        return Some(END_ID.into());
    }
    if is_identifier(expr) {
        if let Some(import) = unit.imports.symbols.get(expr) {
            if import.original == "START" {
                return Some(START_ID.into());
            }
            if import.original == "END" {
                return Some(END_ID.into());
            }
        }
        if known_nodes.contains(expr) {
            return Some(expr.to_owned());
        }
    }
    if let Some(open) = first_call_open(expr) {
        let head = expr[..open].rsplit('.').next().unwrap_or(&expr[..open]);
        if matches!(head, "Send" | "Command") {
            let args = ArgList::parse(&expr[open + 1..expr.len().saturating_sub(1)]);
            if let Some(tuple_arg) = args.positional.first() {
                let target = split_top_level(tuple_arg, ',').into_iter().next()?;
                if let Some(literal) = parse_string_literal(&target) {
                    return Some(match literal.as_str() {
                        "__start__" => START_ID.into(),
                        "__end__" => END_ID.into(),
                        _ => literal,
                    });
                }
            }
            if let Some(goto) = args.named.get("goto") {
                return resolve_target_expr(goto, unit, known_nodes);
            }
        }
    }
    None
}

pub(super) fn infer_router_targets(
    router: &Resolution,
    known_nodes: &HashSet<String>,
) -> Vec<String> {
    let mut strings = Vec::new();
    if let Some(annotation) = &router.return_annotation {
        strings.extend(extract_string_literals(annotation));
    }
    if strings.is_empty() {
        if let Some(body) = &router.body {
            for line in body.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("return ") {
                    strings.extend(extract_string_literals(trimmed));
                }
            }
        }
    }
    let normalize = |value: &str| match value {
        "__start__" | "START" => START_ID.to_owned(),
        "__end__" | "END" => END_ID.to_owned(),
        other => other.to_owned(),
    };
    let all: Vec<String> = strings.into_iter().map(|value| normalize(&value)).collect();
    let matched: Vec<String> = all
        .iter()
        .filter(|target| {
            known_nodes.contains(target.as_str()) || matches!(target.as_str(), START_ID | END_ID)
        })
        .cloned()
        .collect();
    if matched.is_empty() {
        Vec::new()
    } else {
        matched
    }
}

pub(super) fn extract_string_literals(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1] == c && chars[i + 2] == c;
            let qlen = if triple { 3 } else { 1 };
            let start = i;
            i += qlen;
            let mut value = String::new();
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    value.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if triple {
                    if chars[i] == c
                        && i + 2 < chars.len()
                        && chars[i + 1] == c
                        && chars[i + 2] == c
                    {
                        i += 3;
                        break;
                    }
                } else if chars[i] == c {
                    i += 1;
                    break;
                }
                value.push(chars[i]);
                i += 1;
            }
            if i > start + qlen {
                out.push(value);
            }
            continue;
        }
        i += 1;
    }
    out
}
