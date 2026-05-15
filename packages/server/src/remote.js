// FIXME: Standard Schema validation for arguments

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

function register(name, fn, opts) {
	handlers.set(name, { fn, opts });
	return { name, ...opts };
}

export async function dispatchRemote(name, args) {
	const entry = handlers.get(name);
	if (!entry) {
		return {
			status: 404,
			body: { error: `Remote function '${name}' not found` },
		};
	}
	try {
		const result = await entry.fn(...(args || []));
		return { status: 200, body: result };
	} catch (err) {
		return { status: 500, body: { error: err.message } };
	}
}

export async function handleRemoteRequest(req, pathname) {
	const name = pathname.replace("/_flare/remote/", "");
	if (!name) return null;

	const body = await parseBody(req);
	const result = await dispatchRemote(name, body.args || []);
	return result;
}

function parseBody(req) {
	return new Promise((resolve) => {
		let data = "";
		req.on("data", (chunk) => {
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
