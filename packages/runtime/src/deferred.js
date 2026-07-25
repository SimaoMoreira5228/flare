let _deferredInitialized = false;

export function resetDeferredInit() {
	_deferredInitialized = false;
}

export function initDeferredResolver() {
	if (_deferredInitialized) return;
	_deferredInitialized = true;

	if (typeof window !== "undefined" && window.__flare_deferred) {
		for (const s of document.querySelectorAll('script[type="flare/defer"]')) {
			try {
				for (const line of s.textContent.trim().split("\n")) {
					if (!line) continue;
					const { key, data } = JSON.parse(line);
					window.__flare_deferred[key] = data;
				}
			} catch (e) {
				console.warn("[flare] Failed to parse deferred data:", e);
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
