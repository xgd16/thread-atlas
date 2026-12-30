use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub schema: u32,
    pub document: DocumentInfo,
    pub graphs: Vec<GraphModel>,
    pub states: Vec<StateDefinition>,
    pub diagnostics: Vec<Diagnostic>,
    pub coverage: CoverageSummary,
}

impl Analysis {
    pub const SCHEMA_VERSION: u32 = 2;

    pub fn empty(document: DocumentInfo) -> Self {
        Self {
            schema: Self::SCHEMA_VERSION,
            document,
            graphs: Vec::new(),
            states: Vec::new(),
            diagnostics: Vec::new(),
            coverage: CoverageSummary::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInfo {
    pub path: String,
    pub name: String,
    pub language: String,
    pub version: u64,
    pub line_count: usize,
    pub project_root: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphModel {
    pub id: String,
    pub workflow_id: String,
    pub variable: String,
    pub kind: String,
    pub title: String,
    pub state: Option<String>,
    pub state_fields: Vec<StateField>,
    pub implemented_state: bool,
    pub entry_point: Option<String>,
    pub compiled_variables: Vec<String>,
    pub source: SourceRef,
    pub builder: Option<String>,
    pub parent_graph_id: Option<String>,
    pub child_graph_ids: Vec<String>,
    pub coverage: GraphCoverage,
    pub nodes: Vec<NodeModel>,
    pub edges: Vec<EdgeModel>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CoverageSummary {
    pub graphs: usize,
    pub resolved_nodes: usize,
    pub inferred_nodes: usize,
    pub unresolved_nodes: usize,
    pub dynamic_routes: usize,
    pub subgraphs: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GraphCoverage {
    pub construction_sites: usize,
    pub resolved_nodes: usize,
    pub inferred_nodes: usize,
    pub unresolved_nodes: usize,
    pub dynamic_routes: usize,
    pub subgraphs: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NodeModel {
    pub id: String,
    pub label: String,
    pub callable: Option<String>,
    pub kind: String,
    /// `resolved`, `inferred`, `builtin`, `dynamic`, `missing`, or `synthetic`.
    pub resolution: String,
    pub subgraph: Option<SubgraphRef>,
    pub source: Option<SourceRef>,
    pub doc: Option<String>,
    pub reads: Vec<String>,
    pub writes: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubgraphRef {
    pub graph_id: String,
    pub variable: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EdgeModel {
    pub id: String,
    pub from: String,
    pub to: String,
    pub kind: String,
    pub label: Option<String>,
    pub router: Option<String>,
    pub source: Option<SourceRef>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub path: String,
    /// Zero-based line number.
    pub line: u32,
    /// Zero-based UTF-16 column.
    pub column: u32,
    pub symbol: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StateDefinition {
    pub name: String,
    pub style: String,
    pub source: SourceRef,
    pub fields: Vec<StateField>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StateField {
    pub name: String,
    pub type_name: String,
    pub base_type: Option<String>,
    pub default: Option<String>,
    pub reducer: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSummary {
    pub workflow_id: String,
    pub path: String,
    pub file_name: String,
    pub variable: String,
    pub kind: String,
    pub title: String,
    pub state: Option<String>,
    pub node_count: usize,
    pub edge_count: usize,
    pub diagnostic_count: usize,
    pub warning_count: usize,
    pub line: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowCatalog {
    pub workflows: Vec<WorkflowSummary>,
    pub scanned_files: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub severity: String,
    pub code: String,
    pub message: String,
    /// `certain`, `possible`, or `informational`.
    pub certainty: String,
    pub graph_id: Option<String>,
    pub node_id: Option<String>,
    /// Additional nodes involved in a graph-level diagnostic, such as a closed loop.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related_node_ids: Vec<String>,
    pub edge_id: Option<String>,
    pub source: Option<SourceRef>,
}

impl Diagnostic {
    pub fn info(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: "info".into(),
            code: code.into(),
            message: message.into(),
            certainty: "informational".into(),
            graph_id: None,
            node_id: None,
            related_node_ids: Vec::new(),
            edge_id: None,
            source: None,
        }
    }

    pub fn warning(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: "warning".into(),
            certainty: "certain".into(),
            ..Self::info(code, message)
        }
    }

    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: "error".into(),
            certainty: "certain".into(),
            ..Self::info(code, message)
        }
    }

    pub fn on_node(mut self, node_id: impl Into<String>) -> Self {
        self.node_id = Some(node_id.into());
        self
    }

    pub fn related_to_nodes<I, S>(mut self, node_ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for node_id in node_ids {
            let node_id = node_id.into();
            if !self.related_node_ids.contains(&node_id) {
                self.related_node_ids.push(node_id);
            }
        }
        self
    }

    pub fn in_graph(mut self, graph_id: impl Into<String>) -> Self {
        self.graph_id = Some(graph_id.into());
        self
    }

    pub fn on_edge(mut self, edge_id: impl Into<String>) -> Self {
        self.edge_id = Some(edge_id.into());
        self
    }

    pub fn at(mut self, source: SourceRef) -> Self {
        self.source = Some(source);
        self
    }

    pub fn possible(mut self) -> Self {
        self.certainty = "possible".into();
        self
    }
}
