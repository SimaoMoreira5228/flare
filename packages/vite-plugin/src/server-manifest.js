import { join, relative } from "node:path";
import { existsSync, readdirSync } from "node:fs";

export default function serverManifestPlugin(routesDir) {
	return {
		name: "@flare/server-manifest",
		enforce: "post",

		resolveId(id) {
			if (id === "virtual:flare-server-manifest")
				return "\0virtual:flare-server-manifest";
		},

		load(id) {
			if (id !== "\0virtual:flare-server-manifest") return;
			if (!routesDir || !existsSync(routesDir))
				return "export const manifest = []; export function createHandler() {}";

			const routes = [];
			scanRoutes(routesDir, "", routes);

			const manifestItems = routes.map((r) => {
				const relPath = relative(process.cwd(), r.file);
				const webPath = relPath.replace(/\\/g, "/");
				return `  {\n    path: ${JSON.stringify(r.path)},\n    kind: ${JSON.stringify(r.kind)},\n    loadComponent: () => import(${JSON.stringify(`./${webPath}`)}),\n  }`;
			});

			return `
export const manifest = [\n${manifestItems.join(",\n")}\n];

export function createHandler(FlareServer) {
	const server = new FlareServer(manifest);
	return (request) => server.handle(request);
}
`;
		},
	};
}

function scanRoutes(dir, prefix, out) {
	if (!existsSync(dir)) return;
	for (const entry of readdirSync(dir, { withFileTypes: true })) {
		const full = join(dir, entry.name);
		if (entry.isDirectory()) {
			scanRoutes(full, `${prefix}/${entry.name}`, out);
		} else if (entry.isFile()) {
			const kind = detectKind(entry.name);
			if (!kind) continue;
			const path = patternToRoute(prefix, entry.name);
			out.push({ path, kind, file: full });
		}
	}
}

function detectKind(name) {
	if (name.startsWith("page.")) return "page";
	if (name.startsWith("layout.")) return "layout";
	if (name.startsWith("error.")) return "error";
	return null;
}

function patternToRoute(prefix, filename) {
	let route = prefix || "/";
	if (route === "") route = "/";
	const sansKind = filename.replace(/^(page|layout|error)\./, "");
	const extIdx = sansKind.lastIndexOf(".");
	const stem = extIdx > 0 ? sansKind.slice(0, extIdx) : "";
	if (stem) {
		const paramRoute = stem.replace(/\[(\w+)\]/g, ":$1");
		route = route === "/" ? `/${paramRoute}` : `${route}/${paramRoute}`;
	}
	return route;
}
