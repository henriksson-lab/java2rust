// Red-black node topology shared by checked HashMap bins and TreeMap.
type JavaCheckedMapLink = Option<usize>;

#[derive(Clone, Copy, Default)]
struct JavaCheckedMapTreeLinks {
    parent: JavaCheckedMapLink,
    left: JavaCheckedMapLink,
    right: JavaCheckedMapLink,
    red: bool,
}

#[derive(Default)]
struct JavaCheckedMapTree {
    root: JavaCheckedMapLink,
    nodes: std::collections::HashMap<usize, JavaCheckedMapTreeLinks>,
}

impl JavaCheckedMapTree {
    fn links(&self, node: usize) -> JavaCheckedMapTreeLinks {
        self.nodes[&node]
    }

    fn edit(&mut self, node: usize) -> &mut JavaCheckedMapTreeLinks {
        self.nodes
            .get_mut(&node)
            .expect("live checked HashMap tree entry")
    }

    fn child(&self, node: usize, left: bool) -> JavaCheckedMapLink {
        let links = self.links(node);
        if left { links.left } else { links.right }
    }

    fn set_child(&mut self, node: usize, left: bool, child: JavaCheckedMapLink) {
        let links = self.edit(node);
        if left {
            links.left = child;
        } else {
            links.right = child;
        }
    }

    fn is_red(&self, node: JavaCheckedMapLink) -> bool {
        node.is_some_and(|node| self.links(node).red)
    }

    fn rotate(&mut self, pivot: usize, left: bool) {
        let child = self
            .child(pivot, !left)
            .expect("checked HashMap rotation child");
        let moved = self.child(child, left);
        let parent = self.links(pivot).parent;
        self.set_child(pivot, !left, moved);
        self.set_child(child, left, Some(pivot));
        if let Some(moved) = moved {
            self.edit(moved).parent = Some(pivot);
        }
        self.edit(pivot).parent = Some(child);
        self.edit(child).parent = parent;
        if let Some(parent) = parent {
            let from_left = self.child(parent, true) == Some(pivot);
            self.set_child(parent, from_left, Some(child));
        } else {
            self.root = Some(child);
        }
    }

    fn insert(&mut self, added: usize, parent: JavaCheckedMapLink, left: bool) {
        self.nodes.insert(
            added,
            JavaCheckedMapTreeLinks {
                parent,
                red: parent.is_some(),
                ..Default::default()
            },
        );
        let Some(parent) = parent else {
            self.root = Some(added);
            return;
        };
        self.set_child(parent, left, Some(added));

        let mut node = added;
        while let Some(parent) = self
            .links(node)
            .parent
            .filter(|parent| self.links(*parent).red)
        {
            let grand = self
                .links(parent)
                .parent
                .expect("red checked HashMap parent has a grandparent");
            let parent_left = self.child(grand, true) == Some(parent);
            let uncle = self.child(grand, !parent_left);
            if let Some(uncle) = uncle.filter(|uncle| self.is_red(Some(*uncle))) {
                self.edit(parent).red = false;
                self.edit(uncle).red = false;
                self.edit(grand).red = true;
                node = grand;
                continue;
            }

            let promoted = if (self.child(parent, true) == Some(node)) == parent_left {
                parent
            } else {
                self.rotate(parent, parent_left);
                node
            };
            self.edit(promoted).red = false;
            self.edit(grand).red = true;
            self.rotate(grand, !parent_left);
            break;
        }
        self.edit(self.root.expect("checked HashMap tree root")).red = false;
    }

    fn transplant(&mut self, from: usize, to: JavaCheckedMapLink) {
        let parent = self.links(from).parent;
        if let Some(parent) = parent {
            let left = self.child(parent, true) == Some(from);
            self.set_child(parent, left, to);
        } else {
            self.root = to;
        }
        if let Some(to) = to {
            self.edit(to).parent = parent;
        }
    }

    fn remove_node(&mut self, removed: usize) {
        let old = self.links(removed);
        let sibling_direction = old.parent.map(|parent| self.child(parent, true) == Some(removed));
        let (replacement, parent, left, changed_red) = match (old.left, old.right) {
            (Some(left), Some(right)) => {
                let mut successor = right;
                while let Some(next) = self.child(successor, true) {
                    successor = next;
                }
                let successor_links = self.links(successor);
                let replacement = successor_links.right;
                let (parent, left_hole) = if successor == right {
                    (Some(successor), false)
                } else {
                    self.transplant(successor, replacement);
                    self.edit(successor).right = Some(right);
                    self.edit(right).parent = Some(successor);
                    (successor_links.parent, true)
                };
                self.transplant(removed, Some(successor));
                self.edit(successor).left = Some(left);
                self.edit(left).parent = Some(successor);
                self.edit(successor).red = old.red;
                (replacement, parent, left_hole, successor_links.red)
            }
            (left, right) => {
                let replacement = left.or(right);
                self.transplant(removed, replacement);
                (replacement, old.parent, sibling_direction.unwrap_or(false), old.red)
            }
        };
        self.nodes.remove(&removed);
        if !changed_red {
            self.repair_removed_black(replacement, parent, left);
        }
    }

    fn repair_removed_black(&mut self, mut node: JavaCheckedMapLink, mut parent: JavaCheckedMapLink, mut left: bool) {
        while node != self.root && !self.is_red(node) {
            let pivot = parent.expect("non-root black deficit has a parent");
            let mut sibling = self.child(pivot, !left).expect("black deficit has a sibling");
            if self.is_red(Some(sibling)) {
                self.edit(sibling).red = false;
                self.edit(pivot).red = true;
                self.rotate(pivot, left);
                sibling = self.child(pivot, !left).expect("rotated deficit has a sibling");
            }
            let near = self.child(sibling, left);
            let far = self.child(sibling, !left);
            if !self.is_red(near) && !self.is_red(far) {
                self.edit(sibling).red = true;
                node = Some(pivot);
                parent = self.links(pivot).parent;
                left = parent.is_some_and(|parent| self.child(parent, true) == node);
                continue;
            }
            if !self.is_red(far) {
                self.edit(near.expect("red child next to the deficit")).red = false;
                self.edit(sibling).red = true;
                self.rotate(sibling, !left);
                sibling = self.child(pivot, !left).expect("promotion produced a sibling");
            }
            self.edit(sibling).red = self.links(pivot).red;
            self.edit(pivot).red = false;
            if let Some(far) = self.child(sibling, !left) {
                self.edit(far).red = false;
            }
            self.rotate(pivot, left);
            return;
        }
        if let Some(node) = node {
            self.edit(node).red = false;
        }
    }
}
