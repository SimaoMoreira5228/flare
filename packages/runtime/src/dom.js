import { signal, derived, effect, batch, $if, $each } from './signals.js';

export { signal, derived, effect, batch, $if, $each };

const fxMap = new WeakMap()

export function h(tag, attrs, children) {
	const el = document.createElement(tag);
	if (attrs) {
		for (const [key, val] of Object.entries(attrs)) {
			if (key.startsWith('on') && typeof val === 'function') {
				el.addEventListener(key.slice(2).toLowerCase(), val);
			} else if (key === 'className' || key === 'class') {
				el.className = val;
			} else if (key === 'style' && typeof val === 'object') {
				Object.assign(el.style, val);
			} else if (typeof val === 'boolean') {
				if (val) el.setAttribute(key, '');
			} else if (val != null) {
				el.setAttribute(key, String(val));
			}
		}
	}
	if (children) {
		for (const child of children) {
			appendChild(el, child, fxMap);
		}
	}
	return el;
}

function appendChild(parent, child) {
	if (child == null) return;
	if (typeof child === 'function') {
		const anchor = document.createComment('')
		parent.appendChild(anchor)
		const fx = effect(() => {
			let next = anchor.nextSibling
			while (next) {
				const el = next
				next = el.nextSibling
				el.remove()
			}
			const val = child()
			if (Array.isArray(val)) {
				for (const item of val.flat()) {
					const node = item instanceof Node ? item : document.createTextNode(String(item))
					parent.insertBefore(node, anchor.nextSibling)
				}
			} else if (val instanceof Node) {
				parent.insertBefore(val, anchor.nextSibling)
			} else {
				parent.insertBefore(document.createTextNode(String(val)), anchor.nextSibling)
			}
		})
		fxMap.set(anchor, fx)
		return
	}
	if (typeof child === 'string' || typeof child === 'number') {
		parent.appendChild(document.createTextNode(String(child)));
	} else if (child instanceof Node) {
		parent.appendChild(child);
	} else if (Array.isArray(child)) {
		for (const c of child) appendChild(parent, c);
	}
}

export function text(value) {
	return document.createTextNode(String(value));
}

export function mount(Component, target) {
	const parent = typeof target === 'string' ? document.querySelector(target) : target
	if (!parent) throw new Error(`Flare mount target not found: ${target}`)
	const result = Component()
	if (Array.isArray(result)) {
		for (const child of result) appendChild(parent, child)
	} else if (result instanceof Node) {
		parent.appendChild(result)
	}
	return () => { dispose(parent); parent.innerHTML = '' }
}

function dispose(node) {
	for (const child of node.childNodes) {
		if (child.nodeType === 8) {
			const fx = fxMap.get(child)
			if (fx) fx._dispose()
		}
		dispose(child)
	}
}

export function renderComponent() {
	throw new Error('renderComponent is server-only')
}
