import { createServer as createHttpServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { FlareServer, FlareError } from "../core.js";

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
		clientDir = "dist/client",
		dev = false,
	} = opts;
	const server = new FlareServer(manifest);
	const handler = createRequestHandler(server, { publicDir, clientDir, dev });
	const httpServer = createHttpServer(handler);
	httpServer.listen(port, () => {
		console.log(`Flare server running on http://localhost:${port}`);
	});
	return httpServer;
}

export function createRequestHandler(server, opts = {}) {
	const { publicDir = "public", clientDir = "dist/client", dev = false } = opts;
	return async (req, res) => {
		try {
			const protocol = req.headers["x-forwarded-proto"] || "http";
			const host = req.headers.host || "localhost";
			const url = new URL(req.url, `${protocol}://${host}`);

			if (
				await tryServeStatic(req, url.pathname, publicDir, clientDir, dev, res)
			)
				return;

			const hasBody = req.method !== "GET" && req.method !== "HEAD";
			const requestInit = {
				method: req.method,
				headers: req.headers,
			};
			if (hasBody) {
				requestInit.body = req;
				requestInit.duplex = "half";
			}
			const request = new Request(url, requestInit);

			const response = await server.handle(request);

			res.writeHead(
				response.status,
				Object.fromEntries(response.headers.entries()),
			);
			if (response.body) {
				const reader = response.body.getReader();
				while (true) {
					const { done, value } = await reader.read();
					if (done) break;
					res.write(value);
				}
			}
			res.end();
		} catch (err) {
			const status = err instanceof FlareError ? err.status : 500;
			if (status >= 500) console.error("Flare server error:", err);
			res.writeHead(status, { "Content-Type": "text/plain" });
			res.end(err.message || "Internal Server Error");
		}
	};
}

async function tryServeStatic(_req, pathname, publicDir, clientDir, dev, res) {
	if (dev) return false;
	const resolved = pathname === "/" ? "/index.html" : pathname;

	const candidates = [publicDir];
	if (clientDir && clientDir !== publicDir) candidates.push(clientDir);

	for (const base of candidates) {
		const safe = normalize(join(base, resolved));
		if (
			!safe.startsWith(`${normalize(base)}/`) &&
			!safe.startsWith(`${base}/`)
		) {
			continue;
		}
		if (existsSync(safe)) {
			const ext = extname(safe);
			res.writeHead(200, {
				"Content-Type": MIME[ext] || "application/octet-stream",
			});
			res.end(readFileSync(safe));
			return true;
		}
	}
	return false;
}
