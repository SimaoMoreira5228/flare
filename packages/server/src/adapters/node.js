import { createServer as createHttpServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { FlareServer } from "../core.js";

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
	const server = new FlareServer(manifest);
	const handler = createRequestHandler(server, { publicDir, dev });
	const httpServer = createHttpServer(handler);
	httpServer.listen(port, () => {
		console.log(`Flare server running on http://localhost:${port}`);
	});
	return httpServer;
}

export function createRequestHandler(server, opts = {}) {
	const { publicDir = "public", dev = false } = opts;
	return async (req, res) => {
		try {
			const protocol = req.headers["x-forwarded-proto"] || "http";
			const host = req.headers["host"] || "localhost";
			const url = new URL(req.url, `${protocol}://${host}`);

			if (dev && tryServeStatic(req, url.pathname, publicDir, dev, res)) return;

			const request = new Request(url, {
				method: req.method,
				headers: req.headers,
				body: (req.method !== "GET" && req.method !== "HEAD") ? req : null,
				duplex: "half",
			});

			const response = await server.handle(request);

			res.writeHead(response.status, Object.fromEntries(response.headers.entries()));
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

function parseBody(req, limit = 1048576) {
	// SAFETY: [BREAKING] Simple buffer-based body parsing is vulnerable to memory exhaustion (OOM). Production adapters MUST use streaming body parsing with strict, configurable size limits (e.g. 512KB by default).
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
