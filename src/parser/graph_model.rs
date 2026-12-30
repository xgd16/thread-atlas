//! Materializes graph drafts into public graph models and structural diagnostics.

use super::conditional_routes::resolve_conditional_branches;
use super::diagnostics::{closed_loop_components, reachable_from, reachable_to};
use super::graph_builder::{GraphDraft, GraphDraftNote};
use super::python_schema::Unit;
use super::python_syntax::{is_identifier, last_name, unwrap_expr};
use super::resolver::{Resolution, Resolver};
use super::state_access::{state_access, state_update_keys};
use super::state_reachability::analyze_graph_semantics;
use super::{END_ID, START_ID, UiLocale, stable_workflow_id, tr};
use crate::model::*;
use std::collections::HashSet;

pub(super) fn materialize_graph(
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

    let semantic = analyze_graph_semantics(draft, &nodes, &edges, unit, resolver, &state_fields);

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

    let static_reached = reachable_from(&nodes, &edges, entry_point.as_deref());
    let static_reaches_end = reachable_to(&edges, END_ID);
    let reached = semantic
        .as_ref()
        .map(|analysis| analysis.reached.clone())
        .unwrap_or(static_reached);
    let reaches_end = semantic
        .as_ref()
        .map(|analysis| analysis.reaches_end.clone())
        .unwrap_or(static_reaches_end);
    let reachability_edges: Vec<EdgeModel> = edges
        .iter()
        .filter(|edge| {
            semantic
                .as_ref()
                .is_none_or(|analysis| !analysis.excluded_edges.contains(&edge.id))
        })
        .cloned()
        .collect();

    if let Some(analysis) = &semantic {
        for route in &analysis.infeasible_routes {
            let label = route.label.as_deref().unwrap_or(&route.target);
            diagnostics.push(
                Diagnostic::warning(
                    "unreachable_branch",
                    match locale {
                        UiLocale::En => format!(
                            "Conditional branch `{label}` from `{}` can never be selected: `{}` does not overlap the reachable `{}` values {}.",
                            route.source, route.guard, route.field, route.range
                        ),
                        UiLocale::Zh => format!(
                            "来自 `{}` 的条件分支 `{label}` 永远不会被选中：`{}` 与可到达的 `{}` 取值 {} 没有交集。",
                            route.source, route.guard, route.field, route.range
                        ),
                    },
                )
                .in_graph(&graph_id)
                .on_edge(&route.edge_id)
                .on_node(&route.source)
                .at(route.source_ref.clone()),
            );
        }
    }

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
            && !reachability_edges.iter().any(|edge| edge.from == node.id)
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
            && reachability_edges.iter().any(|edge| edge.from == node.id)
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
    for component in closed_loop_components(&nodes, &reachability_edges, &reached) {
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
        .in_graph(&graph_id)
        .related_to_nodes(component.iter().cloned());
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

pub(super) fn normalize_state_name(expr: &str) -> Option<String> {
    let expr = unwrap_expr(expr);
    if is_identifier(expr) {
        return Some(expr.to_owned());
    }
    let first = expr.split(['[', '(']).next()?.trim();
    let tail = first.rsplit('.').next().unwrap_or(first);
    is_identifier(tail).then(|| tail.to_owned())
}

pub(super) fn ensure_node_exists(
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

pub(super) fn push_edge(edges: &mut Vec<EdgeModel>, edge: EdgeModel) {
    if !edges.iter().any(|existing| {
        existing.from == edge.from
            && existing.to == edge.to
            && existing.kind == edge.kind
            && existing.label == edge.label
    }) {
        edges.push(edge);
    }
}
