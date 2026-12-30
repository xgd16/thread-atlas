//! Static scanning of state-field reads, writes, and update dictionary keys.

use super::python_syntax::{
    find_matching_delimiter, is_identifier, parse_string_literal, scan_code, split_once_top_level,
    split_top_level, word_at,
};
use crate::model::StateField;

pub(super) fn state_access(body: &str, fields: &[StateField]) -> (Vec<String>, Vec<String>) {
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let update_keys = state_update_keys(body);
    for field in fields {
        let name = &field.name;
        let quoted = [format!("\"{name}\""), format!("'{name}'")];
        let read = quoted.iter().any(|q| {
            body.contains(&format!("[{q}]"))
                || body.contains(&format!(".get({q}"))
                || body.contains(&format!(" in state[{q}]"))
        }) || body.contains(&format!("state.{name}"));
        let write = update_keys.iter().any(|key| key == name)
            || quoted
                .iter()
                .any(|q| body.contains(&format!("state[{q}] =")))
            || body.contains(&format!("state.{name} ="));
        if read {
            reads.push(name.clone());
        }
        if write {
            writes.push(name.clone());
        }
    }
    (reads, writes)
}

pub(super) fn state_update_keys(body: &str) -> Vec<String> {
    let mut keys = Vec::new();
    scan_code(body, |index, _| {
        if let Some(keyword) = ["return", "yield"]
            .into_iter()
            .find(|keyword| word_at(body, index, keyword))
        {
            let start = skip_horizontal_ws(body, index + keyword.len());
            if let Some(dict) = leading_dict_literal(&body[start..]) {
                collect_mapping_keys(dict, &mut keys);
            }
            return;
        }

        if word_at(body, index, "update")
            && body[..index].trim_end_matches([' ', '\t']).ends_with('.')
        {
            let open = skip_horizontal_ws(body, index + "update".len());
            if body[open..].starts_with('(') {
                if let Some(close) = find_matching_delimiter(body, open, '(', ')') {
                    for argument in split_top_level(&body[open + 1..close], ',') {
                        let argument = argument.trim();
                        if argument.is_empty() {
                            continue;
                        }
                        if let Some(dict) = leading_dict_literal(argument) {
                            collect_mapping_keys(dict, &mut keys);
                        }
                    }
                }
            }
        }
    });
    keys
}

fn skip_horizontal_ws(text: &str, mut index: usize) -> usize {
    while let Some(character) = text[index..].chars().next() {
        if matches!(character, ' ' | '\t' | '\r') {
            index += character.len_utf8();
        } else {
            break;
        }
    }
    index
}

fn leading_dict_literal(expr: &str) -> Option<&str> {
    let expr = expr.trim_start();
    if expr.starts_with('(') {
        let close = find_matching_delimiter(expr, 0, '(', ')')?;
        let inner = expr[1..close].trim();
        let dict = leading_dict_literal(inner)?;
        return inner[dict.len()..].trim().is_empty().then_some(dict);
    }
    if !expr.starts_with('{') {
        return None;
    }
    let close = find_matching_delimiter(expr, 0, '{', '}')?;
    Some(&expr[..close + 1])
}

fn collect_mapping_keys(dict: &str, keys: &mut Vec<String>) {
    if !dict.starts_with('{') || !dict.ends_with('}') {
        return;
    }
    let inner = &dict[1..dict.len() - 1];
    for entry in split_top_level(inner, ',') {
        let entry = entry.trim();
        if entry.is_empty() || entry.starts_with("**") {
            continue;
        }
        let Some((key, value)) = split_once_top_level(entry, ':') else {
            continue;
        };
        if value.trim().is_empty() {
            continue;
        }
        let Some(key) = parse_string_literal(key.trim()) else {
            continue;
        };
        if is_identifier(&key) && !keys.iter().any(|existing| existing == &key) {
            keys.push(key);
        }
    }
}
