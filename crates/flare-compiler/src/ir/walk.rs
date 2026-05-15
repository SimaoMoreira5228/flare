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
			IRNode::Slot(n) => walk_nodes(&n.fallback, f),
			_ => {}
		}
	}
}

pub fn walk_expressions<F>(nodes: &[IRNode], f: &mut F)
where
	F: FnMut(&str),
{
	walk_nodes(nodes, &mut |node: &IRNode| match node {
		IRNode::ReactiveText(n) => f(&n.expression),
		IRNode::Element(n) => {
			for attr in &n.attrs {
				match &attr.value {
					AttrValue::Dynamic { expression, .. } => f(expression),
					AttrValue::Event { handler, .. } => f(handler),
					_ => {}
				}
			}
		}
		IRNode::BlockIf(n) => f(&n.condition),
		IRNode::BlockEach(n) => f(&n.iterable),
		_ => {}
	});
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
			IRNode::Component(n) => n.id,
			IRNode::Slot(n) => n.id,
			IRNode::BlockIf(n) => n.id,
			IRNode::BlockEach(n) => n.id,
			IRNode::Fragment(n) => n.id,
		}
	}

	pub fn walk_children(&self, f: &mut dyn FnMut(&[IRNode])) {
		match self {
			IRNode::Element(n) => f(&n.children),
			IRNode::Component(n) => f(&n.children),
			IRNode::Fragment(n) => f(&n.children),
			IRNode::BlockIf(n) => {
				f(&n.consequent);
				f(&n.alternate);
			}
			IRNode::BlockEach(n) => f(&n.body),
			IRNode::Slot(n) => f(&n.fallback),
			_ => {}
		}
	}
}
