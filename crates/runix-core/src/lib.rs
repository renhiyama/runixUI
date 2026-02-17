//! # Runix Core
//!
//! Core widget tree, state management, and dirty-flag propagation
//! for the Runix UI Framework.

mod context;
mod id;
pub mod node;
mod tree;
pub mod widget;

pub use context::{EventCtx, PaintCtx};
pub use id::WidgetId;
pub use node::{DirtyFlags, LayoutRect, Node};
pub use tree::NodeTree;
pub use widget::{Event, Widget};

