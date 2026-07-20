import { Router } from "@flare/router";
import { setHeadContext, getHeadContext } from "@flare/runtime/head";
import { renderComponent } from "@flare/runtime";
import { renderPage, htmlDocument } from "./render.js";
import { handleRemote } from "./remote.js";

export class FlareError extends Error {
	constructor(status, message) {
		super(message);
		this.status = status;
		this.name = "FlareError";
	}
}

export class FlareServer {
	constructor(manifest, serverManifest) {
		this.router = new Router(manifest, serverManifest);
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

		const matches = await this.router.resolve(pathname);
		if (matches) {
			return await this.renderMatches(matches, pathname, platform, {
				partial: request.headers.get("X-Flare-Navigate") === "1",
			});
		}

		return new Response("Not Found", { status: 404 });
	}

	async renderMatches(matches, pathname, platform, opts = {}) {
		setHeadContext({ title: null, meta: [], links: [] });

		const results = await Promise.allSettled(
			matches.map(async (m) => {
				if (m.load) {
					return await m.load({ params: m.params, platform });
				}
				return null;
			}),
		);

		let tree = null;
		let errorStatus = 200;
		for (let i = matches.length - 1; i >= 0; i--) {
			const m = matches[i];
			const r = results[i];
			let data = {};
			let error = null;
			if (r.status === "fulfilled") {
				data = r.value || {};
			} else {
				error = {
					message: r.reason?.message || "Load failed",
					status: r.reason?.status || 500,
				};
				if (errorStatus === 200) errorStatus = error.status;
			}
			const props = { ...m.params, ...data, error, children: tree };
			tree = m.component(props);
		}

		const headCtx = getHeadContext();

		if (opts.partial) {
			const bodyStream = renderComponent(() => tree, {});
			const headers = {
				"Content-Type": "text/html",
				"X-Flare-Title": headCtx?.title || "",
				"X-Flare-Meta": JSON.stringify(headCtx?.meta || []),
				"X-Flare-Links": JSON.stringify(headCtx?.links || []),
			};
			return new Response(bodyStream, {
				status: errorStatus,
				headers,
			});
		}

		const bodyStream = renderPage(() => tree, { head: headCtx });
		const docStream = htmlDocument(bodyStream, { head: headCtx });

		return new Response(docStream, {
			status: errorStatus,
			headers: { "Content-Type": "text/html" },
		});
	}
}
