use crate::ir::*;

#[derive(Debug, Default)]
pub struct ScanResult {
	pub has_if: bool,
	pub has_each: bool,
	pub has_await: bool,
	pub has_island: bool,
	pub has_spread: bool,
	pub has_events: bool,
	pub hoisted_nodes: Vec<HoistedNode>,
}

#[derive(Debug)]
pub struct HoistedNode {
	pub id: NodeId,
	pub tag: String,
	pub attrs: Vec<Attribute>,
	pub children: Vec<IRNode>,
	pub is_static: bool,
}

pub fn scan(nodes: &[IRNode]) -> ScanResult {
	let mut result = ScanResult::default();

	let mut all_nodes = Vec::new();
	walk::flatten_nodes(nodes, &mut all_nodes);

	for node in &all_nodes {
		if let IRNode::Element(el) = node {
			if el.is_static {
				result.hoisted_nodes.push(HoistedNode {
					id: el.id,
					tag: el.tag.clone(),
					attrs: el.attrs.clone(),
					children: el.children.clone(),
					is_static: true,
				});
			}
			for a in &el.attrs {
				if matches!(a.value, AttrValue::Spread(_)) {
					result.has_spread = true;
				}
				if matches!(a.value, AttrValue::Event { .. }) {
					result.has_events = true;
				}
			}
		}
	}

	walk::walk_nodes(nodes, &mut |n| match n {
		IRNode::BlockIf(_) | IRNode::BlockWhile(_) | IRNode::BlockSwitch(_) => {
			result.has_if = true;
		}
		IRNode::BlockEach(_) => result.has_each = true,
		IRNode::BlockAwait(_) => result.has_await = true,
		IRNode::Component(c) if c.client_directive.is_some() => result.has_island = true,
		_ => {}
	});

	result
}
