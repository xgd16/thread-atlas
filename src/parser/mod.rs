//! Public analysis API and orchestration for the LangGraph static parser.

use crate::model::{
    Analysis, CoverageSummary, Diagnostic, DocumentInfo, GraphModel, StateDefinition,
};
use std::collections::HashMap;

mod conditional_routes;
mod diagnostics;
mod graph_builder;
mod graph_methods;
mod graph_model;
mod python_schema;
mod python_syntax;
mod resolver;
mod state_access;
mod state_domain;
mod state_reachability;
mod state_router;
mod state_transfer;
#[cfg(test)]
mod tests;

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
    let unit = python_schema::Unit::parse(&document.path, &document.text);
    let mut drafts = graph_builder::parse_graph_drafts(&unit);
    let mut resolver = resolver::Resolver {
        project_root: project_root.clone(),
        read_file,
        cache: HashMap::new(),
    };
    graph_builder::append_imported_builder_drafts(&unit, &mut resolver, &mut drafts);
    graph_builder::link_subgraph_drafts(&mut drafts);
    let mut graphs = Vec::with_capacity(drafts.len());
    let mut diagnostics = Vec::new();

    for (index, draft) in drafts.iter().enumerate() {
        let (graph, mut graph_diagnostics) =
            graph_model::materialize_graph(index, draft, &drafts, &unit, &mut resolver, locale);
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
