import { signal, derived, effect, batch, $if, $each } from "./signals.js";

export { signal, derived, effect, batch, $if, $each };

const fxMap = new WeakMap();

// SAFETY: `value`, `checked`, `indeterminate`, `selected` are IDL properties,
// not HTML attributes. Setting via setAttribute sets the default, not the live value.
const IDL_PROPS = new Set([
	"value",
	"checked",
	"indeterminate",
	"selected",
	"htmlFor",
]);

export function h(tag, attrs, children) {
	const el = document.createElement(tag);
	if (attrs) {
		for (const [key, val] of Object.entries(attrs)) {
			if (key.startsWith("on") && typeof val === "function") {
				el.addEventListener(key.slice(2).toLowerCase(), val);
			} else if (key === "className" || key === "class") {
				el.className = val;
			} else if (key === "style" && typeof val === "object") {
				Object.assign(el.style, val);
			} else if (IDL_PROPS.has(key)) {
				el[key] = val;
			} else if (typeof val === "boolean") {
				if (val) el.setAttribute(key, "");
			} else if (val != null) {
				el.setAttribute(key, String(val));
			}
		}
	}
	if (children) {
		for (const child of children) appendChild(el, child);
	}
	return el;
}

function appendChild(parent, child) {
	if (child == null) return;
	if (typeof child === "function") {
		const anchor = document.createComment("");
		parent.appendChild(anchor);
		// TODO: key-by-value reconciliation for stable identity across reorders.
		const fx = effect(() => {
			const val = child();
			const newChildren = Array.isArray(val)
				? val.flat(Infinity)
				: val != null
					? [val]
					: [];

			const live = [];
			let cursor = anchor.nextSibling;
			while (cursor) {
				live.push(cursor);
				cursor = cursor.nextSibling;
			}

			const len = Math.max(live.length, newChildren.length);
			let insertAfter = anchor;
			for (let i = 0; i < len; i++) {
				const existing = live[i];
				const next = newChildren[i];

				if (next == null || next === undefined) {
					if (existing) {
						disposeFx(existing);
						existing.remove();
					}
					continue;
				}

				const newNode =
					next instanceof Node ? next : document.createTextNode(String(next));

				if (!existing) {
					const ref = insertAfter.nextSibling;
					parent.insertBefore(newNode, ref);
					insertAfter = newNode;
				} else if (
					existing.nodeType === newNode.nodeType &&
					existing.nodeName === newNode.nodeName
				) {
					if (
						existing.nodeType === 3 &&
						existing.nodeValue !== newNode.textContent
					) {
						existing.nodeValue = String(next);
					}
					insertAfter = existing;
				} else {
					disposeFx(existing);
					parent.insertBefore(newNode, existing);
					existing.remove();
					insertAfter = newNode;
				}
			}
		});
		fxMap.set(anchor, fx);
		return;
	}
	if (typeof child === "string" || typeof child === "number") {
		parent.appendChild(document.createTextNode(String(child)));
	} else if (child instanceof Node) {
		parent.appendChild(child);
	} else if (Array.isArray(child)) {
		for (const c of child) appendChild(parent, c);
	}
}

function disposeFx(node) {
	if (node.nodeType === 8) {
		const fx = fxMap.get(node);
		if (fx) {
			fx._dispose();
			fxMap.delete(node);
		}
	}
	let child = node.firstChild;
	while (child) {
		const next = child.nextSibling;
		disposeFx(child);
		child = next;
	}
}

export function text(value) {
	return document.createTextNode(String(value));
}

export function mount(Component, target) {
	const parent =
		typeof target === "string" ? document.querySelector(target) : target;
	if (!parent) throw new Error(`Flare mount target not found: ${target}`);
	const result = Component();
	if (Array.isArray(result)) {
		for (const child of result) appendChild(parent, child);
	} else if (result instanceof Node) {
		parent.appendChild(result);
	}
	return () => {
		disposeFx(parent);
		parent.innerHTML = "";
	};
}

export function renderComponent() {
	throw new Error("renderComponent is server-only");
}
