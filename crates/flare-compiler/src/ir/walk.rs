use crate::ir::*;

pub fn walk_nodes<F>(nodes: &[IRNode], f: &mut F)
where
	F: FnMut(&IRNode),
{
	for node in nodes {
		f(node);
		match node {
			IRNode::Element(n) => walk_nodes(&n.children, f),
			IRNode::Component(n) => walk_nodes(&n.children, f),
			IRNode::Fragment(n) => walk_nodes(&n.children, f),
			IRNode::BlockIf(n) => {
				walk_nodes(&n.consequent, f);
				walk_nodes(&n.alternate, f);
			}
			IRNode::BlockEach(n) => walk_nodes(&n.body, f),
			IRNode::BlockAwait(n) => {
				walk_nodes(&n.pending, f);
				walk_nodes(&n.then_body, f);
				walk_nodes(&n.catch_body, f);
			}
			IRNode::BlockWhile(n) => walk_nodes(&n.body, f),
			IRNode::BlockSwitch(n) => {
				for c in &n.cases {
					walk_nodes(&c.body, f);
				}
			}
			IRNode::Slot(n) => walk_nodes(&n.fallback, f),
			_ => {}
		}
	}
}

pub fn walk_nodes_mut<F>(nodes: &mut [IRNode], f: &mut F)
where
	F: FnMut(&mut IRNode),
{
	for node in nodes.iter_mut() {
		f(node);
		match node {
			IRNode::Element(n) => walk_nodes_mut(&mut n.children, f),
			IRNode::Component(n) => walk_nodes_mut(&mut n.children, f),
			IRNode::Fragment(n) => walk_nodes_mut(&mut n.children, f),
			IRNode::BlockIf(n) => {
				walk_nodes_mut(&mut n.consequent, f);
				walk_nodes_mut(&mut n.alternate, f);
			}
			IRNode::BlockEach(n) => walk_nodes_mut(&mut n.body, f),
			IRNode::BlockAwait(n) => {
				walk_nodes_mut(&mut n.pending, f);
				walk_nodes_mut(&mut n.then_body, f);
				walk_nodes_mut(&mut n.catch_body, f);
			}
			IRNode::BlockWhile(n) => walk_nodes_mut(&mut n.body, f),
			IRNode::BlockSwitch(n) => {
				for c in &mut n.cases {
					walk_nodes_mut(&mut c.body, f);
				}
			}
			IRNode::Slot(n) => walk_nodes_mut(&mut n.fallback, f),
			_ => {}
		}
	}
}

pub fn flatten_nodes<'a>(nodes: &'a [IRNode], acc: &mut Vec<&'a IRNode>) {
	for node in nodes {
		acc.push(node);
		match node {
			IRNode::Element(n) => flatten_nodes(&n.children, acc),
			IRNode::Component(n) => flatten_nodes(&n.children, acc),
			IRNode::Fragment(n) => flatten_nodes(&n.children, acc),
			IRNode::BlockIf(n) => {
				flatten_nodes(&n.consequent, acc);
				flatten_nodes(&n.alternate, acc);
			}
			IRNode::BlockEach(n) => flatten_nodes(&n.body, acc),
			IRNode::BlockAwait(n) => {
				flatten_nodes(&n.pending, acc);
				flatten_nodes(&n.then_body, acc);
				flatten_nodes(&n.catch_body, acc);
			}
			IRNode::BlockWhile(n) => flatten_nodes(&n.body, acc),
			IRNode::BlockSwitch(n) => {
				for c in &n.cases {
					flatten_nodes(&c.body, acc);
				}
			}
			IRNode::Slot(n) => flatten_nodes(&n.fallback, acc),
			_ => {}
		}
	}
}

impl IRNode {
	pub fn id(&self) -> types::NodeId {
		match self {
			IRNode::Element(n) => n.id,
			IRNode::Text(n) => n.id,
			IRNode::ReactiveText(n) => n.id,
			IRNode::UnsafeHtml(n) => n.id,
			IRNode::Component(n) => n.id,
			IRNode::Slot(n) => n.id,
			IRNode::BlockIf(n) => n.id,
			IRNode::BlockEach(n) => n.id,
			IRNode::BlockAwait(n) => n.id,
			IRNode::BlockWhile(n) => n.id,
			IRNode::BlockSwitch(n) => n.id,
			IRNode::Fragment(n) => n.id,
		}
	}
}
