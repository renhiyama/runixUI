//! # Runix Layout
//!
//! Bridges the `runix-core` widget tree to **Taffy** for Flexbox/Grid
//! layout computation. Produces absolute `LayoutRect` values for each node.

use std::collections::HashMap;

use runix_core::{LayoutRect, NodeTree, WidgetId};
use taffy::prelude::*;

/// Maps the `runix-core` widget tree into Taffy and computes layout.
pub struct LayoutEngine {
    taffy: TaffyTree<WidgetId>,
    /// runix WidgetId → taffy NodeId
    id_map: HashMap<WidgetId, taffy::NodeId>,
}

impl LayoutEngine {
    pub fn new() -> Self {
        Self {
            taffy: TaffyTree::new(),
            id_map: HashMap::new(),
        }
    }

    /// Synchronize the full `NodeTree` into Taffy.
    ///
    /// This does a full rebuild for simplicity. For incremental updates,
    /// only dirty nodes would be synced (future optimization).
    pub fn sync_tree(&mut self, tree: &NodeTree) {
        // Clear previous state
        self.taffy = TaffyTree::new();
        self.id_map.clear();

        let Some(root_id) = tree.root() else {
            return;
        };

        // First pass: create all taffy nodes
        for &widget_id in &tree.dfs_order() {
            if let Some(node) = tree.get(widget_id) {
                let style = node.widget.layout_style();
                let taffy_node = self
                    .taffy
                    .new_leaf_with_context(style, widget_id)
                    .expect("Failed to create taffy node");
                self.id_map.insert(widget_id, taffy_node);
            }
        }

        // Second pass: wire up parent-child relationships
        for &widget_id in &tree.dfs_order() {
            if let Some(node) = tree.get(widget_id) {
                if !node.children.is_empty() {
                    let taffy_parent = self.id_map[&widget_id];
                    let taffy_children: Vec<taffy::NodeId> = node
                        .children
                        .iter()
                        .filter_map(|cid| self.id_map.get(cid).copied())
                        .collect();
                    self.taffy
                        .set_children(taffy_parent, &taffy_children)
                        .expect("Failed to set taffy children");
                }
            }
        }

        let _ = root_id; // root_id used implicitly via dfs_order
    }

    /// Compute layout for the given available space.
    pub fn compute(&mut self, tree: &NodeTree, available_width: f32, available_height: f32) {
        let Some(root_id) = tree.root() else {
            return;
        };
        let Some(&taffy_root) = self.id_map.get(&root_id) else {
            return;
        };

        let available_space = taffy::Size {
            width: AvailableSpace::Definite(available_width),
            height: AvailableSpace::Definite(available_height),
        };

        // Use compute_layout_with_measure for leaf text measurement
        self.taffy
            .compute_layout_with_measure(
                taffy_root,
                available_space,
                |known_dimensions, available_space, _node_id, node_context, _style| {
                    // Default measure for leaf nodes that have text content
                    if let Some(_widget_id) = node_context {
                        // For now, return known dimensions or a default size.
                        // The counter example uses fixed-size widgets, so this is fine.
                        let width = known_dimensions
                            .width
                            .unwrap_or_else(|| match available_space.width {
                                AvailableSpace::Definite(w) => w,
                                _ => 200.0,
                            });
                        let height = known_dimensions.height.unwrap_or(40.0);
                        taffy::Size { width, height }
                    } else {
                        taffy::Size {
                            width: known_dimensions.width.unwrap_or(0.0),
                            height: known_dimensions.height.unwrap_or(0.0),
                        }
                    }
                },
            )
            .expect("Failed to compute layout");
    }

    /// Write computed absolute positions back into the `NodeTree`.
    pub fn write_layout_results(&self, tree: &mut NodeTree) {
        let Some(root_id) = tree.root() else {
            return;
        };
        self.write_layout_recursive(tree, root_id, 0.0, 0.0);
    }

    fn write_layout_recursive(
        &self,
        tree: &mut NodeTree,
        widget_id: WidgetId,
        parent_x: f64,
        parent_y: f64,
    ) {
        let Some(&taffy_node) = self.id_map.get(&widget_id) else {
            return;
        };
        let taffy_layout = self.taffy.layout(taffy_node).expect("Missing layout");

        let abs_x = parent_x + taffy_layout.location.x as f64;
        let abs_y = parent_y + taffy_layout.location.y as f64;
        let width = taffy_layout.size.width as f64;
        let height = taffy_layout.size.height as f64;

        // Get children before mutable borrow
        let children: Vec<WidgetId> = tree
            .get(widget_id)
            .map(|n| n.children.clone())
            .unwrap_or_default();

        if let Some(node) = tree.get_mut(widget_id) {
            node.layout_rect = LayoutRect::new(abs_x, abs_y, width, height);
        }

        for child_id in children {
            self.write_layout_recursive(tree, child_id, abs_x, abs_y);
        }
    }

    /// Convenience method: sync + compute + write back in one call.
    pub fn layout(
        &mut self,
        tree: &mut NodeTree,
        available_width: f32,
        available_height: f32,
    ) {
        self.sync_tree(tree);
        self.compute(tree, available_width, available_height);
        self.write_layout_results(tree);
    }
}

impl Default for LayoutEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runix_core::{EventCtx, PaintCtx, Widget};
    use runix_core::widget::Event;

    struct FlexChild {
        style: taffy::Style,
    }

    impl Widget for FlexChild {
        fn paint(&self, _ctx: &mut PaintCtx) {}
        fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
            false
        }
        fn layout_style(&self) -> taffy::Style {
            self.style.clone()
        }
    }

    #[test]
    fn test_basic_layout() {
        let mut tree = NodeTree::new();

        // Root: column container, 400x300
        let root = tree.add(Box::new(FlexChild {
            style: taffy::Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
        }));

        // Child: 400x100
        let child = tree.add(Box::new(FlexChild {
            style: taffy::Style {
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(100.0),
                },
                ..Default::default()
            },
        }));

        tree.set_root(root);
        tree.set_children(root, &[child]);

        let mut engine = LayoutEngine::new();
        engine.layout(&mut tree, 400.0, 300.0);

        let root_rect = tree.get(root).unwrap().layout_rect;
        assert_eq!(root_rect.width, 400.0);
        assert_eq!(root_rect.height, 300.0);

        let child_rect = tree.get(child).unwrap().layout_rect;
        assert_eq!(child_rect.width, 400.0);
        assert_eq!(child_rect.height, 100.0);
        assert_eq!(child_rect.x, 0.0);
        assert_eq!(child_rect.y, 0.0);
    }
}
