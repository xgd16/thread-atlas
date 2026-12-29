"""A multi-file editorial workflow.

The node and router callables live in workers.py. Thread Atlas resolves those
imports to make code navigation and state access analysis work across files.
"""

from typing import TypedDict

from langgraph.graph import END, START, StateGraph
from workers import editor, fact_checker, outline_writer, researcher, route_review


class EditorialState(TypedDict):
    brief: str
    notes: list[str]
    sources: list[str]
    outline: list[str]
    draft: str
    verified: bool


editorial_graph = StateGraph(EditorialState)
editorial_graph.add_node("researcher", researcher)
editorial_graph.add_node("outline", outline_writer)
editorial_graph.add_node("fact_check", fact_checker)
editorial_graph.add_node("editor", editor)

editorial_graph.add_edge(START, "researcher")
editorial_graph.add_edge("researcher", "outline")
editorial_graph.add_edge("outline", "editor")
editorial_graph.add_edge("editor", "fact_check")
editorial_graph.add_conditional_edges(
    "fact_check",
    route_review,
    {
        "research_more": "researcher",
        "revise": "editor",
        "ready": END,
    },
)

editorial_app = editorial_graph.compile()
