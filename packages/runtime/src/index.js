export { signal, derived, effect, batch, $if, $each } from "./signals.js";
export { h, text, mount } from "./dom.js";
export { hydrate, registerIsland, destroyAll } from "./hydrate.js";
export {
	initDeferredResolver,
	getDeferredData,
	onDeferredData,
} from "./deferred.js";

// WARN: renderComponent is server-only — re-exported for SSR bundles only
export { renderComponent } from "./dom.js";
