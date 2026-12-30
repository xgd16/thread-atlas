//! Router-function control-flow and integer guard extraction.

use super::python_syntax::{
    Statement, is_identifier, is_python_docstring_statement, parse_function_body,
    parse_string_literal, scan_top_level, split_assignment, strip_keyword, unwrap_expr,
};
use super::state_domain::{CompareOp, Predicate, RouteOperand, RouterAnalysis, RouterCase};
use super::state_transfer::{parse_int_literal, state_field_access};
use std::collections::{HashMap, HashSet};

pub(super) fn parse_router_analysis(
    body: &str,
    tracked_fields: &HashSet<String>,
) -> Option<RouterAnalysis> {
    let (param, statements) = parse_function_body(body)?;
    if statements.is_empty() {
        return None;
    }
    let mut aliases: HashMap<String, RouteOperand> = HashMap::new();
    let mut prefix: Vec<Predicate> = Vec::new();
    let mut cases = Vec::new();
    let mut complete = false;
    let mut index = 0;

    while index < statements.len() {
        let statement = &statements[index];
        if statement.indent > 0 {
            index += 1;
            continue;
        }
        let text = statement.text.trim();
        if text.is_empty() || is_python_docstring_statement(text) {
            index += 1;
            continue;
        }
        if let Some(rest) = strip_keyword(text, "return") {
            let label = parse_string_literal(rest)?;
            cases.push(RouterCase {
                label,
                constraints: prefix.clone(),
            });
            complete = true;
            break;
        }
        if let Some((left, right)) = split_assignment(text) {
            let name = left.trim().trim_start_matches('*');
            let operand = parse_route_operand(right.trim(), &param, tracked_fields, &aliases)?;
            if is_identifier(name) {
                aliases.insert(name.to_owned(), operand);
                index += 1;
                continue;
            }
            return None;
        }
        if !(text.starts_with("if ") || text.starts_with("elif ") || text == "else:") {
            return None;
        }

        let mut accumulated = prefix.clone();
        let mut cursor = index;
        let mut had_else = false;
        loop {
            let header = statements.get(cursor)?;
            if header.indent != 0 {
                return None;
            }
            let header_text = header.text.trim();
            let (branches, is_else) = if let Some(condition) = if_condition(header_text, "if") {
                (
                    parse_condition_conjunction(condition, &param, tracked_fields, &aliases)?,
                    false,
                )
            } else if let Some(condition) = if_condition(header_text, "elif") {
                (
                    parse_condition_conjunction(condition, &param, tracked_fields, &aliases)?,
                    false,
                )
            } else if header_text == "else:" {
                (Vec::new(), true)
            } else {
                return None;
            };

            let mut block_end = cursor + 1;
            while block_end < statements.len() && statements[block_end].indent > 0 {
                block_end += 1;
            }
            let label = return_label_from_block(&statements[cursor + 1..block_end])?;
            let mut constraints = accumulated.clone();
            constraints.extend(branches.iter().cloned());
            cases.push(RouterCase { label, constraints });
            if !is_else {
                accumulated.extend(branches.iter().map(Predicate::negate));
            } else {
                had_else = true;
            }
            cursor = block_end;

            let next_is_continuation = statements.get(cursor).is_some_and(|next| {
                next.indent == 0
                    && (next.text.trim().starts_with("elif ") || next.text.trim() == "else:")
            });
            if !next_is_continuation {
                break;
            }
        }

        index = cursor;
        if had_else {
            complete = true;
            break;
        }
        prefix = accumulated;
    }

    Some(RouterAnalysis { cases, complete })
}

pub(super) fn if_condition<'a>(text: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = strip_keyword(text, keyword)?;
    rest.strip_suffix(':').map(str::trim)
}

pub(super) fn return_label_from_block(block: &[Statement]) -> Option<String> {
    let meaningful: Vec<&Statement> = block
        .iter()
        .filter(|statement| {
            let text = statement.text.trim();
            !text.is_empty() && !is_python_docstring_statement(text)
        })
        .collect();
    if meaningful.len() != 1 {
        return None;
    }
    let rest = strip_keyword(meaningful[0].text.trim(), "return")?;
    parse_string_literal(rest)
}

pub(super) fn parse_condition_conjunction(
    condition: &str,
    param: &str,
    tracked_fields: &HashSet<String>,
    aliases: &HashMap<String, RouteOperand>,
) -> Option<Vec<Predicate>> {
    let condition = unwrap_expr(condition);
    if let Some(rest) = strip_keyword(condition, "not") {
        return Some(
            parse_condition_conjunction(rest, param, tracked_fields, aliases)?
                .iter()
                .map(Predicate::negate)
                .collect(),
        );
    }
    if !top_level_keyword_positions(condition, "or").is_empty() {
        return None;
    }
    let mut predicates = Vec::new();
    for part in split_top_level_keyword(condition, "and") {
        predicates.push(parse_predicate(&part, param, tracked_fields, aliases)?);
    }
    (!predicates.is_empty()).then_some(predicates)
}

pub(super) fn parse_predicate(
    condition: &str,
    param: &str,
    tracked_fields: &HashSet<String>,
    aliases: &HashMap<String, RouteOperand>,
) -> Option<Predicate> {
    let condition = unwrap_expr(condition);
    let mut comparison = None;
    scan_top_level(condition, |index, _| {
        if comparison.is_some() {
            return;
        }
        let rest = &condition[index..];
        for (token, op) in [
            ("==", CompareOp::Eq),
            ("!=", CompareOp::Ne),
            ("<=", CompareOp::Le),
            (">=", CompareOp::Ge),
            ("<", CompareOp::Lt),
            (">", CompareOp::Gt),
        ] {
            if rest.starts_with(token) {
                comparison = Some((index, token.len(), op));
                break;
            }
        }
    });
    let (index, length, op) = comparison?;
    let left = parse_route_operand(condition[..index].trim(), param, tracked_fields, aliases)?;
    let right = parse_route_operand(
        condition[index + length..].trim(),
        param,
        tracked_fields,
        aliases,
    )?;
    match (left, right) {
        (RouteOperand::Field(field), RouteOperand::Constant(value)) => {
            Some(Predicate { field, op, value })
        }
        (RouteOperand::Constant(value), RouteOperand::Field(field)) => Some(Predicate {
            field,
            op: op.reverse(),
            value,
        }),
        _ => None,
    }
}

pub(super) fn parse_route_operand(
    expr: &str,
    param: &str,
    tracked_fields: &HashSet<String>,
    aliases: &HashMap<String, RouteOperand>,
) -> Option<RouteOperand> {
    if let Some(value) = parse_int_literal(expr) {
        return Some(RouteOperand::Constant(value));
    }
    if is_identifier(expr) {
        if let Some(operand) = aliases.get(expr) {
            return Some(operand.clone());
        }
    }
    state_field_access(expr, param, tracked_fields).map(RouteOperand::Field)
}

pub(super) fn top_level_keyword_positions(text: &str, keyword: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    scan_top_level(text, |index, _| {
        if !text[index..].starts_with(keyword) {
            return;
        }
        let before = text[..index].chars().next_back();
        let after = text[index + keyword.len()..].chars().next();
        if before.is_some_and(char::is_whitespace) && after.is_some_and(char::is_whitespace) {
            positions.push(index);
        }
    });
    positions
}

pub(super) fn split_top_level_keyword(text: &str, keyword: &str) -> Vec<String> {
    let positions = top_level_keyword_positions(text, keyword);
    let mut parts = Vec::new();
    let mut start = 0;
    for position in positions {
        parts.push(text[start..position].trim().to_owned());
        start = position + keyword.len();
    }
    parts.push(text[start..].trim().to_owned());
    parts
}
