import { FlareServer } from "../core.js";

export function fromH3(flareServer) {
	return async (event) => {
		const { req } = event.node || {};
		const url = req
			? new URL(req.url || "/", `http://${req.headers.host || "localhost"}`)
			: new URL(event.path || "/", "http://localhost");

		const headers = new Headers();
		if (req?.headers) {
			for (const [k, v] of Object.entries(req.headers)) {
				if (v) headers.set(k, Array.isArray(v) ? v.join(", ") : v);
			}
		}

		const method = req?.method || "GET";
		const body =
			method !== "GET" && method !== "HEAD" && event.body ? event.body : null;

		const request = new Request(url, { method, headers, body });
		const response = await flareServer.handle(request);

		event.node.res.statusCode = response.status;
		for (const [k, v] of response.headers) {
			event.node.res.setHeader(k, v);
		}
		event.node.res.end(await response.text());
	};
}

export async function toH3Handler(manifest) {
	const manifestData =
		typeof manifest === "function" ? await manifest() : manifest;
	const server = new FlareServer(manifestData);
	return fromH3(server);
}

export async function createH3Server(opts = {}) {
	const { port = 3000, manifest } = opts;
	const handler = await toH3Handler(manifest);
	const { createApp, createServer } = await import("h3");
	const app = createApp();
	app.use(handler);
	const srv = createServer(app).listen(port, () => {
		console.log(`Flare (h3) running on http://localhost:${port}`);
	});
	return srv;
}
