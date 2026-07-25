import { flatten } from "@flare/runtime/serialize";

const handlers = new Map();

let _refreshCtx = null;

export function query(schema, fn) {
	if (typeof schema === "function") {
		fn = schema;
		schema = null;
	}
	const id = fn.stableId || fn.name || `q_${handlers.size}`;
	const self = register(id, fn, { type: "query", schema });
	const q = Object.assign(() => {}, self);
	q.refresh = async (...args) => {
		if (_refreshCtx) {
			if (!_refreshCtx.has(id)) _refreshCtx.set(id, []);
			_refreshCtx.get(id).push(args);
		}
		return { args, value: undefined };
	};
	q.stableId = id;
	return q;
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

export function redirect(location) {
	return { _flareRedirect: location };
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

export function registerRemote(id, handler, paramsSig) {
	const entry = handlers.get(handler.name);
	if (entry) {
		handlers.delete(handler.name);
		handlers.set(id, { ...entry, paramsSig });
	} else {
		handlers.set(id, { fn: handler, opts: { type: "unknown" }, paramsSig });
	}
}

function validateArgsBySig(paramsSig, args) {
	if (!paramsSig) return null;
	const parts = splitParams(paramsSig);
	for (let i = 0; i < parts.length; i++) {
		const p = parts[i].trim();
		if (!p) continue;
		if (p.startsWith("...")) continue;
		const colon = p.indexOf(":");
		if (colon === -1) continue;
		const namePart = p.slice(0, colon).trim();
		const optional = namePart.endsWith("?");
		const typeName = p.slice(colon + 1).trim();
		const val = args[i];
		if (val === undefined && optional) continue;
		const baseType = typeName
			.replace("[]", "")
			.replace("| null", "")
			.replace("| undefined", "")
			.trim();
		if (baseType === "string" && typeof val !== "string") {
			return [
				{ message: `Expected string for "${namePart}", got ${typeof val}` },
			];
		}
		if (baseType === "number" && typeof val !== "number") {
			return [
				{ message: `Expected number for "${namePart}", got ${typeof val}` },
			];
		}
		if (baseType === "boolean" && typeof val !== "boolean") {
			return [
				{ message: `Expected boolean for "${namePart}", got ${typeof val}` },
			];
		}
	}
	return null;
}

function splitParams(sig) {
	const parts = [];
	let depth = 0;
	let start = 0;
	for (let i = 0; i < sig.length; i++) {
		const c = sig[i];
		if (c === "{" || c === "[" || c === "(") depth++;
		else if (c === "}" || c === "]" || c === ")") depth--;
		else if (c === "," && depth === 0) {
			parts.push(sig.slice(start, i));
			start = i + 1;
		}
	}
	if (start < sig.length) parts.push(sig.slice(start));
	return parts;
}

function register(name, fn, opts) {
	const id = fn.stableId || name;
	handlers.set(id, { fn, opts });
	return { name: id, ...opts };
}

function sanitizeMessage(msg) {
	if (typeof msg !== "string") return "Internal error";
	const dangerous = [
		process.cwd?.() || "",
		process.env?.HOME || "",
		process.env?.USER || "",
		process.env?.PWD || "",
	].filter(Boolean);
	let sanitized = msg;
	for (const d of dangerous) {
		sanitized = sanitized.replaceAll(d, "[redacted]");
	}
	return sanitized.slice(0, 500);
}

async function validateArgs(schema, args) {
	if (!schema) return null;
	const arg = args.length <= 1 ? args[0] : args;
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
			return [{ message: "Validation failed" }];
		}
	}
	return null;
}

export async function dispatchRemote(name, args) {
	const entry = handlers.get(name);
	if (!entry) {
		return {
			status: 404,
			body: { error: "Not found" },
		};
	}
	const sigIssues = validateArgsBySig(entry.paramsSig, args || []);
	if (sigIssues) {
		return {
			status: 422,
			body: { error: "Type validation failed", issues: sigIssues },
		};
	}
	if (entry.opts.schema && args.length > 0) {
		const issues = await validateArgs(entry.opts.schema, args);
		if (issues) {
			return {
				status: 422,
				body: { error: "Schema validation failed", issues },
			};
		}
	}
	try {
		if (entry.opts.type === "live_query") {
			const generator = entry.fn(...(args || []));
			return { status: 200, isStream: true, generator };
		}

		const prevCtx = _refreshCtx;
		const refreshCtx = new Map();
		_refreshCtx = refreshCtx;
		let result;
		try {
			result = await entry.fn(...(args || []));
		} finally {
			_refreshCtx = prevCtx;
		}

		const refreshResults = {};
		for (const [qid, argList] of refreshCtx) {
			const qEntry = handlers.get(qid);
			if (qEntry && qEntry.opts.type === "query") {
				const results = await Promise.all(
					argList.map(async (a) => ({
						value: await qEntry.fn(...(a || [])),
						args: a,
					})),
				);
				refreshResults[qid] = results.length === 1 ? results[0] : results;
			}
		}

		if (
			result &&
			typeof result === "object" &&
			!Array.isArray(result) &&
			"_flareRedirect" in result
		) {
			return { status: 200, body: result };
		}

		if (Object.keys(refreshResults).length > 0) {
			result.__refreshes = refreshResults;
		}
		return { status: 200, body: result };
	} catch (err) {
		const status = err.status || 500;
		console.error("[flare] Remote function error:", err);
		return { status, body: { error: sanitizeMessage(err.message), status } };
	}
}

export async function handleRemote(request, { reRender } = {}) {
	const url = new URL(request.url);
	if (!url.pathname.startsWith("/_flare/remote/")) return null;
	const name = url.pathname.slice(15);
	if (!name || name.includes("/")) return null;

	const origin = request.headers.get("origin");
	const host = request.headers.get("host");
	if (origin && host) {
		try {
			const originUrl = new URL(origin);
			if (originUrl.host !== host) {
				return new Response(
					JSON.stringify({ error: "Security Violation: Invalid Origin" }),
					{
						status: 403,
						headers: { "Content-Type": "application/json" },
					},
				);
			}
		} catch {
			return new Response(
				JSON.stringify({ error: "Security Violation: Invalid Origin" }),
				{ status: 403, headers: { "Content-Type": "application/json" } },
			);
		}
	}

	const csrfToken = request.headers.get("x-flare-csrf");
	if (!csrfToken) {
		return new Response(
			JSON.stringify({ error: "Security Violation: Missing CSRF Token" }),
			{
				status: 403,
				headers: { "Content-Type": "application/json" },
			},
		);
	}

	try {
		const ct = request.headers.get("content-type") || "";
		const isForm =
			ct.includes("multipart/form-data") ||
			ct.includes("application/x-www-form-urlencoded");
		let args = [];
		if (isForm) {
			const fd = await request.formData();
			const obj = {};
			for (const [k, v] of fd) obj[k] = v;
			args = [obj];
		} else {
			const body = await request.json();
			args = body.args || [];
		}
		const result = await dispatchRemote(name, args);

		if (result.isStream) {
			const { readable, writable } = new TransformStream();
			const writer = writable.getWriter();
			(async () => {
				try {
					for await (const chunk of result.generator) {
						await writer.write(
							new TextEncoder().encode(
								`data: ${JSON.stringify(flatten(chunk))}\n\n`,
							),
						);
					}
				} catch (e) {
					console.error("[flare] SSE generator error:", e);
					await writer.write(
						new TextEncoder().encode(
							`event: error\ndata: ${JSON.stringify({ error: "Stream error" })}\n\n`,
						),
					);
				}
				await writer.close();
			})();
			return new Response(readable, {
				status: result.status,
				headers: {
					"Content-Type": "text/event-stream",
					"Cache-Control": "no-cache",
					Connection: "keep-alive",
				},
			});
		}

		const singleFlight = request.headers.get("X-Flare-Single-Flight");
		if (singleFlight && reRender && result.status < 300) {
			const referer = request.headers.get("referer");
			if (referer) {
				const refererUrl = new URL(referer);
				const html = await reRender(refererUrl.pathname);
				if (html) {
					return new Response(
						JSON.stringify(flatten({ $flight: { result: result.body, html } })),
						{
							status: result.status,
							headers: { "Content-Type": "application/json" },
						},
					);
				}
			}
		}

		return new Response(JSON.stringify(flatten(result.body)), {
			status: result.status,
			headers: { "Content-Type": "application/json" },
		});
	} catch (err) {
		console.error("[flare] Remote handler error:", err);
		return new Response(
			JSON.stringify({ error: sanitizeMessage(err.message) }),
			{
				status: 400,
				headers: { "Content-Type": "application/json" },
			},
		);
	}
}
