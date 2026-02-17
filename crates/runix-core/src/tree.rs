use std::collections::HashMap;

use crate::id::WidgetId;
use crate::node::{DirtyFlags, Node};
use crate::Widget;

/// Arena-based widget tree.
///
/// Nodes are stored in a `HashMap` keyed by `WidgetId`. The root node
/// is set explicitly and acts as the entry point for layout / paint / event traversal.
pub struct NodeTree {
    nodes: HashMap<WidgetId, Node>,
    root: Option<WidgetId>,
}

impl NodeTree {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            root: None,
        }
    }

    /// Insert a new widget and return its assigned `WidgetId`.
    pub fn add(&mut self, widget: Box<dyn Widget>) -> WidgetId {
        let node = Node::new(widget);
        let id = node.id;
        self.nodes.insert(id, node);
        id
    }

    /// Set the root widget of the tree.
    pub fn set_root(&mut self, id: WidgetId) {
        self.root = Some(id);
    }

    /// Get the root `WidgetId`.
    pub fn root(&self) -> Option<WidgetId> {
        self.root
    }

    /// Set the children of `parent`. Updates back-pointers and marks dirty.
    pub fn set_children(&mut self, parent: WidgetId, children: &[WidgetId]) {
        // Clear old parent links
        if let Some(parent_node) = self.nodes.get(&parent) {
            let old_children: Vec<WidgetId> = parent_node.children.clone();
            for &child_id in &old_children {
                if let Some(child) = self.nodes.get_mut(&child_id) {
                    child.parent = None;
                }
            }
        }

        // Set new children
        if let Some(parent_node) = self.nodes.get_mut(&parent) {
            parent_node.children = children.to_vec();
        }

        // Set parent back-pointers
        for &child_id in children {
            if let Some(child) = self.nodes.get_mut(&child_id) {
                child.parent = Some(parent);
            }
        }

        self.mark_dirty(parent, DirtyFlags::LAYOUT);
    }

    /// Mark a node with the given dirty flags, and propagate `SUBTREE` up.
    pub fn mark_dirty(&mut self, id: WidgetId, flags: DirtyFlags) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.dirty |= flags;
            let parent = node.parent;
            // Propagate SUBTREE upward
            if let Some(parent_id) = parent {
                self.propagate_subtree_dirty(parent_id);
            }
        }
    }

    fn propagate_subtree_dirty(&mut self, id: WidgetId) {
        if let Some(node) = self.nodes.get_mut(&id) {
            if node.dirty.contains(DirtyFlags::SUBTREE) {
                return; // Already marked
            }
            node.dirty |= DirtyFlags::SUBTREE;
            let parent = node.parent;
            if let Some(parent_id) = parent {
                self.propagate_subtree_dirty(parent_id);
            }
        }
    }

    /// Clear all dirty flags on every node.
    pub fn clear_all_dirty(&mut self) {
        for node in self.nodes.values_mut() {
            node.dirty = DirtyFlags::empty();
        }
    }

    /// Get an immutable reference to a node.
    pub fn get(&self, id: WidgetId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// Get a mutable reference to a node.
    pub fn get_mut(&mut self, id: WidgetId) -> Option<&mut Node> {
        self.nodes.get_mut(&id)
    }

    /// Return all node IDs in depth-first order starting from root.
    pub fn dfs_order(&self) -> Vec<WidgetId> {
        let mut order = Vec::new();
        if let Some(root) = self.root {
            self.dfs_recurse(root, &mut order);
        }
        order
    }

    fn dfs_recurse(&self, id: WidgetId, order: &mut Vec<WidgetId>) {
        order.push(id);
        if let Some(node) = self.nodes.get(&id) {
            for &child_id in &node.children {
                self.dfs_recurse(child_id, order);
            }
        }
    }

    /// Check if any node is dirty.
    pub fn is_dirty(&self) -> bool {
        self.nodes.values().any(|n| !n.dirty.is_empty())
    }

    /// Total number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

impl Default for NodeTree {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{EventCtx, PaintCtx};
    use crate::widget::Event;

    /// A minimal test widget.
    struct TestWidget;

    impl Widget for TestWidget {
        fn paint(&self, _ctx: &mut PaintCtx) {}
        fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
            false
        }
        fn layout_style(&self) -> taffy::Style {
            taffy::Style::default()
        }
    }

    #[test]
    fn test_add_and_root() {
        let mut tree = NodeTree::new();
        let id = tree.add(Box::new(TestWidget));
        tree.set_root(id);
        assert_eq!(tree.root(), Some(id));
        assert_eq!(tree.len(), 1);
    }

    #[test]
    fn test_set_children_and_parent() {
        let mut tree = NodeTree::new();
        let parent = tree.add(Box::new(TestWidget));
        let child1 = tree.add(Box::new(TestWidget));
        let child2 = tree.add(Box::new(TestWidget));
        tree.set_root(parent);
        tree.set_children(parent, &[child1, child2]);

        assert_eq!(tree.get(parent).unwrap().children.len(), 2);
        assert_eq!(tree.get(child1).unwrap().parent, Some(parent));
        assert_eq!(tree.get(child2).unwrap().parent, Some(parent));
    }

    #[test]
    fn test_dirty_propagation() {
        let mut tree = NodeTree::new();
        let root = tree.add(Box::new(TestWidget));
        let child = tree.add(Box::new(TestWidget));
        tree.set_root(root);
        tree.set_children(root, &[child]);
        tree.clear_all_dirty();

        // Mark child dirty for paint
        tree.mark_dirty(child, DirtyFlags::PAINT);

        // Child should have PAINT
        assert!(tree.get(child).unwrap().dirty.contains(DirtyFlags::PAINT));
        // Root should have SUBTREE
        assert!(tree.get(root).unwrap().dirty.contains(DirtyFlags::SUBTREE));
    }

    #[test]
    fn test_dfs_order() {
        let mut tree = NodeTree::new();
        let root = tree.add(Box::new(TestWidget));
        let a = tree.add(Box::new(TestWidget));
        let b = tree.add(Box::new(TestWidget));
        let a1 = tree.add(Box::new(TestWidget));
        tree.set_root(root);
        tree.set_children(root, &[a, b]);
        tree.set_children(a, &[a1]);

        let order = tree.dfs_order();
        assert_eq!(order, vec![root, a, a1, b]);
    }
}
