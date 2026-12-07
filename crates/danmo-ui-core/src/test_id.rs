//! Stable identifiers for UI tests and automation.

use egui::Id;

/// A stable, namespaced id for a widget or region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TestId(&'static str);

impl TestId {
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// egui id suitable for `Ui::push_id` or `Response::id`.
    pub fn id(self) -> Id {
        Id::unique(("danmo-ui-test-id", self.0))
    }
}

impl From<TestId> for Id {
    fn from(value: TestId) -> Self {
        value.id()
    }
}

impl std::fmt::Display for TestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// Convenience constructor.
pub const fn test_id(id: &'static str) -> TestId {
    TestId::new(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_namespaced() {
        assert_eq!(test_id("save").id(), test_id("save").id());
        assert_ne!(test_id("save").id(), test_id("open").id());
        assert_ne!(test_id("save").id(), Id::unique("save"));
    }
}
