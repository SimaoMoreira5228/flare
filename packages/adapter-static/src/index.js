import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { FlareServer } from "@flare/server";
import {
	writeHtmlRedirect,
	writeRedirectsFile,
} from "@flare/adapter-utils/redirects";
import {
	normalizePath,
	routeToFile,
	needsRedirect,
} from "@flare/adapter-utils/trailing-slash";
import { compressDir } from "@flare/adapter-utils/compress";
import { writeFallbackPage } from "@flare/adapter-utils/fallback";

const CONCURRENCY = 8;

function hasDynamicSegment(path) {
	return path.includes(":") || path.includes("*");
}

function fillDynamicPath(path, params) {
	let result = path;
	for (const [key, value] of Object.entries(params)) {
		result = result.replace(`:${key}`, String(value));
		result = result.replace(`:${key}*`, String(value));
	}
	return result;
}

function extractParamNames(path) {
	const names = [];
	const regex = /:(\w+)\*?/g;
	let match = regex.exec(path);
	while (match !== null) {
		names.push(match[1]);
		match = regex.exec(path);
	}
	return names;
}

export default function staticAdapter(opts = {}) {
	const {
		outDir = "dist/client",
		concurrency = CONCURRENCY,
		trailingSlash = "never",
		fallback = null,
		precompress = false,
		redirects = [],
	} = opts;

	return {
		name: "@flare/adapter-static",

		async buildEnd({ manifest }) {
			if (!manifest || manifest.length === 0) {
				console.warn("[flare] Static adapter: no routes found in manifest");
				return;
			}

			const server = new FlareServer(manifest);
			const pageRoutes = manifest.filter(
				(r) => r.kind === "page" || r.kind === "layout",
			);
			const paths = [];

			for (const route of pageRoutes) {
				if (!hasDynamicSegment(route.path)) {
					paths.push(route.path);
				} else {
					try {
						const mod = await route.loadComponent();
						const pathsFn = mod.pages || mod.paths;
						if (typeof pathsFn === "function") {
							const entries = await pathsFn();
							const paramNames = extractParamNames(route.path);
							for (const entry of entries) {
								const params = {};
								for (const name of paramNames) {
									if (entry.params?.[name] !== undefined) {
										params[name] = entry.params[name];
									} else if (entry[name] !== undefined) {
										params[name] = entry[name];
									}
								}
								paths.push(fillDynamicPath(route.path, params));
							}
						} else {
							console.warn(
								`[flare] Skipping dynamic route ${route.path}: export const paths = async () => [{ params: { ${extractParamNames(
									route.path,
								)
									.map((n) => `${n}: "..."`)
									.join(", ")} } }]`,
							);
						}
					} catch (e) {
						console.warn(
							`[flare] Error processing ${route.path}: ${e.message}`,
						);
					}
				}
			}

			const uniquePaths = [...new Set(paths)];
			if (uniquePaths.length === 0) {
				console.warn("[flare] Static adapter: no routes to prerender");
				return;
			}

			console.log(
				`[flare] Prerendering ${uniquePaths.length} routes (trailingSlash: ${trailingSlash})...`,
			);

			const redirectList = [];
			let completed = 0;

			for (let i = 0; i < uniquePaths.length; i += concurrency) {
				const batch = uniquePaths.slice(i, i + concurrency);
				await Promise.all(
					batch.map(async (path) => {
						const normalized = normalizePath(path, trailingSlash);

						const redirect = needsRedirect(path, trailingSlash);
						if (redirect) {
							redirectList.push({ from: path, to: redirect, status: 301 });
						}

						await prerenderRoute(server, normalized, outDir);
						completed++;
						const pct = ((completed / uniquePaths.length) * 100).toFixed(0);
						process.stdout.write(
							`\r[flare]  ${completed}/${uniquePaths.length} (${pct}%) — ${normalized}  `,
						);
					}),
				);
			}

			for (const r of redirects) {
				writeHtmlRedirect(r.from, r.to, r.status || 302, outDir);
				redirectList.push(r);
			}

			try {
				const errorReq = new Request(
					"http://localhost/this-path-does-not-exist",
				);
				const errorRes = await server.handle(errorReq);
				if (errorRes.status === 404) {
					const errorHtml = await errorRes.text();
					writeFileSync(join(outDir, "404.html"), errorHtml, "utf-8");
				}
			} catch (_e) {
				// optional
			}

			if (fallback) {
				try {
					const fb = typeof fallback === "string" ? fallback : "/";
					await writeFallbackPage(server, fb, outDir);
					console.log(
						`\n[flare] Fallback page: ${fb} → ${join(outDir, "index.html")}`,
					);
				} catch (_e) {
					console.warn(
						`\n[flare] Failed to render fallback page: ${_e.message}`,
					);
				}
			}

			if (redirectList.length > 0) {
				writeRedirectsFile(redirectList, outDir);
			}

			if (precompress) {
				compressDir(outDir);
				console.log(`\n[flare] Precompressed: ${outDir}`);
			}

			console.log(`\n[flare] Prerendering complete: ${completed} pages`);
		},
	};
}

async function prerenderRoute(server, pathname, outDir) {
	const url = `http://localhost${pathname}`;
	const request = new Request(url);
	const response = await server.handle(request);
	const html = await response.text();

	const filePath = join(outDir, routeToFile(pathname));
	const dir = dirname(filePath);
	if (!existsSync(dir)) mkdirSync(dir, { recursive: true });
	writeFileSync(filePath, html, "utf-8");
}
