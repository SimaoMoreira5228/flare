import { FlareServer } from "@flare/server/core";

export default function adapter() {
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

					return await server.handle(request, {
						env,
						ctx,
						cf: request.cf,
					});
				},
			};
		},
	};
}
