export function $signal(initial) {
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

export function $derived(fn) {
	return () => fn();
}

export function $effect() {}

export function h(tag, attrs, children) {
	return { tag, attrs: attrs || {}, children: children || [] };
}

export function $if(_parent, condition, consequent, alternate, _anchor) {
	const c = typeof condition === "function" ? condition() : condition;
	if (c) return typeof consequent === "function" ? consequent() : consequent;
	return typeof alternate === "function" ? alternate() : alternate || [];
}

export function $each(_parent, iterable, _keyFn, mapFn, _anchor) {
	const items = typeof iterable === "function" ? iterable() : iterable;
	return items.flatMap((item, i) => mapFn(item, i));
}

export function $await(
	_parent,
	promiseFn,
	pendingFn,
	thenFn,
	catchFn,
	_anchor,
) {
	const fn =
		typeof thenFn === "function"
			? thenFn
			: typeof pendingFn === "function"
				? pendingFn
				: null;
	if (!fn) return [];
	const nodes = fn();
	return Array.isArray(nodes) ? nodes : [nodes];
}

import { Result, $ok, $error } from "./result.js";

export function $await(promiseFn) {
	let value = undefined;
	const read = () => value;
	read.set = (v) => { value = v; };
	const p = typeof promiseFn === "function" ? promiseFn() : promiseFn;
	Promise.resolve(p).then(
		(v) => { value = Result.ok(v); },
		(e) => { value = Result.error(e); },
	);
	return read;
}

$await.all = function (...fns) {
	const signals = fns.map(() => {
		const read = () => undefined;
		read.set = (v) => {};
		return read;
	});
	const ps = fns.map((fn) => (typeof fn === "function" ? fn() : fn));
	Promise.all(ps).then(
		(vs) => vs.forEach((v, i) => signals[i].set(Result.ok(v))),
		(e) => signals.forEach((s) => s.set(Result.error(e))),
	);
	return signals;
};

$await.settled = function (...fns) {
	const signals = fns.map(() => {
		const read = () => undefined;
		read.set = (v) => {};
		return read;
	});
	const ps = fns.map((fn) => (typeof fn === "function" ? fn() : fn));
	Promise.allSettled(ps).then((results) => {
		results.forEach((r, i) => {
			signals[i].set(
				r.status === "fulfilled"
					? Result.ok(r.value)
					: Result.error(r.reason),
			);
		});
	});
	return signals;
};

export function $head() {}

export function renderComponent(fn, props) {
	const result = fn(props || {});
	if (Array.isArray(result)) return result;
	return [result];
}
