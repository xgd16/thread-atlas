use crate::model::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub const START_ID: &str = "__start__";
pub const END_ID: &str = "__end__";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UiLocale {
    En,
    Zh,
}

impl UiLocale {
    fn from_tag(tag: &str) -> Self {
        if tag.trim().to_ascii_lowercase().starts_with("zh") {
            Self::Zh
        } else {
            Self::En
        }
    }
}

fn tr(locale: UiLocale, en: &str, zh: &str) -> String {
    match locale {
        UiLocale::En => en.to_owned(),
        UiLocale::Zh => zh.to_owned(),
    }
}

pub struct SourceDocument {
    pub path: String,
    pub language: String,
    pub version: u64,
    pub text: String,
}

pub fn analyze(
    document: SourceDocument,
    project_root: Option<String>,
    read_file: &mut dyn FnMut(&str) -> Option<String>,
) -> Analysis {
    analyze_with_locale(document, project_root, read_file, UiLocale::En)
}

pub fn analyze_localized(
    document: SourceDocument,
    project_root: Option<String>,
    read_file: &mut dyn FnMut(&str) -> Option<String>,
    locale: &str,
) -> Analysis {
    analyze_with_locale(
        document,
        project_root,
        read_file,
        UiLocale::from_tag(locale),
    )
}

fn analyze_with_locale(
    document: SourceDocument,
    project_root: Option<String>,
    read_file: &mut dyn FnMut(&str) -> Option<String>,
    locale: UiLocale,
) -> Analysis {
    let name = file_name(&document.path);
    let doc_info = DocumentInfo {
        path: document.path.clone(),
        name,
        language: document.language.clone(),
        version: document.version,
        line_count: document.text.lines().count(),
        project_root: project_root.clone(),
    };
    let unit = Unit::parse(&document.path, &document.text);
    let mut drafts = parse_graph_drafts(&unit);
    let mut resolver = Resolver {
        project_root: project_root.clone(),
        read_file,
        cache: HashMap::new(),
    };
    append_imported_builder_drafts(&unit, &mut resolver, &mut drafts);
    link_subgraph_drafts(&mut drafts);
    let mut graphs = Vec::with_capacity(drafts.len());
    let mut diagnostics = Vec::new();

    for (index, draft) in drafts.iter().enumerate() {
        let (graph, mut graph_diagnostics) =
            materialize_graph(index, draft, &drafts, &unit, &mut resolver, locale);
        diagnostics.append(&mut graph_diagnostics);
        graphs.push(graph);
    }

    let states: Vec<StateDefinition> = unit.states.values().cloned().collect();
    let mut states = states;
    states.sort_by(|a, b| {
        (a.source.path.as_str(), a.source.line).cmp(&(b.source.path.as_str(), b.source.line))
    });

    for graph in &graphs {
        let Some(state_name) = &graph.state else {
            continue;
        };
        if graph.kind == "StateGraph"
            && !graph.implemented_state
            && !unit.states.contains_key(state_name)
        {
            diagnostics.push(
                Diagnostic::warning(
                    "state_definition_missing",
                    match locale {
                        UiLocale::En => format!(
                            "`{state_name}` is used as the state schema for `{}` but is not defined in this file.",
                            graph.variable
                        ),
                        UiLocale::Zh => format!(
                            "`{state_name}` 被 `{}` 用作状态 Schema，但当前文件中没有定义它。",
                            graph.variable
                        ),
                    },
                )
                .in_graph(&graph.id),
            );
        }
    }

    if graphs.is_empty() {
        diagnostics.push(Diagnostic::info(
            "no_graph",
            tr(
                locale,
                "No StateGraph, MessageGraph, or Graph construction was found in this document.",
                "当前文档中没有找到 StateGraph、MessageGraph 或 Graph 构图代码。",
            ),
        ));
    }

    let coverage = summarize_coverage(&graphs);

    Analysis {
        schema: Analysis::SCHEMA_VERSION,
        document: doc_info,
        graphs,
        states,
        diagnostics,
        coverage,
    }
}

fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

fn stable_workflow_id(path: &str, variable: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in path
        .replace('\\', "/")
        .bytes()
        .chain([0])
        .chain(variable.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("wf-{hash:016x}")
}

#[derive(Clone, Debug)]
struct Statement {
    text: String,
    line: usize,
    indent: usize,
}

#[derive(Clone, Debug, Default)]
struct ImportTable {
    symbols: HashMap<String, ImportedSymbol>,
    modules: Vec<ModuleAlias>,
}

#[derive(Clone, Debug)]
struct ImportedSymbol {
    module: String,
    level: usize,
    original: String,
}

#[derive(Clone, Debug)]
struct ModuleAlias {
    local: String,
    module: String,
}

#[derive(Clone, Debug)]
struct SymbolInfo {
    name: String,
    kind: String,
    path: String,
    line: u32,
    column: u32,
    doc: Option<String>,
    body: String,
    tool: bool,
    return_annotation: Option<String>,
}

impl SymbolInfo {
    fn source(&self, symbol: Option<String>) -> SourceRef {
        SourceRef {
            path: self.path.clone(),
            line: self.line,
            column: self.column,
            symbol: Some(symbol.unwrap_or_else(|| self.name.clone())),
        }
    }
}

#[derive(Clone, Debug)]
struct Unit {
    path: String,
    lines: Vec<String>,
    imports: ImportTable,
    defs: HashMap<String, SymbolInfo>,
    states: HashMap<String, StateDefinition>,
    named_values: HashMap<String, String>,
}

impl Unit {
    fn parse(path: &str, text: &str) -> Self {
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

fn indent_width(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

fn collect_statements(lines: &[String], base_line: usize) -> Vec<Statement> {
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

fn python_is_complete(text: &str) -> bool {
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

fn strip_comments(text: &str) -> String {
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

fn scan_top_level(text: &str, mut visit: impl FnMut(usize, char)) {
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
            let triple = i + 2 < chars.len() && chars[i + 1].1 == c && chars[i + 2].1 == c;
            i += if triple { 3 } else { 1 };
            while i < chars.len() {
                if chars[i].1 == '\\' {
                    i += 2;
                    continue;
                }
                if triple {
                    if chars[i].1 == c
                        && i + 2 < chars.len()
                        && chars[i + 1].1 == c
                        && chars[i + 2].1 == c
                    {
                        i += 3;
                        break;
                    }
                } else if chars[i].1 == c || chars[i].1 == '\n' {
                    i += 1;
                    break;
                }
                i += 1;
            }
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

fn split_top_level(text: &str, separator: char) -> Vec<String> {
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

fn find_top_level_char(text: &str, target: char) -> Option<usize> {
    let mut found = None;
    scan_top_level(text, |idx, c| {
        if found.is_none() && c == target {
            found = Some(idx);
        }
    });
    found
}

fn split_once_top_level<'a>(text: &'a str, separator: char) -> Option<(&'a str, &'a str)> {
    let idx = find_top_level_char(text, separator)?;
    Some((&text[..idx], &text[idx + separator.len_utf8()..]))
}

fn split_assignment(text: &str) -> Option<(&str, &str)> {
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

fn parse_string_literal(expr: &str) -> Option<String> {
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

fn is_wrapped(s: &str, open: char, close: char) -> bool {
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

fn unwrap_expr(expr: &str) -> &str {
    let mut s = expr.trim();
    while is_wrapped(s, '(', ')') {
        s = s[1..s.len() - 1].trim();
    }
    s
}

fn find_matching_paren(text: &str, open_byte: usize) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = chars.iter().position(|(idx, _)| *idx == open_byte)?;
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
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1].1 == c && chars[i + 2].1 == c;
            quote = Some((c, triple));
            i += if triple { 3 } else { 1 };
            continue;
        }
        if c == '(' {
            depth += 1;
        } else if c == ')' {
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
struct ArgList {
    positional: Vec<String>,
    named: HashMap<String, String>,
}

impl ArgList {
    fn parse(inside: &str) -> Self {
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

    fn get(&self, index: usize, names: &[&str]) -> Option<&str> {
        self.positional.get(index).map(String::as_str).or_else(|| {
            names
                .iter()
                .find_map(|name| self.named.get(*name).map(String::as_str))
        })
    }
}

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_alphabetic()) && chars.all(|c| c == '_' || c.is_alphanumeric())
}

fn last_name(expr: &str) -> String {
    let cleaned = expr.trim().trim_end_matches(')');
    cleaned
        .rsplit(['.', ' ', '(', '[', ','])
        .next()
        .unwrap_or(cleaned)
        .trim_matches(['"', '\'', ')', '('])
        .to_owned()
}

fn parse_imports(statements: &[Statement]) -> ImportTable {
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

fn parse_named_values(statements: &[Statement]) -> HashMap<String, String> {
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

fn parse_definitions(path: &str, lines: &[String]) -> HashMap<String, SymbolInfo> {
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

fn extract_return_annotation(signature: &str) -> Option<String> {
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

fn extract_docstring(lines: &[String], start: usize, end: usize) -> Option<String> {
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
struct ClassDraft {
    name: String,
    bases: Vec<String>,
    style: Option<String>,
    fields: Vec<StateField>,
    source: SourceRef,
    doc: Option<String>,
    body: String,
}

fn parse_states(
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

fn extract_class_bases(header: &str) -> Vec<String> {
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

fn class_style(bases: &[String], decorators: &[String]) -> Option<String> {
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

fn resolve_class_fields(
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

fn parse_state_field(text: &str) -> Option<StateField> {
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

fn parse_annotated(annotation: &str) -> (Option<String>, Option<String>) {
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

#[derive(Clone, Debug)]
struct Resolution {
    display: String,
    source: Option<SourceRef>,
    doc: Option<String>,
    body: Option<String>,
    tool: bool,
    return_annotation: Option<String>,
    builtin_kind: Option<String>,
}

impl Resolution {
    fn unresolved(display: &str) -> Self {
        Self {
            display: collapse_ws(display),
            source: None,
            doc: None,
            body: None,
            tool: false,
            return_annotation: None,
            builtin_kind: None,
        }
    }

    fn from_symbol(symbol: &SymbolInfo, display: &str) -> Self {
        Self {
            display: collapse_ws(display),
            source: Some(symbol.source(None)),
            doc: symbol.doc.clone(),
            body: Some(symbol.body.clone()),
            tool: symbol.tool,
            return_annotation: symbol.return_annotation.clone(),
            builtin_kind: if symbol.kind == "class" {
                Some("class".into())
            } else {
                None
            },
        }
    }
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Resolver<'a> {
    project_root: Option<String>,
    read_file: &'a mut dyn FnMut(&str) -> Option<String>,
    cache: HashMap<String, Unit>,
}

impl<'a> Resolver<'a> {
    fn load_unit(&mut self, path: &str) -> Option<Unit> {
        if let Some(unit) = self.cache.get(path) {
            return Some(unit.clone());
        }
        let text = (self.read_file)(path)?;
        let unit = Unit::parse(path, &text);
        self.cache.insert(path.to_owned(), unit.clone());
        Some(unit)
    }

    fn resolve(&mut self, current: &Unit, expr: &str, depth: usize) -> Resolution {
        if depth > 6 {
            return Resolution::unresolved(expr);
        }
        let expr = unwrap_expr(expr);
        if expr.is_empty() {
            return Resolution::unresolved(expr);
        }
        if expr.starts_with("lambda") {
            return Resolution::unresolved("lambda");
        }

        // Constructor/call expression: resolve the callable being invoked, while
        // retaining the call syntax as its display value.
        if let Some(open) = first_call_open(expr) {
            if find_matching_paren(expr, open) == Some(expr.len() - 1) {
                let head = expr[..open].trim();
                let inside = &expr[open + 1..expr.len() - 1];
                if head.rsplit('.').next() == Some("partial") {
                    if let Some(first) = split_top_level(inside, ',').into_iter().next() {
                        return self.resolve(current, &first, depth + 1);
                    }
                }
                let mut resolved = self.resolve(current, head, depth + 1);
                resolved.display = collapse_ws(expr);
                if resolved.builtin_kind.is_none() {
                    let tail = head.rsplit('.').next().unwrap_or(head);
                    resolved.builtin_kind = builtin_kind_for(tail).map(str::to_owned);
                    if resolved.builtin_kind.as_deref() == Some("tool") {
                        resolved.tool = true;
                    }
                }
                return resolved;
            }
        }

        if is_identifier(expr) {
            if let Some(symbol) = current.defs.get(expr) {
                return Resolution::from_symbol(symbol, expr);
            }
            if let Some(import) = current.imports.symbols.get(expr) {
                if let Some(resolved) = self.resolve_import(
                    &current.path,
                    &import.module,
                    import.level,
                    &import.original,
                    depth + 1,
                ) {
                    return Resolution {
                        display: collapse_ws(expr),
                        ..resolved
                    };
                }
            }
            if let Some(kind) = builtin_kind_for(expr) {
                return Resolution {
                    display: expr.to_owned(),
                    source: None,
                    doc: None,
                    body: None,
                    tool: kind == "tool",
                    return_annotation: None,
                    builtin_kind: Some(kind.into()),
                };
            }
            return Resolution::unresolved(expr);
        }

        // Imported module member: workers.agent_node
        let mut aliases = current.imports.modules.clone();
        aliases.sort_by(|a, b| b.local.len().cmp(&a.local.len()));
        for alias in aliases {
            let prefix = format!("{}.", alias.local);
            if let Some(rest) = expr.strip_prefix(&prefix) {
                let symbol = rest.rsplit('.').next().unwrap_or(rest);
                if let Some(resolved) =
                    self.resolve_import(&current.path, &alias.module, 0, symbol, depth + 1)
                {
                    return Resolution {
                        display: collapse_ws(expr),
                        ..resolved
                    };
                }
            }
        }

        Resolution::unresolved(expr)
    }

    fn resolve_import(
        &mut self,
        from_path: &str,
        module: &str,
        level: usize,
        original: &str,
        depth: usize,
    ) -> Option<Resolution> {
        if depth > 8 {
            return None;
        }
        if module.is_empty() && !original.is_empty() {
            // `from . import worker` imports a submodule rather than a symbol.
            for path in self.module_paths(from_path, original, level) {
                let Some(imported) = self.load_unit(&path) else {
                    continue;
                };
                if let Some(symbol) = imported.defs.get(original) {
                    return Some(Resolution::from_symbol(symbol, original));
                }
            }
            return None;
        }
        for path in self.module_paths(from_path, module, level) {
            let Some(imported) = self.load_unit(&path) else {
                continue;
            };
            if let Some(symbol) = imported.defs.get(original) {
                return Some(Resolution::from_symbol(symbol, original));
            }
            if let Some(next) = imported.imports.symbols.get(original) {
                if let Some(resolved) =
                    self.resolve_import(&path, &next.module, next.level, &next.original, depth + 1)
                {
                    return Some(resolved);
                }
            }
        }
        None
    }

    fn module_paths(&self, from_path: &str, module: &str, level: usize) -> Vec<String> {
        let module_path = module.trim().replace('.', "/");
        let mut candidates = Vec::new();
        if level > 0 {
            let mut dir = dirname(from_path).to_owned();
            for _ in 1..level {
                dir = dirname(&dir).to_owned();
            }
            if !module_path.is_empty() {
                push_module_candidates(&mut candidates, &dir, &module_path);
            }
        } else {
            if let Some(root) = &self.project_root {
                push_module_candidates(&mut candidates, root, &module_path);
            }
            push_module_candidates(&mut candidates, dirname(from_path), &module_path);
        }
        candidates.dedup();
        candidates
    }
}

fn push_module_candidates(out: &mut Vec<String>, base: &str, module_path: &str) {
    let stem = join_path(base, &format!("{module_path}.py"));
    if !out.contains(&stem) {
        out.push(stem);
    }
    let package = join_path(base, &join_path(module_path, "__init__.py"));
    if !out.contains(&package) {
        out.push(package);
    }
}

fn dirname(path: &str) -> &str {
    path.rfind(['/', '\\'])
        .map(|idx| &path[..idx])
        .unwrap_or("")
}

fn join_path(base: &str, relative: &str) -> String {
    if base.is_empty() {
        return relative.to_owned();
    }
    let sep = if base.contains('\\') && !base.contains('/') {
        '\\'
    } else {
        '/'
    };
    format!(
        "{}{}{}",
        base.trim_end_matches(['/', '\\']),
        sep,
        relative.trim_start_matches(['/', '\\'])
    )
}

fn first_call_open(expr: &str) -> Option<usize> {
    let mut open = None;
    scan_top_level(expr, |idx, c| {
        if open.is_none() && c == '(' {
            open = Some(idx);
        }
    });
    open
}

fn builtin_kind_for(name: &str) -> Option<&'static str> {
    match name {
        "ToolNode" | "tools_condition" => Some("tool"),
        "create_react_agent" | "ChatOpenAI" | "ChatAnthropic" | "ChatGoogleGenerativeAI" => {
            Some("agent")
        }
        "Send" | "Command" => Some("dynamic"),
        _ => None,
    }
}

#[derive(Clone, Debug)]
enum GraphDraftNote {
    DuplicateNode(String),
}

#[derive(Clone, Debug)]
struct GraphDraft {
    variable: String,
    kind: String,
    state_expr: Option<String>,
    constructor: SourceRef,
    builder: Option<String>,
    nodes: Vec<NodeDraft>,
    edges: Vec<EdgeDraft>,
    conditionals: Vec<ConditionalDraft>,
    entry: Option<String>,
    compiled: Vec<String>,
    notes: Vec<GraphDraftNote>,
}

#[derive(Clone, Debug)]
struct NodeDraft {
    id: String,
    callable: Option<String>,
    subgraph_index: Option<usize>,
    inferred: bool,
    source: SourceRef,
}

#[derive(Clone, Debug)]
struct EdgeDraft {
    from: String,
    to: String,
    source: SourceRef,
}

#[derive(Clone, Debug)]
struct ConditionalDraft {
    from: String,
    router: String,
    path_map: Option<String>,
    source: SourceRef,
}

#[derive(Clone, Debug)]
struct ForLoopHeader {
    targets: Vec<String>,
    iterable: String,
}

fn parse_for_header(text: &str) -> Option<ForLoopHeader> {
    let trimmed = text.trim();
    let rest = trimmed.strip_prefix("for")?;
    if !rest.chars().next().is_some_and(|c| c.is_whitespace()) {
        return None;
    }
    let body = rest.trim_start().trim_end();
    let body = body.strip_suffix(':')?.trim_end();
    let mut in_pos = None;
    scan_top_level(body, |idx, c| {
        if in_pos.is_some() || c != 'i' || !body[idx..].starts_with("in") {
            return;
        }
        let before = body[..idx].chars().next_back();
        let after = body[idx + 2..].chars().next();
        if before.is_some_and(|c| c.is_whitespace()) && after.is_some_and(|c| c.is_whitespace()) {
            in_pos = Some(idx);
        }
    });
    let in_pos = in_pos?;
    let mut target_text = body[..in_pos].trim();
    if is_wrapped(target_text, '(', ')') || is_wrapped(target_text, '[', ']') {
        target_text = &target_text[1..target_text.len() - 1];
    }
    let targets: Vec<String> = split_top_level(target_text, ',')
        .into_iter()
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect();
    if targets.is_empty() || !targets.iter().all(|target| is_identifier(target)) {
        return None;
    }
    let iterable = body[in_pos + 2..].trim().to_owned();
    if iterable.is_empty() {
        return None;
    }
    Some(ForLoopHeader { targets, iterable })
}

fn strip_call<'a>(expr: &'a str, name: &str) -> Option<&'a str> {
    let rest = expr.trim().strip_prefix(name)?.trim_start();
    if !rest.starts_with('(') {
        return None;
    }
    let close = find_matching_paren(rest, 0)?;
    (close == rest.len() - 1).then(|| &rest[1..close])
}

fn parse_loop_iterable(
    targets: &[String],
    expr: &str,
    named_values: &HashMap<String, String>,
) -> Option<Vec<Vec<String>>> {
    let arity = targets.len();
    if arity == 0 {
        return None;
    }
    let mut expr = expr.trim();
    for _ in 0..8 {
        if !is_identifier(expr) {
            break;
        }
        let next = named_values.get(expr)?.trim();
        if next == expr {
            break;
        }
        expr = next;
    }

    for (suffix, mode) in [(".items()", 0u8), (".keys()", 1), (".values()", 2)] {
        let Some(base) = expr.strip_suffix(suffix) else {
            continue;
        };
        let mut base = base.trim();
        for _ in 0..8 {
            if !is_identifier(base) {
                break;
            }
            let Some(next) = named_values.get(base) else {
                return None;
            };
            base = next.trim();
        }
        if !is_wrapped(base, '{', '}') {
            return None;
        }
        let inner = &base[1..base.len() - 1];
        let mut rows = Vec::new();
        for entry in split_top_level(inner, ',') {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            let (key, value) = split_once_top_level(entry, ':')?;
            let row = match mode {
                0 if arity == 1 => vec![entry.to_owned()],
                0 if arity == 2 => vec![key.trim().to_owned(), value.trim().to_owned()],
                1 if arity == 1 => vec![key.trim().to_owned()],
                2 if arity == 1 => vec![value.trim().to_owned()],
                _ => return None,
            };
            rows.push(row);
        }
        return Some(rows);
    }

    if let Some(inner) = strip_call(expr, "enumerate") {
        if arity != 2 {
            return None;
        }
        let args = split_top_level(inner, ',');
        let sequence = args.first()?.trim();
        let start = args
            .get(1)
            .and_then(|value| value.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let inner_rows = parse_loop_iterable(&["__item__".to_owned()], sequence, named_values)?;
        let mut rows = Vec::new();
        for (index, row) in inner_rows.into_iter().enumerate() {
            rows.push(vec![
                (start + index as i64).to_string(),
                row.into_iter().next()?,
            ]);
        }
        return Some(rows);
    }

    let items: Vec<String>;
    if is_wrapped(expr, '{', '}') {
        if arity != 1 {
            return None;
        }
        let inner = &expr[1..expr.len() - 1];
        let mut rows = Vec::new();
        for entry in split_top_level(inner, ',') {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            let key = split_once_top_level(entry, ':')
                .map(|(key, _)| key.trim().to_owned())
                .unwrap_or_else(|| entry.to_owned());
            rows.push(vec![key]);
        }
        return Some(rows);
    } else if is_wrapped(expr, '[', ']') || is_wrapped(expr, '(', ')') {
        items = split_top_level(&expr[1..expr.len() - 1], ',')
            .into_iter()
            .filter(|item| !item.trim().is_empty())
            .collect();
    } else {
        let parts = split_top_level(expr, ',');
        if parts.len() <= 1 {
            return None;
        }
        items = parts;
    }

    let mut rows = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            return None;
        }
        if arity == 1 {
            rows.push(vec![item.to_owned()]);
            continue;
        }
        let inner = if is_wrapped(item, '(', ')') || is_wrapped(item, '[', ']') {
            &item[1..item.len() - 1]
        } else {
            item
        };
        let parts: Vec<String> = split_top_level(inner, ',')
            .into_iter()
            .map(|part| part.trim().to_owned())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() != arity {
            return None;
        }
        rows.push(parts);
    }
    Some(rows)
}

fn substitute_identifiers(text: &str, env: &HashMap<String, String>) -> String {
    if env.is_empty() {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut quote: Option<(char, bool)> = None;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if let Some((q, triple)) = quote {
            out.push(c);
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
        if c == '\'' || c == '"' {
            let triple = i + 2 < chars.len() && chars[i + 1] == c && chars[i + 2] == c;
            out.push(c);
            if triple {
                out.push(c);
                out.push(c);
                quote = Some((c, true));
                i += 3;
            } else {
                quote = Some((c, false));
                i += 1;
            }
            continue;
        }
        if c == '_' || c.is_alphabetic() {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i] == '_' || chars[i].is_alphanumeric()) {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            let previous = out.chars().rev().find(|ch| !ch.is_whitespace());
            let next_is_quote = i < chars.len() && matches!(chars[i], '\'' | '"');
            let is_string_prefix = next_is_quote
                && token
                    .chars()
                    .all(|ch| matches!(ch, 'r' | 'R' | 'u' | 'U' | 'b' | 'B' | 'f' | 'F'));
            if previous != Some('.') && !is_string_prefix {
                if let Some(value) = env.get(&token) {
                    out.push_str(value);
                    continue;
                }
            }
            out.push_str(&token);
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn expand_loop_statements(
    statements: &[Statement],
    named_values: &HashMap<String, String>,
) -> Vec<Statement> {
    expand_loop_statements_with_env(statements, &HashMap::new(), named_values, 0)
}

fn expand_loop_statements_with_env(
    statements: &[Statement],
    env: &HashMap<String, String>,
    named_values: &HashMap<String, String>,
    depth: usize,
) -> Vec<Statement> {
    if depth > 16 {
        return statements.to_vec();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < statements.len() {
        let statement = &statements[i];
        let text = substitute_identifiers(&statement.text, env);
        let Some(header) = parse_for_header(&text) else {
            out.push(Statement {
                text,
                line: statement.line,
                indent: statement.indent,
            });
            i += 1;
            continue;
        };
        let mut end = i + 1;
        while end < statements.len() && statements[end].indent > statement.indent {
            end += 1;
        }
        let block = &statements[i + 1..end];
        if let Some(rows) = parse_loop_iterable(&header.targets, &header.iterable, named_values) {
            for row in rows {
                let mut child = env.clone();
                for (target, value) in header.targets.iter().zip(row) {
                    child.insert(target.clone(), value);
                }
                out.extend(expand_loop_statements_with_env(
                    block,
                    &child,
                    named_values,
                    depth + 1,
                ));
            }
        } else {
            out.push(Statement {
                text,
                line: statement.line,
                indent: statement.indent,
            });
            out.extend(expand_loop_statements_with_env(
                block,
                env,
                named_values,
                depth + 1,
            ));
        }
        i = end;
    }
    out
}

#[derive(Clone, Debug)]
struct BuilderParameter {
    name: String,
    default: Option<String>,
}

#[derive(Clone, Debug)]
struct BuilderTemplate {
    parameters: Vec<BuilderParameter>,
    body: String,
    body_line: usize,
    returns_compiled: bool,
}

fn collect_builder_templates(
    lines: &[String],
) -> (HashMap<String, BuilderTemplate>, Vec<(usize, usize)>) {
    let mut templates = HashMap::new();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        let def_pos = if trimmed.starts_with("async def ") {
            trimmed.find("def ")
        } else if trimmed.starts_with("def ") {
            Some(0)
        } else {
            None
        };
        let Some(def_pos) = def_pos else {
            i += 1;
            continue;
        };
        let after = &trimmed[def_pos + 4..];
        let name: String = after
            .chars()
            .take_while(|c| *c == '_' || c.is_alphanumeric())
            .collect();
        if name.is_empty() {
            i += 1;
            continue;
        }
        let indent = indent_width(&lines[i]);
        let mut header_end = i;
        let mut header = lines[i].clone();
        while !header.trim_end().ends_with(':') && header_end + 1 < lines.len() {
            header_end += 1;
            header.push('\n');
            header.push_str(&lines[header_end]);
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
        let body = dedent_lines(&lines[header_end + 1..end]);
        let is_builder = find_graph_constructor(&body).is_some();
        if is_builder {
            let parameters = parse_builder_parameters(&header);
            let returns_compiled = body.contains(".compile(");
            spans.push((i, end));
            templates.entry(name).or_insert(BuilderTemplate {
                parameters,
                body,
                body_line: header_end + 1,
                returns_compiled,
            });
        }
        i = end.max(i + 1);
    }
    (templates, spans)
}

fn dedent_lines(lines: &[String]) -> String {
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

fn parse_builder_parameters(header: &str) -> Vec<BuilderParameter> {
    let Some(open) = header.find('(') else {
        return Vec::new();
    };
    let Some(close) = find_matching_paren(header, open) else {
        return Vec::new();
    };
    split_top_level(&header[open + 1..close], ',')
        .into_iter()
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() || matches!(part, "*" | "/") || part.starts_with("**") {
                return None;
            }
            let (left, default) = split_assignment(part)
                .map(|(left, right)| (left.trim(), Some(right.trim().to_owned())))
                .unwrap_or((part, None));
            let name = left
                .split(':')
                .next()
                .unwrap_or(left)
                .trim()
                .trim_start_matches('*');
            is_identifier(name).then(|| BuilderParameter {
                name: name.to_owned(),
                default,
            })
        })
        .collect()
}

fn builder_calls(statements: &[Statement]) -> Vec<(String, String, ArgList)> {
    let mut calls = Vec::new();
    for statement in statements {
        let text = statement.text.trim();
        let Some((left, right)) = split_assignment(text) else {
            continue;
        };
        let lhs = left.split(':').next().unwrap_or(left).trim();
        if !is_identifier(lhs) {
            continue;
        }
        let right = right.trim();
        let name: String = right
            .chars()
            .take_while(|c| *c == '_' || c.is_alphanumeric() || *c == '.')
            .collect();
        if name.is_empty() {
            continue;
        }
        let open = name.len();
        if !right[open..].starts_with('(') {
            continue;
        }
        let Some(close) = find_matching_paren(right, open) else {
            continue;
        };
        if !right[close + 1..].trim().is_empty() {
            continue;
        }
        calls.push((
            lhs.to_owned(),
            name,
            ArgList::parse(&right[open + 1..close]),
        ));
    }
    calls
}

fn bind_builder_arguments(
    parameters: &[BuilderParameter],
    args: &ArgList,
) -> Option<HashMap<String, String>> {
    if args.positional.len() > parameters.len() {
        return None;
    }
    if args
        .positional
        .iter()
        .chain(args.named.values())
        .any(|value| value.trim_start().starts_with('*'))
    {
        return None;
    }
    if args
        .named
        .keys()
        .any(|name| !parameters.iter().any(|parameter| parameter.name == *name))
    {
        return None;
    }
    let mut bindings = HashMap::new();
    for (index, parameter) in parameters.iter().enumerate() {
        let value = args
            .named
            .get(&parameter.name)
            .cloned()
            .or_else(|| args.positional.get(index).cloned())
            .or_else(|| parameter.default.clone())?;
        bindings.insert(parameter.name.clone(), value);
    }
    Some(bindings)
}

fn substitute_parameters(text: &str, bindings: &HashMap<String, String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                i += 1;
                out.push(chars[i]);
            } else if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            out.push(c);
            i += 1;
            continue;
        }
        if c == '_' || c.is_alphabetic() {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i] == '_' || chars[i].is_alphanumeric()) {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            let previous = chars[..start]
                .iter()
                .rev()
                .find(|candidate| !candidate.is_whitespace());
            let next = chars[i..]
                .iter()
                .find(|candidate| !candidate.is_whitespace());
            let is_keyword =
                next == Some(&'=') && chars.get(i + 1).is_some_and(|candidate| *candidate != '=');
            if previous == Some(&'.') || is_keyword {
                out.push_str(&token);
            } else {
                out.push_str(bindings.get(&token).map(String::as_str).unwrap_or(&token));
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn offset_draft_lines(draft: &mut GraphDraft, offset: u32) {
    draft.constructor.line += offset;
    for node in &mut draft.nodes {
        node.source.line += offset;
    }
    for edge in &mut draft.edges {
        edge.source.line += offset;
    }
    for conditional in &mut draft.conditionals {
        conditional.source.line += offset;
    }
}

fn parse_graph_drafts(unit: &Unit) -> Vec<GraphDraft> {
    let (builder_templates, builder_spans) = collect_builder_templates(&unit.lines);
    let raw_statements: Vec<Statement> = collect_statements(&unit.lines, 0)
        .into_iter()
        .filter(|statement| {
            !builder_spans
                .iter()
                .any(|(start, end)| statement.line >= *start && statement.line < *end)
        })
        .collect();
    let statements = expand_loop_statements(&raw_statements, &unit.named_values);
    let mut graphs: Vec<GraphDraft> = Vec::new();
    let mut graph_vars: HashMap<String, usize> = HashMap::new();

    for statement in &statements {
        let text = statement.text.trim();
        if text.is_empty() || text.starts_with(['@', '"', '\'']) {
            continue;
        }
        let source = SourceRef {
            path: unit.path.clone(),
            line: statement.line as u32,
            column: statement.indent as u32,
            symbol: None,
        };
        let mut assignment_name: Option<String> = None;
        if let Some((left, right)) = split_assignment(text) {
            let lhs = left.split(':').next().unwrap_or(left).trim();
            if is_identifier(lhs) {
                assignment_name = Some(lhs.to_owned());
            }
            if let Some(lhs) = assignment_name.as_deref() {
                if let Some((kind, state_expr, open, close)) = find_graph_constructor(right) {
                    let graph = GraphDraft {
                        variable: lhs.to_owned(),
                        kind: kind.to_owned(),
                        state_expr,
                        constructor: SourceRef {
                            symbol: Some(lhs.to_owned()),
                            ..source.clone()
                        },
                        builder: None,
                        nodes: Vec::new(),
                        edges: Vec::new(),
                        conditionals: Vec::new(),
                        entry: None,
                        compiled: Vec::new(),
                        notes: Vec::new(),
                    };
                    let idx = graphs.len();
                    graphs.push(graph);
                    graph_vars.insert(lhs.to_owned(), idx);
                    let pos = close + 1;
                    scan_method_chain(
                        &right[pos..],
                        idx,
                        assignment_name.as_deref(),
                        &source,
                        &unit.imports,
                        &mut graphs,
                    );
                    let _ = open;
                    continue;
                }
            }
        }

        // Existing graph variables, including calls in function bodies and statements
        // such as `app = graph.compile(...)`.
        let positions = top_level_positions(text);
        for position in positions {
            for (var, idx) in graph_vars.clone() {
                if word_at(text, position, &var) {
                    let mut after = position + var.len();
                    while text[after..].starts_with(char::is_whitespace) {
                        after += text[after..]
                            .chars()
                            .next()
                            .map(char::len_utf8)
                            .unwrap_or(0);
                    }
                    if text[after..].starts_with('.') {
                        scan_method_chain(
                            &text[after..],
                            idx,
                            assignment_name.as_deref(),
                            &source,
                            &unit.imports,
                            &mut graphs,
                        );
                        break;
                    }
                }
            }
        }
    }

    for (lhs, call_name, args) in builder_calls(&statements) {
        let Some(template) = builder_templates.get(&call_name) else {
            continue;
        };
        let Some(bindings) = bind_builder_arguments(&template.parameters, &args) else {
            continue;
        };
        let body = substitute_parameters(&template.body, &bindings);
        let mut synthetic = Unit::parse(&unit.path, &body);
        synthetic.imports = unit.imports.clone();
        synthetic.named_values = unit.named_values.clone();
        synthetic.states = unit.states.clone();
        for mut graph in parse_graph_drafts(&synthetic) {
            offset_draft_lines(&mut graph, template.body_line as u32);
            graph.variable = lhs.clone();
            graph.builder = Some(call_name.clone());
            graph.constructor.symbol = Some(format!("{call_name}()"));
            graph.compiled = if template.returns_compiled {
                vec![lhs.clone()]
            } else {
                Vec::new()
            };
            for node in &mut graph.nodes {
                node.inferred = true;
            }
            graphs.push(graph);
        }
    }
    graphs
}

fn append_imported_builder_drafts(
    unit: &Unit,
    resolver: &mut Resolver<'_>,
    graphs: &mut Vec<GraphDraft>,
) {
    let (local_templates, local_spans) = collect_builder_templates(&unit.lines);
    let raw: Vec<Statement> = collect_statements(&unit.lines, 0)
        .into_iter()
        .filter(|statement| {
            !local_spans
                .iter()
                .any(|(start, end)| statement.line >= *start && statement.line < *end)
        })
        .collect();
    let statements = expand_loop_statements(&raw, &unit.named_values);
    for (lhs, call_name, args) in builder_calls(&statements) {
        if local_templates.contains_key(&call_name) {
            continue;
        }
        let resolution = resolver.resolve(unit, &call_name, 0);
        let (Some(body), Some(source)) = (resolution.body.as_deref(), resolution.source.as_ref())
        else {
            continue;
        };
        let body_lines: Vec<String> = body.lines().map(str::to_owned).collect();
        let (templates, _) = collect_builder_templates(&body_lines);
        let Some(template) = templates
            .values()
            .find(|template| find_graph_constructor(&template.body).is_some())
        else {
            continue;
        };
        let Some(bindings) = bind_builder_arguments(&template.parameters, &args) else {
            continue;
        };
        let substituted = substitute_parameters(&template.body, &bindings);
        let mut synthetic = Unit::parse(&source.path, &substituted);
        if let Some(context) = resolver.cache.get(&source.path).cloned() {
            synthetic.imports = context.imports;
            synthetic.named_values = context.named_values;
            synthetic.states = context.states;
        }
        let line_offset = source.line + template.body_line as u32;
        for mut graph in parse_graph_drafts(&synthetic) {
            offset_draft_lines(&mut graph, line_offset);
            graph.variable = lhs.clone();
            graph.builder = Some(call_name.clone());
            graph.constructor.symbol = Some(format!("{call_name}()"));
            graph.compiled = if template.returns_compiled {
                vec![lhs.clone()]
            } else {
                Vec::new()
            };
            for node in &mut graph.nodes {
                node.inferred = true;
            }
            graphs.push(graph);
        }
    }
}

fn top_level_positions(text: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    scan_top_level(text, |idx, _| positions.push(idx));
    positions
}

fn word_at(text: &str, position: usize, word: &str) -> bool {
    if !text[position..].starts_with(word) {
        return false;
    }
    let before = text[..position].chars().next_back();
    let after = text[position + word.len()..].chars().next();
    !before.is_some_and(is_ident_char) && !after.is_some_and(is_ident_char)
}

fn is_ident_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn find_graph_constructor(rhs: &str) -> Option<(&'static str, Option<String>, usize, usize)> {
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

fn scan_method_chain(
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

fn apply_graph_method(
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

fn node_id_from_callable(expr: &str) -> String {
    let name = last_name(expr);
    if name.is_empty() { "node".into() } else { name }
}

fn endpoint_id(expr: &str, imports: &ImportTable) -> String {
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

fn link_subgraph_drafts(graphs: &mut [GraphDraft]) {
    let mut aliases: HashMap<String, Option<usize>> = HashMap::new();
    for (index, graph) in graphs.iter().enumerate() {
        for alias in &graph.compiled {
            aliases
                .entry(alias.clone())
                .and_modify(|current| {
                    if *current != Some(index) {
                        *current = None;
                    }
                })
                .or_insert(Some(index));
        }
    }
    for (parent_index, parent) in graphs.iter_mut().enumerate() {
        for node in &mut parent.nodes {
            let Some(callable) = node.callable.as_deref() else {
                continue;
            };
            let candidate = aliases
                .get(callable)
                .copied()
                .flatten()
                .or_else(|| aliases.get(&last_name(callable)).copied().flatten());
            if let Some(child_index) = candidate.filter(|index| *index != parent_index) {
                node.subgraph_index = Some(child_index);
                node.callable = None;
            }
        }
    }
}

fn summarize_coverage(graphs: &[GraphModel]) -> CoverageSummary {
    let mut coverage = CoverageSummary {
        graphs: graphs.len(),
        ..CoverageSummary::default()
    };
    for graph in graphs {
        coverage.resolved_nodes += graph.coverage.resolved_nodes;
        coverage.inferred_nodes += graph.coverage.inferred_nodes;
        coverage.unresolved_nodes += graph.coverage.unresolved_nodes;
        coverage.dynamic_routes += graph.coverage.dynamic_routes;
        coverage.subgraphs += graph.coverage.subgraphs;
    }
    coverage
}

fn materialize_graph(
    index: usize,
    draft: &GraphDraft,
    drafts: &[GraphDraft],
    unit: &Unit,
    resolver: &mut Resolver<'_>,
    locale: UiLocale,
) -> (GraphModel, Vec<Diagnostic>) {
    let graph_id = format!("graph-{index}");
    let workflow_id = stable_workflow_id(&draft.constructor.path, &draft.variable);
    let state_name = draft.state_expr.as_deref().and_then(normalize_state_name);
    let state_fields: Vec<StateField> = state_name
        .as_ref()
        .and_then(|name| unit.states.get(name))
        .map(|state| state.fields.clone())
        .or_else(|| {
            (state_name.as_deref() == Some("MessagesState")).then(|| {
                vec![StateField {
                    name: "messages".into(),
                    type_name: "list[AnyMessage]".into(),
                    base_type: Some("list[AnyMessage]".into()),
                    default: Some("[]".into()),
                    reducer: Some("add_messages".into()),
                }]
            })
        })
        .unwrap_or_default();
    let implemented_state = state_name
        .as_ref()
        .is_some_and(|name| unit.states.contains_key(name) || name == "MessagesState");

    let mut diagnostics = Vec::new();
    for note in &draft.notes {
        let note = match (locale, note) {
            (UiLocale::En, GraphDraftNote::DuplicateNode(id)) => {
                format!("Node `{id}` is declared more than once.")
            }
            (UiLocale::Zh, GraphDraftNote::DuplicateNode(id)) => {
                format!("节点 `{id}` 被声明了多次。")
            }
        };
        diagnostics.push(
            Diagnostic::warning("graph_note", format!("`{}`: {note}", draft.variable))
                .in_graph(&graph_id)
                .at(draft.constructor.clone()),
        );
    }

    let mut nodes = Vec::new();
    let mut known_ids = HashSet::new();
    for node in &draft.nodes {
        if !known_ids.insert(node.id.clone()) {
            continue;
        }
        let mut notes = Vec::new();
        if let Some(child_index) = node.subgraph_index {
            let child = &drafts[child_index];
            notes.push(tr(
                locale,
                "This node expands to another compiled graph.",
                "该节点可展开为一个已编译的子图。",
            ));
            nodes.push(NodeModel {
                id: node.id.clone(),
                label: node.id.clone(),
                callable: None,
                kind: "subgraph".into(),
                resolution: "resolved".into(),
                subgraph: Some(SubgraphRef {
                    graph_id: format!("graph-{child_index}"),
                    variable: child.variable.clone(),
                }),
                source: Some(node.source.clone()),
                doc: None,
                reads: Vec::new(),
                writes: Vec::new(),
                notes,
            });
            continue;
        }
        let resolution = match &node.callable {
            Some(callable) => resolver.resolve(unit, callable, 0),
            None => Resolution::unresolved(""),
        };
        let kind = if resolution.tool || resolution.builtin_kind.as_deref() == Some("tool") {
            "tool"
        } else if resolution.builtin_kind.as_deref() == Some("agent") {
            "agent"
        } else {
            "process"
        };
        let resolution_state = if resolution.source.is_some() {
            if node.inferred || draft.builder.is_some() {
                "inferred"
            } else {
                "resolved"
            }
        } else if resolution.builtin_kind.is_some() {
            if resolution.builtin_kind.as_deref() == Some("dynamic") {
                "dynamic"
            } else {
                "builtin"
            }
        } else {
            "unresolved"
        };
        let (reads, writes) = resolution
            .body
            .as_deref()
            .map(|body| state_access(body, &state_fields))
            .unwrap_or_default();
        if !state_fields.is_empty() {
            let known_fields: HashSet<&str> = state_fields
                .iter()
                .map(|field| field.name.as_str())
                .collect();
            if let Some(body) = resolution.body.as_deref() {
                for field in state_update_keys(body) {
                    if known_fields.contains(field.as_str()) {
                        continue;
                    }
                    diagnostics.push(
                        Diagnostic::warning(
                            "state_write_unknown",
                            match locale {
                                UiLocale::En => format!(
                                    "Node `{}` may update state key `{field}`, which is not declared in the parsed schema.",
                                    node.id
                                ),
                                UiLocale::Zh => format!(
                                    "节点 `{}` 可能写入状态键 `{field}`，但已解析的 Schema 中没有声明该字段。",
                                    node.id
                                ),
                            },
                        )
                        .possible()
                        .in_graph(&graph_id)
                        .on_node(&node.id),
                    );
                }
            }
        }
        let source = resolution.source.clone().or_else(|| {
            notes.push(tr(
                locale,
                "The callable was not resolved inside the open project.",
                "无法在已打开的项目中解析该 callable。",
            ));
            Some(node.source.clone())
        });
        if node.callable.is_some() && resolution.source.is_none() && kind == "process" {
            diagnostics.push(
                Diagnostic::info(
                    "external_callable",
                    match locale {
                        UiLocale::En => format!(
                            "Node `{}` points to `{}`, which is defined outside the opened project or imported dynamically.",
                            node.id, resolution.display
                        ),
                        UiLocale::Zh => format!(
                            "节点 `{}` 指向 `{}`；该 callable 定义在已打开项目之外，或通过动态导入获得。",
                            node.id, resolution.display
                        ),
                    },
                )
                .in_graph(&graph_id)
                .on_node(&node.id)
                .at(node.source.clone()),
            );
        }
        nodes.push(NodeModel {
            id: node.id.clone(),
            label: node.id.clone(),
            callable: (!resolution.display.is_empty()).then_some(resolution.display.clone()),
            kind: kind.into(),
            resolution: resolution_state.into(),
            subgraph: None,
            source,
            doc: resolution.doc.clone(),
            reads,
            writes,
            notes,
        });
    }

    let mut edges: Vec<EdgeModel> = Vec::new();
    for edge in &draft.edges {
        push_edge(
            &mut edges,
            EdgeModel {
                id: String::new(),
                from: edge.from.clone(),
                to: edge.to.clone(),
                kind: "direct".into(),
                label: None,
                router: None,
                source: Some(edge.source.clone()),
            },
        );
        ensure_node_exists(
            &mut nodes,
            &mut known_ids,
            &edge.from,
            "missing",
            &edge.source,
            &tr(
                locale,
                "Referenced by a direct edge but never declared with add_node.",
                "被直接边引用，但没有通过 add_node 声明。",
            ),
        );
        ensure_node_exists(
            &mut nodes,
            &mut known_ids,
            &edge.to,
            "missing",
            &edge.source,
            &tr(
                locale,
                "Referenced by a direct edge but never declared with add_node.",
                "被直接边引用，但没有通过 add_node 声明。",
            ),
        );
    }

    let mut entry_point = draft.entry.clone();
    if let Some(entry) = &entry_point {
        if entry != START_ID {
            ensure_node_exists(
                &mut nodes,
                &mut known_ids,
                entry,
                "missing",
                &draft.constructor,
                &tr(
                    locale,
                    "The entry point was not declared with add_node.",
                    "入口节点没有通过 add_node 声明。",
                ),
            );
            push_edge(
                &mut edges,
                EdgeModel {
                    id: String::new(),
                    from: START_ID.into(),
                    to: entry.clone(),
                    kind: "direct".into(),
                    label: None,
                    router: None,
                    source: Some(draft.constructor.clone()),
                },
            );
        }
    } else if let Some(first) = edges.iter().find(|edge| edge.from == START_ID) {
        entry_point = Some(first.to.clone());
    }

    let mut conditional_sources = HashSet::new();
    for conditional in &draft.conditionals {
        conditional_sources.insert(conditional.from.clone());
        let router_resolution = resolver.resolve(unit, &conditional.router, 0);
        let router_display = if router_resolution.display.is_empty() {
            last_name(&conditional.router)
        } else {
            router_resolution.display.clone()
        };
        let branches = resolve_conditional_branches(
            conditional,
            unit,
            &router_resolution,
            &known_ids,
            &graph_id,
        );
        if branches.is_empty() {
            let dynamic_id = format!("__dynamic__:{router_display}");
            ensure_node_exists(
                &mut nodes,
                &mut known_ids,
                &dynamic_id,
                "dynamic",
                &conditional.source,
                &tr(
                    locale,
                    "The router chooses its target at runtime. Add path_map or a Literal[...] return type to reveal branches.",
                    "路由函数在运行时选择目标。添加 path_map 或 Literal[...] 返回类型可显示分支。",
                ),
            );
            if let Some(node) = nodes.iter_mut().find(|node| node.id == dynamic_id) {
                node.label = format!("{router_display}()");
                node.callable = Some(router_display.clone());
                node.doc = router_resolution.doc.clone();
                node.source = router_resolution
                    .source
                    .clone()
                    .or_else(|| Some(conditional.source.clone()));
            }
            push_edge(
                &mut edges,
                EdgeModel {
                    id: String::new(),
                    from: conditional.from.clone(),
                    to: dynamic_id,
                    kind: "conditional".into(),
                    label: Some(tr(locale, "runtime", "动态")),
                    router: Some(router_display.clone()),
                    source: Some(conditional.source.clone()),
                },
            );
            diagnostics.push(
                Diagnostic::info(
                    "dynamic_branch",
                    match locale {
                        UiLocale::En => format!(
                            "Conditional edge from `{}` via `{router_display}` has no statically known targets.",
                            conditional.from
                        ),
                        UiLocale::Zh => format!(
                            "来自 `{}`、经由 `{router_display}` 的条件边没有可静态确定的目标。",
                            conditional.from
                        ),
                    },
                )
                .in_graph(&graph_id)
                .on_node(&conditional.from)
                .at(conditional.source.clone()),
            );
            continue;
        }
        for branch in branches {
            let target = branch.target;
            ensure_node_exists(
                &mut nodes,
                &mut known_ids,
                &target,
                "missing",
                &conditional.source,
                &match locale {
                    UiLocale::En => format!(
                        "Target `{target}` is referenced by a conditional edge but not declared with add_node."
                    ),
                    UiLocale::Zh => {
                        format!("目标 `{target}` 被条件边引用，但没有通过 add_node 声明。")
                    }
                },
            );
            push_edge(
                &mut edges,
                EdgeModel {
                    id: String::new(),
                    from: conditional.from.clone(),
                    to: target,
                    kind: "conditional".into(),
                    label: branch.label,
                    router: Some(router_display.clone()),
                    source: Some(conditional.source.clone()),
                },
            );
        }
    }

    for node in &mut nodes {
        if conditional_sources.contains(&node.id) && node.kind != "dynamic" {
            node.notes.push(tr(
                locale,
                "Routes conditionally to one or more next nodes.",
                "按条件路由到一个或多个后继节点。",
            ));
            if node.kind == "process" {
                node.kind = "router".into();
            }
        }
    }

    let has_start = edges.iter().any(|edge| edge.from == START_ID);
    let has_end = edges.iter().any(|edge| edge.to == END_ID);
    if has_start {
        nodes.insert(
            0,
            NodeModel {
                id: START_ID.into(),
                label: tr(locale, "Start", "起点"),
                callable: None,
                kind: "entry".into(),
                resolution: "synthetic".into(),
                subgraph: None,
                source: Some(draft.constructor.clone()),
                doc: None,
                reads: Vec::new(),
                writes: Vec::new(),
                notes: vec![tr(locale, "Execution enters here.", "工作流从这里进入。")],
            },
        );
    }
    if has_end {
        nodes.push(NodeModel {
            id: END_ID.into(),
            label: tr(locale, "End", "终点"),
            callable: None,
            kind: "exit".into(),
            resolution: "synthetic".into(),
            subgraph: None,
            source: Some(draft.constructor.clone()),
            doc: None,
            reads: Vec::new(),
            writes: Vec::new(),
            notes: vec![tr(
                locale,
                "Execution stops when this node is reached.",
                "到达此节点后，工作流执行结束。",
            )],
        });
    }

    for (edge_index, edge) in edges.iter_mut().enumerate() {
        edge.id = format!("{graph_id}:edge-{edge_index}");
    }

    if draft.nodes.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                "empty_graph",
                match locale {
                    UiLocale::En => format!("Graph `{}` has no nodes.", draft.variable),
                    UiLocale::Zh => format!("图谱 `{}` 中没有节点。", draft.variable),
                },
            )
            .in_graph(&graph_id)
            .at(draft.constructor.clone()),
        );
    }
    if entry_point.is_none() {
        diagnostics.push(
            Diagnostic::warning(
                "missing_entry",
                match locale {
                    UiLocale::En => format!(
                        "Graph `{}` has no entry point. Call set_entry_point or add an edge from START.",
                        draft.variable
                    ),
                    UiLocale::Zh => format!(
                        "图谱 `{}` 没有入口节点。请调用 set_entry_point，或添加一条从 START 出发的边。",
                        draft.variable
                    ),
                },
            )
            .in_graph(&graph_id)
            .at(draft.constructor.clone()),
        );
    }

    let reached = reachable_from(&nodes, &edges, entry_point.as_deref());
    let reaches_end = reachable_to(&edges, END_ID);
    let has_dynamic_routes = nodes.iter().any(|node| node.kind == "dynamic");
    for node in &nodes {
        if matches!(node.id.as_str(), START_ID | END_ID) || node.kind == "dynamic" {
            continue;
        }
        if !reached.contains(&node.id) && entry_point.is_some() {
            let mut diagnostic = Diagnostic::warning(
                "unreachable_node",
                match locale {
                    UiLocale::En => format!(
                        "Node `{}` cannot be reached from the entry point.",
                        node.label
                    ),
                    UiLocale::Zh => {
                        format!("从入口无法到达节点 `{}`。", node.label)
                    }
                },
            )
            .in_graph(&graph_id)
            .on_node(&node.id);
            if has_dynamic_routes {
                diagnostic = diagnostic.possible();
            }
            diagnostics.push(diagnostic);
        }
        if node.kind == "missing" {
            diagnostics.push(
                Diagnostic::warning(
                    "unknown_target",
                    match locale {
                        UiLocale::En => format!(
                            "Node `{}` is referenced by an edge but never declared.",
                            node.label
                        ),
                        UiLocale::Zh => format!("节点 `{}` 被边引用，但从未声明。", node.label),
                    },
                )
                .in_graph(&graph_id)
                .on_node(&node.id),
            );
        }
        if node.kind != "exit"
            && !matches!(node.id.as_str(), START_ID | END_ID)
            && !edges.iter().any(|edge| edge.from == node.id)
        {
            diagnostics.push(
                Diagnostic::warning(
                    "dead_end",
                    match locale {
                        UiLocale::En => {
                            format!("Node `{}` has no outgoing edge.", node.label)
                        }
                        UiLocale::Zh => {
                            format!("节点 `{}` 没有可用出口。", node.label)
                        }
                    },
                )
                .in_graph(&graph_id)
                .on_node(&node.id),
            );
        }
        if has_end
            && reached.contains(&node.id)
            && !reaches_end.contains(&node.id)
            && !matches!(node.id.as_str(), START_ID | END_ID)
            && node.kind != "dynamic"
            && node.kind != "missing"
            && edges.iter().any(|edge| edge.from == node.id)
        {
            let mut diagnostic = Diagnostic::warning(
                "cannot_reach_end",
                match locale {
                    UiLocale::En => format!(
                        "Node `{}` is reachable from START but has no route to END.",
                        node.label
                    ),
                    UiLocale::Zh => format!(
                        "从起点可以到达节点 `{}`，但从该节点无法到达终点。",
                        node.label
                    ),
                },
            )
            .in_graph(&graph_id)
            .on_node(&node.id);
            if has_dynamic_routes {
                diagnostic = diagnostic.possible();
            }
            diagnostics.push(diagnostic);
        }
    }
    for component in closed_loop_components(&nodes, &edges, &reached) {
        let labels = component.join(", ");
        let mut diagnostic = Diagnostic::warning(
            "closed_loop",
            match locale {
                UiLocale::En => format!(
                    "Nodes `{labels}` form a cycle with no declared route to the rest of the graph."
                ),
                UiLocale::Zh => {
                    format!("节点 `{labels}` 形成了回环，但没有已声明的路线离开该回环。")
                }
            },
        )
        .in_graph(&graph_id);
        if has_dynamic_routes {
            diagnostic = diagnostic.possible();
        }
        diagnostics.push(diagnostic);
    }
    if has_start && has_end && entry_point.is_some() && !reached.contains(END_ID) {
        let mut diagnostic = Diagnostic::warning(
            "no_terminal_path",
            match locale {
                UiLocale::En => format!(
                    "No route from START to END was found in graph `{}`.",
                    draft.variable
                ),
                UiLocale::Zh => format!(
                    "在图谱 `{}` 中没有找到从 START 到 END 的路径。",
                    draft.variable
                ),
            },
        )
        .in_graph(&graph_id);
        if has_dynamic_routes {
            diagnostic = diagnostic.possible();
        }
        diagnostics.push(diagnostic);
    }

    if !state_fields.is_empty() && !nodes.is_empty() {
        let touched: HashSet<&str> = nodes
            .iter()
            .flat_map(|node| {
                node.reads
                    .iter()
                    .chain(node.writes.iter())
                    .map(String::as_str)
            })
            .collect();
        for field in &state_fields {
            if !touched.contains(field.name.as_str()) {
                diagnostics.push(
                    Diagnostic::info(
                        "state_field_idle",
                        match locale {
                            UiLocale::En => format!(
                                "State field `{}` is declared but no resolved node reads or writes it.",
                                field.name
                            ),
                            UiLocale::Zh => format!(
                                "状态字段 `{}` 已声明，但没有已解析的节点读取或写入它。",
                                field.name
                            ),
                        },
                    )
                    .in_graph(&graph_id)
                    .at(draft.constructor.clone()),
                );
            }
        }
    }

    let child_graph_ids: Vec<String> = {
        let mut seen = HashSet::new();
        draft
            .nodes
            .iter()
            .filter_map(|node| node.subgraph_index)
            .filter_map(|child| {
                let id = format!("graph-{child}");
                seen.insert(id.clone()).then_some(id)
            })
            .collect()
    };
    let parent_graph_id = drafts
        .iter()
        .enumerate()
        .find(|(parent_index, parent)| {
            *parent_index != index
                && parent
                    .nodes
                    .iter()
                    .any(|node| node.subgraph_index == Some(index))
        })
        .map(|(parent_index, _)| format!("graph-{parent_index}"));
    let dynamic_node_ids: HashSet<&str> = nodes
        .iter()
        .filter(|node| node.kind == "dynamic")
        .map(|node| node.id.as_str())
        .collect();
    let construction_sites = nodes
        .iter()
        .filter_map(|node| node.source.as_ref())
        .chain(edges.iter().filter_map(|edge| edge.source.as_ref()))
        .map(|source| (source.path.as_str(), source.line))
        .chain(std::iter::once((
            draft.constructor.path.as_str(),
            draft.constructor.line,
        )))
        .collect::<HashSet<_>>()
        .len();
    let coverage = GraphCoverage {
        construction_sites,
        resolved_nodes: nodes
            .iter()
            .filter(|node| node.resolution == "resolved")
            .count(),
        inferred_nodes: nodes
            .iter()
            .filter(|node| node.resolution == "inferred")
            .count(),
        unresolved_nodes: nodes
            .iter()
            .filter(|node| node.resolution == "unresolved")
            .count(),
        dynamic_routes: edges
            .iter()
            .filter(|edge| {
                edge.kind == "conditional" && dynamic_node_ids.contains(edge.to.as_str())
            })
            .count(),
        subgraphs: child_graph_ids.len(),
    };

    let title = state_name
        .as_ref()
        .map(|state| match locale {
            UiLocale::En => format!("{state} workflow"),
            UiLocale::Zh => format!("{state} 工作流"),
        })
        .unwrap_or_else(|| match locale {
            UiLocale::En => format!("{} workflow", draft.variable),
            UiLocale::Zh => format!("{} 工作流", draft.variable),
        });

    (
        GraphModel {
            id: graph_id,
            workflow_id,
            variable: draft.variable.clone(),
            kind: draft.kind.clone(),
            title,
            state: state_name,
            state_fields: state_fields.clone(),
            implemented_state,
            entry_point,
            compiled_variables: draft.compiled.clone(),
            source: draft.constructor.clone(),
            builder: draft.builder.clone(),
            parent_graph_id,
            child_graph_ids,
            coverage,
            nodes,
            edges,
        },
        diagnostics,
    )
}

fn normalize_state_name(expr: &str) -> Option<String> {
    let expr = unwrap_expr(expr);
    if is_identifier(expr) {
        return Some(expr.to_owned());
    }
    let first = expr.split(['[', '(']).next()?.trim();
    let tail = first.rsplit('.').next().unwrap_or(first);
    is_identifier(tail).then(|| tail.to_owned())
}

fn ensure_node_exists(
    nodes: &mut Vec<NodeModel>,
    known: &mut HashSet<String>,
    id: &str,
    kind: &str,
    source: &SourceRef,
    note: &str,
) {
    if known.contains(id) || id.is_empty() || matches!(id, START_ID | END_ID) {
        return;
    }
    known.insert(id.to_owned());
    nodes.push(NodeModel {
        id: id.to_owned(),
        label: id.to_owned(),
        callable: None,
        kind: kind.into(),
        resolution: if kind == "dynamic" {
            "dynamic".into()
        } else {
            "missing".into()
        },
        subgraph: None,
        source: Some(source.clone()),
        doc: None,
        reads: Vec::new(),
        writes: Vec::new(),
        notes: vec![note.into()],
    });
}

fn push_edge(edges: &mut Vec<EdgeModel>, edge: EdgeModel) {
    if !edges.iter().any(|existing| {
        existing.from == edge.from
            && existing.to == edge.to
            && existing.kind == edge.kind
            && existing.label == edge.label
    }) {
        edges.push(edge);
    }
}

#[derive(Clone, Debug)]
struct BranchDraft {
    label: Option<String>,
    target: String,
}

fn resolve_conditional_branches(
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

fn expand_target_expr(expr: &str) -> Vec<String> {
    let expr = expr.trim();
    if expr.starts_with('[') && expr.ends_with(']') {
        return split_top_level(&expr[1..expr.len() - 1], ',')
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
    }
    vec![expr.to_owned()]
}

fn resolve_target_expr(expr: &str, unit: &Unit, known_nodes: &HashSet<String>) -> Option<String> {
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

fn infer_router_targets(router: &Resolution, known_nodes: &HashSet<String>) -> Vec<String> {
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

fn extract_string_literals(text: &str) -> Vec<String> {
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

fn state_access(body: &str, fields: &[StateField]) -> (Vec<String>, Vec<String>) {
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    for field in fields {
        let name = &field.name;
        let quoted = [format!("\"{name}\""), format!("'{name}'")];
        let read = quoted.iter().any(|q| {
            body.contains(&format!("[{q}]"))
                || body.contains(&format!(".get({q}"))
                || body.contains(&format!(" in state[{q}]"))
        }) || body.contains(&format!("state.{name}"));
        let write = quoted.iter().any(|q| body.contains(&format!("{q}:")))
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

fn state_update_keys(body: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for marker in ["return {", ".update(", "yield {"] {
        let mut offset = 0;
        while let Some(found) = body[offset..].find(marker) {
            let start = offset + found + marker.len();
            let segment_end = body[start..]
                .find(['}', ')'])
                .map(|index| start + index + 1)
                .unwrap_or(body.len());
            let fragment = &body[start..segment_end];
            let mut chars = fragment.char_indices().peekable();
            while let Some((index, quote)) = chars.next() {
                if quote != '\'' && quote != '"' {
                    continue;
                }
                let content_start = index + quote.len_utf8();
                let mut end = None;
                while let Some((next_index, next)) = chars.next() {
                    if next == quote {
                        end = Some(next_index);
                        break;
                    }
                    if next == '\\' {
                        chars.next();
                    }
                }
                let Some(end) = end else {
                    break;
                };
                let rest = fragment[end + quote.len_utf8()..].trim_start();
                if rest.starts_with(':') {
                    let key = &fragment[content_start..end];
                    if is_identifier(key) && !keys.iter().any(|existing| existing == key) {
                        keys.push(key.to_owned());
                    }
                }
            }
            offset = segment_end.min(body.len());
            if offset >= body.len() {
                break;
            }
        }
    }
    keys
}

fn reachable_from(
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

fn reachable_to(edges: &[EdgeModel], target: &str) -> HashSet<String> {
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

fn reachable_nodes_from(start: &str, edges: &[EdgeModel]) -> HashSet<String> {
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

fn closed_loop_components(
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

#[cfg(test)]
mod tests {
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
        let mut read_file =
            |path: &str| (path == "/workspace/builders.py").then(|| builders.into());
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
}
