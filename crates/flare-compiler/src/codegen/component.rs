use super::buffer::CodeBuffer;
use super::emit::emit_nodes;
use crate::codegen::BuildTarget;
use crate::ir::*;

pub fn emit_component(
	comp: &ComponentNode,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	resumable: bool,
	parent_var: Option<&str>,
) {
	let has_children = !comp.children.is_empty();

	if target == BuildTarget::Client {
		if let Some(dir) = &comp.client_directive {
			let dir_str = match dir {
				ClientDirective::Load => "load",
				ClientDirective::Visible => "visible",
				ClientDirective::Idle => "idle",
				ClientDirective::Media(_) => "media",
			};
			let prefix = if let Some(pv) = parent_var {
				format!("{}.appendChild(", pv)
			} else {
				String::new()
			};
			let suffix = if parent_var.is_some() { "));" } else { ")," };
			if has_children {
				buf.line(format!(
					"{}hydrate({}, {{ client: {:?}, id: {:?}, props: {{",
					prefix, comp.name, dir_str, comp.name
				));
				buf.indent();
				emit_component_props(comp, buf);
				emit_children_prop(comp, buf, target, scoped_hash, resumable);
				buf.dedent();
				buf.line(format!("}}}}{}", suffix));
			} else {
				let props_str = comp.props.iter().map(format_prop_value).collect::<Vec<_>>().join(", ");
				buf.line(format!(
					"{}hydrate({}, {{ client: {:?}, id: {:?}, props: {{ {} }} }}{}",
					prefix, comp.name, dir_str, comp.name, props_str, suffix
				));
			}
			return;
		}
	} else if let Some(dir) = &comp.client_directive {
		let dir_str = match dir {
			ClientDirective::Load => "load",
			ClientDirective::Visible => "visible",
			ClientDirective::Idle => "idle",
			ClientDirective::Media(m) => m,
		};
		if has_children {
			let scope_attr = scoped_hash
				.map(|h| format!("'data-flare-scope': {:?}, ", h))
				.unwrap_or_default();
			buf.line(format!(
				"h('div', {{ {}'data-flare-island': {:?}, 'data-flare-client': {:?} }}, [",
				scope_attr, comp.name, dir_str
			));
			buf.indent();
			buf.line(format!("renderComponent({}, {{", comp.name));
			buf.indent();
			emit_component_props(comp, buf);
			emit_children_prop(comp, buf, target, scoped_hash, resumable);
			buf.dedent();
			buf.line("}),");
			buf.dedent();
			buf.line("]),");
		} else {
			let props_str = comp.props.iter().map(format_prop_value).collect::<Vec<_>>().join(", ");
			let scope_attr = scoped_hash
				.map(|h| format!("'data-flare-scope': {:?}, ", h))
				.unwrap_or_default();
			buf.line(format!(
				"h('div', {{ {}'data-flare-island': {:?}, 'data-flare-client': {:?} }}, [renderComponent({}, {{ {} }})]),",
				scope_attr, comp.name, dir_str, comp.name, props_str
			));
		}
		return;
	}

	if has_children {
		buf.line(format!("{}({{", comp.name));
		buf.indent();
		emit_component_props(comp, buf);
		emit_children_prop(comp, buf, target, scoped_hash, resumable);
		buf.dedent();
		buf.line("}),");
	} else {
		let props_str = comp.props.iter().map(format_prop_value).collect::<Vec<_>>().join(", ");
		buf.line(format!("{}({{ {} }}),", comp.name, props_str));
	}
}

fn format_prop_value(p: &PropAssignment) -> String {
	match &p.value {
		AttrValue::Static(val) => format!("{}: {:?}", p.name, val),
		AttrValue::Dynamic { expression, .. } => format!("{}: () => ({})", p.name, expression),
		AttrValue::Event { event, handler, .. } => format!("on{}: {}", crate::util::capitalize(event), handler),
		AttrValue::Spread(expr) => format!("...({})", expr),
	}
}

fn emit_component_props(comp: &ComponentNode, buf: &mut CodeBuffer) {
	for p in comp.props.iter().map(format_prop_value) {
		buf.line(format!("{},", p));
	}
}

fn emit_children_prop(
	comp: &ComponentNode,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	resumable: bool,
) {
	buf.line("children: [");
	buf.indent();
	emit_nodes(&comp.children, buf, target, scoped_hash, None, resumable);
	buf.dedent();
	buf.line("],");
}
