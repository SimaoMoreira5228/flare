export { $head } from "./head.js";

export function viewTransition(fn) {
	return Promise.resolve(fn());
}

import { Result } from "./result.js";

let _resumableState = null;

export function setResumableCollector(state) {
	_resumableState = state;
}

export function clearResumableCollector() {
	_resumableState = null;
}

export function $signal(initial) {
	const read = () => initial;
	read.set = () => {};
	read.update = () => {};
	if (_resumableState) {
		_resumableState.signals ??= {};
		_resumableState.signals[initial] ??= initial;
	}
	return read;
}

export function $derived(fn) {
	const val = fn();
	if (_resumableState) {
		_resumableState.derived ??= {};
	}
	return () => val;
}

export function $effect() {}
$effect.onError = () => $effect;

export function $if(condition, consequent, alternate) {
	const c = condition();
	const fn = c ? consequent : alternate;
	return fn ? fn() : [];
}

export function $each(iterable, _keyFn, mapFn) {
	const items = iterable();
	return items.flatMap((item, i) => mapFn(item, i));
}

export async function _legacy_$await(promiseFn, _pendingFn, thenFn, catchFn) {
	try {
		const value = await promiseFn();
		return thenFn ? thenFn(value) : [];
	} catch (e) {
		return catchFn ? catchFn(e) : [];
	}
}

export function $await(promiseFn) {
	const read = () => {
		const p = typeof promiseFn === "function" ? promiseFn() : promiseFn;
		return Promise.resolve(p).then(
			(v) => Result.ok(v),
			(e) => Result.error(e),
		);
	};
	return read;
}

$await.all =
	(...fns) =>
	() => {
		const ps = fns.map((fn) => (typeof fn === "function" ? fn() : fn));
		return Promise.all(ps).then(
			(vs) => vs.map((v) => Result.ok(v)),
			(e) => fns.map(() => Result.error(e)),
		);
	};

$await.settled =
	(...fns) =>
	() => {
		const ps = fns.map((fn) => (typeof fn === "function" ? fn() : fn));
		return Promise.allSettled(ps).then((results) =>
			results.map((r) =>
				r.status === "fulfilled" ? Result.ok(r.value) : Result.error(r.reason),
			),
		);
	};

function escapeHtml(str) {
	return String(str)
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;")
		.replace(/'/g, "&#39;");
}

export function h(tag, attrs, children) {
	return { tag, attrs: attrs || {}, children: children || [] };
}

export async function* renderComponent(fn, props, signal) {
	yield "<!--f:c-->";
	const result = fn(props || {});
	if (Array.isArray(result)) {
		for (const child of result) {
			if (signal?.aborted) break;
			yield* emitNode(child, signal);
		}
	} else {
		yield* emitNode(result, signal);
	}
	yield "<!--/f:c-->";
}

function isResult(val) {
	return val != null && typeof val === "object" && "ok" in val;
}

async function* emitNode(node, signal) {
	if (signal?.aborted) return;
	if (node == null) return;
	if (typeof node === "string" || typeof node === "number") {
		yield escapeHtml(node);
		return;
	}
	if (typeof node.then === "function") {
		const val = await node;
		if (signal?.aborted) return;
		yield* emitNode(val, signal);
		return;
	}
	if (isResult(node)) {
		if (node.ok) {
			yield* emitNode(node.value, signal);
		}
		return;
	}
	if (typeof node === "function") {
		yield "<!--f:r-->";
		const val = node();
		if (Array.isArray(val)) {
			for (const child of val.flat(Infinity)) {
				if (signal?.aborted) break;
				yield* emitNode(child, signal);
			}
		} else if (val != null && typeof val === "object" && "__flare_key" in val) {
			yield* emitNode(val.nodes, signal);
		} else if (val != null && typeof val.then === "function") {
			const resolved = await val;
			if (signal?.aborted) return;
			yield* emitNode(resolved, signal);
		} else if (val != null) {
			yield* emitNode(val, signal);
		}
		yield "<!--/f:r-->";
		return;
	}
	if (node != null && typeof node === "object" && "__flare_key" in node) {
		yield* emitNode(node.nodes, signal);
		return;
	}
	if (node != null && typeof node === "object" && "__flare_html" in node) {
		if (
			typeof process !== "undefined" &&
			process.env.NODE_ENV !== "production"
		) {
			console.warn("[flare] {@html} used — ensure content is sanitized");
		}
		yield String(node.__flare_html);
		return;
	}
	if (
		node != null &&
		typeof node === "object" &&
		"children" in node &&
		"tag" in node
	) {
		let html = `<${node.tag}`;
		const attrs = node.attrs;
		let innerRaw = null;
		if (attrs) {
			for (const [key, val] of Object.entries(attrs)) {
				if (key === "innerHTML") {
					innerRaw = typeof val === "function" ? val() : val;
					continue;
				}
				if (key.startsWith("on")) continue;
				const v = typeof val === "function" ? val() : val;
				if (typeof v === "boolean") {
					if (v) html += ` ${key}`;
				} else if (v != null) {
					html += ` ${key}="${escapeHtml(String(v))}"`;
				}
			}
		}
		if (innerRaw != null) {
			html += `>${String(innerRaw)}</${node.tag}>`;
			yield html;
		} else if (node.children.length > 0) {
			html += ">";
			yield html;
			for (const child of node.children) {
				yield* emitNode(child, signal);
			}
			yield `</${node.tag}>`;
		} else {
			html += " />";
			yield html;
		}
		return;
	}
	if (Array.isArray(node)) {
		for (const child of node.flat(Infinity)) {
			if (signal?.aborted) break;
			yield* emitNode(child, signal);
		}
		return;
	}
	yield String(node);
}
