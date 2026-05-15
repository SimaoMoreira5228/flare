import { Readable } from 'stream';
import { renderComponent } from '@flare/runtime';
import { initDeferredResolver, getDeferredData } from '@flare/runtime/deferred';

export function renderPage(Component, props = {}) {
	return new ReadableStream({
		async start(controller) {
			try {
				const vnodes = Component(props);
				const html = renderComponent(() => vnodes, {});
				controller.enqueue(new TextEncoder().encode(html));
			} catch (err) {
				const errHtml = `<div data-flare-error>${escapeHtml(err.message)}</div>`;
				controller.enqueue(new TextEncoder().encode(errHtml));
			}

			for (const [key, value] of Object.entries(props)) {
				if (value != null && typeof value === 'object' && Symbol.asyncIterator in value) {
					controller.enqueue(
						new TextEncoder().encode(`<script type="flare/defer" data-key="${key}">`)
					);
					try {
						for await (const chunk of value) {
							const json = JSON.stringify({ key, data: chunk });
							controller.enqueue(new TextEncoder().encode(`${json}\n`));
						}
					} catch { /* stream error — skip remaining chunks */ }
					controller.enqueue(new TextEncoder().encode(`</script>`));
				}
			}
			controller.close();
		}
	});
}

export function renderLayout(Component, content) {
	const vnodes = Component({ children: content });
	return renderComponent(() => vnodes, {});
}

export function htmlDocument(bodyStream, opts = {}) {
	const { viewTransition = true } = opts;
	const encoder = new TextEncoder();
	const transitionInline = viewTransition ? `
<script>
if (document.startViewTransition) {
	const orig = history.pushState;
	history.pushState = function() {
		if (document.startViewTransition) {
			document.startViewTransition(() => orig.apply(history, arguments));
		} else {
			orig.apply(history, arguments);
		}
	};
}
</script>` : '';

	const header = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Flare App</title>
<meta name="view-transition" content="same-origin">${transitionInline}
<script type="module">
import { initDeferredResolver } from '/@id/__x00__@flare/runtime/deferred';
initDeferredResolver();
</script>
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
		}
	});
}

function escapeHtml(str) {
	return String(str).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}
