//! Graph construction drafts, including loop expansion and builder factories.

use super::graph_methods::{find_graph_constructor, scan_method_chain};
use super::python_schema::Unit;
use super::python_syntax::{
    ArgList, Statement, collect_statements, dedent_lines, find_matching_paren, indent_width,
    is_identifier, is_wrapped, last_name, scan_top_level, split_assignment, split_once_top_level,
    split_top_level, strip_call, top_level_positions, word_at,
};
use super::resolver::Resolver;
use crate::model::SourceRef;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) enum GraphDraftNote {
    DuplicateNode(String),
}

#[derive(Clone, Debug)]
pub(super) struct GraphDraft {
    pub(super) variable: String,
    pub(super) kind: String,
    pub(super) state_expr: Option<String>,
    pub(super) constructor: SourceRef,
    pub(super) builder: Option<String>,
    pub(super) nodes: Vec<NodeDraft>,
    pub(super) edges: Vec<EdgeDraft>,
    pub(super) conditionals: Vec<ConditionalDraft>,
    pub(super) entry: Option<String>,
    pub(super) compiled: Vec<String>,
    pub(super) notes: Vec<GraphDraftNote>,
}

#[derive(Clone, Debug)]
pub(super) struct NodeDraft {
    pub(super) id: String,
    pub(super) callable: Option<String>,
    pub(super) subgraph_index: Option<usize>,
    pub(super) inferred: bool,
    pub(super) source: SourceRef,
}

#[derive(Clone, Debug)]
pub(super) struct EdgeDraft {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) source: SourceRef,
}

#[derive(Clone, Debug)]
pub(super) struct ConditionalDraft {
    pub(super) from: String,
    pub(super) router: String,
    pub(super) path_map: Option<String>,
    pub(super) source: SourceRef,
}

#[derive(Clone, Debug)]
pub(super) struct ForLoopHeader {
    targets: Vec<String>,
    iterable: String,
}

pub(super) fn parse_for_header(text: &str) -> Option<ForLoopHeader> {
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

pub(super) fn parse_loop_iterable(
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

pub(super) fn substitute_identifiers(text: &str, env: &HashMap<String, String>) -> String {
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

pub(super) fn expand_loop_statements(
    statements: &[Statement],
    named_values: &HashMap<String, String>,
) -> Vec<Statement> {
    expand_loop_statements_with_env(statements, &HashMap::new(), named_values, 0)
}

pub(super) fn expand_loop_statements_with_env(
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
pub(super) struct BuilderParameter {
    name: String,
    default: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct BuilderTemplate {
    parameters: Vec<BuilderParameter>,
    body: String,
    body_line: usize,
    returns_compiled: bool,
}

pub(super) fn collect_builder_templates(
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

pub(super) fn parse_builder_parameters(header: &str) -> Vec<BuilderParameter> {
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

pub(super) fn builder_calls(statements: &[Statement]) -> Vec<(String, String, ArgList)> {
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

pub(super) fn bind_builder_arguments(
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

pub(super) fn substitute_parameters(text: &str, bindings: &HashMap<String, String>) -> String {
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

pub(super) fn offset_draft_lines(draft: &mut GraphDraft, offset: u32) {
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

pub(super) fn parse_graph_drafts(unit: &Unit) -> Vec<GraphDraft> {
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

pub(super) fn append_imported_builder_drafts(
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

pub(super) fn link_subgraph_drafts(graphs: &mut [GraphDraft]) {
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
