use super::buffer::CodeBuffer;
use super::emit::emit_nodes;
use crate::codegen::BuildTarget;
use crate::ir::*;

pub fn emit_block_if(
	b: &BlockIf,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
	resumable: bool,
) {
	if let Some(p) = parent_var
		&& target != BuildTarget::Server
	{
		let anchor = format!("__anchor_{}", b.id);
		buf.line(format!("const {} = document.createComment('if');", anchor));
		buf.line(format!("{}.appendChild({});", p, anchor));
		buf.line_with_span(format!("$if({}, () => ({}), () => [", p, b.condition), Some(b.span));
		buf.indent();
		emit_nodes(&b.consequent, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("], () => [");
		buf.indent();
		emit_nodes(&b.alternate, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line(format!("], {});", anchor));
	} else if target == BuildTarget::Server {
		buf.line_with_span(format!("$if(() => ({}), () => [", b.condition), Some(b.span));
		buf.indent();
		emit_nodes(&b.consequent, buf, target, scoped_hash, None, resumable);
		if !b.alternate.is_empty() {
			buf.dedent();
			buf.line("], () => [");
			buf.indent();
			emit_nodes(&b.alternate, buf, target, scoped_hash, None, resumable);
		}
		buf.dedent();
		buf.line("]),");
	} else {
		buf.line_with_span("(() => {", Some(b.span));
		buf.indent();
		buf.line("const _fragment = document.createDocumentFragment();");
		buf.line("const _anchor = document.createComment('if');");
		buf.line("_fragment.appendChild(_anchor);");
		buf.line(format!("$if(_fragment, () => ({}), () => [", b.condition));
		buf.indent();
		emit_nodes(&b.consequent, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("], () => [");
		buf.indent();
		emit_nodes(&b.alternate, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("], _anchor);");
		buf.line("return _fragment;");
		buf.dedent();
		buf.line("})(),");
	}
}

pub fn emit_block_each(
	e: &BlockEach,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
	resumable: bool,
) {
	let params = match &e.index_name {
		Some(idx) => format!("{}, {}", e.item_name, idx),
		None => e.item_name.clone(),
	};
	if let Some(p) = parent_var
		&& target != BuildTarget::Server
	{
		let anchor = format!("__anchor_{}", e.id);
		buf.line(format!("const {} = document.createComment('each');", anchor));
		buf.line(format!("{}.appendChild({});", p, anchor));
		if let Some(key) = &e.key_name {
			buf.line_with_span(
				format!(
					"$each({}, () => ({}), ({}) => ({}), ({}) => [",
					p, e.iterable, params, key, params
				),
				Some(e.span),
			);
		} else {
			buf.line_with_span(
				format!("$each({}, () => ({}), null, ({}) => [", p, e.iterable, params),
				Some(e.span),
			);
		}
		buf.indent();
		emit_nodes(&e.body, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line(format!("], {});", anchor));
	} else if target == BuildTarget::Server {
		if let Some(key) = &e.key_name {
			buf.line_with_span(
				format!("$each(() => ({}), ({}) => ({}), ({}) => [", e.iterable, params, key, params),
				Some(e.span),
			);
		} else {
			buf.line_with_span(format!("$each(() => ({}), null, ({}) => [", e.iterable, params), Some(e.span));
		}
		buf.indent();
		emit_nodes(&e.body, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("]),");
	} else {
		buf.line_with_span("(() => {", Some(e.span));
		buf.indent();
		buf.line("const _fragment = document.createDocumentFragment();");
		buf.line("const _anchor = document.createComment('each');");
		buf.line("_fragment.appendChild(_anchor);");
		if let Some(key) = &e.key_name {
			buf.line(format!(
				"$each(_fragment, () => ({}), ({}) => ({}), ({}) => [",
				e.iterable, params, key, params
			));
		} else {
			buf.line(format!("$each(_fragment, () => ({}), null, ({}) => [", e.iterable, params));
		}
		buf.indent();
		emit_nodes(&e.body, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("], _anchor);");
		buf.line("return _fragment;");
		buf.dedent();
		buf.line("})(),");
	}
}

pub fn emit_block_await(
	a: &BlockAwait,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
	resumable: bool,
) {
	let then_name = a.then_name.as_deref().unwrap_or("value").to_string();
	let catch_name = a.catch_name.as_deref().unwrap_or("error").to_string();
	if let Some(p) = parent_var
		&& target != BuildTarget::Server
	{
		let anchor = format!("__anchor_{}", a.id);
		buf.line(format!("const {} = document.createComment('await');", anchor));
		buf.line(format!("{}.appendChild({});", p, anchor));
		buf.line_with_span(format!("$await({}, () => ({}), () => [", p, a.expression), Some(a.span));
		buf.indent();
		emit_nodes(&a.pending, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		if !a.then_body.is_empty() {
			buf.line(format!("], ({}) => [", then_name));
			buf.indent();
			emit_nodes(&a.then_body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		if !a.catch_body.is_empty() {
			buf.line(format!("], ({}) => [", catch_name));
			buf.indent();
			emit_nodes(&a.catch_body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		buf.line(format!("], {});", anchor));
	} else if target == BuildTarget::Server {
		buf.line_with_span(format!("$await(() => ({}), () => [", a.expression), Some(a.span));
		buf.indent();
		emit_nodes(&a.pending, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		if !a.then_body.is_empty() {
			buf.line(format!("], ({}) => [", then_name));
			buf.indent();
			emit_nodes(&a.then_body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		if !a.catch_body.is_empty() {
			buf.line(format!("], ({}) => [", catch_name));
			buf.indent();
			emit_nodes(&a.catch_body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		buf.line("]),");
	} else {
		buf.line_with_span("(() => {", Some(a.span));
		buf.indent();
		buf.line("const _fragment = document.createDocumentFragment();");
		buf.line("const _anchor = document.createComment('await');");
		buf.line("_fragment.appendChild(_anchor);");
		buf.line(format!("$await(_fragment, () => ({}), () => [", a.expression));
		buf.indent();
		emit_nodes(&a.pending, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		if !a.then_body.is_empty() {
			buf.line(format!("], ({}) => [", then_name));
			buf.indent();
			emit_nodes(&a.then_body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		if !a.catch_body.is_empty() {
			buf.line(format!("], ({}) => [", catch_name));
			buf.indent();
			emit_nodes(&a.catch_body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		buf.line("], _anchor);");
		buf.line("return _fragment;");
		buf.dedent();
		buf.line("})(),");
	}
}

pub fn emit_block_while(
	w: &BlockWhile,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
	resumable: bool,
) {
	if let Some(p) = parent_var
		&& target != BuildTarget::Server
	{
		let anchor = format!("__anchor_{}", w.id);
		buf.line(format!("const {} = document.createComment('while');", anchor));
		buf.line(format!("{}.appendChild({});", p, anchor));
		buf.line_with_span(format!("$if({}, () => ({}), () => [", p, w.condition), Some(w.span));
		buf.indent();
		emit_nodes(&w.body, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line(format!("], () => [], {});", anchor));
	} else if target == BuildTarget::Server {
		buf.line_with_span(format!("$if(() => ({}), () => [", w.condition), Some(w.span));
		buf.indent();
		emit_nodes(&w.body, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("], () => []),");
	} else {
		buf.line_with_span("(() => {", Some(w.span));
		buf.indent();
		buf.line("const _fragment = document.createDocumentFragment();");
		buf.line("const _anchor = document.createComment('while');");
		buf.line("_fragment.appendChild(_anchor);");
		buf.line(format!("$if(_fragment, () => ({}), () => [", w.condition));
		buf.indent();
		emit_nodes(&w.body, buf, target, scoped_hash, None, resumable);
		buf.dedent();
		buf.line("], () => [], _anchor);");
		buf.line("return _fragment;");
		buf.dedent();
		buf.line("})(),");
	}
}

pub fn emit_block_switch(
	s: &BlockSwitch,
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
	resumable: bool,
) {
	let expr_var = format!("__switch_{}", s.id);
	if let Some(p) = parent_var
		&& target != BuildTarget::Server
	{
		let anchor = format!("__anchor_{}", s.id);
		buf.line(format!("const {} = document.createComment('switch');", anchor));
		buf.line(format!("{}.appendChild({});", p, anchor));
		buf.line(format!("const {} = ({});", expr_var, s.expression));

		for (i, case) in s.cases.iter().enumerate() {
			let condition = match &case.value {
				Some(v) => format!("{} === {}", expr_var, v),
				None => {
					if i == 0 {
						continue;
					}
					"true".to_string()
				}
			};
			if i == 0 {
				buf.line(format!("$if({}, () => ({}), () => [", p, condition));
			} else {
				buf.line(format!("], () => ({}), () => [", condition));
			}
			buf.indent();
			emit_nodes(&case.body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		buf.line(format!("], () => [], {});", anchor));
	} else if target == BuildTarget::Server {
		buf.line(format!("const {} = ({});", expr_var, s.expression));
		for (i, case) in s.cases.iter().enumerate() {
			let condition = match &case.value {
				Some(v) => format!("{} === {}", expr_var, v),
				None => "true".to_string(),
			};
			if i == 0 {
				buf.line(format!("$if(() => ({}), () => [", condition));
			} else {
				buf.line(format!("], () => ({}), () => [", condition));
			}
			buf.indent();
			emit_nodes(&case.body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		buf.line("], () => []),");
	} else {
		buf.line_with_span("(() => {", Some(s.span));
		buf.indent();
		buf.line("const _fragment = document.createDocumentFragment();");
		buf.line("const _anchor = document.createComment('switch');");
		buf.line("_fragment.appendChild(_anchor);");
		buf.line(format!("const {} = ({});", expr_var, s.expression));

		for (i, case) in s.cases.iter().enumerate() {
			let condition = match &case.value {
				Some(v) => format!("{} === {}", expr_var, v),
				None => "true".to_string(),
			};
			if i == 0 {
				buf.line(format!("$if(_fragment, () => ({}), () => [", condition));
			} else {
				buf.line(format!("], () => ({}), () => [", condition));
			}
			buf.indent();
			emit_nodes(&case.body, buf, target, scoped_hash, None, resumable);
			buf.dedent();
		}
		buf.line("], () => [], _anchor);");
		buf.line("return _fragment;");
		buf.dedent();
		buf.line("})(),");
	}
}
