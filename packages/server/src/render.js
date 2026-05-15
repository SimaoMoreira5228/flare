import { renderComponent } from "@flare/runtime";

function escapeHtml(str) {
	return String(str)
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;")
		.replace(/'/g, "&#39;");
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
	// SAFETY: [BREAKING] The nonce should be cryptographically secure and rotated per request. Current impl relies on user-provided opts, but we should enforce auto-generation in production adapters.
	const nonceAttr = opts.nonce ? ` nonce="${opts.nonce}"` : "";
	return new ReadableStream({
		async start(controller) {
			try {
				const vnodes = Component(props);
				// FIXME: [BREAKING] No timeout handling for SSR streams. A hanging signal or async generator can hang the entire HTTP response indefinitely. Need a global SSR timeout (e.g. 5-10s).
				for await (const chunk of renderComponent(() => vnodes, {})) {
					controller.enqueue(new TextEncoder().encode(chunk));
				}
			} catch (err) {
				const errHtml = `<div data-flare-error>${escapeHtml(err.message)}</div>`;
				controller.enqueue(new TextEncoder().encode(errHtml));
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
	const { viewTransition = true, title = "Flare App", nonce = "" } = opts;
	const encoder = new TextEncoder();
	const n = nonce ? ` nonce="${nonce}"` : "";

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

	const header = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>${escapeHtml(title)}</title>
<meta name="view-transition" content="same-origin">
<meta name="flare-csrf" content="${opts.csrf || ""}">
${transitionInline}
${getDeferredInline(nonce)}
<script${n}>window.__flare_csrf = "${opts.csrf || ""}";</script>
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
