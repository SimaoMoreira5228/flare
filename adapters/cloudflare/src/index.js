// FIXME: KV asset serving — currently only SSR routes, no static files.

import { Router } from "@flare/router";
import { renderPage, htmlDocument } from "@flare/server";

export function createFetchHandler(routesDir = "src/routes") {
	const router = new Router(routesDir);

	return async (request, env, ctx) => {
		const url = new URL(request.url);
		const pathname = url.pathname;

		if (request.method === "GET") {
			const page = await router.loadPage(pathname);
			if (!page) {
				return new Response("404 Not Found", { status: 404 });
			}

			const params = { ...page.params };
			const mod = await router.loadServerModule(pathname);
			if (mod?.load) {
				const data = await mod.load({ params: mod.params, env, ctx });
				if (data) Object.assign(params, data);
			}

			const bodyStream = renderPage(page.component, params);
			const docStream = htmlDocument(bodyStream);
			const reader = docStream.getReader();
			const chunks = [];
			while (true) {
				const { done, value } = await reader.read();
				if (done) break;
				chunks.push(value);
			}

			return new Response(concatUint8(chunks), {
				headers: { "Content-Type": "text/html; charset=utf-8" },
			});
		}

		if (request.method === "POST" && pathname.startsWith("/_flare/remote/")) {
			const body = await request.json();
			const result = await handleRemote(body);
			return new Response(JSON.stringify(result.body), {
				status: result.status,
				headers: { "Content-Type": "application/json" },
			});
		}

		return new Response("Method Not Allowed", { status: 405 });
	};
}

function concatUint8(chunks) {
	let len = 0;
	for (const c of chunks) len += c.length;
	const out = new Uint8Array(len);
	let off = 0;
	for (const c of chunks) {
		out.set(c, off);
		off += c.length;
	}
	return out;
}
