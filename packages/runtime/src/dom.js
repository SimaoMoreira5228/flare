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
		const fxList = [];
		for (const [key, val] of Object.entries(attrs)) {
			if (key.startsWith("on") && typeof val === "function") {
				el.addEventListener(key.slice(2).toLowerCase(), val);
			} else if (typeof val === "function") {
				const fx = effect(() => applyAttr(el, key, val()));
				fxList.push(fx);
			} else {
				applyAttr(el, key, val);
			}
		}
		if (fxList.length > 0) fxMap.set(el, fxList);
	}
	if (children) {
		for (const child of children) appendChild(el, child);
	}
	return el;
}

function applyAttr(el, key, val) {
	if (key === "className" || key === "class") {
		el.className = val ?? "";
	} else if (key === "style" && typeof val === "object") {
		Object.assign(el.style, val);
	} else if (IDL_PROPS.has(key)) {
		el[key] = val;
	} else if (typeof val === "boolean") {
		if (val) el.setAttribute(key, "");
		else el.removeAttribute(key);
	} else if (val != null) {
		el.setAttribute(key, String(val));
	} else {
		el.removeAttribute(key);
	}
}

function appendChild(parent, child) {
	if (child == null) return;
	if (typeof child === "function") {
		const anchor = document.createComment("");
		parent.appendChild(anchor);
		const fx = effect(() => {
			const val = child();

			const normalized = [];
			const flatten = (items, currentKey = null) => {
				for (const item of Array.isArray(items) ? items : [items]) {
					if (item == null) continue;
					if (typeof item === "object" && "__flare_key" in item) {
						flatten(item.nodes, item.__flare_key);
					} else {
						const n =
							item instanceof Node
								? item
								: document.createTextNode(String(item));
						n.__flare_key = currentKey;
						normalized.push(n);
					}
				}
			};
			flatten(val);

			const live = [];
			const liveMap = new Map();
			const unkeyedLive = [];

			let cursor = anchor.nextSibling;
			while (cursor) {
				live.push(cursor);
				const k = cursor.__flare_key;
				if (k != null) {
					if (!liveMap.has(k)) liveMap.set(k, []);
					liveMap.get(k).push(cursor);
				} else {
					unkeyedLive.push(cursor);
				}
				cursor = cursor.nextSibling;
			}

			let insertAfter = anchor;
			for (let i = 0; i < normalized.length; i++) {
				const nextNode = normalized[i];
				const key = nextNode.__flare_key;

				let existing = null;
				if (key != null && liveMap.has(key)) {
					const arr = liveMap.get(key);
					if (arr.length > 0) {
						existing = arr.shift();
					}
				} else if (key == null && unkeyedLive.length > 0) {
					existing = unkeyedLive.shift();
				}

				if (existing && existing !== nextNode) {
					if (
						existing.nodeType === nextNode.nodeType &&
						existing.nodeName === nextNode.nodeName
					) {
						if (
							existing.nodeType === 3 &&
							existing.nodeValue !== nextNode.nodeValue
						) {
							existing.nodeValue = nextNode.nodeValue;
						}
					} else {
						existing = null;
					}
				}

				const nodeToInsert = existing || nextNode;
				if (insertAfter.nextSibling !== nodeToInsert) {
					parent.insertBefore(nodeToInsert, insertAfter.nextSibling);
				}
				insertAfter = nodeToInsert;
				nodeToInsert.__flare_reused = true;
			}

			for (const node of live) {
				if (!node.__flare_reused) {
					disposeFx(node);
					node.remove();
				} else {
					node.__flare_reused = false;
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
	} else if (node.nodeType === 1) {
		const fxList = fxMap.get(node);
		if (fxList) {
			for (const fx of fxList) fx._dispose();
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
