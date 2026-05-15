const registry = new Map();

function makeRemote(name, handler, opts = {}) {
  const fn = async (...args) => {
    // HACK: determine if we're on server or client by checking for document
    const isServer = typeof document === 'undefined';
    if (isServer) return handler(...args);
    const res = await fetch(`/flare/remote/${name}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ args }),
    });
    if (!res.ok) throw new Error(await res.text());
    return res.json();
  };
  registry.set(name, { handler, opts, fn });
  return fn;
}

export function query(handler) {
  return makeRemote(handler.name || 'anonymous', handler, { type: 'query' });
}

export function command(handler) {
  return makeRemote(handler.name || 'anonymous', handler, { type: 'command' });
}

export async function dispatchRemote(name, body) {
  const entry = registry.get(name);
  if (!entry) return { status: 404, body: { error: `Remote function '${name}' not found` } };
  try {
    const result = await entry.handler(...(body.args || []));
    return { status: 200, body: result };
  } catch (err) {
    return { status: 500, body: { error: err.message } };
  }
}
