//! Lightweight Python lexical and expression helpers used by the static parser.

use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) struct Statement {
    pub(super) text: String,
    pub(super) line: usize,
    pub(super) indent: usize,
}
pub(super) fn indent_width(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

pub(super) fn collect_statements(lines: &[String], base_line: usize) -> Vec<Statement> {
    let mut statements = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        let start = i;
        let indent = indent_width(&lines[i]);
        let mut combined = lines[i].clone();
        while !python_is_complete(&combined) && i + 1 < lines.len() {
            i += 1;
            combined.push('\n');
            combined.push_str(&lines[i]);
        }
        statements.push(Statement {
            text: strip_comments(&combined),
            line: base_line + start,
            indent,
        });
        i += 1;
    }
    statements
}

pub(super) fn python_is_complete(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut stack: Vec<char> = Vec::new();
    let mut quote: Option<(char, bool)> = None;
    let mut i = 0;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if let Some((q, triple)) = quote {
            if escaped {
                escaped = false;
                i += 1;
                continue;
            }
            if c == '\\' {
                escaped = true;
                i += 1;
                continue;
            }
            if triple {
                if c == q && i + 2 < chars.len() && chars[i + 1] == q && chars[i + 2] == q {
                    quote = None;
                    i += 3;
                    continue;
                }
                i += 1;
                continue;
            }
            if c == q {
                quote = None;
            } else if c == '\n' {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1] == c && chars[i + 2] == c;
            quote = Some((c, triple));
            i += if triple { 3 } else { 1 };
            continue;
        }
        match c {
            '(' | '[' | '{' => stack.push(c),
            ')' => {
                if matches!(stack.last(), Some('(')) {
                    stack.pop();
                }
            }
            ']' => {
                if matches!(stack.last(), Some('[')) {
                    stack.pop();
                }
            }
            '}' => {
                if matches!(stack.last(), Some('{')) {
                    stack.pop();
                }
            }
            _ => {}
        }
        i += 1;
    }
    let continued = text
        .trim_end_matches([' ', '\t', '\r', '\n'])
        .ends_with('\\');
    stack.is_empty() && quote.is_none() && !continued
}

pub(super) fn strip_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut quote: Option<(char, bool)> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some((q, triple)) = quote {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                i += 1;
                out.push(chars[i]);
                i += 1;
                continue;
            }
            if triple {
                if c == q && i + 2 < chars.len() && chars[i + 1] == q && chars[i + 2] == q {
                    out.push(q);
                    out.push(q);
                    quote = None;
                    i += 3;
                    continue;
                }
            } else if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1] == c && chars[i + 2] == c;
            quote = Some((c, triple));
            out.push(c);
            if triple {
                out.push(c);
                out.push(c);
                i += 3;
            } else {
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn skip_python_string(chars: &[(usize, char)], i: &mut usize, quote: char) {
    let triple = *i + 2 < chars.len() && chars[*i + 1].1 == quote && chars[*i + 2].1 == quote;
    *i += if triple { 3 } else { 1 };
    while *i < chars.len() {
        if chars[*i].1 == '\\' {
            *i += 2;
            continue;
        }
        if triple {
            if chars[*i].1 == quote
                && *i + 2 < chars.len()
                && chars[*i + 1].1 == quote
                && chars[*i + 2].1 == quote
            {
                *i += 3;
                break;
            }
        } else if chars[*i].1 == quote || chars[*i].1 == '\n' {
            *i += 1;
            break;
        }
        *i += 1;
    }
}

pub(super) fn scan_code(text: &str, mut visit: impl FnMut(usize, char)) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (idx, c) = chars[i];
        if c == '#' {
            while i < chars.len() && chars[i].1 != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' || c == '"' {
            skip_python_string(&chars, &mut i, c);
            continue;
        }
        visit(idx, c);
        i += 1;
    }
}

pub(super) fn scan_top_level(text: &str, mut visit: impl FnMut(usize, char)) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut stack: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (idx, c) = chars[i];
        if c == '#' {
            while i < chars.len() && chars[i].1 != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' || c == '"' {
            skip_python_string(&chars, &mut i, c);
            continue;
        }
        if stack.is_empty() {
            visit(idx, c);
        }
        match c {
            '(' | '[' | '{' => stack.push(c),
            ')' => {
                if matches!(stack.last(), Some('(')) {
                    stack.pop();
                }
            }
            ']' => {
                if matches!(stack.last(), Some('[')) {
                    stack.pop();
                }
            }
            '}' => {
                if matches!(stack.last(), Some('{')) {
                    stack.pop();
                }
            }
            _ => {}
        }
        i += 1;
    }
}

pub(super) fn split_top_level(text: &str, separator: char) -> Vec<String> {
    let mut positions = Vec::new();
    scan_top_level(text, |idx, c| {
        if c == separator {
            positions.push(idx);
        }
    });
    let mut out = Vec::new();
    let mut start = 0;
    for pos in positions {
        out.push(text[start..pos].trim().to_owned());
        start = pos + separator.len_utf8();
    }
    out.push(text[start..].trim().to_owned());
    out
}

pub(super) fn find_top_level_char(text: &str, target: char) -> Option<usize> {
    let mut found = None;
    scan_top_level(text, |idx, c| {
        if found.is_none() && c == target {
            found = Some(idx);
        }
    });
    found
}

pub(super) fn split_once_top_level<'a>(
    text: &'a str,
    separator: char,
) -> Option<(&'a str, &'a str)> {
    let idx = find_top_level_char(text, separator)?;
    Some((&text[..idx], &text[idx + separator.len_utf8()..]))
}

pub(super) fn split_assignment(text: &str) -> Option<(&str, &str)> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut positions = Vec::new();
    scan_top_level(text, |idx, c| {
        if c == '=' {
            positions.push(idx);
        }
    });
    for idx in positions {
        let byte_pos = chars.iter().position(|(i, _)| *i == idx).unwrap_or(0);
        let prev = byte_pos
            .checked_sub(1)
            .and_then(|i| chars.get(i))
            .map(|x| x.1);
        let next = chars.get(byte_pos + 1).map(|x| x.1);
        if next == Some('=') || matches!(prev, Some('=' | '!' | '<' | '>' | ':')) {
            continue;
        }
        return Some((&text[..idx], &text[idx + 1..]));
    }
    None
}

pub(super) fn parse_string_literal(expr: &str) -> Option<String> {
    let mut s = expr.trim();
    while s.starts_with('(') && s.ends_with(')') && is_wrapped(s, '(', ')') {
        s = s[1..s.len() - 1].trim();
    }
    let mut chars = s.chars().peekable();
    let mut prefix = String::new();
    while let Some(c) = chars.peek().copied() {
        if matches!(c, 'r' | 'R' | 'u' | 'U' | 'b' | 'B' | 'f' | 'F') {
            prefix.push(c);
            chars.next();
        } else {
            break;
        }
    }
    let rest: String = chars.collect();
    let quote = rest.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let triple = rest.starts_with(&quote.to_string().repeat(3));
    let qlen = if triple { 3 } else { 1 };
    if rest.len() < qlen * 2 || !rest.ends_with(&quote.to_string().repeat(qlen)) {
        return None;
    }
    let inner = &rest[qlen..rest.len() - qlen];
    if prefix.chars().any(|c| matches!(c, 'r' | 'R')) {
        return Some(inner.to_owned());
    }
    let mut out = String::new();
    let mut esc = false;
    for c in inner.chars() {
        if esc {
            out.push(match c {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                other => other,
            });
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

pub(super) fn is_wrapped(s: &str, open: char, close: char) -> bool {
    let chars: Vec<char> = s.chars().collect();
    if chars.first() != Some(&open) || chars.last() != Some(&close) {
        return false;
    }
    let mut depth = 0i32;
    let mut quote: Option<(char, bool)> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some((q, triple)) = quote {
            if c == '\\' {
                i += 2;
                continue;
            }
            if triple {
                if c == q && i + 2 < chars.len() && chars[i + 1] == q && chars[i + 2] == q {
                    quote = None;
                    i += 3;
                    continue;
                }
            } else if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1] == c && chars[i + 2] == c;
            quote = Some((c, triple));
            i += if triple { 3 } else { 1 };
            continue;
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 && i != chars.len() - 1 {
                return false;
            }
        }
        i += 1;
    }
    depth == 0
}

pub(super) fn unwrap_expr(expr: &str) -> &str {
    let mut s = expr.trim();
    while is_wrapped(s, '(', ')') {
        s = s[1..s.len() - 1].trim();
    }
    s
}

pub(super) fn find_matching_paren(text: &str, open_byte: usize) -> Option<usize> {
    find_matching_delimiter(text, open_byte, '(', ')')
}

pub(super) fn find_matching_delimiter(
    text: &str,
    open_byte: usize,
    open: char,
    close: char,
) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = chars.iter().position(|(idx, _)| *idx == open_byte)?;
    if chars[i].1 != open {
        return None;
    }
    let mut depth = 0i32;
    let mut quote: Option<(char, bool)> = None;
    while i < chars.len() {
        let c = chars[i].1;
        if let Some((q, triple)) = quote {
            if c == '\\' {
                i += 2;
                continue;
            }
            if triple {
                if c == q && i + 2 < chars.len() && chars[i + 1].1 == q && chars[i + 2].1 == q {
                    quote = None;
                    i += 3;
                    continue;
                }
            } else if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i].1 != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1].1 == c && chars[i + 2].1 == c;
            quote = Some((c, triple));
            i += if triple { 3 } else { 1 };
            continue;
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(chars[i].0);
            }
        }
        i += 1;
    }
    None
}

#[derive(Default, Debug)]
pub(super) struct ArgList {
    pub(super) positional: Vec<String>,
    pub(super) named: HashMap<String, String>,
}

impl ArgList {
    pub(super) fn parse(inside: &str) -> Self {
        let mut out = Self::default();
        for part in split_top_level(inside, ',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((left, right)) = split_assignment(part) {
                let key = left.trim();
                if is_identifier(key) {
                    out.named.insert(key.to_owned(), right.trim().to_owned());
                    continue;
                }
            }
            out.positional.push(part.to_owned());
        }
        out
    }

    pub(super) fn get(&self, index: usize, names: &[&str]) -> Option<&str> {
        self.positional.get(index).map(String::as_str).or_else(|| {
            names
                .iter()
                .find_map(|name| self.named.get(*name).map(String::as_str))
        })
    }
}

pub(super) fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_alphabetic()) && chars.all(|c| c == '_' || c.is_alphanumeric())
}

pub(super) fn last_name(expr: &str) -> String {
    let cleaned = expr.trim().trim_end_matches(')');
    cleaned
        .rsplit(['.', ' ', '(', '[', ','])
        .next()
        .unwrap_or(cleaned)
        .trim_matches(['"', '\'', ')', '('])
        .to_owned()
}

pub(super) fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
pub(super) fn first_call_open(expr: &str) -> Option<usize> {
    let mut open = None;
    scan_top_level(expr, |idx, c| {
        if open.is_none() && c == '(' {
            open = Some(idx);
        }
    });
    open
}
pub(super) fn strip_call<'a>(expr: &'a str, name: &str) -> Option<&'a str> {
    let rest = expr.trim().strip_prefix(name)?.trim_start();
    if !rest.starts_with('(') {
        return None;
    }
    let close = find_matching_paren(rest, 0)?;
    (close == rest.len() - 1).then(|| &rest[1..close])
}

pub(super) fn dedent_lines(lines: &[String]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent_width(line))
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                let mut consumed = 0;
                let mut chars = line.chars();
                let mut out = String::new();
                for c in &mut chars {
                    let width = if c == '\t' { 4 } else { 1 };
                    if consumed + width > indent {
                        out.push(c);
                        out.extend(chars);
                        break;
                    }
                    consumed += width;
                }
                out
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub(super) fn top_level_positions(text: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    scan_top_level(text, |idx, _| positions.push(idx));
    positions
}

pub(super) fn word_at(text: &str, position: usize, word: &str) -> bool {
    if !text[position..].starts_with(word) {
        return false;
    }
    let before = text[..position].chars().next_back();
    let after = text[position + word.len()..].chars().next();
    !before.is_some_and(is_ident_char) && !after.is_some_and(is_ident_char)
}

pub(super) fn is_ident_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

pub(super) fn parse_function_body(body: &str) -> Option<(String, Vec<Statement>)> {
    if body.trim().is_empty() {
        return None;
    }
    let header = body;
    let open = header.find('(')?;
    let close = find_matching_paren(header, open)?;
    let first_parameter = split_top_level(&header[open + 1..close], ',')
        .into_iter()
        .next()?;
    let parameter = first_parameter
        .trim()
        .trim_start_matches('*')
        .split([':', '='])
        .next()?
        .trim();
    if !is_identifier(parameter) {
        return None;
    }
    let suite_colon = close + 1 + find_top_level_char(&header[close + 1..], ':')?;
    let suite = header[suite_colon + 1..]
        .strip_prefix('\n')
        .unwrap_or(&header[suite_colon + 1..]);
    let body_lines: Vec<String> = suite.lines().map(str::to_owned).collect();
    let dedented = dedent_lines(&body_lines);
    let statements =
        collect_statements(&dedented.lines().map(str::to_owned).collect::<Vec<_>>(), 0);
    Some((parameter.to_owned(), statements))
}

pub(super) fn is_python_docstring_statement(text: &str) -> bool {
    text.starts_with("\"\"\"")
        || text.starts_with("'''")
        || (text.starts_with('"') && text.ends_with('"'))
        || (text.starts_with('\'') && text.ends_with('\''))
}

pub(super) fn strip_keyword<'a>(text: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(keyword)?;
    rest.chars()
        .next()
        .is_some_and(char::is_whitespace)
        .then(|| rest.trim_start())
}
