import { signal, derived, effect, batch } from "./signals.js";

export { signal, derived, effect, batch };

let islandId = 0;

// HACK: hydration currently clears server DOM and re-renders client-side.
// True hydration (attach events to existing DOM) requires per-node effect targeting.
export function hydrate(Component, opts = {}) {
	const { client, props } = opts;
	const name = opts.id || Component.name || `island_${islandId++}`;

	const render = () => {
		const root = document.querySelector(`[data-flare-island="${name}"]`);
		// HACK: [BREAKING] "Hydration" is currently just client-side re-rendering. This destroys any existing DOM, losing input focus, scroll position, and causing a layout shift. True hydration must attach to existing nodes.
		if (root) root.innerHTML = "";
		const parent = root || document.body;
		const result = Component(props || {});
		if (Array.isArray(result)) {
			for (const child of result) {
				if (child instanceof Node) parent.appendChild(child);
			}
		}
		if (root) root.setAttribute("data-flare-hydrated", "");
	};

	switch (client) {
		case "load":
			render();
			break;
		case "visible":
			if (typeof IntersectionObserver !== "undefined") {
				const observer = new IntersectionObserver((entries) => {
					for (const entry of entries) {
						if (entry.isIntersecting) {
							observer.disconnect();
							render();
						}
					}
				});
				const target = document.querySelector(`[data-flare-island="${name}"]`);
				if (target) observer.observe(target);
				else render();
			} else {
				render();
			}
			break;
		case "idle":
			if (typeof requestIdleCallback !== "undefined") {
				requestIdleCallback(render, { timeout: 2000 });
			} else {
				setTimeout(render, 200);
			}
			break;
		default:
			render();
	}
}
