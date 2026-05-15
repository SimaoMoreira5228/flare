import { Router } from "@flare/router";
import { renderPage, htmlDocument } from "./render.js";
import { handleRemote } from "./remote.js";

export class FlareServer {
	constructor(manifest) {
		this.router = new Router(manifest);
	}

	async handle(request, platform = {}) {
		const url = new URL(request.url);
		const pathname = url.pathname;

		const contentLength = request.headers.get("content-length");
		if (contentLength && parseInt(contentLength, 10) > 1048576) {
			return new Response("Payload Too Large", { status: 413 });
		}

		if (pathname.startsWith("/_flare/remote/")) {
			const res = await handleRemote(request);
			if (res) return res;
		}

		const matches = await this.router.loadPage(pathname);
		if (matches) {
			return await this.renderMatches(matches, pathname, platform);
		}

		return new Response("Not Found", { status: 404 });
	}

	async renderMatches(matches, pathname, platform) {
		const serverMatches = await this.router.loadServerModule(pathname);

		const dataResults = await Promise.all(
			serverMatches.map(async (m) => {
				if (m.load) {
					return await m.load({ params: m.params, platform });
				}
				return null;
			}),
		);

		let tree = null;
		for (let i = matches.length - 1; i >= 0; i--) {
			const m = matches[i];
			const data = dataResults[i] || {};
			const props = { ...m.params, ...data, children: tree };
			tree = m.component(props);
		}

		const bodyStream = renderPage(() => tree, {});
		const docStream = htmlDocument(bodyStream);

		return new Response(docStream, {
			headers: { "Content-Type": "text/html" },
		});
	}
}
