let currentEffect = null;
const pendingEffects = new Set();
let batchDepth = 0;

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

export function signal(initial) {
	let value = initial;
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
		for (const sub of subs) {
			if (!sub._dirty) {
				sub._dirty = true;
				pendingEffects.add(sub);
			}
		}
		if (pendingEffects.size > 0) scheduleBatch();
	};

	read.update = (fn) => read.set(fn(value));
	read._subs = subs;
	return read;
}

export function derived(fn) {
	let value;
	let dirty = true;
	const subs = new Set();

	const memo = {
		_subs: new Set(),
		_dirty: true,
		_run: () => {
			for (const s of memo._subs) s._subs.delete(memo);
			memo._subs.clear();
			const prev = currentEffect;
			currentEffect = memo;
			try {
				value = fn();
			} finally {
				currentEffect = prev;
			}
			dirty = false;
			memo._dirty = false;
			for (const sub of subs) {
				if (!sub._dirty) {
					sub._dirty = true;
					pendingEffects.add(sub);
				}
			}
			if (pendingEffects.size > 0) scheduleBatch();
		},
		_dispose: () => {
			for (const s of memo._subs) s._subs.delete(memo);
			memo._subs.clear();
		},
	};

	const read = () => {
		if (currentEffect) {
			subs.add(currentEffect);
			currentEffect._subs.add(read);
		}
		if (dirty) {
			memo._run();
		}
		return value;
	};

	read._subs = subs;
	read._dispose = memo._dispose;
	return read;
}

export function effect(fn) {
	let cleanup = null;

	const eff = {
		_subs: new Set(),
		_dirty: true,
		_run: () => {
			if (typeof cleanup === "function") {
				cleanup();
				cleanup = null;
			}
			for (const s of eff._subs) s._subs.delete(eff);
			eff._subs.clear();
			const prev = currentEffect;
			currentEffect = eff;
			try {
				const ret = fn();
				if (typeof ret === "function") cleanup = ret;
			} finally {
				currentEffect = prev;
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
		},
	};

	eff._run();
	return eff;
}

// HACK: batch uses depth counting to support nesting correctly.
// A flush is deferred until the outermost batch exits.
export function batch(fn) {
	batchDepth++;
	try {
		fn();
	} finally {
		batchDepth--;
		if (batchDepth === 0 && pendingEffects.size > 0) scheduleBatch();
	}
}

export function $if(condition, consequent, alternate) {
	// TODO: key-by-value reconciliation — current impl is key-by-index.
	// List reordering still triggers full swap of affected positions.
	return () => {
		const c = typeof condition === "function" ? condition() : condition;
		if (c) return typeof consequent === "function" ? consequent() : consequent;
		return typeof alternate === "function" ? alternate() : alternate || [];
	};
}

export function $each(iterable, fn) {
	// TODO: key-by-value reconciliation — same caveat as $if.
	return () => {
		const items = typeof iterable === "function" ? iterable() : iterable;
		return items.flatMap((item, i) => fn(item, i));
	};
}
