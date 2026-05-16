import { renderComponent } from "@flare/runtime";
import { setHeadContext, getHeadContext } from "@flare/runtime/head";

function escapeHtml(str) {
	return String(str)
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;")
		.replace(/'/g, "&#39;");
}

function autoNonce() {
	if (typeof crypto !== "undefined" && crypto.randomUUID) {
		return crypto.randomUUID();
	}
	return Date.now().toString(36) + Math.random().toString(36).slice(2);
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

export function renderPage(Component, props = {}, opts = {}) {
	const nonce = opts.nonce ?? autoNonce();
	const nonceAttr = ` nonce="${nonce}"`;
	const ssrTimeout = opts.ssrTimeout ?? 10000;

	setHeadContext({ title: null, meta: [], links: [] });
	const vnodes = Component(props);
	const headCtx = getHeadContext();

	opts = { ...opts, head: headCtx };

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
					const errHtml = `<div data-flare-error>${escapeHtml(err.message)}</div>`;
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
					} catch {
						/* stream error — skip remaining chunks */
					}
					controller.enqueue(new TextEncoder().encode(`</script>`));
				}
			}
			controller.close();
		},
	});
}

export function renderLayout(Component, content) {
	const vnodes = Component({ children: content });
	return renderComponent(() => vnodes, {});
}

export function htmlDocument(bodyStream, opts = {}) {
	const { viewTransition = true, nonce = "" } = opts;
	const head = opts.head || { title: "Flare App", meta: [], links: [] };
	const title = head.title || "Flare App";
	const encoder = new TextEncoder();
	const n = nonce ? ` nonce="${nonce}"` : "";
	const csrf = opts.csrf || autoNonce();

	const transitionInline = viewTransition
		? `<script${n}>
if (document.startViewTransition) {
	var orig = history.pushState;
	history.pushState = function() {
		if (document.startViewTransition) {
			document.startViewTransition(function() { return orig.apply(history, arguments); });
		} else {
			orig.apply(history, arguments);
		}
	};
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
${transitionInline}
${getDeferredInline(nonce)}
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
