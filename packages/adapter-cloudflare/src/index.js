import { FlareServer } from "@flare/server";
import { writeHtmlRedirect } from "@flare/adapter-utils/redirects";

export default function cloudflareAdapter(opts = {}) {
	const { redirects = [] } = opts;

	return {
		name: "@flare/adapter-cloudflare",

		async createHandler({ manifest }) {
			const server = new FlareServer(manifest);

			return {
				async fetch(request, env, ctx) {
					if (env.ASSETS) {
						const res = await env.ASSETS.fetch(request);
						if (res.ok) return res;
					}
					return await server.handle(request, { env, ctx, cf: request.cf });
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
