import { $effect, root } from "./signals.js";

let hydration = null;

export function setHydrationContext(ctx) {
	hydration = ctx;
}
const _templateCache = new Map();
export function template(html) {
	if (!_templateCache.has(html)) {
		const t = document.createElement("template");
		t.innerHTML = html;
		_templateCache.set(html, t);
	}
	const t = _templateCache.get(html);
	return () => {
		if (hydration?.claim) {
			const node = hydration.claim();
			if (node) return node;
		}
		return t.content.cloneNode(true);
	};
}

export function insert(parent, accessor, anchor = null, initialNodes = null) {
	if (hydration?.register) {
		hydration.register(parent, accessor, anchor);
		return;
	}

	if (typeof accessor !== "function") {
		const val = accessor;
		const nodes = Array.isArray(val)
			? val
			: [val instanceof Node ? val : document.createTextNode(String(val))];
		if (!initialNodes) {
			for (const node of nodes) parent.insertBefore(node, anchor);
		}
		return nodes;
	}

	let currentNodes = initialNodes || [];

	$effect(() => {
		const val = accessor();
		const newNodes = [];
		const flatten = (v) => {
			if (v == null) return;
			if (Array.isArray(v)) {
				for (const item of v) flatten(item);
			} else if (v instanceof Node) {
				newNodes.push(v);
			} else {
				newNodes.push(document.createTextNode(String(v)));
			}
		};
		flatten(val);

		if (newNodes.length === 0 && currentNodes.length === 0) return;

		if (
			currentNodes.length === 1 &&
			currentNodes[0].nodeType === 3 &&
			newNodes.length === 1 &&
			newNodes[0].nodeType === 3
		) {
			currentNodes[0].nodeValue = newNodes[0].nodeValue;
			return;
		}

		reconcileArrays(parent, currentNodes, newNodes, anchor);
		currentNodes = newNodes;
	});
}

function reconcileArrays(parent, a, b, anchor) {
	let aEnd = a.length;
	let bEnd = b.length;
	let aStart = 0;
	let bStart = 0;

	while (aStart < aEnd && bStart < bEnd && a[aStart] === b[bStart]) {
		aStart++;
		bStart++;
	}

	while (aStart < aEnd && bStart < bEnd && a[aEnd - 1] === b[bEnd - 1]) {
		aEnd--;
		bEnd--;
	}

	if (aStart === aEnd) {
		const nextNode = bEnd < b.length ? b[bEnd] : anchor;
		for (let i = bStart; i < bEnd; i++) {
			parent.insertBefore(b[i], nextNode);
		}
	} else if (bStart === bEnd) {
		for (let i = aStart; i < aEnd; i++) {
			a[i].remove();
		}
	} else if (aEnd - aStart <= 2 && bEnd - bStart <= 2) {
		for (let i = bStart; i < bEnd; i++) {
			parent.insertBefore(b[i], bEnd < b.length ? b[bEnd] : anchor);
		}
		for (let i = aStart; i < aEnd; i++) {
			if (!b.includes(a[i])) a[i].remove();
		}
	} else {
		const map = new Map();
		for (let i = aStart; i < aEnd; i++) {
			map.set(a[i], i);
		}

		let nextNode = bEnd < b.length ? b[bEnd] : anchor;

		for (let i = bEnd - 1; i >= bStart; i--) {
			const node = b[i];
			if (map.has(node)) {
				map.delete(node);
			}
			parent.insertBefore(node, nextNode);
			nextNode = node;
		}

		for (const node of map.keys()) {
			node.remove();
		}
	}
}

export function $if(parent, condition, consequent, alternate, anchor) {
	let currentBranch;
	let currentNodes = [];
	let dispose = null;

	$effect(() => {
		const val = condition();
		const nextBranch = !!val;
		if (currentBranch === nextBranch) return;

		if (dispose) dispose();

		root((cleanup) => {
			dispose = cleanup;
			const fn = val ? consequent : alternate;
			let nodes = fn ? fn() : [];
			if (!Array.isArray(nodes)) nodes = [nodes];

			reconcileArrays(parent, currentNodes, nodes, anchor);
			currentNodes = nodes;
		});

		currentBranch = nextBranch;
	});
}

export function $await(parent, promiseFn, pendingFn, thenFn, onError, anchor) {
	let currentDispose = null;
	let currentNodes = [];
	let currentVersion = 0;

	const swapTo = (nodes, dispose) => {
		if (currentDispose) currentDispose();
		for (const n of currentNodes) n.remove();
		currentDispose = null;
		currentNodes = [];
		if (!nodes || nodes.length === 0) return;
		root((cleanup) => {
			currentDispose = cleanup;
			if (dispose) currentDispose = dispose;
			currentNodes = nodes;
			for (let i = nodes.length - 1; i >= 0; i--)
				parent.insertBefore(nodes[i], anchor);
		});
	};

	$effect(() => {
		const promise = promiseFn();
		const version = ++currentVersion;

		swapTo(pendingFn ? pendingFn() : []);

		Promise.resolve(promise).then((result) => {
			if (version !== currentVersion) return;
			if (result && typeof result === "object" && "ok" in result) {
				if (result.ok) {
					if (!thenFn) {
						swapTo([]);
						return;
					}
					root((cleanup) => {
						const nodes = thenFn(result.value);
						swapTo(Array.isArray(nodes) ? nodes : [nodes].flat(), cleanup);
					});
				} else {
					if (!onError) {
						swapTo([]);
						return;
					}
					root((cleanup) => {
						const nodes = onError(result.error);
						swapTo(Array.isArray(nodes) ? nodes : [nodes].flat(), cleanup);
					});
				}
			} else {
				if (!thenFn) {
					swapTo([]);
					return;
				}
				root((cleanup) => {
					const nodes = thenFn(result);
					swapTo(Array.isArray(nodes) ? nodes : [nodes].flat(), cleanup);
				});
			}
		});
	});
}

export function $each(parent, iterable, keyFn, mapFn, anchor) {
	let currentKeys = [];
	let currentNodes = [];
	let currentDisposers = [];

	$effect(() => {
		const newItems = iterable();
		const newKeys = newItems.map((item, i) => (keyFn ? keyFn(item, i) : i));
		const newNodes = [];
		const newDisposers = [];

		const oldKeyMap = new Map();
		for (let i = 0; i < currentKeys.length; i++) {
			oldKeyMap.set(currentKeys[i], i);
		}

		for (let i = 0; i < newItems.length; i++) {
			const key = newKeys[i];
			const oldIndex = oldKeyMap.get(key);
			if (oldIndex !== undefined) {
				newNodes.push(currentNodes[oldIndex]);
				newDisposers.push(currentDisposers[oldIndex]);
				oldKeyMap.delete(key);
			} else {
				let nodes;
				let dispose;
				root((cleanup) => {
					dispose = cleanup;
					nodes = mapFn(newItems[i], i);
					if (!Array.isArray(nodes)) nodes = [nodes];
				});
				newNodes.push(nodes);
				newDisposers.push(dispose);
			}
		}

		for (const index of oldKeyMap.values()) {
			currentDisposers[index]();
			for (const node of currentNodes[index]) node.remove();
		}

		let nextAnchor = anchor;
		for (let i = newNodes.length - 1; i >= 0; i--) {
			const nodes = newNodes[i];
			if (nodes.length > 0) {
				if (nodes[nodes.length - 1].nextSibling !== nextAnchor) {
					for (let j = nodes.length - 1; j >= 0; j--) {
						parent.insertBefore(nodes[j], nextAnchor);
					}
				}
				nextAnchor = nodes[0];
			}
		}

		currentKeys = newKeys;
		currentNodes = newNodes;
		currentDisposers = newDisposers;
	});
}

export function spread(el, props) {
	if (props == null || typeof props !== "object") return;
	for (const key of Object.keys(props)) {
		const val = props[key];
		if (val != null && typeof val !== "boolean") {
			el.setAttribute(key, String(val));
		} else if (typeof val === "boolean") {
			if (val) el.setAttribute(key, "");
			else el.removeAttribute(key);
		} else {
			el.removeAttribute(key);
		}
	}
}

export function viewTransition(fn) {
	if (typeof document !== "undefined" && document.startViewTransition) {
		const t = document.startViewTransition(() => fn());
		return t.finished;
	}
	return Promise.resolve(fn());
}

export function mount(Component, target) {
	const parent =
		typeof target === "string" ? document.querySelector(target) : target;
	if (!parent) throw new Error(`Flare mount target not found: ${target}`);
	if (parent.__flare_dispose) {
		parent.__flare_dispose();
	}
	parent.innerHTML = "";
	let dispose;
	root((cleanup) => {
		dispose = cleanup;
		insert(parent, Component);
	});
	const unmount = () => {
		dispose();
		parent.innerHTML = "";
		delete parent.__flare_dispose;
	};
	parent.__flare_dispose = unmount;
	return unmount;
}

const HMR_DATA = new Map();

export function hot(Component, id) {
	if (HMR_DATA.has(id)) {
		const data = HMR_DATA.get(id);
		data.impl = Component;
		data.instances.forEach((update) => {
			update();
		});
		return data.proxy;
	}

	const data = {
		impl: Component,
		instances: new Set(),
		proxy: null,
	};

	data.proxy = function HMRProxy(props) {
		const start = document.createComment(`hmr-start:${id}`);
		const end = document.createComment(`hmr-end:${id}`);
		let currentNodes = [];

		const update = () => {
			const val = data.impl(props);
			const newNodes = [];
			const flatten = (v) => {
				if (v == null) return;
				if (Array.isArray(v)) {
					for (const item of v) flatten(item);
				} else if (v instanceof Node) {
					newNodes.push(v);
				} else {
					newNodes.push(document.createTextNode(String(v)));
				}
			};
			flatten(val);

			const parent = start.parentNode;
			if (parent) {
				reconcileArrays(parent, currentNodes, newNodes, end);
				currentNodes = newNodes;
			}
		};

		data.instances.add(update);

		const initial = data.impl(props);
		const initialNodes = [];
		const flattenInitial = (v) => {
			if (v == null) return;
			if (Array.isArray(v)) {
				for (const item of v) flattenInitial(item);
			} else if (v instanceof Node) {
				initialNodes.push(v);
			} else {
				initialNodes.push(document.createTextNode(String(v)));
			}
		};
		flattenInitial(initial);
		currentNodes = initialNodes;

		return [start, ...initialNodes, end];
	};

	HMR_DATA.set(id, data);
	return data.proxy;
}
