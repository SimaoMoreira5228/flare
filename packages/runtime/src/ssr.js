export { $if, $each } from "./signals.js";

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

export async function* renderComponent(fn, props) {
	const result = fn(props || {});
	if (Array.isArray(result)) {
		for (const child of result) {
			yield* emitNode(child);
		}
	} else {
		yield* emitNode(result);
	}
}

async function* emitNode(node) {
	if (node == null) return;
	if (typeof node === "string" || typeof node === "number") {
		yield escapeHtml(node);
		return;
	}
	if (typeof node.then === "function") {
		const val = await node;
		yield* emitNode(val);
		return;
	}
	if (typeof node === "function") {
		const val = node();
		if (Array.isArray(val)) {
			for (const child of val.flat(Infinity)) yield* emitNode(child);
			return;
		}
		if (val != null && typeof val === "object" && "__flare_key" in val) {
			yield* emitNode(val.nodes);
			return;
		}
		if (val == null) return;
		if (typeof val.then === "function") {
			const resolved = await val;
			yield* emitNode(resolved);
			return;
		}
		yield escapeHtml(String(val));
		return;
	}
	if (node != null && typeof node === "object" && "__flare_key" in node) {
		yield* emitNode(node.nodes);
		return;
	}
	if (node.__html) {
		yield node.__html;
		return;
	}
	if (Array.isArray(node)) {
		for (const child of node.flat(Infinity)) yield* emitNode(child);
		return;
	}
	yield String(node);
}
