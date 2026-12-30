//! Callable resolution and cross-file symbol lookup.

use super::python_schema::{SymbolInfo, Unit};
use super::python_syntax::{
    collapse_ws, find_matching_paren, first_call_open, is_identifier, split_top_level, unwrap_expr,
};
use crate::model::SourceRef;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) struct Resolution {
    pub(super) display: String,
    pub(super) source: Option<SourceRef>,
    pub(super) doc: Option<String>,
    pub(super) body: Option<String>,
    pub(super) tool: bool,
    pub(super) return_annotation: Option<String>,
    pub(super) builtin_kind: Option<String>,
}

impl Resolution {
    pub(super) fn unresolved(display: &str) -> Self {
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

pub(super) struct Resolver<'a> {
    pub(super) project_root: Option<String>,
    pub(super) read_file: &'a mut dyn FnMut(&str) -> Option<String>,
    pub(super) cache: HashMap<String, Unit>,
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

    pub(super) fn resolve(&mut self, current: &Unit, expr: &str, depth: usize) -> Resolution {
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

pub(super) fn push_module_candidates(out: &mut Vec<String>, base: &str, module_path: &str) {
    let stem = join_path(base, &format!("{module_path}.py"));
    if !out.contains(&stem) {
        out.push(stem);
    }
    let package = join_path(base, &join_path(module_path, "__init__.py"));
    if !out.contains(&package) {
        out.push(package);
    }
}

pub(super) fn dirname(path: &str) -> &str {
    path.rfind(['/', '\\'])
        .map(|idx| &path[..idx])
        .unwrap_or("")
}

pub(super) fn join_path(base: &str, relative: &str) -> String {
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

pub(super) fn builtin_kind_for(name: &str) -> Option<&'static str> {
    match name {
        "ToolNode" | "tools_condition" => Some("tool"),
        "create_react_agent" | "ChatOpenAI" | "ChatAnthropic" | "ChatGoogleGenerativeAI" => {
            Some("agent")
        }
        "Send" | "Command" => Some("dynamic"),
        _ => None,
    }
}
