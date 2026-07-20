export { $signal, $derived, $effect, batch, root, untrack } from "./signals.js";
export {
	h,
	mount,
	insert,
	template,
	$if,
	$each,
	$await as _legacy_$await,
	hot,
} from "./dom.js";
export { $await } from "./await.js";
export { Result, $ok, $error } from "./result.js";
export { $head } from "./head.js";
export { hydrate, rehydrateIslands, disposeAllIslands } from "./hydrate.js";
export {
	initDeferredResolver,
	getDeferredData,
	onDeferredData,
} from "./deferred.js";

export { renderComponent } from "./ssr.js";
