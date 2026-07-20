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

function parseFile(routesDir, fullPath) {
	const rel = relative(routesDir, fullPath);
	const parts = rel.split(sep);
	const filename = parts.pop();
	const path = `/${parts
		.join("/")
		.replace(/\[\.\.\.([^\]]+)\]/g, ":$1*")
		.replace(/\[([^\]]+)\]/g, ":$1")}`;

	if (
		filename === "page.flare" ||
		filename === "page.jsx" ||
		filename === "page.tsx" ||
		filename === "page.md"
	) {
		return {
			path: path === "//" ? "/" : path,
			kind: "page",
			file: fullPath,
		};
	}

	if (
		filename === "layout.flare" ||
		filename === "layout.jsx" ||
		filename === "layout.tsx" ||
		filename === "layout.md"
	) {
		return {
			path: path === "//" ? "/" : path,
			kind: "layout",
			file: fullPath,
		};
	}

	if (
		filename === "error.flare" ||
		filename === "error.jsx" ||
		filename === "error.tsx"
	) {
		return {
			path: path === "//" ? "/" : path,
			kind: "error",
			file: fullPath,
		};
	}

	return null;
}
