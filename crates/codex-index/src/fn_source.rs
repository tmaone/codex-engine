//! The `fn.user.*` node source (T121): mounted routines from `codex-lang`'s `fn_store` registry
//! under `config_home/fn/…` exposed as index nodes.
//!
//! Decision: `codex-index` depends directly on `codex-lang` for the registry loader. There is no
//! dependency cycle (`codex-lang` does not depend on `codex-index`), and it avoids a trait that
//! the CLI would have to fill in later for M2. The registry has no tier field; `fn.user.*` is the
//! user-mounted routine namespace (§8.13 resolves at tier 2/3), so nodes are tier 2.

use std::path::Path;

use codex_lang::{FnNode, FnRegistry};
use codex_redact::SecretScrubber;

use crate::config_source::SourceDiagnostic;
use crate::node::{IndexNode, NodeSource, cap_preview};
use crate::value_util::{text_for, value_hash};

/// A node source over the `fn.user.*` registry at a config home (`~/.config/codex`).
#[derive(Debug, Clone, Default)]
pub struct FnSource {
    nodes: Vec<IndexNode>,
    diagnostics: Vec<SourceDiagnostic>,
}

impl FnSource {
    /// Load the registry under `config_home` (`<config_home>/fn/…`). Load diagnostics are kept in
    /// [`FnSource::diagnostics`].
    pub fn new<P: AsRef<Path>>(config_home: P) -> Self {
        let registry = FnRegistry::load(config_home.as_ref());
        Self::from_registry(&registry)
    }

    /// Alias for [`FnSource::new`].
    pub fn load<P: AsRef<Path>>(config_home: P) -> Self {
        Self::new(config_home)
    }

    /// Build the source from an already loaded registry.
    pub fn from_registry(registry: &FnRegistry) -> Self {
        let scrubber = SecretScrubber::default();
        let mut nodes: Vec<IndexNode> = registry
            .nodes()
            .into_iter()
            .map(|node| node_from_fn(&scrubber, node))
            .collect();
        nodes.sort_by(|a, b| a.cell_path.cmp(&b.cell_path));
        let diagnostics = registry
            .diagnostics()
            .iter()
            .map(|diag| SourceDiagnostic {
                file: diag.file.clone(),
                message: diag.message.clone(),
            })
            .collect();
        Self { nodes, diagnostics }
    }

    /// Load diagnostics from the registry.
    pub fn diagnostics(&self) -> &[SourceDiagnostic] {
        &self.diagnostics
    }

    /// Borrow the built nodes.
    pub fn nodes_ref(&self) -> &[IndexNode] {
        &self.nodes
    }
}

impl NodeSource for FnSource {
    fn nodes(&self) -> Vec<IndexNode> {
        self.nodes.clone()
    }
}

/// The display signature of a routine: `fn files.markdowns(dir: ExistingPath{dir} = ...)`.
pub fn fn_signature(node: &FnNode) -> String {
    let params: Vec<String> = node
        .switches
        .iter()
        .map(|switch| {
            if switch.default {
                format!("{}: {} = ...", switch.name, switch.ty)
            } else {
                format!("{}: {}", switch.name, switch.ty)
            }
        })
        .collect();
    format!("fn {}({})", node.name(), params.join(", "))
}

fn node_from_fn(scrubber: &SecretScrubber, node: &FnNode) -> IndexNode {
    let signature = fn_signature(node);
    let signature_scrubbed = scrubber.scrub(&signature).text;
    let embedding_scrubbed = scrubber.scrub(&node.embedding).text;
    let desc = scrubber.scrub(&node.desc).text;
    let desc_origin = if node.desc.is_empty() {
        "generated"
    } else {
        "authored"
    };
    let hash = value_hash(&codex_proto::DataValue::Str(signature));
    // Index text: the embedding (name + @desc + params); preview: the signature.
    let value_text = text_for(&embedding_scrubbed, false, false, false);
    let preview = cap_preview(&signature_scrubbed);
    IndexNode {
        cell_path: node.id.clone(),
        tier: 2,
        kind: "routine".to_string(),
        value_preview: preview,
        value_type: "Fn".to_string(),
        source: node.source.clone(),
        hash,
        desc,
        desc_origin: desc_origin.to_string(),
        ops: vec!["call".to_string()],
        secret: false,
        value_text,
    }
}
