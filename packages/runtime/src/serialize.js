const builtins = [
	{
		marker: "d",
		test: (v) => v instanceof Date,
		flatten: (v) => v.toISOString(),
		unflatten: (v) => new Date(v),
	},
	{
		marker: "m",
		test: (v) => v instanceof Map,
		flatten: (v) => [...v],
		unflatten: (v) => new Map(v),
	},
	{
		marker: "s",
		test: (v) => v instanceof Set,
		flatten: (v) => [...v],
		unflatten: (v) => new Set(v),
	},
	{
		marker: "r",
		test: (v) => v instanceof RegExp,
		flatten: (v) => ({ s: v.source, f: v.flags }),
		unflatten: (v) => new RegExp(v.s, v.f),
	},
	{
		marker: "e",
		test: (v) => v instanceof Error,
		flatten: (v) => ({ n: v.name || "Error", m: v.message }),
		unflatten: (v) => {
			const e = new Error(v.m);
			e.name = v.n || "Error";
			return e;
		},
	},
	{
		marker: "b",
		test: (v) => typeof v === "bigint",
		flatten: (v) => v.toString(),
		unflatten: (v) => BigInt(v),
	},
	{
		marker: "U",
		test: (v) => v instanceof URL,
		flatten: (v) => v.href,
		unflatten: (v) => new URL(v),
	},
	{
		marker: "Q",
		test: (v) => v instanceof URLSearchParams,
		flatten: (v) => [...v],
		unflatten: (v) => new URLSearchParams(v),
	},
	{
		marker: "H",
		test: (v) => v instanceof Headers,
		flatten: (v) => [...v.entries()],
		unflatten: (v) => {
			const h = new Headers();
			for (const [k, val] of v) h.set(k, val);
			return h;
		},
	},
];

function getHandlers(opts = {}) {
	return [...builtins, ...(opts.types || [])];
}

function matchHandler(value, handlers) {
	for (const h of handlers) {
		if (h.test(value)) return h;
	}
	return null;
}

export function flatten(value, opts = {}) {
	const handlers = getHandlers(opts);

	function walk(v) {
		if (v === null) return null;
		if (v === undefined) return { $: "u" };
		if (typeof v === "boolean" || typeof v === "string") return v;

		if (typeof v === "number") {
			if (Number.isNaN(v)) return { $: "n" };
			if (v === Infinity) return { $: "i", v: 1 };
			if (v === -Infinity) return { $: "i", v: -1 };
			return v;
		}

		if (typeof v === "bigint") return { $: "b", v: v.toString() };

		if (typeof v === "object") {
			const handler = matchHandler(v, handlers);
			if (handler) {
				const inner = handler.flatten(v);
				if (inner && typeof inner.then === "function") {
					return { $: "P", v: inner };
				}
				return { $: handler.marker, v: walk(inner) };
			}

			if (v instanceof Promise || (v !== null && typeof v.then === "function"))
				return { $: "u" };
			if (typeof Blob !== "undefined" && v instanceof Blob)
				return { $: "B", v: { t: v.type, s: v.size } };
			if (typeof File !== "undefined" && v instanceof File)
				return { $: "F", v: { n: v.name, t: v.type, s: v.size } };
			if (v instanceof FormData) {
				const entries = [];
				for (const [k, val] of v.entries())
					entries.push([
						k,
						typeof val === "string" ? val : `[File: ${val.name}]`,
					]);
				return { $: "D", v: entries };
			}
			if (v instanceof ReadableStream || typeof v.getReader === "function")
				return { $: "u" };

			if (Array.isArray(v)) {
				const arr = new Array(v.length);
				for (let i = 0; i < v.length; i++)
					arr[i] = i in v ? walk(v[i]) : undefined;
				return arr;
			}

			const proto = Object.getPrototypeOf(v);
			if (proto === null || proto === Object.prototype) {
				const obj = {};
				for (const key of Object.keys(v)) obj[key] = walk(v[key]);
				return obj;
			}
		}

		return { $: "u" };
	}

	return walk(value);
}

export function unflatten(value, opts = {}) {
	const handlers = getHandlers(opts);

	function hydrate(v) {
		if (
			v === null ||
			typeof v === "boolean" ||
			typeof v === "number" ||
			typeof v === "string"
		)
			return v;
		if (v === undefined) return v;

		if (Array.isArray(v)) {
			for (let i = 0; i < v.length; i++) if (i in v) v[i] = hydrate(v[i]);
			return v;
		}

		if (typeof v === "object" && v.$ !== undefined) {
			if (v.$ === "u") return undefined;
			if (v.$ === "n") return NaN;
			if (v.$ === "i") return v.v === 1 ? Infinity : -Infinity;
			if (v.$ === "P") return v.v;

			const handler = handlers.find((h) => h.marker === v.$);
			if (handler) {
				const inner = hydrate(v.v);
				return handler.unflatten(inner);
			}

			if (v.$ === "B" && typeof Blob !== "undefined")
				return new Blob([], { type: v.v?.t || "" });
			if (v.$ === "F" && typeof File !== "undefined")
				return new File([], v.v?.n || "file", { type: v.v?.t || "" });
			if (v.$ === "D" && typeof FormData !== "undefined") {
				const fd = new FormData();
				for (const [k, val] of v.v || []) fd.append(k, String(val));
				return fd;
			}

			return v;
		}

		if (typeof v === "object") {
			for (const key of Object.keys(v)) v[key] = hydrate(v[key]);
			return v;
		}

		return v;
	}

	return hydrate(value);
}
