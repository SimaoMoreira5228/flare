const idMap = new Map();
let nextId = 0;

function makeId(name) {
	if (!idMap.has(name)) idMap.set(name, `rf_${nextId++}`);
	return idMap.get(name);
}

export function query(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}

	const cache = new Map();
	const inflight = new Map();

	const remote = async (...args) => {
		const isServer = typeof document === "undefined";
		if (isServer) return fn(...args);

		const key = JSON.stringify(args);
		const cached = cache.get(key);
		if (cached && !cached.stale) return cached.value;

		if (inflight.has(key)) return inflight.get(key);

		const promise = (async () => {
			const res = await fetch(`/_flare/remote/${makeId(remote.name)}`, {
				method: "POST",
				headers: { "Content-Type": "application/json" },
				body: JSON.stringify({ args, type: "query" }),
			});
			if (!res.ok) throw new Error(await res.text());
			const data = await res.json();
			cache.set(key, { value: data, stale: false });
			inflight.delete(key);
			return data;
		})();

		inflight.set(key, promise);
		return promise;
	};

	remote.refresh = (...args) => {
		const key = JSON.stringify(args);
		cache.delete(key);
		return remote(...args);
	};

	remote.invalidate = (...args) => {
		const key = JSON.stringify(args);
		const entry = cache.get(key);
		if (entry) entry.stale = true;
	};

	remote.name = fn.name || "anonymous";
	return remote;
}

export function queryLive(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}

	const remote = async function* (...args) {
		const isServer = typeof document === "undefined";
		if (isServer) {
			yield* fn(...args);
			return;
		}

		const res = await fetch(`/_flare/remote/${makeId(remote.name)}`, {
			method: "POST",
			headers: {
				"Content-Type": "application/json",
				Accept: "text/event-stream",
			},
			body: JSON.stringify({ args, type: "live_query" }),
		});

		if (!res.ok) throw new Error(await res.text());

		const reader = res.body.getReader();
		const decoder = new TextDecoder();
		let buffer = "";

		try {
			while (true) {
				const { done, value } = await reader.read();
				if (done) break;
				buffer += decoder.decode(value, { stream: true });
				const lines = buffer.split("\n\n");
				buffer = lines.pop();

				for (const line of lines) {
					if (line.startsWith("data: ")) {
						const dataStr = line.slice(6);
						yield JSON.parse(dataStr);
					}
				}
			}
		} finally {
			reader.cancel();
		}
	};

	remote.name = fn.name || "anonymous";
	return remote;
}

export function command(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}

	const remote = async (...args) => {
		const isServer = typeof document === "undefined";
		if (isServer) return fn(...args);

		const res = await fetch(`/_flare/remote/${makeId(remote.name)}`, {
			method: "POST",
			headers: { "Content-Type": "application/json" },
			body: JSON.stringify({ args, type: "command" }),
		});
		if (!res.ok) throw new Error(await res.text());
		return res.json();
	};

	remote.name = fn.name || "anonymous";
	return remote;
}

export function form(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}

	const action = async (formData) => {
		const isServer = typeof document === "undefined";
		if (isServer) {
			const data = Object.fromEntries(formData);
			return fn(data);
		}

		const res = await fetch(`/_flare/remote/${makeId(action.name)}`, {
			method: "POST",
			body: formData,
		});
		if (!res.ok) throw new Error(await res.text());
		return res.json();
	};

	action.name = fn.name || "anonymous";
	return action;
}
