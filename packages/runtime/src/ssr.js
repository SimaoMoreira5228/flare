export { $if, $each } from "./signals.js";

function escapeHtml(str) {
	return String(str)
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;");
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

export function renderComponent(fn, props) {
	const result = fn(props || {});
	if (Array.isArray(result)) {
		return result.map(emitNode).join("");
	}
	return emitNode(result);
}

function emitNode(node) {
	if (node == null) return "";
	if (typeof node === "string" || typeof node === "number")
		return escapeHtml(node);
	if (typeof node === "function") {
		const val = node();
		if (Array.isArray(val)) return val.flat(Infinity).map(emitNode).join("");
		if (val != null && typeof val === "object" && "__flare_key" in val) {
			return emitNode(val.nodes);
		}
		if (val == null) return "";
		return escapeHtml(String(val));
	}
	if (node != null && typeof node === "object" && "__flare_key" in node) {
		return emitNode(node.nodes);
	}
	if (node.__html) return node.__html;
	if (Array.isArray(node)) return node.flat(Infinity).map(emitNode).join("");
	return String(node);
}
