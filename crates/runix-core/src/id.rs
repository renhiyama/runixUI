use std::sync::atomic::{AtomicU64, Ordering};

/// A lightweight, unique, `Copy`-able identifier for every widget node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(u64);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl WidgetId {
    /// Create a new unique `WidgetId`.
    pub fn next() -> Self {
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Return the raw numeric value (useful for debugging / taffy context).
    pub fn raw(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for WidgetId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Widget({})", self.0)
    }
}
