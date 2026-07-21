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

export function getRouteParams(routesDir, fullPath) {
	const rel = relative(routesDir, fullPath);
	const parts = rel.split(sep);
	const params = [];
	for (const part of parts) {
		const match = part.match(/^\[\.\.\.([^\]]+)\]$/);
		if (match) {
			params.push(match[1]);
		} else {
			const m = part.match(/^\[([^\]]+)\]$/);
			if (m) params.push(m[1]);
		}
	}
	return params;
}

function stripTypeAnnotation(param) {
	const idx = param.indexOf(":");
	return idx > 0 ? param.slice(0, idx) : param;
}

function getParamName(raw) {
	const idx = raw.indexOf(":");
	return idx > 0 ? raw.slice(0, idx) : raw;
}

function getParamType(raw) {
	const idx = raw.indexOf(":");
	return idx > 0 ? raw.slice(idx + 1) : "string";
}

function parseFile(routesDir, fullPath) {
	const rel = relative(routesDir, fullPath);
	const parts = rel.split(sep);
	const filename = parts.pop();
	const rawParts = parts.join("/");
	const path = `/${rawParts
		.replace(/\[\.\.\.([^\]]+)\]/g, (_, name) => `:${getParamName(name)}*`)
		.replace(/\[([^\]]+)\]/g, (_, name) => `:${getParamName(name)}`)}`;

	const paramTypes = {};
	for (const part of parts) {
		const m = part.match(/^\[([^\]]+)\]$/);
		if (m) {
			const raw = m[1];
			paramTypes[getParamName(raw)] = getParamType(raw);
		}
	}

	const hasParams = Object.keys(paramTypes).length > 0;
	const extra = hasParams ? { paramTypes } : {};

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
			...extra,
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
			...extra,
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
			...extra,
		};
	}

	return null;
}
