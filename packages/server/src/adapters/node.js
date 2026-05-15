import { createServer as createHttpServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { Router } from "@flare/router";
import { renderPage, htmlDocument } from "../render.js";
import { handleRemoteRequest } from "../remote.js";

const MIME = {
	".html": "text/html",
	".js": "application/javascript",
	".css": "text/css",
	".json": "application/json",
	".png": "image/png",
	".jpg": "image/jpeg",
	".svg": "image/svg+xml",
};

export function createServer(opts = {}) {
	const {
		port = 3000,
		manifest = [],
		publicDir = "public",
		dev = false,
	} = opts;
	const router = new Router(manifest);
	const handler = createRequestHandler(router, { publicDir, dev });
	const server = createHttpServer(handler);
	server.listen(port, () => {
		console.log(`Flare server running on http://localhost:${port}`);
	});
	return server;
}

export function createRequestHandler(router, opts = {}) {
	const { publicDir = "public", dev = false } = opts;
	return async (req, res) => {
		try {
			const url = new URL(req.url, `http://${req.headers.host || "localhost"}`);
			const pathname = url.pathname;

			if (pathname.startsWith("/_flare/remote/") && req.method === "POST") {
				const result = await handleRemoteRequest(req, pathname);
				if (result) {
					if (result.isStream) {
						res.writeHead(result.status, {
							"Content-Type": "text/event-stream",
							"Cache-Control": "no-cache",
							Connection: "keep-alive",
						});

						req.on("close", () => {
							if (result.generator.return) result.generator.return();
						});

						try {
							for await (const chunk of result.generator) {
								res.write(`data: ${JSON.stringify(chunk)}\n\n`);
							}
						} catch (e) {
							res.write(
								`event: error\ndata: ${JSON.stringify({ error: e.message })}\n\n`,
							);
						}
						res.end();
						return;
					}

					res.writeHead(result.status, { "Content-Type": "application/json" });
					res.end(JSON.stringify(result.body));
					return;
				}
			}

			if (tryServeStatic(req, pathname, publicDir, dev, res)) return;
			if (await tryHandleAction(req, pathname, url, router, res)) return;
			if (await tryRenderPage(req, pathname, router, res)) return;

			res.writeHead(405, { "Content-Type": "text/plain" });
			res.end("Method Not Allowed");
		} catch (err) {
			console.error("Flare server error:", err);
			res.writeHead(500, { "Content-Type": "text/html" });
			res.end("<h1>500 Server Error</h1>");
		}
	};
}

function tryServeStatic(_req, pathname, publicDir, dev, res) {
	if (dev) return false;
	const resolved = pathname === "/" ? "/index.html" : pathname;
	const safe = normalize(join(publicDir, resolved));
	// SAFETY: `normalize` resolves `..` and `join` rejects absolute embed.
	// Double-check that the result is within publicDir to prevent path traversal.
	if (
		!safe.startsWith(`${normalize(publicDir)}/`) &&
		!safe.startsWith(`${publicDir}/`)
	) {
		return false;
	}
	if (existsSync(safe)) {
		const ext = extname(safe);
		res.writeHead(200, {
			"Content-Type": MIME[ext] || "application/octet-stream",
		});
		res.end(readFileSync(safe));
		return true;
	}
	return false;
}

async function tryHandleAction(req, pathname, url, router, res) {
	if (req.method !== "POST") return false;
	const serverMod = await router.loadServerModule(pathname);
	if (!serverMod?.actions) return false;
	const actionName =
		url.searchParams.get("action") || Object.keys(serverMod.actions)[0];
	const action = serverMod.actions[actionName];
	if (typeof action !== "function") return false;
	const body = await parseBody(req);
	const result = await action({ request: req, params: serverMod.params, body });
	if (result?.redirect) {
		res.writeHead(302, { Location: result.redirect });
		res.end();
		return true;
	}
	res.writeHead(200, { "Content-Type": "application/json" });
	res.end(JSON.stringify(result || {}));
	return true;
}

async function tryRenderPage(_req, pathname, router, res) {
	if (_req.method !== "GET") return false;
	const page = await router.loadPage(pathname);
	if (!page) {
		res.writeHead(404, { "Content-Type": "text/html" });
		res.end("<!DOCTYPE html><html><body><h1>404 Not Found</h1></body></html>");
		return true;
	}

	let props = { ...page.params };
	const serverMod = await router.loadServerModule(pathname);
	if (serverMod?.load) {
		const data = await serverMod.load({ params: serverMod.params });
		if (data) props = { ...props, ...data };
	}

	res.writeHead(200, {
		"Content-Type": "text/html",
		"Transfer-Encoding": "chunked",
	});
	const bodyStream = renderPage(page.component, props);
	const docStream = htmlDocument(bodyStream);
	const reader = docStream.getReader();
	while (true) {
		const { done, value } = await reader.read();
		if (done) break;
		res.write(value);
	}
	res.end();
	return true;
}

function parseBody(req, limit = 1048576) {
	return new Promise((resolve, reject) => {
		let data = "";
		let size = 0;
		const onData = (chunk) => {
			size += chunk.length;
			if (size > limit) {
				cleanup();
				reject(new Error("Payload too large"));
				return;
			}
			data += chunk;
		};
		const onEnd = () => {
			cleanup();
			try {
				const ct = req.headers["content-type"] || "";
				if (ct.includes("application/json")) resolve(JSON.parse(data));
				else if (ct.includes("application/x-www-form-urlencoded")) {
					const params = new URLSearchParams(data);
					const obj = {};
					for (const [k, v] of params) obj[k] = v;
					resolve(obj);
				} else resolve(data);
			} catch {
				resolve(data);
			}
		};
		const onError = (err) => {
			cleanup();
			reject(err);
		};
		const cleanup = () => {
			req.removeListener("data", onData);
			req.removeListener("end", onEnd);
			req.removeListener("error", onError);
		};
		req.on("data", onData);
		req.on("end", onEnd);
		req.on("error", onError);
	});
}
