const deferred = {};
let initialized = false;

export function initDeferredResolver() {
	if (initialized) return;
	initialized = true;
	processScripts();
	const observer = new MutationObserver(() => processScripts());
	observer.observe(document.documentElement, {
		childList: true,
		subtree: true,
	});
}

export function getDeferredData(key) {
	const data = deferred[key];
	delete deferred[key];
	return data;
}

export function onDeferredData(key, callback) {
	if (key in deferred) {
		callback(deferred[key]);
		delete deferred[key];
		return;
	}
	const handler = (e) => {
		if (e.detail.key === key) {
			callback(e.detail.data);
			delete deferred[key];
			document.removeEventListener("flare:deferred", handler);
		}
	};
	document.addEventListener("flare:deferred", handler);
}

function processScripts() {
	for (const script of document.querySelectorAll(
		'script[type="flare/defer"]',
	)) {
		try {
			const lines = script.textContent.trim().split("\n");
			for (const line of lines) {
				if (!line) continue;
				const { key, data } = JSON.parse(line);
				deferred[key] = data;
				document.dispatchEvent(
					new CustomEvent("flare:deferred", { detail: { key, data } }),
				);
			}
		} catch {
			// skip malformed scripts
		}
		script.remove();
	}
}
