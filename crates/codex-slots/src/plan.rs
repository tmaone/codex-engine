//! The sentence → chain skeleton planner (§14.2): typed slots for each operand.

use serde::{Deserialize, Serialize};

use crate::kind::{Provenance, Slot, SlotKind, SlotType, SlotValue};

/// One step of the chain skeleton.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    /// The verb (or the first word when unrecognised).
    pub verb: String,
    /// The node kind the step lowers to.
    pub node_kind: String,
    /// The slots the step carries.
    pub slots: Vec<Slot>,
}

/// The chain skeleton: the sentence, its steps and the flattened slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// The original sentence.
    pub sentence: String,
    /// The steps.
    pub steps: Vec<Step>,
    /// All slots, in order.
    pub slots: Vec<Slot>,
    /// A note on how the skeleton was produced.
    pub note: String,
}

/// Verbs recognised by the skeleton planner and the node kind each lowers to.
const VERBS: &[(&str, &str)] = &[
    ("find", "tool"),
    ("search", "tool"),
    ("list", "cell"),
    ("show", "cell"),
    ("get", "cell"),
    ("copy", "tool"),
    ("move", "tool"),
    ("delete", "tool"),
    ("remove", "tool"),
    ("install", "tool"),
    ("run", "tool"),
    ("show", "cell"),
];

/// Turn a sentence into a chain skeleton with typed slots (§14.2).
///
/// This is the deterministic skeleton pass: the leading verb chooses the step's node kind,
/// path-looking operands become `path` (or `glob`) slots, numbers become `number` slots, and
/// everything else becomes an `arg` slot. Candidates are left unbound (`unbound`), so the
/// contract stays a Skeleton until the slot resolver fills them (§14.4).
pub fn plan(sentence: &str) -> Plan {
    let trimmed = sentence.trim();
    let tokens = tokenize(trimmed);
    let mut steps: Vec<Step> = Vec::new();
    let mut current: Option<Step> = None;

    for token in tokens {
        if let Some((verb, node_kind)) = VERBS.iter().find(|(verb, _)| *verb == token) {
            if let Some(step) = current.take() {
                steps.push(step);
            }
            current = Some(Step {
                verb: verb.to_string(),
                node_kind: node_kind.to_string(),
                slots: Vec::new(),
            });
            continue;
        }
        let step = current.get_or_insert_with(|| Step {
            verb: "run".to_string(),
            node_kind: "tool".to_string(),
            slots: Vec::new(),
        });
        step.slots.push(slot_for(&token));
    }
    if let Some(step) = current {
        steps.push(step);
    }

    let slots: Vec<Slot> = steps
        .iter()
        .flat_map(|step| step.slots.iter().cloned())
        .collect();

    Plan {
        sentence: trimmed.to_string(),
        steps,
        slots,
        note: "deterministic skeleton: verb → node kind, operand → typed slot (unbound)"
            .to_string(),
    }
}

fn tokenize(sentence: &str) -> Vec<String> {
    sentence
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '!' | '?')))
        .filter(|word| !word.is_empty())
        .map(|word| word.to_string())
        .collect()
}

fn slot_for(token: &str) -> Slot {
    if token.contains('*') || token.contains('?') {
        return Slot::unbound("target", SlotType::bare(SlotKind::Glob), Vec::new());
    }
    if token.starts_with('/') || token.starts_with('~') || token.starts_with('.') {
        return Slot::unbound("path", SlotType::bare(SlotKind::Path), Vec::new());
    }
    if token.chars().all(|c| c.is_ascii_digit()) && !token.is_empty() {
        return Slot::unbound(
            "count",
            SlotType::parse("number<int>").unwrap_or_else(|| SlotType::bare(SlotKind::Number)),
            Vec::new(),
        );
    }
    Slot {
        name: "arg".to_string(),
        slot_type: SlotType::bare(SlotKind::Arg),
        value: SlotValue::Literal(token.trim_matches('"').to_string()),
    }
}

/// Fill a slot with a resolved value (provenance recorded).
pub fn fill(slot: &mut Slot, value: impl Into<String>, provenance: Provenance) {
    slot.value = SlotValue::Resolved {
        value: value.into(),
        provenance,
    };
}

/// Whether every slot of the plan is bound (`satisfiable` for the client claim, §16.2).
pub fn satisfiable(plan: &Plan) -> bool {
    plan.slots.iter().all(|slot| slot.value.is_bound())
}
