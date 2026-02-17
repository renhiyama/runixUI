use crate::id::WidgetId;
use bitflags::bitflags;

bitflags! {
    /// Dirty flags that track what needs to be recomputed for a node.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DirtyFlags: u8 {
        /// The node's layout style changed — needs Taffy re-sync.
        const LAYOUT  = 0b0001;
        /// The node's visual appearance changed — needs repaint.
        const PAINT   = 0b0010;
        /// At least one descendant is dirty — used for pruning traversals.
        const SUBTREE = 0b0100;
        /// Everything is dirty (initial state).
        const ALL     = Self::LAYOUT.bits() | Self::PAINT.bits() | Self::SUBTREE.bits();
    }
}

/// An absolute bounding rectangle produced by the layout pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LayoutRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Check if a point (px, py) falls inside this rectangle.
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x
            && px <= self.x + self.width
            && py >= self.y
            && py <= self.y + self.height
    }

    /// Convert to a `kurbo::Rect`.
    pub fn to_kurbo(&self) -> kurbo::Rect {
        kurbo::Rect::new(self.x, self.y, self.x + self.width, self.y + self.height)
    }
}

/// A single node in the retained widget tree.
pub struct Node {
    /// Unique identifier.
    pub id: WidgetId,
    /// The polymorphic widget stored in this node.
    pub widget: Box<dyn crate::Widget>,
    /// Parent node (None for root).
    pub parent: Option<WidgetId>,
    /// Ordered child IDs.
    pub children: Vec<WidgetId>,
    /// Dirty flags for incremental updates.
    pub dirty: DirtyFlags,
    /// Cached absolute layout rectangle (filled after layout pass).
    pub layout_rect: LayoutRect,
}

impl Node {
    pub fn new(widget: Box<dyn crate::Widget>) -> Self {
        Self {
            id: WidgetId::next(),
            widget,
            parent: None,
            children: Vec::new(),
            dirty: DirtyFlags::ALL,
            layout_rect: LayoutRect::default(),
        }
    }
}
