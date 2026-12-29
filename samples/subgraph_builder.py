from typing import Literal, TypedDict

from langgraph.graph import END, START, StateGraph


class ReviewState(TypedDict):
    draft: str
    feedback: str


def collect(state: ReviewState):
    return {"draft": state["draft"]}


def critique(state: ReviewState):
    return {"feedback": state["draft"]}


def finalize(state: ReviewState):
    return {}


def build_review_graph():
    graph = StateGraph(ReviewState)
    graph.add_node("collect", collect)
    graph.add_node("critique", critique)
    graph.add_node("finalize", finalize)
    graph.add_edge(START, "collect")
    graph.add_edge("collect", "critique")
    graph.add_edge("critique", "finalize")
    graph.add_edge("finalize", END)
    return graph.compile()


review_graph = build_review_graph()


def coordinator(state: ReviewState):
    return {"draft": state["draft"]}


def choose_next(state: ReviewState) -> Literal["review", "done"]:
    return "done" if state.get("feedback") else "review"


def done(state: ReviewState):
    return {}


workflow = StateGraph(ReviewState)
workflow.add_node("coordinator", coordinator)
workflow.add_node("review", review_graph)
workflow.add_node("done", done)
workflow.add_edge(START, "coordinator")
workflow.add_conditional_edges(
    "coordinator",
    choose_next,
    {"review": "review", "done": "done"},
)
workflow.add_edge("review", "coordinator")
workflow.add_edge("done", END)

app = workflow.compile()
