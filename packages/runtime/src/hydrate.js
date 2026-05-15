import { signal, derived, effect, batch } from './signals.js';

export { signal, derived, effect, batch };

let islandRegistry = new Map();
let islandId = 0;

export function registerIsland(name, Component) {
	islandRegistry.set(name, Component);
}

// HACK: hydrate reuses server-rendered DOM — walks existing elements and attaches
// event listeners + signal subscriptions. Falls back to fresh mount if no server DOM.
export function hydrate(Component, opts = {}) {
	const { client, props } = opts;
	const name = opts.id || Component.name || `island_${islandId++}`;

	const doHydrate = () => {
		const root = document.querySelector(`[data-flare-island="${name}"]`);
		if (!root) {
			// No server HTML — create from scratch (mount mode fallback)
			const vnodes = Component(props || {});
			const parent = document.body;
			if (Array.isArray(vnodes)) {
				for (const child of vnodes) {
					if (child instanceof Node) parent.appendChild(child);
				}
			}
			return;
		}

		// WARN: component creates new DOM via h() but we attach to existing DOM
		// we let effects target the existing root
		const _cleanup = Component(props || {});

		if (root._flareEvents) {
			for (const [event, handler] of root._flareEvents) {
				root.addEventListener(event, handler);
			}
		}

		root.setAttribute('data-flare-hydrated', '');
	};

	switch (client) {
		case 'load':
			doHydrate();
			break;
		case 'visible':
			if (typeof IntersectionObserver !== 'undefined') {
				const observer = new IntersectionObserver((entries) => {
					for (const entry of entries) {
						if (entry.isIntersecting) {
							observer.disconnect();
							doHydrate();
						}
					}
				});
				const target = document.querySelector(`[data-flare-island="${name}"]`);
				if (target) {
					observer.observe(target);
				} else {
					doHydrate(); // fallback: no server DOM
				}
			} else {
				doHydrate();
			}
			break;
		case 'idle':
			if (typeof requestIdleCallback !== 'undefined') {
				requestIdleCallback(doHydrate, { timeout: 2000 });
			} else {
				setTimeout(doHydrate, 200);
			}
			break;
		default:
			doHydrate();
	}
}

export function destroyAll() {
	for (const el of document.querySelectorAll('[data-flare-hydrated]')) {
		el.removeAttribute('data-flare-hydrated');
	}
}
