//! Abstract state domain: integer intervals, route predicates, and analysis results.

use crate::model::SourceRef;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum IntRange {
    Empty,
    Bounded { lo: Option<i64>, hi: Option<i64> },
}

impl IntRange {
    pub(super) fn full() -> Self {
        Self::Bounded { lo: None, hi: None }
    }

    pub(super) fn exact(value: i64) -> Self {
        Self::Bounded {
            lo: Some(value),
            hi: Some(value),
        }
    }

    fn from_bounds(lo: Option<i64>, hi: Option<i64>) -> Self {
        if lo.zip(hi).is_some_and(|(lo, hi)| lo > hi) {
            Self::Empty
        } else {
            Self::Bounded { lo, hi }
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub(super) fn join(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Empty, range) | (range, Self::Empty) => range.clone(),
            (
                Self::Bounded {
                    lo: left_lo,
                    hi: left_hi,
                },
                Self::Bounded {
                    lo: right_lo,
                    hi: right_hi,
                },
            ) => Self::Bounded {
                lo: join_lower(*left_lo, *right_lo),
                hi: join_upper(*left_hi, *right_hi),
            },
        }
    }

    fn widen_join(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Empty, range) | (range, Self::Empty) => range.clone(),
            (
                Self::Bounded {
                    lo: left_lo,
                    hi: left_hi,
                },
                Self::Bounded {
                    lo: right_lo,
                    hi: right_hi,
                },
            ) => {
                let lo = join_lower(*left_lo, *right_lo);
                let hi = join_upper(*left_hi, *right_hi);
                Self::Bounded {
                    lo: if lo != *left_lo { None } else { lo },
                    hi: if hi != *left_hi { None } else { hi },
                }
            }
        }
    }

    pub(super) fn add(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Empty, _) | (_, Self::Empty) => Self::Empty,
            (
                Self::Bounded {
                    lo: left_lo,
                    hi: left_hi,
                },
                Self::Bounded {
                    lo: right_lo,
                    hi: right_hi,
                },
            ) => Self::Bounded {
                lo: add_bounds(*left_lo, *right_lo),
                hi: add_bounds(*left_hi, *right_hi),
            },
        }
    }

    pub(super) fn subtract(&self, other: &Self) -> Self {
        match other {
            Self::Empty => Self::Empty,
            Self::Bounded { lo, hi } => {
                let negated = Self::Bounded {
                    lo: hi.and_then(|value| value.checked_neg()),
                    hi: lo.and_then(|value| value.checked_neg()),
                };
                self.add(&negated)
            }
        }
    }

    fn contains(&self, value: i64) -> bool {
        match self {
            Self::Empty => false,
            Self::Bounded { lo, hi } => {
                lo.is_none_or(|lo| value >= lo) && hi.is_none_or(|hi| value <= hi)
            }
        }
    }

    pub(super) fn apply_predicate(&self, predicate: &Predicate) -> Self {
        let Self::Bounded { lo, hi } = *self else {
            return Self::Empty;
        };
        let value = predicate.value;
        match predicate.op {
            CompareOp::Eq => {
                if self.contains(value) {
                    Self::exact(value)
                } else {
                    Self::Empty
                }
            }
            CompareOp::Ne => {
                if !self.contains(value) {
                    self.clone()
                } else if lo == Some(value) && hi == Some(value) {
                    Self::Empty
                } else if lo == Some(value) && value < i64::MAX {
                    Self::from_bounds(Some(value + 1), hi)
                } else if hi == Some(value) && value > i64::MIN {
                    Self::from_bounds(lo, Some(value - 1))
                } else {
                    self.clone()
                }
            }
            CompareOp::Lt => {
                if value <= i64::MIN {
                    if lo.is_some() {
                        Self::Empty
                    } else {
                        self.clone()
                    }
                } else {
                    Self::from_bounds(lo, constrain_upper(hi, value - 1))
                }
            }
            CompareOp::Le => Self::from_bounds(lo, constrain_upper(hi, value)),
            CompareOp::Gt => {
                if value >= i64::MAX {
                    if hi.is_some() {
                        Self::Empty
                    } else {
                        self.clone()
                    }
                } else {
                    Self::from_bounds(constrain_lower(lo, value + 1), hi)
                }
            }
            CompareOp::Ge => Self::from_bounds(constrain_lower(lo, value), hi),
        }
    }

    pub(super) fn display(&self) -> String {
        match self {
            Self::Empty => "∅".into(),
            Self::Bounded { lo, hi } => match (lo, hi) {
                (Some(lo), Some(hi)) if lo == hi => lo.to_string(),
                (Some(lo), Some(hi)) => format!("[{lo}, {hi}]"),
                (Some(lo), None) => format!("[{lo}, +∞)"),
                (None, Some(hi)) => format!("(-∞, {hi}]"),
                (None, None) => "any integer".into(),
            },
        }
    }
}

pub(super) fn join_lower(left: Option<i64>, right: Option<i64>) -> Option<i64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.min(right)),
        _ => None,
    }
}

pub(super) fn join_upper(left: Option<i64>, right: Option<i64>) -> Option<i64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.max(right)),
        _ => None,
    }
}

pub(super) fn constrain_lower(current: Option<i64>, required: i64) -> Option<i64> {
    Some(current.map_or(required, |current| current.max(required)))
}

pub(super) fn constrain_upper(current: Option<i64>, required: i64) -> Option<i64> {
    Some(current.map_or(required, |current| current.min(required)))
}

pub(super) fn add_bounds(left: Option<i64>, right: Option<i64>) -> Option<i64> {
    left.and_then(|left| right.and_then(|right| left.checked_add(right)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StateValues {
    pub(super) ints: BTreeMap<String, IntRange>,
}

impl StateValues {
    pub(super) fn new(fields: &[String], initializer: impl Fn(&str) -> IntRange) -> Self {
        Self {
            ints: fields
                .iter()
                .map(|field| (field.clone(), initializer(field)))
                .collect(),
        }
    }

    pub(super) fn join(&self, other: &Self, widen: bool) -> Self {
        let mut ints = BTreeMap::new();
        for (field, range) in &self.ints {
            let incoming = other.ints.get(field).unwrap_or(range);
            ints.insert(
                field.clone(),
                if widen {
                    range.widen_join(incoming)
                } else {
                    range.join(incoming)
                },
            );
        }
        Self { ints }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CompareOp {
    fn flip(self) -> Self {
        match self {
            Self::Eq => Self::Ne,
            Self::Ne => Self::Eq,
            Self::Lt => Self::Ge,
            Self::Le => Self::Gt,
            Self::Gt => Self::Le,
            Self::Ge => Self::Lt,
        }
    }

    pub(super) fn reverse(self) -> Self {
        match self {
            Self::Eq => Self::Eq,
            Self::Ne => Self::Ne,
            Self::Lt => Self::Gt,
            Self::Le => Self::Ge,
            Self::Gt => Self::Lt,
            Self::Ge => Self::Le,
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Predicate {
    pub(super) field: String,
    pub(super) op: CompareOp,
    pub(super) value: i64,
}

impl Predicate {
    pub(super) fn negate(&self) -> Self {
        Self {
            field: self.field.clone(),
            op: self.op.flip(),
            value: self.value,
        }
    }

    pub(super) fn display(&self) -> String {
        format!("{} {} {}", self.field, self.op.symbol(), self.value)
    }
}

#[derive(Clone, Debug)]
pub(super) struct RouterCase {
    pub(super) label: String,
    pub(super) constraints: Vec<Predicate>,
}

#[derive(Clone, Debug)]
pub(super) struct RouterAnalysis {
    pub(super) cases: Vec<RouterCase>,
    pub(super) complete: bool,
}

#[derive(Clone, Debug)]
pub(super) enum RouteOperand {
    Field(String),
    Constant(i64),
}

#[derive(Clone, Debug)]
pub(super) struct EdgeGuard {
    pub(super) constraints: Vec<Predicate>,
}

pub(super) struct InfeasibleRoute {
    pub(super) edge_id: String,
    pub(super) source: String,
    pub(super) source_ref: SourceRef,
    pub(super) label: Option<String>,
    pub(super) target: String,
    pub(super) guard: String,
    pub(super) field: String,
    pub(super) range: String,
}

pub(super) struct SemanticGraphAnalysis {
    pub(super) reached: HashSet<String>,
    pub(super) reaches_end: HashSet<String>,
    pub(super) excluded_edges: HashSet<String>,
    pub(super) infeasible_routes: Vec<InfeasibleRoute>,
}
