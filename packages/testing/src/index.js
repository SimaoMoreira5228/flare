// @flare/testing — component rendering + query API for Node.js (no DOM/JSDOM)
// Usage:
//   import { render, screen } from '@flare/testing'
//   const { container } = render(MyComponent, { props: { name: 'world' } })
//   screen.getByText('hello')    // -> { tag, attrs, children }
//   screen.getByRole('button')   // -> first element with role="button"

import {
	$signal,
	$derived,
	$effect,
	h,
	$if,
	$each,
	$await,
	$head,
	renderComponent,
} from "@flare/runtime/test";

export { $signal, $derived, $effect, h, $if, $each, $await, $head };

let screenRoot = null;

export function render(Component, { props = {} } = {}) {
	const vtree = renderComponent(Component, props);
	screenRoot =
		vtree.length === 1
			? vtree[0]
			: { tag: "__fragment__", attrs: {}, children: vtree };
	return { container: screenRoot };
}

export const screen = {
	getByText(text) {
		return findNode(screenRoot, (n) => isTextNode(n) && n.includes(text));
	},
	getByRole(role) {
		return findNode(screenRoot, (n) => n.attrs?.role === role);
	},
	getByTestId(id) {
		return findNode(screenRoot, (n) => n.attrs?.["data-testid"] === id);
	},
	getByLabel(label) {
		const aria = findNode(screenRoot, (n) => n.attrs?.["aria-label"] === label);
		if (aria) return aria;
		return findNode(screenRoot, (n) => {
			if (n.tag === "label") {
				for (const c of flattenChildren(n)) {
					if (isTextNode(c) && c.includes(label)) return true;
				}
			}
			return false;
		});
	},
};

function findNode(root, predicate) {
	if (predicate(root)) return root;
	for (const child of flattenChildren(root)) {
		const found = findNode(child, predicate);
		if (found) return found;
	}
	return null;
}

function isTextNode(n) {
	return typeof n === "string" || typeof n === "number";
}

function flattenChildren(node) {
	const children = node.children || [];
	const flat = [];
	for (const c of children) {
		if (isTextNode(c)) {
			flat.push(c);
		} else if (c && typeof c === "object" && c.tag) {
			flat.push(c);
			flat.push(...flattenChildren(c));
		}
	}
	return flat;
}
