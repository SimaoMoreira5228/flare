let currentEffect = null
let pendingEffects = new Set()
let scheduled = false
let flushing = false

function scheduleBatch() {
	if (scheduled) return
	scheduled = true
	queueMicrotask(flushBatch)
}

function flushBatch() {
	if (flushing) return
	flushing = true
	scheduled = false
	const effects = [...pendingEffects]
	pendingEffects.clear()
	for (const eff of effects) {
		if (eff._dirty) eff._run()
	}
	flushing = false
	if (pendingEffects.size > 0) scheduleBatch()
}

export function signal(initial) {
	let value = initial
	const subscribers = new Set()

	const read = () => {
		if (currentEffect) {
			subscribers.add(currentEffect)
			currentEffect._deps.add(read)
		}
		return value
	}

	read.set = (next) => {
		if (Object.is(value, next)) return
		value = typeof next === 'function' ? next(value) : next
		for (const sub of subscribers) {
			sub._dirty = true
			pendingEffects.add(sub)
		}
		scheduleBatch()
	}

	read.update = (fn) => read.set(fn(value))
	return read
}

export function derived(fn) {
	const sig = signal()
	effect(() => { sig.set(fn()) })
	return () => sig()
}

export function effect(fn, opts = {}) {
	const eff = {
		_fn: fn,
		_deps: new Set(),
		_dirty: true,
		_run: () => {
			eff._cleanup()
			const prev = currentEffect
			currentEffect = eff
			eff._deps.clear()
			try {
				fn()
			} finally {
				currentEffect = prev
			}
			eff._dirty = false
		},
		_cleanup: () => {
			for (const dep of eff._deps) {
				if (dep._subscribers) dep._subscribers.delete(eff)
			}
			eff._deps.clear()
		},
	}

	// HACK: initial run is synchronous for setup, subsequent updates are async-batched
	if (opts.schedule === 'raf') {
		// TODO: implement requestAnimationFrame scheduling
		eff._run()
	} else {
		eff._run()
	}

	return eff
}

export function batch(fn) {
	const prevScheduled = scheduled
	scheduled = true
	try {
		fn()
	} finally {
		scheduled = prevScheduled
		if (!scheduled && pendingEffects.size > 0) {
			scheduleBatch()
		}
	}
}
