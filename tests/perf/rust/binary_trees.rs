//! Complete binary trees built, counted, and freed, an allocation per node.

use std::ffi::c_int;

struct Node {
    children: Option<(Box<Node>, Box<Node>)>,
}

impl Node {
    fn build(depth: i32) -> Box<Node> {
        let children = (depth > 0).then(|| (Node::build(depth - 1), Node::build(depth - 1)));
        Box::new(Node { children })
    }

    fn count(&self) -> i64 {
        match &self.children {
            Some((left, right)) => 1 + left.count() + right.count(),
            None => 1,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(max_depth: c_int) -> f64 {
    let mut total = Node::build(max_depth + 1).count();
    let long_lived = Node::build(max_depth);
    for depth in (4..=max_depth).step_by(2) {
        let iterations = 1 << (max_depth - depth + 4);
        total += (0..iterations)
            .map(|_| Node::build(depth).count())
            .sum::<i64>();
    }
    total += long_lived.count();
    total as f64
}
