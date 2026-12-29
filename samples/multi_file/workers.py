"""Node functions imported by main.py."""

from typing import Literal


def researcher(state):
    """Gather notes and sources for the brief."""
    brief = state["brief"]
    return {
        "notes": [f"Research angle for: {brief}"],
        "sources": ["internal/editorial-guide"],
    }


def outline_writer(state):
    """Turn research notes into an outline."""
    notes = state.get("notes", [])
    return {"outline": [note[:90] for note in notes]}


def editor(state):
    """Write a draft from the outline and source material."""
    outline = state["outline"]
    sources = state.get("sources", [])
    return {"draft": " | ".join(outline) + f"\nSources: {', '.join(sources)}"}


def fact_checker(state):
    """Verify the draft and record the verification result."""
    draft = state["draft"]
    if "Sources:" in draft:
        return {"verified": True, "notes": state.get("notes", [])}
    return {"verified": False}


def route_review(state) -> Literal["researcher", "editor", "done"]:
    """Choose whether to research more, revise, or finish."""
    if not state["verified"]:
        return "editor"
    if "NEEDS_SOURCE" in state["draft"]:
        return "researcher"
    return "done"
