import { Router } from "@flare/router";
import { setHeadContext, getHeadContext } from "@flare/runtime/head";
import { renderComponent } from "@flare/runtime/server";
import { renderPage, htmlDocument } from "./render.js";
import { handleRemote } from "./remote.js";
import { remapStack } from "./sourcemap.js";

export class FlareError extends Error {
	constructor(status, message) {
		super(message);
		this.status = status;
		this.name = "FlareError";
	}
}

export class FlareServer {
	constructor(manifest) {
		this.router = new Router(manifest);
	}

	async handle(request, _platform = {}) {
		const url = new URL(request.url);
		const pathname = url.pathname;

		const contentLength = request.headers.get("content-length");
		if (contentLength && parseInt(contentLength, 10) > 1048576) {
			return new Response("Payload Too Large", { status: 413 });
		} else if (
			!contentLength &&
			request.body &&
			pathname.startsWith("/_flare/remote/")
		) {
			// Chunked encoding: limit body reading in handleRemote via size-limited reader
		}

		if (pathname.startsWith("/_flare/remote/")) {
			const res = await handleRemote(request, {
				reRender: async (renderPath) => {
					const matches = await this.router.resolve(renderPath);
					if (!matches) return null;
					const response = await this.renderMatches(matches, renderPath, {
						partial: true,
					});
					return response ? await response.text() : null;
				},
			});
			if (res) return res;
		}

		const partial = request.headers.get("X-Flare-Navigate") === "1";
		const matches = await this.router.resolve(pathname);
		if (matches) {
			return await this.renderMatches(matches, pathname, { partial });
		}

		return await this.renderError(new FlareError(404, "Not Found"), pathname, {
			partial,
		});
	}

	async renderMatches(matches, pathname, opts = {}) {
		setHeadContext({ title: null, meta: [], links: [] });

		let tree = null;
		let resumableState = null;
		try {
			for (let i = matches.length - 1; i >= 0; i--) {
				const m = matches[i];
				tree = m.component({ ...m.params, children: tree });
				if (m.component.__flare_state) {
					resumableState = m.component.__flare_state;
				}
			}
		} catch (err) {
			return await this.renderError(err, pathname, opts);
		}

		return this.emitHtml(tree, { ...opts, resumableState });
	}

	async renderError(err, pathname, opts = {}) {
		const status = err instanceof FlareError ? err.status : 500;
		setHeadContext({ title: null, meta: [], links: [] });

		const dev = process.env.NODE_ENV !== "production";
		const errorInfo = {
			message: err.message,
			status,
			...(dev ? { stack: remapStack(err.stack, process.cwd()) } : {}),
		};

		try {
			const ErrorComp = await this.router.resolveError(pathname);
			if (ErrorComp) {
				const tree = ErrorComp({
					error: errorInfo,
					children: null,
				});
				return this.emitHtml(tree, { ...opts, status });
			}
		} catch (_e) {
			// Error page itself threw — fall through to plain text
		}

		const body =
			dev && err.stack
				? `${err.message}\n\n${remapStack(err.stack, process.cwd())}`
				: err.message || "Internal Server Error";
		return new Response(body, { status });
	}

	emitHtml(tree, opts = {}) {
		const headCtx = getHeadContext();
		const status = opts.status || 200;
		const nonce = crypto.randomUUID();
		const resumableState = opts.resumableState || null;
		const csp =
			opts.csp !== false
				? [
						`default-src 'self'`,
						`script-src 'strict-dynamic' 'nonce-${nonce}'`,
						`style-src 'unsafe-inline'`,
						`img-src 'self' data:`,
						`connect-src 'self'`,
						`frame-ancestors 'none'`,
						`form-action 'self'`,
						`base-uri 'none'`,
						`object-src 'none'`,
					].join("; ")
				: null;

		if (opts.partial) {
			const bodyStream = renderComponent(() => tree, {});
			const headers = {
				"Content-Type": "text/html",
				"X-Flare-Title": headCtx?.title || "",
				"X-Flare-Meta": JSON.stringify(headCtx?.meta || []),
				"X-Flare-Links": JSON.stringify(headCtx?.links || []),
			};
			if (csp) headers["Content-Security-Policy"] = csp;
			return new Response(bodyStream, { status, headers });
		}

		const bodyStream = renderPage(() => tree, {
			head: headCtx,
			nonce,
			resumableState,
		});
		const docStream = htmlDocument(bodyStream, {
			head: headCtx,
			nonce,
			csp: csp || undefined,
			resumableState,
		});
		const headers = { "Content-Type": "text/html" };
		if (csp) headers["Content-Security-Policy"] = csp;
		return new Response(docStream, {
			status,
			headers,
		});
	}
}
