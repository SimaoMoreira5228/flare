let batchDepth = 0;
let pendingEffects = [];
let currentEffect = null;

export function signal(initial) {
  let value = initial;
  const subscribers = new Set();

  const read = () => {
    if (currentEffect) {
      subscribers.add(currentEffect);
      currentEffect._deps.add(read);
    }
    return value;
  };

  read.set = (next) => {
    if (Object.is(value, next)) return;
    value = typeof next === 'function' ? next(value) : next;
    const snapshot = [...subscribers];
    for (const sub of snapshot) sub._run();
  };

  read.update = (fn) => read.set(fn(value));
  read._subscribers = subscribers;
  return read;
}

export function derived(fn) {
  const sig = signal();
  effect(() => { sig.set(fn()); });
  return () => sig();
}

export function effect(fn, opts = {}) {
  const eff = {
    _fn: fn, _deps: new Set(), _dirty: true, _val: undefined,
    _run: () => {
      eff._cleanup();
      currentEffect = eff;
      eff._deps.clear();
      try {
        const result = fn();
        if (opts.lazy) eff._val = result;
      } finally { currentEffect = null; }
    },
    _cleanup: () => {
      for (const dep of eff._deps) { dep._subscribers.delete(eff); }
      eff._deps.clear();
    },
  };
  if (!opts.lazy) { batchDepth++; eff._run(); batchDepth--; }
  return eff;
}

export function batch(fn) {
  batchDepth++;
  try { fn(); }
  finally {
    batchDepth--;
    if (batchDepth === 0) {
      const effects = pendingEffects.slice();
      pendingEffects = [];
      for (const eff of effects) eff._run();
    }
  }
}
