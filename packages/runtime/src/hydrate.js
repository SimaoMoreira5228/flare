import {
	$signal,
	$derived,
	$effect,
	batch,
	root as createRoot,
	setResumableValues,
} from "./signals.js";
import { setHydrationContext, insert } from "./dom.js";
import {
	isResumable,
	getResumableState,
	resumeComponent,
} from "./resumable.js";

export { $signal, $derived, $effect, batch };

let islandId = 0;

const islandRegistry = new Map();

function scheduleHydration(client, render, name) {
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

function createElementFromVNode(vnode) {
	if (!vnode || typeof vnode !== "object" || !vnode.tag) return null;
	const el = document.createElement(vnode.tag);
	if (vnode.attrs) {
		for (const [key, val] of Object.entries(vnode.attrs)) {
			if (val != null) el.setAttribute(key, String(val));
		}
	}
	if (vnode.children) {
		for (const child of vnode.children) {
			const childEl = createElementFromVNode(child);
			if (childEl) el.appendChild(childEl);
		}
	}
	return el;
}

function createHydrator(Component, opts) {
	const name = opts.id || Component.name || `island_${islandId++}`;
	const { client, props } = opts;
	let dispose = null;

	const render = () => {
		try {
			const entry = islandRegistry.get(name);
			const container = entry?.container;
			let rootNode = document.querySelector(`[data-flare-island="${name}"]`);
			if (!rootNode && container && container.parentNode) {
				rootNode = container;
			}

			if (!rootNode) return;

			const hasSsrContent = rootNode.childNodes.length > 0;

			if (!hasSsrContent) {
				const result = Component(props || {});
				if (result && Array.isArray(result)) {
					for (const vnode of result) {
						const el = createElementFromVNode(vnode);
						if (el) rootNode.appendChild(el);
					}
				}
				rootNode.setAttribute("data-flare-hydrated", "");
				return;
			}

			createRoot((_cleanup) => {
				dispose = _cleanup;

				const walker = document.createTreeWalker(
					rootNode,
					NodeFilter.SHOW_COMMENT,
					null,
					false,
				);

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
									setHydrationContext(null);
									insert(parent, accessor, endMarker, nodes);
									setHydrationContext(this);
								}
								return;
							}
						}
					},
				});

				const resumable = isResumable();
				try {
					if (
						resumable &&
						typeof Component.__flare_createInstance === "function"
					) {
						const state = getResumableState();
						resumeComponent(rootNode, Component, state);
					} else {
						if (resumable) {
							setResumableValues(getResumableState());
						}
						Component(props || {});
					}
				} catch (e) {
					console.error("[flare] Island hydration error:", e);
					rootNode.innerHTML = `<div data-flare-error>Island failed to hydrate: ${e.message}`;
				}
				clearResumableValues();
				setHydrationContext(null);
			});

			rootNode.setAttribute("data-flare-hydrated", "");
		} catch (e) {
			console.error("[flare] Island render error:", e);
		}
	};

	const cleanup = () => {
		if (dispose) {
			dispose();
			dispose = null;
		}
	};

	return { name, client, render, cleanup };
}

export function hydrate(Component, opts = {}) {
	const { name, client, render, cleanup } = createHydrator(Component, opts);
	const container = document.createElement("div");
	container.setAttribute("data-flare-island", name);
	islandRegistry.set(name, { client, render, cleanup, container });
	scheduleHydration(client, render, name);
	return container;
}

export function rehydrateIslands() {
	for (const [name, entry] of islandRegistry) {
		const rootNode = document.querySelector(`[data-flare-island="${name}"]`);
		if (!rootNode) continue;
		if (rootNode.hasAttribute("data-flare-hydrated")) continue;
		entry.cleanup();
		scheduleHydration(entry.client, entry.render, name);
	}
}

export function disposeAllIslands() {
	for (const [, entry] of islandRegistry) {
		entry.cleanup();
	}
	islandRegistry.clear();
	disposeFrameworkIslands();
}

function disposeFrameworkIslands() {
	const reg = window.__flare_framework_islands;
	if (reg) {
		for (const [, dispose] of reg) {
			if (typeof dispose === "function") dispose();
		}
		reg.clear();
	}
}
