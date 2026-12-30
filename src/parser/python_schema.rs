//! Python symbol discovery, state schemas, imports, and per-file source units.

use super::python_syntax::{
    Statement, collect_statements, find_matching_paren, find_top_level_char, indent_width,
    is_identifier, parse_string_literal, python_is_complete, split_assignment, split_top_level,
};
use crate::model::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub(super) struct ImportTable {
    pub(super) symbols: HashMap<String, ImportedSymbol>,
    pub(super) modules: Vec<ModuleAlias>,
}

#[derive(Clone, Debug)]
pub(super) struct ImportedSymbol {
    pub(super) module: String,
    pub(super) level: usize,
    pub(super) original: String,
}

#[derive(Clone, Debug)]
pub(super) struct ModuleAlias {
    pub(super) local: String,
    pub(super) module: String,
}

#[derive(Clone, Debug)]
pub(super) struct SymbolInfo {
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) path: String,
    pub(super) line: u32,
    pub(super) column: u32,
    pub(super) doc: Option<String>,
    pub(super) body: String,
    pub(super) tool: bool,
    pub(super) return_annotation: Option<String>,
}

impl SymbolInfo {
    pub(super) fn source(&self, symbol: Option<String>) -> SourceRef {
        SourceRef {
            path: self.path.clone(),
            line: self.line,
            column: self.column,
            symbol: Some(symbol.unwrap_or_else(|| self.name.clone())),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Unit {
    pub(super) path: String,
    pub(super) lines: Vec<String>,
    pub(super) imports: ImportTable,
    pub(super) defs: HashMap<String, SymbolInfo>,
    pub(super) states: HashMap<String, StateDefinition>,
    pub(super) named_values: HashMap<String, String>,
}

impl Unit {
    pub(super) fn parse(path: &str, text: &str) -> Self {
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let statements = collect_statements(&lines, 0);
        let imports = parse_imports(&statements);
        let named_values = parse_named_values(&statements);
        let (states, class_defs) = parse_states(path, &lines);
        let mut defs = parse_definitions(path, &lines);
        for (name, symbol) in class_defs {
            defs.entry(name).or_insert(symbol);
        }
        Self {
            path: path.to_owned(),
            lines,
            imports,
            defs,
            states,
            named_values,
        }
    }
}

pub(super) fn parse_imports(statements: &[Statement]) -> ImportTable {
    let mut table = ImportTable::default();
    for statement in statements {
        if statement.indent != 0 {
            continue;
        }
        let text = statement.text.trim();
        if let Some(rest) = text.strip_prefix("from ") {
            let Some((module_part, names_part)) = rest.split_once(" import ") else {
                continue;
            };
            let module_part = module_part.trim();
            let level = module_part.chars().take_while(|c| *c == '.').count();
            let module = module_part.trim_start_matches('.').trim().replace(' ', "");
            for item in split_top_level(names_part, ',') {
                let item = item.trim().trim_matches(['(', ')']);
                if item.is_empty() || item == "*" {
                    continue;
                }
                let mut pieces = item.split_whitespace();
                let Some(original) = pieces.next() else {
                    continue;
                };
                let alias = match (pieces.next(), pieces.next()) {
                    (Some("as"), Some(alias)) => alias,
                    _ => original,
                };
                table.symbols.insert(
                    alias.to_owned(),
                    ImportedSymbol {
                        module: module.clone(),
                        level,
                        original: original.to_owned(),
                    },
                );
            }
        } else if let Some(rest) = text.strip_prefix("import ") {
            for item in split_top_level(rest, ',') {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }
                let mut pieces = item.split_whitespace();
                let Some(module) = pieces.next() else {
                    continue;
                };
                let alias = match (pieces.next(), pieces.next()) {
                    (Some("as"), Some(alias)) => alias.to_owned(),
                    _ => module.split('.').next().unwrap_or(module).to_owned(),
                };
                table.modules.push(ModuleAlias {
                    local: alias,
                    module: module.to_owned(),
                });
            }
        }
    }
    table
}

pub(super) fn parse_named_values(statements: &[Statement]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for statement in statements {
        let trimmed = statement.text.trim();
        if trimmed.is_empty() || trimmed.starts_with(['@', '#']) {
            continue;
        }
        let Some((left, right)) = split_assignment(trimmed) else {
            continue;
        };
        let name = left.split(':').next().unwrap_or(left).trim();
        if is_identifier(name) {
            let rhs = right.trim();
            if rhs.starts_with('{') || rhs.starts_with('[') || rhs.starts_with('(') {
                out.insert(name.to_owned(), rhs.to_owned());
            }
        }
    }
    out
}

pub(super) fn parse_definitions(path: &str, lines: &[String]) -> HashMap<String, SymbolInfo> {
    let mut defs = HashMap::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        let is_async = trimmed.starts_with("async def ");
        let def_pos = if is_async {
            trimmed.find("def ")
        } else if trimmed.starts_with("def ") {
            Some(0)
        } else {
            None
        };
        let Some(pos) = def_pos else {
            i += 1;
            continue;
        };
        let after = &trimmed[pos + 4..];
        let name: String = after
            .chars()
            .take_while(|c| *c == '_' || c.is_alphanumeric())
            .collect();
        if name.is_empty() {
            i += 1;
            continue;
        }
        let indent = indent_width(&lines[i]);
        let mut end = i + 1;
        while end < lines.len() {
            let candidate = &lines[end];
            if candidate.trim().is_empty() || candidate.trim_start().starts_with('#') {
                end += 1;
                continue;
            }
            if indent_width(candidate) <= indent {
                break;
            }
            end += 1;
        }
        let mut decorators = Vec::new();
        let mut d = i;
        while d > 0 {
            d -= 1;
            let prev = lines[d].trim();
            if prev.is_empty() || prev.starts_with('#') {
                continue;
            }
            if prev.starts_with('@') {
                decorators.push(prev.to_owned());
            } else {
                break;
            }
        }
        let tool = decorators.iter().any(|attr| {
            let attr = attr
                .trim_start_matches('@')
                .split('(')
                .next()
                .unwrap_or(attr);
            attr.rsplit('.').next() == Some("tool")
        });
        let signature = lines[i..end]
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let return_annotation = extract_return_annotation(&signature);
        let body = lines[i..end].join("\n");
        let doc = extract_docstring(lines, i + 1, end);
        defs.insert(
            name.clone(),
            SymbolInfo {
                name,
                kind: "function".into(),
                path: path.to_owned(),
                line: i as u32,
                column: indent as u32,
                doc,
                body,
                tool,
                return_annotation,
            },
        );
        i = end;
    }

    // Lambda assignments are common for tiny nodes and routers.
    let statements = collect_statements(lines, 0);
    for statement in statements {
        let text = statement.text.trim();
        let Some((left, right)) = split_assignment(text) else {
            continue;
        };
        let name = left.split(':').next().unwrap_or(left).trim();
        if is_identifier(name) && right.trim_start().starts_with("lambda") {
            defs.entry(name.to_owned()).or_insert_with(|| SymbolInfo {
                name: name.to_owned(),
                kind: "lambda".into(),
                path: path.to_owned(),
                line: statement.line as u32,
                column: statement.indent as u32,
                doc: None,
                body: right.trim().to_owned(),
                tool: false,
                return_annotation: None,
            });
        }
    }
    defs
}

pub(super) fn extract_return_annotation(signature: &str) -> Option<String> {
    let chars: Vec<(usize, char)> = signature.char_indices().collect();
    let mut stack = Vec::new();
    let mut quote: Option<char> = None;
    let mut i = 0;
    let mut start = None;
    while i < chars.len() {
        let (_idx, c) = chars[i];
        if let Some(q) = quote {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            i += 1;
            continue;
        }
        match c {
            '(' | '[' | '{' => stack.push(c),
            ')' | ']' | '}' => {
                stack.pop();
            }
            '-' if stack.is_empty() && i + 1 < chars.len() && chars[i + 1].1 == '>' => {
                start = Some(chars[i + 1].0 + 1);
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let start = start?;
    let rest = signature.get(start..)?;
    let mut stack = Vec::new();
    let mut quote: Option<(char, bool)> = None;
    let chars: Vec<(usize, char)> = rest.char_indices().collect();
    let mut end = rest.len();
    let mut j = 0;
    while j < chars.len() {
        let (idx, c) = chars[j];
        if let Some((q, triple)) = quote {
            if c == '\\' {
                j += 2;
                continue;
            }
            if triple {
                if c == q && j + 2 < chars.len() && chars[j + 1].1 == q && chars[j + 2].1 == q {
                    quote = None;
                    j += 3;
                    continue;
                }
            } else if c == q {
                quote = None;
            }
            j += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            let triple = j + 2 < chars.len() && chars[j + 1].1 == c && chars[j + 2].1 == c;
            quote = Some((c, triple));
            j += if triple { 3 } else { 1 };
            continue;
        }
        match c {
            '(' | '[' | '{' => stack.push(c),
            ')' | ']' | '}' => {
                stack.pop();
            }
            ':' if stack.is_empty() => {
                end = idx;
                break;
            }
            '\n' if stack.is_empty() => {
                end = idx;
                break;
            }
            _ => {}
        }
        j += 1;
    }
    let annotation = rest[..end].trim();
    (!annotation.is_empty()).then(|| annotation.to_owned())
}

pub(super) fn extract_docstring(lines: &[String], start: usize, end: usize) -> Option<String> {
    let mut i = start;
    while i < end && lines[i].trim().is_empty() {
        i += 1;
    }
    if i >= end {
        return None;
    }
    let first = lines[i].trim_start();
    let triple = if first.starts_with("\"\"\"") {
        Some("\"\"\"")
    } else if first.starts_with("'''") {
        Some("'''")
    } else {
        None
    };
    let mut doc = if let Some(delim) = triple {
        let mut collected = String::new();
        let mut j = i;
        while j < end {
            let piece = lines[j].trim();
            let trimmed = piece
                .strip_prefix(delim)
                .unwrap_or(piece)
                .strip_suffix(delim)
                .unwrap_or(piece.strip_prefix(delim).unwrap_or(piece));
            if !collected.is_empty() && !trimmed.is_empty() {
                collected.push(' ');
            }
            collected.push_str(trimmed);
            if piece.ends_with(delim) {
                break;
            }
            j += 1;
        }
        collected
    } else if let Some(value) = parse_string_literal(first) {
        value
    } else {
        return None;
    };
    doc = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    if doc.is_empty() { None } else { Some(doc) }
}

#[derive(Clone, Debug)]
pub(super) struct ClassDraft {
    name: String,
    bases: Vec<String>,
    style: Option<String>,
    fields: Vec<StateField>,
    source: SourceRef,
    doc: Option<String>,
    body: String,
}

pub(super) fn parse_states(
    path: &str,
    lines: &[String],
) -> (
    HashMap<String, StateDefinition>,
    HashMap<String, SymbolInfo>,
) {
    let mut drafts: Vec<ClassDraft> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if !trimmed.starts_with("class ") {
            i += 1;
            continue;
        }
        let indent = indent_width(&lines[i]);
        let mut header = lines[i].trim().to_owned();
        let mut header_end = i;
        while !python_is_complete(&header) && header_end + 1 < lines.len() {
            header_end += 1;
            header.push('\n');
            header.push_str(lines[header_end].trim());
        }
        let after_class = &header["class ".len()..];
        let name: String = after_class
            .trim_start()
            .chars()
            .take_while(|c| *c == '_' || c.is_alphanumeric())
            .collect();
        if name.is_empty() {
            i = header_end + 1;
            continue;
        }
        let bases = extract_class_bases(&header);
        let mut decorators = Vec::new();
        let mut d = i;
        while d > 0 {
            d -= 1;
            let prev = lines[d].trim();
            if prev.is_empty() {
                continue;
            }
            if prev.starts_with('@') {
                decorators.push(prev.to_owned());
            } else {
                break;
            }
        }
        let mut end = header_end + 1;
        while end < lines.len() {
            let candidate = &lines[end];
            if candidate.trim().is_empty() || candidate.trim_start().starts_with('#') {
                end += 1;
                continue;
            }
            if indent_width(candidate) <= indent {
                break;
            }
            end += 1;
        }
        let body_lines = lines[header_end + 1..end].to_vec();
        let statements = collect_statements(&body_lines, header_end + 1);
        let body_indent = body_lines
            .iter()
            .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
            .map(|line| indent_width(line))
            .min()
            .unwrap_or(indent + 4);
        let mut fields = Vec::new();
        for statement in &statements {
            if statement.indent != body_indent {
                continue;
            }
            let text = statement.text.trim();
            if text.starts_with('@')
                || text.starts_with("def ")
                || text.starts_with("async def ")
                || text.starts_with("class ")
                || text.starts_with(['"', '\''])
            {
                continue;
            }
            if let Some(field) = parse_state_field(text) {
                fields.push(field);
            }
        }
        let style = class_style(&bases, &decorators);
        drafts.push(ClassDraft {
            name: name.clone(),
            bases: bases.clone(),
            style: style.clone(),
            fields,
            source: SourceRef {
                path: path.to_owned(),
                line: i as u32,
                column: indent as u32,
                symbol: Some(name.clone()),
            },
            doc: extract_docstring(lines, header_end + 1, end),
            body: lines[i..end].join("\n"),
        });
        i = end;
    }

    let direct: HashSet<String> = drafts
        .iter()
        .filter(|d| d.style.is_some())
        .map(|d| d.name.clone())
        .collect();
    let all_names: HashSet<String> = drafts.iter().map(|d| d.name.clone()).collect();
    let mut state_names = direct.clone();
    loop {
        let before = state_names.len();
        for draft in &drafts {
            if draft
                .bases
                .iter()
                .any(|base| state_names.contains(base.split('[').next().unwrap_or(base)))
            {
                state_names.insert(draft.name.clone());
            }
        }
        if state_names.len() == before {
            break;
        }
    }

    let by_name: HashMap<String, &ClassDraft> = drafts
        .iter()
        .map(|draft| (draft.name.clone(), draft))
        .collect();
    let mut resolved: HashMap<String, Vec<StateField>> = HashMap::new();
    for name in &state_names {
        let mut visiting = HashSet::new();
        let fields = resolve_class_fields(name, &by_name, &mut resolved, &mut visiting);
        resolved.insert(name.clone(), fields);
    }

    let mut states = HashMap::new();
    let mut class_defs = HashMap::new();
    for draft in drafts {
        let is_state = state_names.contains(&draft.name);
        class_defs.insert(
            draft.name.clone(),
            SymbolInfo {
                name: draft.name.clone(),
                kind: "class".into(),
                path: draft.source.path.clone(),
                line: draft.source.line,
                column: draft.source.column,
                doc: draft.doc.clone(),
                body: draft.body,
                tool: false,
                return_annotation: None,
            },
        );
        if is_state {
            let mut fields = resolved
                .remove(&draft.name)
                .unwrap_or_else(|| draft.fields.clone());
            if fields.is_empty() {
                fields = draft.fields.clone();
            }
            let style = draft.style.clone().unwrap_or_else(|| "typed_dict".into());
            states.insert(
                draft.name.clone(),
                StateDefinition {
                    name: draft.name,
                    style,
                    source: draft.source,
                    fields,
                },
            );
        }
    }
    let _ = all_names;
    (states, class_defs)
}

pub(super) fn extract_class_bases(header: &str) -> Vec<String> {
    let Some(open) = header.find('(') else {
        return Vec::new();
    };
    let Some(close) = find_matching_paren(header, open) else {
        return Vec::new();
    };
    split_top_level(&header[open + 1..close], ',')
        .into_iter()
        .map(|s| s.trim().trim_end_matches(')').to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

pub(super) fn class_style(bases: &[String], decorators: &[String]) -> Option<String> {
    let base_names: Vec<String> = bases
        .iter()
        .map(|base| {
            base.split(['[', '('])
                .next()
                .unwrap_or(base)
                .rsplit('.')
                .next()
                .unwrap_or(base)
                .trim()
                .to_owned()
        })
        .collect();
    if base_names.iter().any(|b| b == "MessagesState") {
        return Some("messages_state".into());
    }
    if base_names.iter().any(|b| b == "TypedDict") {
        return Some("typed_dict".into());
    }
    if base_names.iter().any(|b| b == "BaseModel") {
        return Some("pydantic".into());
    }
    if decorators.iter().any(|attr| {
        attr.trim_start_matches('@')
            .split('(')
            .next()
            .unwrap_or(attr)
            .ends_with("dataclass")
    }) {
        return Some("dataclass".into());
    }
    None
}

pub(super) fn resolve_class_fields(
    name: &str,
    drafts: &HashMap<String, &ClassDraft>,
    resolved: &mut HashMap<String, Vec<StateField>>,
    visiting: &mut HashSet<String>,
) -> Vec<StateField> {
    if let Some(fields) = resolved.get(name) {
        return fields.clone();
    }
    if !visiting.insert(name.to_owned()) {
        return Vec::new();
    }
    let Some(draft) = drafts.get(name) else {
        return Vec::new();
    };
    let mut fields = Vec::new();
    for base in &draft.bases {
        let base_name = base
            .split(['[', '('])
            .next()
            .unwrap_or(base)
            .rsplit('.')
            .next()
            .unwrap_or(base);
        if base_name == "MessagesState" {
            fields.push(StateField {
                name: "messages".into(),
                type_name: "list[AnyMessage]".into(),
                base_type: Some("list[AnyMessage]".into()),
                default: Some("[]".into()),
                reducer: Some("add_messages".into()),
            });
        } else if drafts.contains_key(base_name) {
            for field in resolve_class_fields(base_name, drafts, resolved, visiting) {
                if !fields.iter().any(|existing| existing.name == field.name) {
                    fields.push(field);
                }
            }
        }
    }
    for field in &draft.fields {
        if let Some(existing) = fields
            .iter_mut()
            .find(|existing| existing.name == field.name)
        {
            *existing = field.clone();
        } else {
            fields.push(field.clone());
        }
    }
    visiting.remove(name);
    fields
}

pub(super) fn parse_state_field(text: &str) -> Option<StateField> {
    let colon = find_top_level_char(text, ':')?;
    let name = text[..colon].trim();
    if !is_identifier(name) {
        return None;
    }
    let rest = text[colon + 1..].trim();
    let (annotation, default) = match split_assignment(rest) {
        Some((left, right)) => (left.trim(), Some(right.trim().to_owned())),
        None => (rest, None),
    };
    if annotation.is_empty() {
        return None;
    }
    let (base_type, reducer) = parse_annotated(annotation);
    Some(StateField {
        name: name.to_owned(),
        type_name: annotation.to_owned(),
        base_type,
        default,
        reducer,
    })
}

pub(super) fn parse_annotated(annotation: &str) -> (Option<String>, Option<String>) {
    let s = annotation.trim();
    if let Some(rest) = s.strip_prefix("Annotated[") {
        if let Some(inner) = rest.strip_suffix(']') {
            let parts = split_top_level(inner, ',');
            if parts.len() >= 2 {
                return (
                    Some(parts[0].trim().to_owned()),
                    Some(parts[1..].join(", ").trim().to_owned()),
                );
            }
        }
    }
    (Some(s.to_owned()), None)
}
