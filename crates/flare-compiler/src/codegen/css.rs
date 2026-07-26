use std::convert::Infallible;

use lightningcss::printer::PrinterOptions;
use lightningcss::selector::{Combinator, Component, PseudoClass, Selector, SelectorList};
use lightningcss::stylesheet::{ParserFlags, ParserOptions, StyleSheet};
use lightningcss::values::ident::Ident;
use lightningcss::values::string::{CSSString, CowArcStr};
use lightningcss::visitor::{Visit, VisitTypes, Visitor};
use lightningcss::{css_modules, visit_types};
use parcel_selectors::attr::{AttrSelectorOperator, ParsedCaseSensitivity};
use parcel_sourcemap::SourceMap;
use smallvec::smallvec;

use crate::ir::ComponentIR;

pub fn emit_scoped_css(component: &ComponentIR) -> Option<String> {
	if component.styles.is_empty() {
		return None;
	}
	let mut parts = Vec::new();
	for s in &component.styles {
		if s.global {
			parts.push(s.css.clone());
		} else {
			let (css, _) = scope_css(&s.css, &s.hash);
			parts.push(css);
		}
	}
	Some(parts.join("\n"))
}

fn scope_css(css: &str, hash: &str) -> (String, Option<String>) {
	let source_path = "style.css";
	let mut source_map = SourceMap::new("");
	let idx = source_map.add_source(source_path) as usize;
	let _ = source_map.set_source_content(idx, css);

	let options = ParserOptions {
		flags: ParserFlags::NESTING,
		filename: "style.css".into(),
		css_modules: Some(css_modules::Config {
			pattern: css_modules::Pattern {
				segments: smallvec![css_modules::Segment::Local],
			},
			animation: false,
			grid: false,
			custom_idents: false,
			container: false,
			dashed_idents: false,
			pure: false,
		}),
		..ParserOptions::default()
	};

	let mut stylesheet = match StyleSheet::parse(css, options) {
		Ok(ss) => ss,
		Err(_) => return (css.to_string(), None),
	};

	let mut visitor = ScopeVisitor { hash };
	let _ = stylesheet.visit(&mut visitor);

	let result = stylesheet
		.to_css(PrinterOptions {
			source_map: Some(&mut source_map),
			..PrinterOptions::default()
		})
		.unwrap_or_else(|_| lightningcss::stylesheet::ToCssResult {
			code: css.to_string(),
			exports: None,
			references: None,
			dependencies: None,
		});

	let sourcemap_b64 = vlq_to_base64(&mut source_map);
	let sm_comment = sourcemap_b64
		.as_ref()
		.map(|v| format!("\n/*# sourceMappingURL=data:application/json;base64,{} */", v))
		.unwrap_or_default();
	(format!("{}{}", result.code, sm_comment), sourcemap_b64)
}

fn vlq_to_base64(sm: &mut SourceMap) -> Option<String> {
	let mut buf = Vec::new();
	if sm.write_vlq(&mut buf).is_err() {
		return None;
	}
	Some(base64_simd::STANDARD.encode_to_string(&buf))
}

struct ScopeVisitor<'a> {
	hash: &'a str,
}

impl<'i> Visitor<'i> for ScopeVisitor<'_> {
	type Error = Infallible;

	fn visit_types(&self) -> VisitTypes {
		visit_types!(SELECTORS)
	}

	fn visit_selector_list(&mut self, selectors: &mut SelectorList<'i>) -> Result<(), Self::Error> {
		let new_selectors: Vec<Selector<'i>> = selectors
			.0
			.iter()
			.flat_map(|selector| self.scope_selector(selector))
			.collect();
		selectors.0 = new_selectors.into();
		Ok(())
	}
}

impl ScopeVisitor<'_> {
	fn scope_component<'i>(&self) -> Component<'i> {
		let name: CowArcStr<'i> = "data-flare-scope".into();
		let val: CowArcStr<'i> = self.hash.to_string().into();
		Component::AttributeInNoNamespace {
			local_name: Ident(name),
			operator: AttrSelectorOperator::Equal,
			value: CSSString(val),
			case_sensitivity: ParsedCaseSensitivity::CaseSensitive,
			never_matches: false,
		}
	}

	fn scope_selector<'i>(&self, selector: &Selector<'i>) -> Vec<Selector<'i>> {
		let compounds = self.split_into_compounds(selector);
		let merged = self.merge_pseudo_element_compounds(&compounds);

		let mut result_components: Vec<Component<'i>> = Vec::new();
		let starts_with_bare_nesting = merged
			.first()
			.map(|(_, compound)| compound.len() == 1 && matches!(compound[0], Component::Nesting))
			.unwrap_or(false);

		for (i, (combinator, compound)) in merged.iter().enumerate() {
			if i > 0
				&& let Some(comb) = combinator
			{
				result_components.push(Component::Combinator(*comb));
			}

			let skip_scope = starts_with_bare_nesting && i > 0 && matches!(combinator, Some(Combinator::Descendant));

			if skip_scope {
				result_components.extend(compound.iter().cloned());
			} else {
				let scoped = self.scope_compound(compound);
				result_components.extend(scoped);
			}
		}

		if result_components.is_empty() {
			return vec![];
		}
		vec![result_components.into()]
	}

	fn merge_pseudo_element_compounds<'i>(
		&self,
		compounds: &[(Option<Combinator>, Vec<Component<'i>>)],
	) -> Vec<(Option<Combinator>, Vec<Component<'i>>)> {
		let mut result: Vec<(Option<Combinator>, Vec<Component<'i>>)> = Vec::new();
		for (combinator, compound) in compounds {
			if matches!(
				combinator,
				Some(Combinator::PseudoElement | Combinator::Part | Combinator::SlotAssignment)
			) {
				if let Some(last) = result.last_mut() {
					last.1.extend(compound.iter().cloned());
				} else {
					result.push((*combinator, compound.clone()));
				}
			} else {
				result.push((*combinator, compound.clone()));
			}
		}
		result
	}

	fn split_into_compounds<'i>(&self, selector: &Selector<'i>) -> Vec<(Option<Combinator>, Vec<Component<'i>>)> {
		let raw_slice = selector.iter_raw_match_order().as_slice();
		let combinators: Vec<Combinator> = selector
			.iter_raw_match_order()
			.rev()
			.filter_map(|x| x.as_combinator())
			.collect();
		let compound_slices: Vec<&[Component<'i>]> = raw_slice.split(|x| x.is_combinator()).rev().collect();

		let mut result: Vec<(Option<Combinator>, Vec<Component<'i>>)> = Vec::with_capacity(compound_slices.len());
		for (i, compound) in compound_slices.iter().enumerate() {
			let combinator = if i == 0 { None } else { combinators.get(i - 1).copied() };
			result.push((combinator, compound.to_vec()));
		}
		result
	}

	fn scope_compound<'i>(&self, compound: &[Component<'i>]) -> Vec<Component<'i>> {
		if compound.is_empty() {
			return vec![];
		}

		if self.is_global_compound(compound) {
			return self.process_global_compound(compound);
		}

		if compound.len() == 1 && matches!(&compound[0], Component::Root) {
			return compound.to_vec();
		}

		if self.is_body_or_html(compound) {
			return compound.to_vec();
		}

		if self.has_nesting(compound) {
			return self.scope_nesting_compound(compound);
		}

		let has_pseudo = compound.iter().any(|c| matches!(c, Component::PseudoElement(_)));
		let mut result: Vec<Component<'i>> = Vec::with_capacity(compound.len() + 1);
		for component in compound {
			if has_pseudo && matches!(component, Component::PseudoElement(_)) {
				result.push(self.scope_component());
			}
			result.push(component.clone());
		}
		if !has_pseudo {
			result.push(self.scope_component());
		}
		result
	}

	fn has_nesting(&self, compound: &[Component<'_>]) -> bool {
		compound.iter().any(|c| matches!(c, Component::Nesting))
	}

	fn is_global_compound(&self, compound: &[Component<'_>]) -> bool {
		compound.iter().any(|c| self.is_global_pseudo(c))
	}

	fn is_global_pseudo(&self, component: &Component<'_>) -> bool {
		matches!(component, Component::NonTSPseudoClass(PseudoClass::Global { .. }))
	}

	fn is_body_or_html(&self, compound: &[Component<'_>]) -> bool {
		compound.iter().any(|c| match c {
			Component::LocalName(local) => {
				let name = local.name.0.as_ref();
				name == "body" || name == "html"
			}
			_ => false,
		})
	}

	fn extract_global_components<'i>(selector: &Selector<'i>) -> Vec<Component<'i>> {
		let raw = selector.iter_raw_match_order().as_slice();
		let combinators: Vec<Combinator> = selector
			.iter_raw_match_order()
			.rev()
			.filter_map(|c| c.as_combinator())
			.collect();
		let compound_slices: Vec<&[Component<'i>]> = raw.split(|c| c.is_combinator()).rev().collect();

		let mut result = Vec::new();
		for (i, compound) in compound_slices.iter().enumerate() {
			if i > 0
				&& let Some(comb) = combinators.get(i - 1)
			{
				result.push(Component::Combinator(*comb));
			}
			result.extend(compound.iter().cloned());
		}
		result
	}

	fn process_global_compound<'i>(&self, compound: &[Component<'i>]) -> Vec<Component<'i>> {
		let mut result = Vec::new();
		for component in compound {
			if let Component::NonTSPseudoClass(PseudoClass::Global { selector }) = component {
				let inner = Self::extract_global_components(selector);
				result.extend(inner);
				continue;
			}
			if matches!(component, Component::PseudoElement(_)) {
				result.push(component.clone());
				continue;
			}
			result.push(component.clone());
			result.push(self.scope_component());
		}
		result
	}

	fn scope_nesting_compound<'i>(&self, compound: &[Component<'i>]) -> Vec<Component<'i>> {
		let mut result: Vec<Component<'i>> = Vec::new();
		for component in compound {
			if matches!(component, Component::Nesting) {
				result.push(component.clone());
				result.push(self.scope_component());
			} else {
				result.push(component.clone());
			}
		}
		result
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn append_scope_to_class() {
		let (css, sm) = scope_css(".foo { color: red; }", "abc");
		assert!(css.contains(r#"data-flare-scope="abc""#), "css: {}", css);
		assert!(css.contains(".foo"));
		assert!(sm.is_some(), "sourcemap should be present");
	}

	#[test]
	fn append_scope_to_element() {
		let (css, _) = scope_css("button { x: 1; }", "h1");
		assert!(css.contains(r#"data-flare-scope="h1""#), "css: {}", css);
		assert!(css.contains("button"));
	}

	#[test]
	fn handle_pseudo_classes_with_parens() {
		let (css, _) = scope_css(":is(.a, .b):hover { x: 1; }", "x");
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
		assert!(css.contains(":is"));
	}

	#[test]
	fn handle_pseudo_element_before() {
		let (css, _) = scope_css(".foo::before { content: \",\"; }", "x");
		assert!(css.contains(r#"data-flare-scope="x""#), "should contain scope attr: {}", css);
		let scope_pos = css.find(r#"data-flare-scope="x""#).unwrap();
		let before_pos = css.find(":before").unwrap();
		assert!(scope_pos < before_pos, "scope before :before, got: {:?}", css);
	}

	#[test]
	fn handle_has_pseudo_class() {
		let (css, _) = scope_css("div:has(> .active) { }", "x");
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
		assert!(css.contains(":has"));
	}

	#[test]
	fn at_rule_media_is_not_scoped() {
		let (css, _) = scope_css("@media (min-width: 768px) { .foo { color: red; } }", "x");
		assert!(css.contains(".foo"));
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
	}

	#[test]
	fn at_rule_keyframes_is_not_scoped() {
		let (css, _) = scope_css("@keyframes slide { from { left: 0%; } to { left: 100%; } }", "x");
		assert!(!css.contains(r#"data-flare-scope="x""#));
	}

	#[test]
	fn multiple_rulesets() {
		let (css, _) = scope_css(".a { color: red; } .b { color: blue; }", "x");
		assert_eq!(css.matches(r#"data-flare-scope="x""#).count(), 2, "css: {}", css);
	}

	#[test]
	fn body_is_not_scoped() {
		let (css, _) = scope_css("body { margin: 0; }", "x");
		assert!(!css.contains(r#"data-flare-scope="x""#));
	}

	#[test]
	fn html_is_not_scoped() {
		let (css, _) = scope_css("html { height: 100%; }", "x");
		assert!(!css.contains(r#"data-flare-scope="x""#));
	}

	#[test]
	fn root_is_not_scoped() {
		let (css, _) = scope_css(":root { --color: red; }", "x");
		assert!(!css.contains(r#"data-flare-scope="x""#));
	}

	#[test]
	fn at_layer_passthrough() {
		let (css, _) = scope_css("@layer base { .foo { color: red; } }", "x");
		assert!(css.contains("@layer"));
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
	}

	#[test]
	fn at_container_passthrough() {
		let (css, _) = scope_css("@container (min-width: 700px) { .foo { color: red; } }", "x");
		assert!(css.contains("@container"));
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
	}

	#[test]
	fn at_supports_passthrough() {
		let (css, _) = scope_css("@supports (display: grid) { .foo { display: grid; } }", "x");
		assert!(css.contains("@supports"));
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
	}

	#[test]
	fn global_unscopes_partial_selector() {
		let (css, _) = scope_css(":global(.foo) .bar { color: red; }", "x");
		assert!(css.contains(r#"data-flare-scope="x""#), "css: {}", css);
		assert!(css.contains(".bar"));
	}

	#[test]
	fn global_at_start_unscopes_entire_compound() {
		let (css, _) = scope_css(":global(.foo) { color: red; }", "x");
		assert!(
			!css.contains(r#"data-flare-scope="x""#),
			"pure global should not be scoped: {}",
			css
		);
	}

	#[test]
	fn global_nested_mixed() {
		let (css, _) = scope_css(".wrapper :global(.theme) .inner { color: red; }", "x");
		assert!(css.contains(r#"data-flare-scope="x""#), "should have scope: {}", css);
		assert!(css.contains(".wrapper"), "should have .wrapper: {}", css);
		assert!(css.contains(".inner"), "should have .inner: {}", css);
	}

	#[test]
	fn sourcemap_is_valid_base64() {
		let (_css, sm) = scope_css(".foo { color: red; }", "x");
		assert!(sm.is_some(), "should produce sourcemap: {:?}", sm);
		let sm = sm.unwrap();
		assert!(!sm.is_empty(), "sourcemap should not be empty");
		assert!(!sm.contains(' '), "base64 should have no spaces: {:?}", sm);
		assert_eq!(sm.len() % 4, 0, "base64 length should be multiple of 4: {}", sm.len());
	}

	#[test]
	fn sourcemap_comment_appended() {
		let (css, _) = scope_css(".foo { color: red; }", "x");
		assert!(
			css.contains("sourceMappingURL=data:application/json;base64,"),
			"should have inline sourcemap comment: {}",
			css
		);
	}
}
