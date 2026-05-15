// Deferred data runtime — reads from window.__flare_deferred (set by SSR inline script)
// or falls back to scanning remaining script[type="flare/defer"] nodes.

export function initDeferredResolver() {
	if (initDeferredResolver._done) return;
	initDeferredResolver._done = true;

	if (typeof window !== "undefined" && window.__flare_deferred) {
		// Already resolved by SSR inline script — process remaining nodes
		for (const s of document.querySelectorAll('script[type="flare/defer"]')) {
			try {
				for (const line of s.textContent.trim().split("\n")) {
					if (!line) continue;
					const { key, data } = JSON.parse(line);
					window.__flare_deferred[key] = data;
				}
			} catch {
				/* skip */
			}
			s.remove();
		}
	}
}

export function getDeferredData(key) {
	if (typeof window === "undefined" || !window.__flare_deferred)
		return undefined;
	const data = window.__flare_deferred[key];
	delete window.__flare_deferred[key];
	return data;
}

export function onDeferredData(key, callback) {
	const data = getDeferredData(key);
	if (data !== undefined) {
		callback(data);
		return;
	}
	const handler = (e) => {
		if (e.detail.key === key) {
			callback(e.detail.data);
			document.removeEventListener("flare:deferred", handler);
		}
	};
	document.addEventListener("flare:deferred", handler);
}
