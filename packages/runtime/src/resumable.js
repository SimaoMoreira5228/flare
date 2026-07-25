const RESUMABLE_STATE_KEY = "__FLARE_RESUMABLE__";
const _handlerTable = new Map();

export function resolveHandler(name) {
	if (_handlerTable.has(name)) return _handlerTable.get(name);
	return null;
}

export function registerHandler(name, handler) {
	_handlerTable.set(name, handler);
}

export function isResumable() {
	if (typeof document === "undefined") return false;
	const el = document.getElementById(RESUMABLE_STATE_KEY);
	return el !== null;
}

export function getResumableState() {
	if (typeof document === "undefined") return null;
	const el = document.getElementById(RESUMABLE_STATE_KEY);
	if (!el) return null;
	try {
		return JSON.parse(el.textContent || "{}");
	} catch (e) {
		console.warn("[flare] Failed to parse resumable state:", e);
		return null;
	}
}

export function resumeComponent(Component, opts = {}) {
	const state = getResumableState();
	if (!state) {
		return () => {};
	}

	const rootNode =
		document.querySelector(
			`[data-flare-island="${opts.id || Component.name || "root"}"]`,
		) || document.getElementById("app");

	if (!rootNode) return () => {};

	if (state.listeners) {
		for (const listener of state.listeners) {
			const el = rootNode.querySelector(listener.selector);
			if (el && typeof listener.handler === "string") {
				const handler = resolveHandler(listener.handler);
				if (handler) {
					el.addEventListener(listener.event, handler);
				} else {
					console.warn("[flare] Unknown resumable handler:", listener.handler);
				}
			}
		}
	}

	rootNode.setAttribute("data-flare-resumed", "");

	return () => {};
}

export function attachListener(el, event, handler) {
	el.addEventListener(event, handler);
}
