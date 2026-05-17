import { existsSync, readdirSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";

export function generateManifest(routesDir) {
	const routes = [];
	const walk = (dir) => {
		const files = readdirSync(dir);
		for (const file of files) {
			const fullPath = join(dir, file);
			if (statSync(fullPath).isDirectory()) {
				walk(fullPath);
			} else {
				const route = parseFile(routesDir, fullPath);
				if (route) routes.push(route);
			}
		}
	};

	if (existsSync(routesDir)) {
		walk(routesDir);
	}
	return routes;
}

export function generateServerModules(routesDir) {
	const modules = [];
	const walk = (dir) => {
		const files = readdirSync(dir);
		for (const file of files) {
			const fullPath = join(dir, file);
			if (statSync(fullPath).isDirectory()) {
				walk(fullPath);
			} else if (file.startsWith("+page.server.")) {
				const rel = relative(routesDir, fullPath);
				const parts = rel.split(sep);
				parts.pop();
				const path = `/${parts
					.join("/")
					.replace(/\[\.\.\.([^\]]+)\]/g, ":$1*")
					.replace(/\[([^\]]+)\]/g, ":$1")}`;
				modules.push({
					path: path === "//" ? "/" : path,
					file: fullPath,
				});
			}
		}
	};
	if (existsSync(routesDir)) {
		walk(routesDir);
	}
	return modules;
}

function parseFile(routesDir, fullPath) {
	const rel = relative(routesDir, fullPath);
	const parts = rel.split(sep);
	const filename = parts.pop();
	const path = `/${parts
		.join("/")
		.replace(/\[\.\.\.([^\]]+)\]/g, ":$1*")
		.replace(/\[([^\]]+)\]/g, ":$1")}`;

	if (filename.startsWith("+page.")) {
		const ext = filename.split(".").pop();
		if (["fl", "jsx", "tsx", "js", "md"].includes(ext)) {
			return {
				path: path === "//" ? "/" : path,
				kind: "page",
				file: fullPath,
			};
		}
	}

	if (filename.startsWith("+layout.")) {
		const ext = filename.split(".").pop();
		if (["fl", "jsx", "tsx", "js", "md"].includes(ext)) {
			return {
				path: path === "//" ? "/" : path,
				kind: "layout",
				file: fullPath,
			};
		}
	}

	return null;
}
