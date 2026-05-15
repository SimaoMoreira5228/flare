import { effect, root } from "./signals.js";

export function template(html) {
	const t = document.createElement("template");
	t.innerHTML = html;
	return () => t.content.cloneNode(true);
}

export function insert(parent, accessor, anchor = null) {
	if (typeof accessor !== "function") {
		const val = accessor;
		const nodes = Array.isArray(val)
			? val
			: [val instanceof Node ? val : document.createTextNode(String(val))];
		for (const node of nodes) parent.insertBefore(node, anchor);
		return nodes;
	}

	let currentNodes = [];

	effect(() => {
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
	let map = null;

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
	} else {
		map = new Map();
		for (let i = aStart; i < aEnd; i++) {
			map.set(a[i], i);
		}

		let nextNode = bEnd < b.length ? b[bEnd] : anchor;

		for (let i = bEnd - 1; i >= bStart; i--) {
			const node = b[i];
			const oldIndex = map.get(node);
			if (oldIndex !== undefined) {
				map.delete(node);
				parent.insertBefore(node, nextNode);
			} else {
				parent.insertBefore(node, nextNode);
			}
			nextNode = node;
		}

		for (const node of map.keys()) {
			node.remove();
		}
	}
}

export function $if(condition, consequent, alternate) {
	let currentBranch;
	let currentNodes = [];
	let dispose = null;

	return () => {
		const val = typeof condition === "function" ? condition() : condition;
		const nextBranch = val ? 1 : 0;
		if (currentBranch === nextBranch) {
			return currentNodes;
		}

		if (dispose) dispose();

		let nodes;
		root((cleanup) => {
			dispose = cleanup;
			const fn = val ? consequent : alternate;
			nodes = fn ? fn() : [];
			if (!Array.isArray(nodes)) nodes = [nodes];
		});

		currentBranch = nextBranch;
		currentNodes = nodes;
		return currentNodes;
	};
}

export function $each(iterable, keyFn, mapFn) {
	let currentKeys = [];
	let currentNodes = [];
	let currentDisposers = [];

	return () => {
		const newItems = typeof iterable === "function" ? iterable() : iterable;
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
		}

		currentKeys = newKeys;
		currentNodes = newNodes;
		currentDisposers = newDisposers;

		return newNodes.flat();
	};
}

export function mount(Component, target) {
	const parent =
		typeof target === "string" ? document.querySelector(target) : target;
	if (!parent) throw new Error(`Flare mount target not found: ${target}`);
	parent.innerHTML = "";
	let dispose;
	root((cleanup) => {
		dispose = cleanup;
		insert(parent, Component);
	});
	return () => {
		dispose();
		parent.innerHTML = "";
	};
}

export function renderComponent() {
	throw new Error("renderComponent is server-only");
}

const HMR_DATA = new Map();

export function hot(Component, id) {
	if (HMR_DATA.has(id)) {
		const data = HMR_DATA.get(id);
		data.impl = Component;
		data.instances.forEach((update) => update());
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
