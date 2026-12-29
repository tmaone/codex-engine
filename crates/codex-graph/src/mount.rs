//! [`Mount`] — a domain in the registry: its provider, or its absence (R1, §7.12).

use codex_proto::Cell;

use crate::resolver::Resolver;

/// One registered domain: a name and either a [`Resolver`] or the record that the domain has
/// no provider on this machine (R1).
#[derive(Debug)]
pub struct Mount {
    domain: String,
    /// The provider; `None` for an absent domain.
    resolver: Option<Box<dyn Resolver>>,
}

impl Mount {
    /// A domain mounted with a provider. The name is the resolver's own `domain()`.
    pub fn provider(resolver: Box<dyn Resolver>) -> Self {
        Self {
            domain: resolver.domain().to_string(),
            resolver: Some(resolver),
        }
    }

    /// A domain that exists in the registry but has no provider here (R1): it resolves to an
    /// absent node (`@status = "absent"`, `@managed_by = "none"`, kind null with the reason).
    pub fn absent(domain: impl Into<String>) -> Self {
        Self {
            domain: domain.into(),
            resolver: None,
        }
    }

    /// The domain name.
    pub fn domain(&self) -> &str {
        &self.domain
    }

    /// The provider, when there is one.
    pub fn resolver(&self) -> Option<&dyn Resolver> {
        self.resolver.as_deref()
    }

    /// Whether the domain has a provider here.
    pub fn is_provided(&self) -> bool {
        self.resolver.is_some()
    }

    /// Whether the domain has no provider here (R1 absence).
    pub fn is_absent(&self) -> bool {
        self.resolver.is_none()
    }

    /// The absent-domain node for `path` (R1): no kind, value null, `@status = "absent"`,
    /// `@managed_by = "none"`, the reason on `@kind` and `@desc`.
    ///
    /// A free function [`absent_cell`] does the work so the graph can build it without a
    /// `Mount` in hand.
    pub fn absent_cell(path: &codex_proto::CellPath) -> Cell {
        absent_cell(path)
    }
}

/// The node an absent domain resolves to (R1): it exists, it is not an error, and it says it
/// has no provider.
pub(crate) fn absent_cell(path: &codex_proto::CellPath) -> Cell {
    use codex_proto::{DataValue, Facet, NullReason};

    let mut cell = Cell::new_absent(path.clone());
    cell.set_facet(Facet::Value, DataValue::Null);
    cell.set_facet(Facet::Status, DataValue::Str("absent".to_string()));
    cell.set_facet(Facet::ManagedBy, DataValue::Str("none".to_string()));
    cell.set_facet(
        Facet::Desc,
        DataValue::Str(format!(
            "domain `{}` is absent on this machine: no provider is mounted (R1)",
            path.root
        )),
    );
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell.set_null_facet(
        Facet::Kind,
        NullReason::new(format!(
            "absent: domain `{}` has no provider on this machine (R1)",
            path.root
        )),
    );
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_mount_is_searchable_data() {
        let mount = Mount::absent("pkg");
        assert_eq!(mount.domain(), "pkg");
        assert!(mount.is_absent());
        assert!(!mount.is_provided());
        assert!(mount.resolver().is_none());
    }
}
