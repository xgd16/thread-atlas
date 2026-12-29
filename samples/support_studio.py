"""A support-agent workflow for exercising Thread Atlas.

This file is original sample content for the plugin. It intentionally combines
conditional routes, a tool loop, a terminal branch, and a reducer-backed state.
"""

from typing import Annotated, Literal, TypedDict

from langchain_core.tools import tool
from langgraph.graph import END, START, StateGraph
from langgraph.graph.message import add_messages
from langgraph.prebuilt import ToolNode


class SupportState(TypedDict):
    messages: Annotated[list[str], add_messages]
    customer: str
    intent: str
    evidence: list[str]
    draft: str
    escalated: bool
    legacy_notes: str


@tool
def search_knowledge_base(query: str) -> str:
    """Search the internal support knowledge base."""
    return f"results for {query}"


def triage(state: SupportState):
    """Classify the request before choosing a route."""
    request = state["customer"].lower()
    if "urgent" in request or "billing" in request:
        intent = "urgent"
    elif "how" in request:
        intent = "lookup"
    else:
        intent = "draft"
    return {"intent": intent, "messages": [f"intent:{intent}"]}


def retrieve(state: SupportState):
    """Collect evidence from the customer message and prior notes."""
    evidence = [state["customer"][:80]]
    return {"evidence": evidence, "messages": ["retrieved evidence"]}


def answer(state: SupportState):
    """Draft a grounded reply from the available evidence."""
    evidence = state.get("evidence", [])
    draft = f"Suggested reply for {state['customer']}: {', '.join(evidence) or 'no evidence yet'}"
    return {"draft": draft, "messages": ["draft updated"]}


def review(state: SupportState):
    """Review the draft and update the escalation flag."""
    draft = state["draft"]
    return {"escalated": "refund" in draft.lower(), "messages": ["review complete"]}


def escalate(state: SupportState):
    """Hand an urgent or unresolved request to a human."""
    return {
        "escalated": True,
        "draft": state["draft"] + "\\nEscalated to a support specialist.",
    }


def route_after_triage(state: SupportState) -> Literal["retrieve", "answer", "escalate"]:
    """Choose the first worker from the classified intent."""
    intent = state["intent"]
    if intent == "urgent":
        return "escalate"
    if intent == "lookup":
        return "retrieve"
    return "answer"


def route_after_review(state: SupportState) -> Literal["answer", "escalate", "done"]:
    """Send reviewed drafts to revision, escalation, or the terminal node."""
    if state["escalated"]:
        return "escalate"
    if "again" in state["draft"].lower():
        return "answer"
    return "done"


support_graph = StateGraph(SupportState)
support_graph.add_node("triage", triage)
support_graph.add_node("retrieve", retrieve)
support_graph.add_node("answer", answer)
support_graph.add_node("tools", ToolNode([search_knowledge_base]))
support_graph.add_node("review", review)
support_graph.add_node("escalate", escalate)

support_graph.add_edge(START, "triage")
support_graph.add_conditional_edges(
    "triage",
    route_after_triage,
    {
        "lookup": "retrieve",
        "draft": "answer",
        "urgent": "escalate",
    },
)
support_graph.add_edge("retrieve", "answer")
support_graph.add_edge("answer", "tools")
support_graph.add_edge("tools", "answer")
support_graph.add_edge("answer", "review")
support_graph.add_conditional_edges(
    "review",
    route_after_review,
    {
        "revise": "answer",
        "escalate": "escalate",
        "finish": END,
    },
)
support_graph.add_edge("escalate", END)

support_app = support_graph.compile()
