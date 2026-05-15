import { signal, derived, effect, batch } from './signals.js';

export { signal, derived, effect, batch };

let islandId = 0;

// HACK: hydration re-renders into existing server DOM. True DOM reuse TBD.
export function hydrate(Component, opts = {}) {
	const { client, props } = opts;
	const name = opts.id || Component.name || `island_${islandId++}`;

	const doHydrate = () => {
		const root = document.querySelector(`[data-flare-island="${name}"]`);
		if (root) {
			root.innerHTML = '';
		}
		const parent = root || document.body;
		const result = Component(props || {});
		if (Array.isArray(result)) {
			for (const child of result) {
				if (child instanceof Node) parent.appendChild(child);
			}
		}
		if (root) root.setAttribute('data-flare-hydrated', '');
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
				if (target) observer.observe(target);
				else doHydrate();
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
