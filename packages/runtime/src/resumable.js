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

export function clearHandlers() {
	_handlerTable.clear();
}

export function resumeComponent(rootNode, Component, state) {
	if (!Component.__flare_createInstance) return;
	const inst = Component.__flare_createInstance(state || {});
	const els = rootNode.querySelectorAll("[data-flare-handler-id]");
	for (const el of els) {
		const handlerId = el.getAttribute("data-flare-handler-id");
		const event = el.getAttribute("data-flare-event");
		if (handlerId && event) {
			const handler = resolveHandler(handlerId);
			if (handler) {
				el.addEventListener(event, handler);
			} else {
				console.warn("[flare] Unknown resumable handler:", handlerId);
			}
		}
	}
	rootNode.setAttribute("data-flare-resumed", "");
	return inst;
}

export function attachListener(el, event, handler) {
	el.addEventListener(event, handler);
}
