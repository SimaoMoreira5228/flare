import { readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

function segmentize(path) {
	return path.split("/").filter(Boolean);
}

function matchSegments(routeSegs, pathSegs) {
	if (routeSegs.length !== pathSegs.length) return null;
	const params = {};
	for (let i = 0; i < routeSegs.length; i++) {
		if (routeSegs[i].startsWith(":")) {
			params[routeSegs[i].slice(1)] = pathSegs[i];
		} else if (routeSegs[i] !== pathSegs[i]) {
			return null;
		}
	}
	return params;
}

// WARN: synchronous filesystem I/O — acceptable at startup, not per-request
export class Router {
	constructor(routesDir) {
		this.routesDir = resolve(routesDir);
		this.routes = [];
		this._scan(this.routesDir, "");
	}

	_scan(dir, prefix) {
		let entries;
		try {
			entries = readdirSync(dir);
		} catch {
			return;
		}
		for (const name of entries) {
			const full = join(dir, name);
			const st = statSync(full);
			if (st.isDirectory()) {
				const seg =
					name.startsWith("[") && name.endsWith("]")
						? `:${name.slice(1, -1)}`
						: name;
				this._scan(full, `${prefix}/${seg}`);
			} else if (st.isFile()) {
				const base = name.replace(/\.(fl|jsx|tsx|js|ts)$/, "");
				const kind = base.replace(/^\+/, "");
				this.routes.push({
					kind,
					path: prefix || "/",
					file: full,
					params: this._extractParams(prefix),
				});
			}
		}
	}

	_extractParams(prefix) {
		return segmentize(prefix)
			.filter((s) => s.startsWith(":"))
			.map((s) => s.slice(1));
	}

	_matchRoute(pathname, kind) {
		const pathSegs = segmentize(pathname);
		for (const route of this.routes) {
			if (route.kind !== kind) continue;
			const params = matchSegments(segmentize(route.path), pathSegs);
			if (params) return { route, params };
		}
		return null;
	}

	async loadPage(pathname) {
		const match = this._matchRoute(pathname, "page");
		if (!match) return null;
		const mod = await import(match.route.file);
		return {
			component: mod.default || mod.Component,
			params: match.params,
			route: match.route,
		};
	}

	async loadServerModule(pathname) {
		const match = this._matchRoute(pathname, "page.server");
		if (!match) return null;
		const mod = await import(match.route.file);
		return {
			load: mod.load || null,
			actions: mod.actions || null,
			params: match.params,
		};
	}
}
