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
			const host = req.headers.host || "localhost";
			const url = new URL(req.url, `${protocol}://${host}`);

			if (await tryServeStatic(req, url.pathname, publicDir, dev, res)) return;

			const request = new Request(url, {
				method: req.method,
				headers: req.headers,
				body: req.method !== "GET" && req.method !== "HEAD" ? req : null,
				duplex: "half",
			});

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
			console.error("Flare server error:", err);
			res.writeHead(500, { "Content-Type": "text/html" });
			res.end("<h1>500 Server Error</h1>");
		}
	};
}

async function tryServeStatic(_req, pathname, publicDir, dev, res) {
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
