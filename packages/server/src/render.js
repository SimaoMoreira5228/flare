import { renderComponent } from "@flare/runtime/server";
import { setHeadContext, getHeadContext } from "@flare/runtime/head";
import { remapStack } from "./sourcemap.js";
export { setHeadContext, getHeadContext } from "@flare/runtime/head";

function escapeHtml(str) {
	return String(str)
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;")
		.replace(/'/g, "&#39;");
}

function randomId() {
	return crypto.randomUUID();
}

function autoNonce() {
	return randomId();
}

function getDeferredInline(nonce) {
	const n = nonce ? ` nonce="${nonce}"` : "";
	return `<script${n}>
window.__flare_deferred = {};
document.addEventListener("DOMContentLoaded", function() {
	for (var s of document.querySelectorAll('script[type="flare/defer"]')) {
		try {
			for (var line of s.textContent.trim().split("\\n")) {
				if (!line) continue;
				var d = JSON.parse(line);
				window.__flare_deferred[d.key] = d.data;
				document.dispatchEvent(new CustomEvent("flare:deferred", { detail: d }));
			}
		} catch(e) {}
		s.remove();
	}
});
</script>`;
}

function getResumableInline(state, nonce) {
	if (!state || Object.keys(state.signals || {}).length === 0) return "";
	const n = nonce ? ` nonce="${nonce}"` : "";
	const json = escapeHtml(JSON.stringify(state));
	return `<script id="__FLARE_RESUMABLE__" type="application/json"${n}>${json}</script>`;
}

export function renderPage(Component, props = {}, opts = {}) {
	const nonce = opts.nonce ?? autoNonce();
	const nonceAttr = ` nonce="${nonce}"`;
	const ssrTimeout = opts.ssrTimeout ?? 10000;

	let vnodes, headCtx;
	if (opts.head) {
		headCtx = opts.head;
		vnodes = Component(props);
	} else {
		setHeadContext({ title: null, meta: [], links: [] });
		vnodes = Component(props);
		headCtx = getHeadContext();
		opts = { ...opts, head: headCtx };
	}

	const resumableState = opts.resumableState || null;

	return new ReadableStream({
		async start(controller) {
			const ac = new AbortController();
			const timer = setTimeout(
				() => ac.abort(new Error("SSR timeout")),
				ssrTimeout,
			);
			try {
				for await (const chunk of renderComponent(
					() => vnodes,
					{},
					ac.signal,
				)) {
					if (ac.signal.aborted) break;
					controller.enqueue(new TextEncoder().encode(chunk));
				}
			} catch (err) {
				if (err?.name === "AbortError") {
					controller.enqueue(
						new TextEncoder().encode(
							`<div data-flare-error>SSR timeout after ${ssrTimeout}ms</div>`,
						),
					);
				} else {
					const stack = remapStack(err.stack, process.cwd());
					const msg = escapeHtml(err.message);
					const trace = stack ? `\n<pre>${escapeHtml(stack)}</pre>` : "";
					const errHtml = `<div data-flare-error>${msg}${trace}</div>`;
					controller.enqueue(new TextEncoder().encode(errHtml));
				}
			} finally {
				clearTimeout(timer);
			}

			for (const [key, value] of Object.entries(props)) {
				if (
					value != null &&
					typeof value === "object" &&
					Symbol.asyncIterator in value
				) {
					controller.enqueue(
						new TextEncoder().encode(
							`<script type="flare/defer" data-key="${key}"${nonceAttr}>`,
						),
					);
					try {
						for await (const chunk of value) {
							if (ac.signal.aborted) break;
							const json = JSON.stringify({ key, data: chunk });
							controller.enqueue(new TextEncoder().encode(`${json}\n`));
						}
					} catch {}
					controller.enqueue(new TextEncoder().encode(`</script>`));
				}
			}
			controller.close();
		},
	});
}

function buildCsp(nonce) {
	return [
		`default-src 'self'`,
		`script-src 'strict-dynamic' 'nonce-${nonce}'`,
		`style-src 'unsafe-inline'`,
		`img-src 'self' data:`,
		`connect-src 'self'`,
		`frame-ancestors 'none'`,
		`form-action 'self'`,
		`base-uri 'none'`,
		`object-src 'none'`,
	].join("; ");
}

export function htmlDocument(bodyStream, opts = {}) {
	const { viewTransition = true, nonce = "" } = opts;
	const csp =
		typeof opts.csp === "string"
			? opts.csp
			: opts.csp !== false
				? buildCsp(nonce)
				: null;
	const head = opts.head || { title: "Flare App", meta: [], links: [] };
	const title = head.title || "Flare App";
	const encoder = new TextEncoder();
	const n = nonce ? ` nonce="${nonce}"` : "";
	const csrf = opts.csrf || randomId();
	const resumableInline = opts.resumableState
		? getResumableInline(opts.resumableState, nonce)
		: "";

	const transitionInline = viewTransition
		? `<script${n}>
if (document.startViewTransition) {
	var origPushState = history.pushState;
	var origReplaceState = history.replaceState;
	history.pushState = function() {
		var result = origPushState.apply(this, arguments);
		document.startViewTransition(function() {});
		return result;
	};
	history.replaceState = function() {
		var result = origReplaceState.apply(this, arguments);
		document.startViewTransition(function() {});
		return result;
	};
	document.addEventListener("flare:navigate", function(e) {
		if (e.detail?.viewTransition !== false) {
			document.startViewTransition(function() {});
		}
	});
}
</script>`
		: "";

	const metaHtml = head.meta
		.map((m) => {
			const attrs = [];
			if (m.name) attrs.push(`name="${escapeHtml(m.name)}"`);
			if (m.property) attrs.push(`property="${escapeHtml(m.property)}"`);
			if (m.content) attrs.push(`content="${escapeHtml(m.content)}"`);
			return `<meta ${attrs.join(" ")}>`;
		})
		.join("\n");

	const linksHtml = head.links
		.map((l) => {
			const attrs = [];
			if (l.rel) attrs.push(`rel="${escapeHtml(l.rel)}"`);
			if (l.href) attrs.push(`href="${escapeHtml(l.href)}"`);
			return `<link ${attrs.join(" ")}>`;
		})
		.join("\n");

	const header = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>${escapeHtml(title)}</title>
${metaHtml}
${linksHtml}
<meta name="view-transition" content="same-origin">
<meta name="flare-csrf" content="${csrf}">
${csp ? `<meta http-equiv="Content-Security-Policy" content="${escapeHtml(csp)}">` : ""}
${transitionInline}
${getDeferredInline(nonce)}
${resumableInline}
<script${n}>window.__flare_csrf = "${csrf}";</script>
</head>
<body>
<div id="app">`;

	const footer = `</div>
</body>
</html>`;

	return new ReadableStream({
		async start(controller) {
			controller.enqueue(encoder.encode(header));
			if (bodyStream) {
				const reader = bodyStream.getReader();
				while (true) {
					const { done, value } = await reader.read();
					if (done) break;
					controller.enqueue(value);
				}
			}
			controller.enqueue(encoder.encode(footer));
			controller.close();
		},
	});
}
