"""A compact dataclass-state workflow using add_sequence."""

from dataclasses import dataclass

from langgraph.graph import END, StateGraph


@dataclass
class DraftState:
    topic: str
    draft: str = ""
    revision: int = 0
    approved: bool = False


def plan(state: DraftState):
    return {"draft": f"Plan for {state.topic}"}


def write(state: DraftState):
    return {"draft": state["draft"] + "\nFirst pass.", "revision": state["revision"] + 1}


def polish(state: DraftState):
    return {"draft": state["draft"] + "\nPolished.", "approved": state["revision"] >= 1}


def publish(state: DraftState):
    return {"approved": True, "draft": state["draft"] + "\nPublished."}


def after_polish(state: DraftState):
    return "publish" if state["approved"] else "write"


draft_graph = StateGraph(DraftState)
draft_graph.add_sequence([plan, write, polish])
draft_graph.add_node("publish", publish)
draft_graph.add_conditional_edges(
    "polish",
    after_polish,
    {"write": "write", "publish": "publish"},
)
draft_graph.add_edge("publish", END)

draft_app = draft_graph.compile()
