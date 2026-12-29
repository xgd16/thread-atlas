pub mod model;
pub mod parser;

use model::Analysis;
use openidea_plugin::views::{Body, View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, Invocation, Plugin, host, register_plugin};
use serde::{Deserialize, Serialize};

const VIEW_ID: &str = "atlas";

#[derive(Default)]
pub struct ThreadAtlas;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClientMessage {
    op: String,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    line: Option<u32>,
    #[serde(default)]
    column: Option<u32>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    locale: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisReply {
    op: &'static str,
    request_id: Option<String>,
    analysis: Option<Analysis>,
    error_code: Option<String>,
    error: Option<String>,
    locale: String,
}

impl AnalysisReply {
    fn ok(request_id: Option<String>, analysis: Analysis, locale: String) -> Self {
        Self {
            op: "analysis",
            request_id,
            analysis: Some(analysis),
            error_code: None,
            error: None,
            locale,
        }
    }

    fn error(
        request_id: Option<String>,
        code: impl Into<String>,
        message: impl Into<String>,
        locale: String,
    ) -> Self {
        Self {
            op: "analysis",
            request_id,
            analysis: None,
            error_code: Some(code.into()),
            error: Some(message.into()),
            locale,
        }
    }
}

impl Plugin for ThreadAtlas {
    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "open" => {
                if let Some(path) = ctx
                    .selected_paths()
                    .into_iter()
                    .find(|path| is_python_path(path))
                {
                    host::open_location(&path, 0, 0)?;
                }
                host::reveal_view(VIEW_ID)?;
                Ok(None)
            }
            "refresh" => {
                host::post_view_message(
                    VIEW_ID,
                    &serde_json::json!({ "op": "refresh" }).to_string(),
                )?;
                Ok(None)
            }
            other => Err(Error::NotFound(format!("command {other}"))),
        }
    }
}

impl Views for ThreadAtlas {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        _ctx: &Invocation,
    ) -> Result<View, Error> {
        if view != VIEW_ID {
            return Err(Error::NotFound(view.into()));
        }
        // The production UI is the sandboxed web document declared in plugin.toml.
        // This fallback is only used by hosts that render the native view body.
        let message = if is_chinese_locale(&host::locale()) {
            "打开 Thread Atlas 面板以查看 LangGraph 工作流。"
        } else {
            "Open the Thread Atlas panel to inspect a LangGraph workflow."
        };
        Ok(View::new(Body::Message(message.into())))
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if view != VIEW_ID {
            return Ok(());
        }
        let ViewEvent::Message(text) = event else {
            return Ok(());
        };
        let Ok(message) = serde_json::from_str::<ClientMessage>(&text) else {
            return Ok(());
        };
        match message.op.as_str() {
            "analyze" => {
                let reply =
                    analyze_active_editor(ctx, message.request_id, message.locale.as_deref());
                if let Ok(payload) = serde_json::to_string(&reply) {
                    host::post_view_message(VIEW_ID, &payload)?;
                }
            }
            "reveal" => {
                if let (Some(path), Some(line), Some(column)) =
                    (message.path.as_deref(), message.line, message.column)
                {
                    if path_allowed(ctx, path) {
                        host::open_location(path, line, column)?;
                    }
                }
            }
            "notice" => {
                if let Some(message) = message.message.filter(|value| !value.is_empty()) {
                    host::notify(
                        openidea_plugin::NotificationLevel::Info,
                        "Thread Atlas",
                        &message,
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn analyze_active_editor(
    ctx: &Invocation,
    request_id: Option<String>,
    requested_locale: Option<&str>,
) -> AnalysisReply {
    let host_locale = canonical_locale(&host::locale());
    let active_locale = requested_locale
        .map(canonical_locale)
        .unwrap_or_else(|| host_locale.clone());
    let chinese = is_chinese_locale(&active_locale);
    let Some(editor) = ctx.editor() else {
        return AnalysisReply::error(
            request_id,
            "no_editor",
            if chinese {
                "打开包含 LangGraph 图谱的 Python 文件，然后刷新 Thread Atlas。"
            } else {
                "Open a Python file containing a LangGraph graph, then refresh Thread Atlas."
            },
            active_locale,
        );
    };
    let path = editor.path();
    let language = editor.language();
    if !is_python_path(&path) && language != "python" {
        let file_name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
        let language_label = if language.is_empty() {
            if chinese {
                "未知语言"
            } else {
                "unknown language"
            }
        } else {
            &language
        };
        return AnalysisReply::error(
            request_id,
            "unsupported_language",
            if chinese {
                format!(
                    "Thread Atlas 目前分析 Python 中的 LangGraph 代码。当前编辑器是 `{file_name}`（{language_label}）。"
                )
            } else {
                format!(
                    "Thread Atlas currently analyzes Python LangGraph files. The active editor is `{file_name}` ({language_label})."
                )
            },
            active_locale,
        );
    }
    let document = match editor.document() {
        Ok(document) => document,
        Err(error) => {
            return AnalysisReply::error(
                request_id,
                "editor_unavailable",
                if chinese {
                    format!("无法读取当前活动编辑器：{error}")
                } else {
                    format!("Could not read the active editor: {error}")
                },
                active_locale,
            );
        }
    };
    let project = ctx.project();
    let project_root = project.as_ref().and_then(|project| project.root().ok());
    let mut read_file = |candidate: &str| {
        project
            .as_ref()
            .and_then(|project| project.read_file(candidate).ok())
    };
    let analysis = parser::analyze_localized(
        parser::SourceDocument {
            path,
            language: if language.is_empty() {
                "python".into()
            } else {
                language
            },
            version: document.version,
            text: document.text,
        },
        project_root,
        &mut read_file,
        &active_locale,
    );
    AnalysisReply::ok(request_id, analysis, active_locale)
}

fn canonical_locale(tag: &str) -> String {
    if is_chinese_locale(tag) {
        "zh-CN".into()
    } else {
        "en".into()
    }
}

fn is_chinese_locale(tag: &str) -> bool {
    tag.trim().to_ascii_lowercase().starts_with("zh")
}

fn is_python_path(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".py") || path.to_ascii_lowercase().ends_with(".pyi")
}

fn path_allowed(ctx: &Invocation, candidate: &str) -> bool {
    if candidate.is_empty() || candidate.contains("..") {
        return false;
    }
    if let Some(editor) = ctx.editor() {
        if same_path(&editor.path(), candidate) {
            return true;
        }
    }
    let Some(project) = ctx.project() else {
        return false;
    };
    let Ok(root) = project.root() else {
        return false;
    };
    let root = normalize_path(&root);
    let candidate = normalize_path(candidate);
    if candidate == root {
        return true;
    }
    candidate
        .strip_prefix(&root)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn same_path(a: &str, b: &str) -> bool {
    normalize_path(a) == normalize_path(b)
}

fn normalize_path(value: &str) -> String {
    value.replace('\\', "/").trim_end_matches('/').to_owned()
}

register_plugin!(ThreadAtlas, views);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    use openidea_plugin::views::ViewEvent;

    const MAIN: &str = r#"
from typing import TypedDict
from langgraph.graph import END, START, StateGraph
from workers import worker

class State(TypedDict):
    text: str

g = StateGraph(State)
g.add_node("worker", worker)
g.add_edge(START, "worker")
g.add_edge("worker", END)
"#;

    const WORKERS: &str = r#"
def worker(state):
    return {"text": state["text"]}
"#;

    fn install_host() -> MockHost {
        let host = MockHost::install().with_capabilities(&["editor.read", "project.read"]);
        host.set_project_root(Some("/workspace"));
        host.add_file("/workspace/workers.py", WORKERS);
        host.open_editor("/workspace/main.py", "python", MAIN, &[]);
        host
    }

    #[test]
    fn view_message_analyzes_the_active_document_and_project_imports() {
        let host = install_host();
        let mut plugin = ThreadAtlas;
        let request = serde_json::json!({
            "op": "analyze",
            "requestId": "test-1"
        })
        .to_string();
        plugin
            .handle("atlas", ViewEvent::Message(request), &host.invocation())
            .unwrap();
        let messages = host.view_messages();
        let (view, payload) = messages.last().unwrap();
        assert_eq!(view, "atlas");
        let reply: serde_json::Value = serde_json::from_str(payload).unwrap();
        assert_eq!(reply["op"], "analysis");
        assert_eq!(reply["requestId"], "test-1");
        assert_eq!(reply["locale"], "en");
        let graph = &reply["analysis"]["graphs"][0];
        assert_eq!(graph["variable"], "g");
        let worker = graph["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "worker")
            .unwrap();
        assert_eq!(worker["source"]["path"], "/workspace/workers.py");
        assert_eq!(worker["reads"], serde_json::json!(["text"]));
        assert_eq!(worker["writes"], serde_json::json!(["text"]));
    }

    #[test]
    fn reveal_only_opens_files_inside_the_project_or_active_document() {
        let host = install_host();
        let mut plugin = ThreadAtlas;
        let inside = serde_json::json!({
            "op": "reveal",
            "path": "/workspace/workers.py",
            "line": 1,
            "column": 0
        })
        .to_string();
        plugin
            .handle("atlas", ViewEvent::Message(inside), &host.invocation())
            .unwrap();
        assert_eq!(
            host.opened_locations(),
            vec![("/workspace/workers.py".into(), 1, 0)]
        );

        let outside = serde_json::json!({
            "op": "reveal",
            "path": "/etc/passwd",
            "line": 0,
            "column": 0
        })
        .to_string();
        plugin
            .handle("atlas", ViewEvent::Message(outside), &host.invocation())
            .unwrap();
        assert_eq!(host.opened_locations().len(), 1);
    }

    #[test]
    fn analysis_follows_the_host_locale_and_honors_an_explicit_locale() {
        let host = install_host();
        host.set_locale("zh-CN");
        let mut plugin = ThreadAtlas;

        let request = serde_json::json!({
            "op": "analyze",
            "requestId": "zh-host"
        })
        .to_string();
        plugin
            .handle("atlas", ViewEvent::Message(request), &host.invocation())
            .unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(&host.view_messages().last().unwrap().1).unwrap();
        assert_eq!(reply["locale"], "zh-CN");
        assert!(
            reply["analysis"]["graphs"][0]["title"]
                .as_str()
                .unwrap()
                .ends_with("工作流")
        );
        let start = reply["analysis"]["graphs"][0]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "__start__")
            .unwrap();
        assert_eq!(start["label"], "起点");

        let request = serde_json::json!({
            "op": "analyze",
            "requestId": "explicit-en",
            "locale": "en"
        })
        .to_string();
        plugin
            .handle("atlas", ViewEvent::Message(request), &host.invocation())
            .unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(&host.view_messages().last().unwrap().1).unwrap();
        assert_eq!(reply["locale"], "en");
        let start = reply["analysis"]["graphs"][0]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "__start__")
            .unwrap();
        assert_eq!(start["label"], "Start");
    }

    #[test]
    fn errors_and_empty_documents_are_localized() {
        let host = MockHost::install().with_capabilities(&["editor.read", "project.read"]);
        host.set_locale("zh-CN");
        let mut plugin = ThreadAtlas;
        let request = serde_json::json!({ "op": "analyze", "requestId": "zh-error" }).to_string();
        plugin
            .handle("atlas", ViewEvent::Message(request), &host.invocation())
            .unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(&host.view_messages().last().unwrap().1).unwrap();
        assert_eq!(reply["errorCode"], "no_editor");
        assert_eq!(reply["locale"], "zh-CN");
        assert!(
            reply["error"]
                .as_str()
                .unwrap()
                .contains("打开包含 LangGraph")
        );

        host.open_editor("/workspace/plain.py", "python", "print('hello')\n", &[]);
        plugin
            .handle(
                "atlas",
                ViewEvent::Message(
                    serde_json::json!({ "op": "analyze", "requestId": "zh-empty" }).to_string(),
                ),
                &host.invocation(),
            )
            .unwrap();
        let reply: serde_json::Value =
            serde_json::from_str(&host.view_messages().last().unwrap().1).unwrap();
        let message = reply["analysis"]["diagnostics"][0]["message"]
            .as_str()
            .unwrap();
        assert!(message.contains("没有找到 StateGraph"));
    }
}
