import { signal, derived, effect, batch } from './signals.js';

export { signal, derived, effect, batch };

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
			if (child == null) continue;
			if (typeof child === 'string' || typeof child === 'number') {
				el.appendChild(document.createTextNode(String(child)));
			} else if (child instanceof Node) {
				el.appendChild(child);
			} else if (Array.isArray(child)) {
				for (const c of child.flat()) {
					if (c instanceof Node) el.appendChild(c);
				}
			}
		}
	}
	return el;
}

export function text(value) {
	return document.createTextNode(String(value));
}

export function mount(Component, target) {
	const result = Component();
	const parent = typeof target === 'string' ? document.querySelector(target) : target;
	if (!parent) throw new Error(`Flare mount target not found: ${target}`);
	if (Array.isArray(result)) {
		for (const child of result) {
			if (child instanceof Node) parent.appendChild(child);
		}
	} else if (result instanceof Node) {
		parent.appendChild(result);
	}
	return () => { parent.innerHTML = ''; };
}

// WARN: renderComponent is server-only — guards against client-side usage
export function renderComponent() {
	throw new Error('renderComponent is server-only');
}
