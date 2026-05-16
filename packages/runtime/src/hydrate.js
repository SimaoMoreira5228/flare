import {
	$signal,
	$derived,
	$effect,
	batch,
	root as createRoot,
} from "./signals.js";
import { setHydrationContext, insert } from "./dom.js";

export { $signal, $derived, $effect, batch };

let islandId = 0;

export function hydrate(Component, opts = {}) {
	const { client, props } = opts;
	const name = opts.id || Component.name || `island_${islandId++}`;

	const render = () => {
		const rootNode = document.querySelector(`[data-flare-island="${name}"]`);
		if (!rootNode) return;

		const walker = document.createTreeWalker(
			rootNode,
			NodeFilter.SHOW_COMMENT,
			null,
			false,
		);

		createRoot((_cleanup) => {
			let claimedIndex = 0;
			const allChildren = Array.from(rootNode.childNodes);

			setHydrationContext({
				claim() {
					if (claimedIndex >= allChildren.length) return null;
					const node = allChildren[claimedIndex];
					if (
						node.nodeValue === "f:c" ||
						node.nodeValue === "/f:c" ||
						node.nodeValue?.startsWith("hmr-")
					) {
						claimedIndex++;
						return this.claim();
					}
					claimedIndex++;
					return node;
				},
				register(parent, accessor, _anchor) {
					while (true) {
						const marker = walker.nextNode();
						if (!marker) break;
						if (marker.nodeValue === "f:r") {
							const startMarker = marker;
							let endMarker;
							const nodes = [];
							let curr = startMarker.nextSibling;
							while (curr && curr.nodeValue !== "/f:r") {
								nodes.push(curr);
								curr = curr.nextSibling;
							}
							endMarker = curr;

							if (typeof accessor === "function") {
								const currentHydration = hydration;
								setHydrationContext(null);
								insert(parent, accessor, endMarker, nodes);
								setHydrationContext(currentHydration);
							}
							return;
						}
					}
				},
			});

			Component(props || {});
			setHydrationContext(null);
		});

		rootNode.setAttribute("data-flare-hydrated", "");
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
