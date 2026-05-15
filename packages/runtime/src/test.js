export function signal(initial) {
	let value = initial;
	const read = () => value;
	read.set = (v) => {
		value = typeof v === "function" ? v(value) : v;
	};
	read.update = (fn) => {
		value = fn(value);
	};
	return read;
}

export function derived(fn) {
	return () => fn();
}

export function effect() {}

export function h(tag, attrs, children) {
	return { tag, attrs: attrs || {}, children: children || [] };
}

export function $if(condition, consequent, alternate) {
	const c = typeof condition === "function" ? condition() : condition;
	if (c) return typeof consequent === "function" ? consequent() : consequent;
	return typeof alternate === "function" ? alternate() : alternate || [];
}

export function $each(iterable, fn) {
	const items = typeof iterable === "function" ? iterable() : iterable;
	return items.flatMap((item, i) => fn(item, i));
}

export function renderComponent(fn, props) {
	const result = fn(props || {});
	if (Array.isArray(result)) return result;
	return [result];
}
