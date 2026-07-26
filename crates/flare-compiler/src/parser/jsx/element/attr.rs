use super::super::lex::Parser;
use crate::ir::*;

impl Parser<'_> {
	pub(super) fn parse_jsx_attr(
		&mut self,
		attrs: &mut Vec<Attribute>,
		props: &mut Vec<PropAssignment>,
		client_directive: &mut Option<ClientDirective>,
		is_component: bool,
		key: &mut Option<String>,
	) {
		let attr_name = self.read_ident();

		if attr_name == "key" && !is_component {
			self.skip_ws();
			if self.peek() == Some('=') {
				self.advance();
				self.skip_ws();
				*key = Some(self.read_attr_value_internal().0);
			}
			return;
		}

		if self.peek() == Some(':') {
			self.advance();
			let ns_part = self.read_ident();
			if attr_name == "client" {
				*client_directive = match ns_part.as_str() {
					"load" => Some(ClientDirective::Load),
					"visible" => Some(ClientDirective::Visible),
					"idle" => Some(ClientDirective::Idle),
					_ => None,
				};
				return;
			}
			if attr_name == "on" {
				let handler = if self.peek() == Some('{') {
					self.read_brace_expr()
				} else {
					self.read_attr_value_string()
				};
				attrs.push(Attribute {
					name: format!("on{}", ns_part),
					value: AttrValue::Event { event: ns_part, handler },
				});
				return;
			}
			self.skip_ws();
			if self.peek() == Some('=') {
				self.advance();
				self.skip_ws();
				let (val, _) = self.read_attr_value_internal();
				let av = AttrValue::Static(val);
				if is_component {
					props.push(PropAssignment {
						name: format!("{}:{}", attr_name, ns_part),
						value: av,
					});
				} else {
					attrs.push(Attribute {
						name: format!("{}:{}", attr_name, ns_part),
						value: av,
					});
				}
			}
			return;
		}
		self.skip_ws();
		if self.peek() == Some('=') {
			self.advance();
			self.skip_ws();
			let (raw, is_brace) = self.read_attr_value_internal();
			let attr_value = if !is_brace {
				AttrValue::Static(raw)
			} else if attr_name.starts_with("on")
				&& attr_name.len() > 2
				&& attr_name.chars().nth(2).is_some_and(|c| c.is_ascii_uppercase())
			{
				AttrValue::Event {
					event: attr_name[2..].to_lowercase(),
					handler: raw,
				}
			} else if crate::parser::lex::is_likely_dynamic(&raw) {
				AttrValue::Dynamic { expression: raw }
			} else {
				AttrValue::Static(raw)
			};
			if is_component {
				props.push(PropAssignment {
					name: attr_name,
					value: attr_value,
				});
			} else {
				attrs.push(Attribute {
					name: attr_name,
					value: attr_value,
				});
			}
		} else {
			let val = AttrValue::Static("true".to_string());
			if is_component {
				props.push(PropAssignment {
					name: attr_name,
					value: val,
				});
			} else {
				attrs.push(Attribute {
					name: attr_name,
					value: val,
				});
			}
		}
	}

	fn read_attr_value_internal(&mut self) -> (String, bool) {
		if self.peek() == Some('{') {
			(self.read_brace_expr(), true)
		} else if self.peek() == Some('"') || self.peek() == Some('\'') {
			(self.read_attr_value_string(), false)
		} else {
			(self.read_ident(), false)
		}
	}
}
