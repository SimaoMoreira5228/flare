import { FlareServer } from "@flare/server";
import { writeHtmlRedirect } from "@flare/adapter-utils/redirects";

export default function denoAdapter(opts = {}) {
	const { clientDir = "dist/client", redirects = [], port = 8000 } = opts;

	return {
		name: "@flare/adapter-deno",

		async createHandler({ manifest }) {
			const server = new FlareServer(manifest);

			return {
				async fetch(request) {
					const url = new URL(request.url);
					if (url.pathname.startsWith("/_flare/")) {
						return await server.handle(request);
					}
					try {
						const filePath = `${clientDir}${url.pathname === "/" ? "/index.html" : url.pathname}`;
						const file = await Deno.open(filePath, { read: true });
						const ext = url.pathname.split(".").pop() || "html";
						const contentType = MIME_TYPES[ext] || "application/octet-stream";
						return new Response(file.readable, {
							headers: { "content-type": contentType },
						});
					} catch {
						return await server.handle(request);
					}
				},

				start() {
					Deno.serve({ port }, this.fetch);
					console.log(`[flare] Deno server on http://localhost:${port}`);
				},
			};
		},

		buildEnd({ outDir }) {
			if (redirects.length > 0 && outDir) {
				for (const r of redirects) {
					writeHtmlRedirect(r.from, r.to, r.status || 302, outDir);
				}
			}
		},
	};
}

const MIME_TYPES = {
	html: "text/html",
	css: "text/css",
	js: "application/javascript",
	mjs: "application/javascript",
	json: "application/json",
	png: "image/png",
	jpg: "image/jpeg",
	jpeg: "image/jpeg",
	gif: "image/gif",
	svg: "image/svg+xml",
	webp: "image/webp",
	ico: "image/x-icon",
	woff: "font/woff",
	woff2: "font/woff2",
	ttf: "font/ttf",
	otf: "font/otf",
	wasm: "application/wasm",
	pdf: "application/pdf",
	txt: "text/plain",
	xml: "application/xml",
	map: "application/json",
};
