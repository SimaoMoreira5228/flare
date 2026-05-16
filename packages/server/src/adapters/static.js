import { writeFileSync, mkdirSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { FlareServer } from "../core.js";

/**
 * prerender generates static HTML files for all static routes in the manifest.
 *
 * @param {object} opts
 * @param {any[]} opts.manifest - The route manifest.
 * @param {string} opts.outDir - The directory to write static files to.
 * @param {string[]} [opts.routes] - Optional list of specific routes to prerender.
 */
export async function prerender(opts = {}) {
	const { manifest = [], outDir = "dist", routes = null } = opts;

	const server = new FlareServer(manifest);
	const targetRoutes =
		routes ||
		manifest
			.filter((r) => r.kind === "page" && !r.path.includes(":"))
			.map((r) => r.path);

	console.log(`Prerendering ${targetRoutes.length} routes to ${outDir}...`);

	for (const path of targetRoutes) {
		try {
			const request = new Request(`http://localhost${path}`);
			const response = await server.handle(request);

			if (response.status !== 200) {
				console.warn(
					`[static] Failed to prerender ${path}: Status ${response.status}`,
				);
				continue;
			}

			const html = await response.text();
			const filePath = join(
				outDir,
				path === "/" ? "index.html" : `${path}.html`,
			);

			const dir = dirname(filePath);
			if (!existsSync(dir)) {
				mkdirSync(dir, { recursive: true });
			}

			writeFileSync(filePath, html);
			console.log(`  ✓ ${path} -> ${filePath}`);
		} catch (err) {
			console.error(`[static] Error prerendering ${path}:`, err);
		}
	}
}
