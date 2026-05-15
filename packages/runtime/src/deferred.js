const deferred = {};
let initialized = false;

export function initDeferredResolver() {
	if (initialized) return;
	initialized = true;

	processScripts();

	const observer = new MutationObserver(() => processScripts());
	observer.observe(document.documentElement, { childList: true, subtree: true });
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
	// FIXME: proper event-based waiting for deferred data not yet in DOM
	// For now, poll on a short interval
	const interval = setInterval(() => {
		if (key in deferred) {
			callback(deferred[key]);
			delete deferred[key];
			clearInterval(interval);
		}
	}, 50);
}

function processScripts() {
	for (const script of document.querySelectorAll('script[type="flare/defer"]')) {
		try {
			const key = script.dataset.key;
			const lines = script.textContent.trim().split('\n');
			for (const line of lines) {
				if (!line) continue;
				const { key: k, data } = JSON.parse(line);
				deferred[k] = data;
			}
		} catch {
			// skip malformed scripts
		}
		script.remove();
	}
}
