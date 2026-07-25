import { $ok, $error } from "./result.js";
import { unflatten } from "./serialize.js";

const queryRegistry = new Map();
const CACHE_MAX = 100;

export function query(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}

	const cache = new Map();
	const inflight = new Map();
	const cacheKeys = [];

	function evictIfNeeded() {
		if (cacheKeys.length > CACHE_MAX) {
			const oldest = cacheKeys.shift();
			cache.delete(oldest);
		}
	}

	const remote = async (...args) => {
		if (typeof document === "undefined") return $ok(await fn(...args));
		const key = stableHash(args);
		const cached = cache.get(key);
		if (cached && !cached.stale) return cached.value;

		const pending = inflight.get(key);
		if (pending) return pending;

		const promise = (async () => {
			try {
				const endpoint = remote.stableId || remote.name;
				const res = await fetch(`/_flare/remote/${endpoint}`, {
					method: "POST",
					headers: {
						"Content-Type": "application/json",
						"X-Flare-CSRF":
							(typeof window !== "undefined" && window.__flare_csrf) || "",
					},
					body: JSON.stringify({ args, type: "query" }),
				});
				if (!res.ok) return $error(await res.text());
				const data = unflatten(await res.json());
				cache.set(key, { value: $ok(data), stale: false });
				evictIfNeeded();
				return $ok(data);
			} finally {
				inflight.delete(key);
			}
		})();

		inflight.set(key, promise);
		return promise;
	};

	remote.refresh = (...args) => {
		const key = stableHash(args);
		cache.delete(key);
		inflight.delete(key);
		return remote(...args);
	};

	remote.invalidate = (...args) => {
		const key = stableHash(args);
		cache.delete(key);
	};

	remote.__updateCache = (value, args = []) => {
		const key = stableHash(args);
		cache.set(key, { value: $ok(value), stale: false });
		evictIfNeeded();
	};

	remote.name = fn.name || "anonymous";
	const registryKey = remote.stableId || remote.name;
	if (registryKey)
		queryRegistry.set(registryKey, { __updateCache: remote.__updateCache });
	return remote;
}

export function queryLive(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}

	const remote = async function* (...args) {
		if (typeof document === "undefined") {
			for await (const v of fn(...args)) {
				yield $ok(v);
			}
			return;
		}

		const endpoint = remote.stableId || remote.name;
		const res = await fetch(`/_flare/remote/${endpoint}`, {
			method: "POST",
			headers: {
				"Content-Type": "application/json",
				Accept: "text/event-stream",
				"X-Flare-CSRF":
					(typeof window !== "undefined" && window.__flare_csrf) || "",
			},
			body: JSON.stringify({ args, type: "live_query" }),
		});

		if (!res.ok) {
			const text = await res.text();
			yield $error(text || "Live query failed");
			return;
		}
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
						try {
							yield unflatten(JSON.parse(line.slice(6)));
						} catch (e) {
							console.warn("[flare] SSE parse error:", e);
						}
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
		if (typeof document === "undefined") return $ok(await fn(...args));

		const endpoint = remote.stableId || remote.name;
		const isFlight = typeof document !== "undefined";
		const res = await fetch(`/_flare/remote/${endpoint}`, {
			method: "POST",
			headers: {
				"Content-Type": "application/json",
				"X-Flare-CSRF":
					(typeof window !== "undefined" && window.__flare_csrf) || "",
				...(isFlight ? { "X-Flare-Single-Flight": "1" } : {}),
			},
			body: JSON.stringify({ args, type: "command" }),
		});
		const rawData = await res.json().catch(() => {
			console.warn("[flare] Failed to parse command response");
			return {};
		});
		const data = unflatten(rawData);
		if (!res.ok) {
			return $error(data.error || "Request failed");
		}

		if (data?.$flight) {
			const app = document.getElementById("app");
			if (app && data.$flight.html) {
				app.innerHTML = data.$flight.html;
			}
			return $ok(data.$flight.result);
		}

		if (data?._flareRedirect) {
			if (typeof window.__flare_navigate === "function") {
				window.__flare_navigate(data._flareRedirect);
			} else {
				window.location.href = data._flareRedirect;
			}
			return $ok(null);
		}

		if (data.__refreshes) {
			for (const [id, entry] of Object.entries(data.__refreshes)) {
				const q = queryRegistry.get(id);
				if (q) {
					q.__updateCache(entry.value, entry.args ?? []);
				}
			}
		}

		return $ok(data);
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
		if (typeof document === "undefined") {
			return $ok(await fn(Object.fromEntries(formData)));
		}

		const endpoint = action.stableId || action.name;
		const res = await fetch(`/_flare/remote/${endpoint}`, {
			method: "POST",
			headers: {
				"X-Flare-CSRF":
					(typeof window !== "undefined" && window.__flare_csrf) || "",
			},
			body: formData,
		});
		const rawData = await res.json().catch(() => {
			console.warn("[flare] Failed to parse form response");
			return {};
		});
		const data = unflatten(rawData);
		if (!res.ok) {
			return $error(data.error || "Request failed");
		}
		if (data?._flareRedirect) {
			if (typeof window.__flare_navigate === "function") {
				window.__flare_navigate(data._flareRedirect);
			} else {
				window.location.href = data._flareRedirect;
			}
			return $ok(null);
		}
		return $ok(data);
	};

	action.name = fn.name || "anonymous";
	return action;
}

function stableHash(obj) {
	const str = JSON.stringify(obj, (_, v) => {
		if (v && typeof v === "object" && !Array.isArray(v)) {
			return Object.keys(v)
				.sort()
				.reduce((acc, key) => {
					acc[key] = v[key];
					return acc;
				}, {});
		}
		return v;
	});
	return str;
}
