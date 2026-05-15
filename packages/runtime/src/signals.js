let currentEffect = null;
const pendingEffects = new Set();
let scheduled = false;

function scheduleBatch() {
	if (scheduled) return;
	scheduled = true;
	queueMicrotask(flushBatch);
}

function flushBatch() {
	scheduled = false;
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
	return () => fn();
}

export function effect(fn) {
	const eff = {
		_subs: new Set(),
		_dirty: true,
		_run: () => {
			for (const s of eff._subs) s._subs.delete(eff);
			eff._subs.clear();
			const prev = currentEffect;
			currentEffect = eff;
			try {
				fn();
			} finally {
				currentEffect = prev;
			}
			eff._dirty = false;
		},
		_dispose: () => {
			for (const s of eff._subs) s._subs.delete(eff);
			eff._subs.clear();
		},
	};

	eff._run();
	return eff;
}

export function batch(fn) {
	const prev = scheduled;
	scheduled = true;
	try {
		fn();
	} finally {
		scheduled = prev;
		if (!scheduled && pendingEffects.size > 0) scheduleBatch();
	}
}

export function $if(condition, consequent, alternate) {
	return () => {
		const c = typeof condition === "function" ? condition() : condition;
		if (c) return typeof consequent === "function" ? consequent() : consequent;
		return typeof alternate === "function" ? alternate() : alternate || [];
	};
}

export function $each(iterable, fn) {
	return () => {
		const items = typeof iterable === "function" ? iterable() : iterable;
		return items.flatMap((item, i) => fn(item, i));
	};
}
