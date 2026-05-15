// Schema validation supports the Standard Schema spec (~standard) natively.
// For libraries that haven't migrated yet (e.g. Zod), we gracefully fallback
// to .safeParse() and .parse().

const handlers = new Map();

export function query(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}
	return register(fn.name || `q_${handlers.size}`, fn, {
		type: "query",
		schema,
	});
}

query.live = (schema, fn) => {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}
	return register(fn.name || `ql_${handlers.size}`, fn, {
		type: "live_query",
		schema,
	});
};

export function command(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}
	return register(fn.name || `c_${handlers.size}`, fn, {
		type: "command",
		schema,
	});
}

export function form(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}
	return register(fn.name || `f_${handlers.size}`, fn, {
		type: "form",
		schema,
	});
}

export function prerender(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}
	return register(fn.name || `p_${handlers.size}`, fn, {
		type: "prerender",
		schema,
	});
}

export function registerRemote(id, handler) {
	const entry = handlers.get(handler.name);
	if (entry) {
		handlers.delete(handler.name);
		handlers.set(id, entry);
	} else {
		handlers.set(id, { fn: handler, opts: { type: "unknown" } });
	}
}

function register(name, fn, opts) {
	const id = fn.stableId || name;
	handlers.set(id, { fn, opts });
	return { name: id, ...opts };
}

async function validateArgs(schema, arg) {
	if (!schema) return null;
	const std = schema["~standard"];
	if (std) {
		const result = await std.validate(arg);
		if (result.issues) return result.issues;
		return null;
	}
	if (typeof schema.safeParse === "function") {
		const result = schema.safeParse(arg);
		if (!result.success)
			return result.error?.issues ?? [{ message: "Validation failed" }];
		return null;
	}
	if (typeof schema.parse === "function") {
		try {
			schema.parse(arg);
		} catch (err) {
			return [{ message: err.message }];
		}
	}
	return null;
}

export async function dispatchRemote(name, args) {
	const entry = handlers.get(name);
	if (!entry) {
		return {
			status: 404,
			body: { error: `Remote function '${name}' not found` },
		};
	}
	const issues = await validateArgs(entry.opts.schema, args[0]);
	if (issues) {
		return { status: 422, body: { error: "Validation failed", issues } };
	}
	try {
		if (entry.opts.type === "live_query") {
			const generator = entry.fn(...(args || []));
			return { status: 200, isStream: true, generator };
		}
		const result = await entry.fn(...(args || []));
		return { status: 200, body: result };
	} catch (err) {
		return { status: 500, body: { error: err.message } };
	}
}

export async function handleRemoteRequest(req, pathname) {
	if (!pathname.startsWith("/_flare/remote/")) return null;
	const name = pathname.slice(15);
	if (!name || name.includes("/")) return null;

	const body = await parseBody(req);
	const result = await dispatchRemote(name, body.args || []);
	return result;
}

function parseBody(req, limit = 1048576) {
	return new Promise((resolve, reject) => {
		let data = "";
		let size = 0;
		req.on("data", (chunk) => {
			size += chunk.length;
			if (size > limit) {
				reject(new Error("Payload too large"));
				return;
			}
			data += chunk;
		});
		req.on("end", () => {
			try {
				const ct = req.headers["content-type"] || "";
				if (ct.includes("application/json")) {
					resolve(JSON.parse(data));
				} else if (ct.includes("application/x-www-form-urlencoded")) {
					const params = new URLSearchParams(data);
					const args = [Object.fromEntries(params)];
					resolve({ args, type: "form" });
				} else {
					resolve({ args: [data], type: "unknown" });
				}
			} catch {
				resolve({ args: [], type: "unknown" });
			}
		});
	});
}
