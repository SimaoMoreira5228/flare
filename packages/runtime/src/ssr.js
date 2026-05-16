export function $if(condition, consequent, alternate) {
	const c = condition();
	const fn = c ? consequent : alternate;
	return fn ? fn() : [];
}

export function $each(iterable, _keyFn, mapFn) {
	const items = iterable();
	return items.flatMap((item, i) => mapFn(item, i));
}

function escapeHtml(str) {
	return String(str)
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;")
		.replace(/'/g, "&#39;");
}

export function h(tag, attrs, children) {
	let html = `<${tag}`;
	if (attrs) {
		for (let [key, val] of Object.entries(attrs)) {
			if (key.startsWith("on")) continue;
			if (typeof val === "function") val = val();
			if (typeof val === "boolean") {
				if (val) html += ` ${key}`;
			} else if (val != null) {
				html += ` ${key}="${escapeHtml(String(val))}"`;
			}
		}
	}
	if (children && children.length > 0) {
		html += ">";
		for (const child of children) {
			html += emitNode(child);
		}
		html += `</${tag}>`;
	} else {
		html += " />";
	}
	return { __html: html, tag };
}

export function text(value) {
	return escapeHtml(String(value));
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
			yield escapeHtml(String(val));
		}
		yield "<!--/f:r-->";
		return;
	}
	if (node != null && typeof node === "object" && "__flare_key" in node) {
		yield* emitNode(node.nodes, signal);
		return;
	}
	if (node.__html) {
		yield node.__html;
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
