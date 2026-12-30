//! Node state-transfer interpretation and initial counter-state inference.

use super::python_schema::Unit;
use super::python_syntax::{
    ArgList, collect_statements, find_matching_paren, is_ident_char, is_identifier,
    is_python_docstring_statement, parse_function_body, parse_string_literal, scan_top_level,
    split_assignment, split_once_top_level, split_top_level, strip_call, strip_keyword,
    unwrap_expr, word_at,
};
use super::state_access::state_access;
use super::state_domain::{IntRange, StateValues};
use crate::model::StateField;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub(super) struct NodeTransfer {
    param: String,
    fields: HashSet<String>,
    assignments: Vec<(String, String)>,
    returned: Option<Vec<(String, String)>>,
    clobbered: HashSet<String>,
}

impl NodeTransfer {
    pub(super) fn clobber_all(fields: &[String]) -> Self {
        Self {
            param: "state".into(),
            fields: fields.iter().cloned().collect(),
            assignments: Vec::new(),
            returned: None,
            clobbered: fields.iter().cloned().collect(),
        }
    }
}
pub(super) fn parse_int_literal(expr: &str) -> Option<i64> {
    let expr = expr.trim().replace('_', "");
    if expr.is_empty() {
        return None;
    }
    let digits = expr
        .strip_prefix('+')
        .or_else(|| expr.strip_prefix('-'))
        .unwrap_or(&expr);
    if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    expr.parse().ok()
}

pub(super) fn state_field_access(
    expr: &str,
    parameter: &str,
    tracked_fields: &HashSet<String>,
) -> Option<String> {
    let expr = unwrap_expr(expr);
    let rest = expr.strip_prefix(parameter)?;
    if rest.starts_with(|character: char| is_ident_char(character)) {
        return None;
    }
    let field = if let Some(rest) = rest.strip_prefix('[') {
        let close = rest.find(']')?;
        parse_string_literal(rest[..close].trim())?
    } else if let Some(rest) = rest.strip_prefix('.') {
        if let Some(arguments) = strip_call(rest, "get") {
            let args = ArgList::parse(arguments);
            let first = args.positional.first().or_else(|| args.named.get("key"))?;
            parse_string_literal(first)?
        } else {
            let field: String = rest
                .chars()
                .take_while(|character| is_ident_char(*character))
                .collect();
            if field == "get" {
                return None;
            }
            field
        }
    } else {
        return None;
    };
    tracked_fields.contains(&field).then_some(field)
}

pub(super) fn eval_int_expr(
    expr: &str,
    parameter: &str,
    state: &StateValues,
    locals: &HashMap<String, Option<IntRange>>,
    tracked_fields: &HashSet<String>,
) -> Option<IntRange> {
    let expr = unwrap_expr(expr);
    if let Some(value) = parse_int_literal(expr) {
        return Some(IntRange::exact(value));
    }
    if is_identifier(expr) {
        if let Some(value) = locals.get(expr) {
            return value.clone();
        }
    }
    if let Some(field) = state_field_access(expr, parameter, tracked_fields) {
        return state.ints.get(&field).cloned();
    }
    if let Some(rest) = expr.strip_prefix('-') {
        let value = eval_int_expr(rest.trim_start(), parameter, state, locals, tracked_fields)?;
        return Some(IntRange::exact(0).subtract(&value));
    }

    let operator = find_binary_operator(expr, &['+', '-'])?;
    let left = eval_int_expr(
        expr[..operator].trim_end(),
        parameter,
        state,
        locals,
        tracked_fields,
    )?;
    let right = eval_int_expr(
        expr[operator + 1..].trim_start(),
        parameter,
        state,
        locals,
        tracked_fields,
    )?;
    Some(if expr[operator..].starts_with('+') {
        left.add(&right)
    } else {
        left.subtract(&right)
    })
}

pub(super) fn find_binary_operator(text: &str, operators: &[char]) -> Option<usize> {
    let mut found = None;
    scan_top_level(text, |index, character| {
        if index == 0 || !operators.contains(&character) {
            return;
        }
        let Some(before) = text[..index].chars().next_back() else {
            return;
        };
        if before.is_whitespace() || is_ident_char(before) || matches!(before, ')' | ']' | '}') {
            found = Some(index);
        }
    });
    found
}

pub(super) fn parse_string_mapping(expr: &str) -> Option<Vec<(String, String)>> {
    let expr = expr.trim();
    if !expr.starts_with('{') || !expr.ends_with('}') {
        return None;
    }
    let inner = &expr[1..expr.len() - 1];
    let mut entries = Vec::new();
    for entry in split_top_level(inner, ',') {
        if entry.trim().is_empty() {
            continue;
        }
        let (key, value) = split_once_top_level(&entry, ':')?;
        let key = parse_string_literal(key.trim())?;
        entries.push((key, value.trim().to_owned()));
    }
    Some(entries)
}

pub(super) fn split_compound_assignment(text: &str) -> Option<(&str, &'static str, &str)> {
    let mut found = None;
    for operator in [
        "+=", "-=", "*=", "/=", "//=", "%=", "**=", "@=", "&=", "|=", "^=",
    ] {
        scan_top_level(text, |index, _| {
            if found.is_some() || !text[index..].starts_with(operator) {
                return;
            }
            let before = text[..index].chars().next_back();
            if before.is_some_and(|character| {
                character.is_whitespace()
                    || is_ident_char(character)
                    || matches!(character, ')' | ']')
            }) {
                found = Some((index, operator));
            }
        });
        if found.is_some() {
            break;
        }
    }
    let (index, operator) = found?;
    Some((
        text[..index].trim(),
        operator,
        text[index + operator.len()..].trim(),
    ))
}

pub(super) fn assignment_target_names(left: &str) -> Vec<String> {
    split_top_level(left, ',')
        .into_iter()
        .filter_map(|target| {
            let target = target.trim().trim_start_matches('*').trim();
            let target = target.split(':').next().unwrap_or(target).trim();
            is_identifier(target).then(|| target.to_owned())
        })
        .collect()
}

pub(super) fn split_assignment_chain(text: &str) -> Option<(Vec<String>, &str)> {
    let (first_left, mut right) = split_assignment(text)?;
    let mut targets = assignment_target_names(first_left);
    while let Some((left, next_right)) = split_assignment(right) {
        targets.extend(assignment_target_names(left));
        right = next_right;
    }
    (!targets.is_empty()).then_some((targets, right.trim()))
}

pub(super) fn statement_passes_state_to_call(text: &str, parameter: &str) -> bool {
    for (index, _) in text.match_indices(parameter) {
        let before = text[..index].chars().next_back();
        let after = text[index + parameter.len()..].chars().next();
        if before.is_some_and(is_ident_char) || after.is_some_and(is_ident_char) {
            continue;
        }
        let before = text[..index]
            .chars()
            .rev()
            .find(|character| !character.is_whitespace());
        let after = text[index + parameter.len()..]
            .chars()
            .find(|character| !character.is_whitespace());
        let passed_as_argument =
            matches!(before, Some('(' | ',' | '*' | '=')) && matches!(after, Some(',' | ')' | '='));
        if passed_as_argument {
            return true;
        }
    }
    false
}

pub(super) fn parse_node_transfer(
    body: &str,
    state_fields: &[StateField],
    tracked_fields: &[String],
) -> NodeTransfer {
    let Some((param, statements)) = parse_function_body(body) else {
        return NodeTransfer::clobber_all(tracked_fields);
    };
    let mut assignments = Vec::new();
    let mut returned = None;
    let mut opaque_return = false;
    let mut nested_locals = HashSet::new();
    let mut direct_mutations = HashSet::new();
    let tracked_set: HashSet<String> = tracked_fields.iter().cloned().collect();

    for statement in &statements {
        let text = statement.text.trim();
        if text.is_empty() || is_python_docstring_statement(text) {
            continue;
        }
        if statement.indent > 0 {
            if text.starts_with("return ")
                || text == "return"
                || text.starts_with("yield ")
                || text == "yield"
            {
                opaque_return = true;
            }
            if let Some((left, _, _)) = split_compound_assignment(text) {
                let targets = assignment_target_names(left);
                if !targets.is_empty() {
                    for target in targets {
                        if target == param {
                            direct_mutations.extend(tracked_fields.iter().cloned());
                        } else {
                            nested_locals.insert(target);
                        }
                    }
                } else if let Some(field) = state_field_access(left, &param, &tracked_set) {
                    direct_mutations.insert(field);
                }
            } else if let Some((left, _)) = split_assignment(text) {
                let targets = assignment_target_names(left);
                if !targets.is_empty() {
                    for target in targets {
                        if target == param {
                            direct_mutations.extend(tracked_fields.iter().cloned());
                        } else {
                            nested_locals.insert(target);
                        }
                    }
                } else if let Some(field) = state_field_access(left, &param, &tracked_set) {
                    direct_mutations.insert(field);
                }
            }
            continue;
        }
        if let Some(rest) = strip_keyword(text, "return") {
            if let Some(mapping) = parse_string_mapping(rest) {
                returned = Some(mapping);
            } else {
                opaque_return = true;
            }
            break;
        }
        if strip_keyword(text, "yield").is_some() {
            opaque_return = true;
            break;
        }
        if let Some((left, operator, right)) = split_compound_assignment(text) {
            let targets = assignment_target_names(left);
            if targets.len() == 1 && targets[0] != param {
                let name = &targets[0];
                let expression = match operator {
                    "+=" => format!("({name}) + ({right})"),
                    "-=" => format!("({name}) - ({right})"),
                    _ => "__unsupported__".to_owned(),
                };
                assignments.push((name.to_owned(), expression));
            } else if targets.iter().any(|target| target.as_str() == param) {
                direct_mutations.extend(tracked_fields.iter().cloned());
            } else if let Some(field) = state_field_access(left, &param, &tracked_set) {
                direct_mutations.insert(field);
            }
            continue;
        }
        if let Some((targets, right)) = split_assignment_chain(text) {
            if targets.len() == 1 && targets[0] != param {
                assignments.push((targets[0].clone(), right.to_owned()));
            } else if !targets.is_empty() {
                for target in targets {
                    if target == param {
                        direct_mutations.extend(tracked_fields.iter().cloned());
                    } else {
                        assignments.push((target, "__unsupported__".into()));
                    }
                }
            }
        } else if let Some((left, _)) = split_assignment(text) {
            if let Some(field) = state_field_access(left, &param, &tracked_set) {
                direct_mutations.insert(field);
            }
        }
    }
    for local in nested_locals {
        assignments.push((local, "__unsupported__".into()));
    }
    if body.contains(&format!("{param}.update(")) {
        direct_mutations.extend(tracked_fields.iter().cloned());
    }
    if statements
        .iter()
        .any(|statement| statement_passes_state_to_call(statement.text.trim(), &param))
    {
        direct_mutations.extend(tracked_fields.iter().cloned());
    }

    let (_, writes) = state_access(body, state_fields);
    let mut clobbered: HashSet<String> = writes.into_iter().collect();
    if let Some(entries) = &returned {
        let mapped: HashSet<&str> = entries.iter().map(|(field, _)| field.as_str()).collect();
        clobbered.retain(|field| !mapped.contains(field.as_str()));
    }
    clobbered.extend(direct_mutations);
    if opaque_return {
        clobbered.extend(tracked_fields.iter().cloned());
    }
    NodeTransfer {
        param,
        fields: tracked_fields.iter().cloned().collect(),
        assignments,
        returned,
        clobbered,
    }
}

impl NodeTransfer {
    pub(super) fn apply(&self, input: &StateValues) -> StateValues {
        let mut locals: HashMap<String, Option<IntRange>> = HashMap::new();
        for (name, expression) in &self.assignments {
            let value = eval_int_expr(expression, &self.param, input, &locals, &self.fields);
            locals.insert(name.clone(), value);
        }

        let mut output = input.clone();
        if let Some(entries) = &self.returned {
            for field in self.fields.iter() {
                let Some((_, expression)) = entries.iter().rev().find(|(key, _)| key == field)
                else {
                    continue;
                };
                let range = eval_int_expr(expression, &self.param, input, &locals, &self.fields)
                    .unwrap_or_else(IntRange::full);
                output.ints.insert(field.clone(), range);
            }
        }
        for field in &self.clobbered {
            output.ints.insert(field.clone(), IntRange::full());
        }
        output
    }
}

pub(super) fn integer_state_fields(state_fields: &[StateField]) -> Vec<String> {
    state_fields
        .iter()
        .filter(|field| {
            field.reducer.is_none()
                && (field.base_type.as_deref().map(str::trim) == Some("int")
                    || field.type_name.trim() == "int")
        })
        .map(|field| field.name.clone())
        .collect()
}

pub(super) fn launch_call_arguments<'a>(text: &'a str, variable: &str) -> Option<&'a str> {
    let mut found = None;
    scan_top_level(text, |index, _| {
        if found.is_some() || !word_at(text, index, variable) {
            return;
        }
        let after_variable = &text[index + variable.len()..];
        let after_variable = after_variable.trim_start();
        let Some(after_dot) = after_variable.strip_prefix('.') else {
            return;
        };
        let method: String = after_dot
            .chars()
            .take_while(|character| is_ident_char(*character))
            .collect();
        if !matches!(method.as_str(), "invoke" | "ainvoke" | "stream" | "astream") {
            return;
        }
        let rest = &after_dot[method.len()..];
        let Some(open) = rest.find('(') else {
            return;
        };
        if !rest[..open].trim().is_empty() {
            return;
        }
        let Some(close) = find_matching_paren(rest, open) else {
            return;
        };
        found = Some(&rest[open + 1..close]);
    });
    found
}

pub(super) fn infer_initial_state(
    unit: &Unit,
    compiled_variables: &[String],
    state_fields: &[StateField],
    tracked_fields: &[String],
) -> StateValues {
    let statements = collect_statements(&unit.lines, 0);
    let mut call_inputs = Vec::new();
    for statement in &statements {
        for variable in compiled_variables {
            let Some(arguments) = launch_call_arguments(&statement.text, variable) else {
                continue;
            };
            let args = ArgList::parse(arguments);
            let Some(input) = args.get(0, &["input"]) else {
                call_inputs.push(None);
                continue;
            };
            let mut expression = input.trim();
            if is_identifier(expression) {
                if let Some(value) = unit.named_values.get(expression) {
                    expression = value;
                }
            }
            call_inputs.push(parse_string_mapping(expression));
        }
    }

    let defaults: HashMap<&str, Option<i64>> = state_fields
        .iter()
        .map(|field| {
            (
                field.name.as_str(),
                field.default.as_deref().and_then(parse_int_literal),
            )
        })
        .collect();
    let initial = |field: &str| {
        if call_inputs.is_empty() {
            return defaults
                .get(field)
                .copied()
                .flatten()
                .map(IntRange::exact)
                .unwrap_or_else(IntRange::full);
        }
        let mut combined: Option<IntRange> = None;
        for input in &call_inputs {
            let range = match input {
                Some(entries) => match entries.iter().rev().find(|(key, _)| key == field) {
                    Some((_, value)) => parse_int_literal(value)
                        .map(IntRange::exact)
                        .unwrap_or_else(IntRange::full),
                    None => defaults
                        .get(field)
                        .copied()
                        .flatten()
                        .map(IntRange::exact)
                        .unwrap_or_else(IntRange::full),
                },
                None => IntRange::full(),
            };
            combined = Some(
                combined
                    .as_ref()
                    .map(|existing| existing.join(&range))
                    .unwrap_or(range),
            );
        }
        combined.unwrap_or_else(IntRange::full)
    };
    StateValues::new(tracked_fields, initial)
}
