let currentEffect = null;
let currentOwner = null;
const pendingEffects = new Set();
const pendingRafEffects = new Set();
let batchDepth = 0;
let rafScheduled = false;

function scheduleBatch() {
	if (batchDepth > 0) return;
	queueMicrotask(flushBatch);
}

function flushBatch() {
	const effects = [...pendingEffects];
	pendingEffects.clear();
	for (const eff of effects) {
		if (eff._dirty) eff._run();
	}
}

function scheduleRafBatch() {
	if (rafScheduled || batchDepth > 0) return;
	rafScheduled = true;
	requestAnimationFrame(() => {
		rafScheduled = false;
		const effects = [...pendingRafEffects];
		pendingRafEffects.clear();
		for (const eff of effects) {
			if (eff._dirty) eff._run();
		}
	});
}

export function root(fn) {
	const prevOwner = currentOwner;
	const prevEffect = currentEffect;
	const owner = { _cleanups: [] };
	currentOwner = owner;
	currentEffect = null;
	try {
		return fn(() => {
			for (const c of owner._cleanups) c();
			owner._cleanups = [];
		});
	} finally {
		currentOwner = prevOwner;
		currentEffect = prevEffect;
	}
}

let _resumableValues = null;
export function setResumableValues(state) {
	_resumableValues = state?.signals || null;
}
export function clearResumableValues() {
	_resumableValues = null;
}

export function $signal(name, initial) {
	if (arguments.length === 1) {
		initial = name;
		name = null;
	}
	let value =
		_resumableValues && name && name in _resumableValues
			? _resumableValues[name]
			: initial;
	const subs = new Set();

	const read = () => {
		if (currentEffect) {
			subs.add(currentEffect);
			currentEffect._subs.add(read);
		}
		return value;
	};

	read.set = (next) => {
		if (Object.is(value, next)) return;
		value = typeof next === "function" ? next(value) : next;
		for (const sub of [...subs]) {
			if (!sub._dirty) {
				sub._dirty = true;
				if (sub._isEffect) {
					if (sub._schedule === "raf") {
						pendingRafEffects.add(sub);
					} else {
						pendingEffects.add(sub);
					}
				} else if (sub._subscribers && sub._subscribers.size > 0) {
					sub._run();
				}
			}
		}
		if (pendingEffects.size > 0) scheduleBatch();
		if (pendingRafEffects.size > 0) scheduleRafBatch();
	};

	read.update = (fn) => read.set(fn(value));
	read._subs = subs;
	read._dispose = () => {
		for (const sub of [...subs]) sub._subs.delete(read);
		subs.clear();
	};
	if (currentOwner) currentOwner._cleanups.push(read._dispose);
	return read;
}

let _derivedStack = 0;

export function $derived(fn) {
	let value;
	const subs = new Set();

	const memo = {
		_subs: new Set(),
		_cleanups: [],
		_dirty: true,
		_subscribers: subs,
		_run: () => {
			if (_derivedStack > 32) {
				console.error("[flare] Circular dependency detected in $derived");
				memo._dirty = false;
				return;
			}
			_derivedStack++;
			for (const s of memo._subs) s._subs.delete(memo);
			memo._subs.clear();
			for (const c of memo._cleanups) c();
			memo._cleanups = [];
			const prevEffect = currentEffect;
			const prevOwner = currentOwner;
			currentEffect = memo;
			currentOwner = memo;
			try {
				value = fn();
			} finally {
				_derivedStack--;
				currentEffect = prevEffect;
				currentOwner = prevOwner;
			}
			memo._dirty = false;
			for (const sub of [...subs]) {
				if (!sub._dirty) {
					sub._dirty = true;
					if (sub._isEffect) {
						if (sub._schedule === "raf") {
							pendingRafEffects.add(sub);
						} else {
							pendingEffects.add(sub);
						}
					} else if (sub._subscribers && sub._subscribers.size > 0) {
						sub._run();
					}
				}
			}
			if (pendingEffects.size > 0) scheduleBatch();
			if (pendingRafEffects.size > 0) scheduleRafBatch();
		},
		_dispose: () => {
			for (const s of memo._subs) s._subs.delete(memo);
			memo._subs.clear();
			for (const c of memo._cleanups) c();
			memo._cleanups = [];
		},
	};

	if (currentOwner) {
		currentOwner._cleanups.push(memo._dispose);
	}

	const read = () => {
		if (currentEffect) {
			subs.add(currentEffect);
			currentEffect._subs.add(read);
		}
		if (memo._dirty) {
			memo._run();
		}
		return value;
	};

	read._subs = subs;
	read._dispose = memo._dispose;
	return read;
}

export function $effect(fn, opts = {}) {
	let cleanup = null;

	const eff = {
		_subs: new Set(),
		_cleanups: [],
		_dirty: true,
		_isEffect: true,
		_schedule: opts.schedule || null,
		_onError: null,
		_run: () => {
			if (typeof cleanup === "function") {
				cleanup();
				cleanup = null;
			}
			for (const s of eff._subs) s._subs.delete(eff);
			eff._subs.clear();
			for (const c of eff._cleanups) c();
			eff._cleanups = [];
			const prevEffect = currentEffect;
			const prevOwner = currentOwner;
			currentEffect = eff;
			currentOwner = eff;
			try {
				const ret = fn();
				if (typeof ret === "function") cleanup = ret;
			} catch (e) {
				if (typeof eff._onError === "function") {
					eff._onError(e);
				} else {
					console.error("[flare] Unhandled effect error:", e);
				}
			} finally {
				currentEffect = prevEffect;
				currentOwner = prevOwner;
			}
			eff._dirty = false;
		},
		_dispose: () => {
			if (typeof cleanup === "function") {
				cleanup();
				cleanup = null;
			}
			for (const s of eff._subs) s._subs.delete(eff);
			eff._subs.clear();
			for (const c of eff._cleanups) c();
			eff._cleanups = [];
		},
	};

	if (currentOwner) {
		currentOwner._cleanups.push(eff._dispose);
	}

	eff._run();
	return eff;
}

$effect.onError = (handler) => {
	return (fn, opts = {}) => {
		const eff = $effect(() => {
			try {
				fn();
			} catch (e) {
				handler(e);
			}
		}, opts);
		eff._onError = handler;
		return eff;
	};
};

export function batch(fn) {
	batchDepth++;
	try {
		return fn();
	} finally {
		batchDepth--;
		if (batchDepth === 0 && pendingEffects.size > 0) scheduleBatch();
	}
}

export function untrack(fn) {
	const prevEffect = currentEffect;
	currentEffect = null;
	try {
		return fn();
	} finally {
		currentEffect = prevEffect;
	}
}
