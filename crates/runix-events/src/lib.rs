//! # Runix Events
//!
//! Hit-testing engine and event dispatcher for the Runix UI Framework.
//! Resolves raw pointer coordinates to target widgets using layout rects.

use runix_core::{EventCtx, NodeTree, WidgetId};

/// Re-export the event type from core.
pub use runix_core::widget::Event;

/// Determines which widget is hit by a pointer at `(x, y)`.
///
/// Walks the tree in reverse DFS order (back-to-front in paint order,
/// meaning the front-most / deepest widget is checked first).
pub struct HitTester;

impl HitTester {
    /// Find the deepest widget whose `LayoutRect` contains `(x, y)`.
    ///
    /// Returns `None` if the point is outside all widgets.
    pub fn hit_test(tree: &NodeTree, x: f64, y: f64) -> Option<WidgetId> {
        let order = tree.dfs_order();

        // Iterate in reverse so that children (painted on top) are hit first.
        for &widget_id in order.iter().rev() {
            if let Some(node) = tree.get(widget_id) {
                if node.layout_rect.contains(x, y) {
                    return Some(widget_id);
                }
            }
        }

        None
    }
}

/// Dispatches an event to the target widget and handles bubbling.
#[derive(Default)]
pub struct EventDispatcher {
    last_hovered: Option<runix_core::WidgetId>,
}

impl EventDispatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Dispatch an event: hit-test to find target, call `widget.event()`,
    /// and bubble upward if not consumed.
    ///
    /// Returns the list of `WidgetId`s that need repaint/relayout.
    pub fn dispatch(&mut self, tree: &mut NodeTree, event: &Event) -> Vec<WidgetId> {
        let coords = match event {
            Event::PointerDown { x, y } => Some((*x, *y)),
            Event::PointerUp { x, y } => Some((*x, *y)),
            Event::PointerMove { x, y } => Some((*x, *y)),
            Event::MouseWheel { x, y, .. } => Some((*x, *y)),
            Event::PointerLeave => None,
        };

        let target = if let Some((x, y)) = coords {
            HitTester::hit_test(tree, x, y)
        } else {
            None
        };

        let mut dirty_ids = Vec::new();

        // Handle PointerLeave if target changed
        if let Event::PointerMove { .. } = event {
            if target != self.last_hovered {
                if let Some(old_id) = self.last_hovered {
                    let mut leave_ctx = EventCtx::new(old_id, tree.get(old_id).map(|n| n.layout_rect).unwrap_or_default());
                    if let Some(node) = tree.get_mut(old_id) {
                        node.widget.event(&mut leave_ctx, &Event::PointerLeave);
                        if leave_ctx.request_paint || leave_ctx.request_layout {
                            dirty_ids.push(old_id);
                        }
                    }
                }
                self.last_hovered = target;
            }
        }

        let Some(actual_target) = target else {
            // Apply dirty flags from leave if any
            for &id in &dirty_ids {
                tree.mark_dirty(id, runix_core::DirtyFlags::PAINT);
            }
            return dirty_ids;
        };

        // Build the ancestor chain for bubbling: [target, parent, grandparent, ...]
        let mut chain = Vec::new();
        let mut current = Some(actual_target);
        while let Some(id) = current {
            chain.push(id);
            current = tree.get(id).and_then(|n| n.parent);
        }

        for &widget_id in &chain {
            let rect = tree.get(widget_id).map(|n| n.layout_rect).unwrap_or_default();
            let mut ctx = EventCtx::new(widget_id, rect);

            let node = tree.get_mut(widget_id).expect("Node in chain must exist");
            let consumed = node.widget.event(&mut ctx, event);

            if ctx.request_paint || ctx.request_layout {
                dirty_ids.push(widget_id);
            }

            if consumed {
                break; // Event consumed, stop bubbling
            }
        }

        // Apply dirty flags
        for &id in &dirty_ids {
            tree.mark_dirty(
                id,
                runix_core::DirtyFlags::PAINT | runix_core::DirtyFlags::LAYOUT,
            );
        }

        dirty_ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runix_core::{LayoutRect, NodeTree, PaintCtx, Widget};

    struct HitWidget;

    impl Widget for HitWidget {
        fn paint(&self, _ctx: &mut PaintCtx) {}
        fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
            false
        }
        fn layout_style(&self) -> taffy::Style {
            taffy::Style::default()
        }
    }

    #[test]
    fn test_hit_test_basic() {
        let mut tree = NodeTree::new();
        let root = tree.add(Box::new(HitWidget));
        tree.set_root(root);

        // Manually set layout rect
        tree.get_mut(root).unwrap().layout_rect = LayoutRect::new(0.0, 0.0, 100.0, 100.0);

        assert_eq!(HitTester::hit_test(&tree, 50.0, 50.0), Some(root));
        assert_eq!(HitTester::hit_test(&tree, 150.0, 150.0), None);
    }

    #[test]
    fn test_hit_test_child_on_top() {
        let mut tree = NodeTree::new();
        let root = tree.add(Box::new(HitWidget));
        let child = tree.add(Box::new(HitWidget));
        tree.set_root(root);
        tree.set_children(root, &[child]);

        tree.get_mut(root).unwrap().layout_rect = LayoutRect::new(0.0, 0.0, 200.0, 200.0);
        tree.get_mut(child).unwrap().layout_rect = LayoutRect::new(50.0, 50.0, 100.0, 100.0);

        // Point inside child → should hit child (front-most)
        assert_eq!(HitTester::hit_test(&tree, 75.0, 75.0), Some(child));

        // Point outside child but inside root → should hit root
        assert_eq!(HitTester::hit_test(&tree, 10.0, 10.0), Some(root));
    }
}
