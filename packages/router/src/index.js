function segmentize(path) {
	return path.split("/").filter(Boolean);
}

function isCatchAll(segment) {
	return segment.endsWith("*");
}

function matchRoute(route, pathname) {
	const pathSegs = segmentize(pathname);
	const routeSegs = route.segments;

	const hasCatchAll =
		routeSegs.length > 0 && isCatchAll(routeSegs[routeSegs.length - 1]);

	if (
		route.kind === "page" &&
		!hasCatchAll &&
		routeSegs.length !== pathSegs.length
	)
		return null;
	if (
		route.kind === "layout" &&
		!hasCatchAll &&
		routeSegs.length > pathSegs.length
	)
		return null;

	const params = {};
	for (let i = 0; i < routeSegs.length; i++) {
		if (isCatchAll(routeSegs[i])) {
			const name = routeSegs[i].slice(1, -1);
			params[name] = pathSegs.slice(i).join("/");
			return params;
		}
		if (routeSegs[i].startsWith(":")) {
			if (i >= pathSegs.length) return null;
			params[routeSegs[i].slice(1)] = pathSegs[i];
		} else if (routeSegs[i] !== pathSegs[i]) {
			return null;
		}
	}

	if (pathSegs.length > routeSegs.length) return null;
	return params;
}

export class Router {
	constructor(manifest = [], serverManifest = []) {
		const serverMap = new Map();
		for (const sm of serverManifest) {
			serverMap.set(sm.path, sm.loadServer);
		}
		this.routes = manifest
			.map((route) => {
				const segments = segmentize(route.path);
				const hasCatchAll =
					segments.length > 0 && isCatchAll(segments[segments.length - 1]);
				return {
					...route,
					loadServer: serverMap.get(route.path) || null,
					segments,
					hasCatchAll,
					paramNames: segments
						.filter((s) => s.startsWith(":"))
						.map((s) => s.slice(1)),
				};
			})
			.sort((a, b) => {
				if (a.hasCatchAll !== b.hasCatchAll) return a.hasCatchAll ? 1 : -1;
				return b.segments.length - a.segments.length;
			});
	}

	_matchRoute(pathname) {
		const matches = [];
		for (const route of this.routes) {
			const params = matchRoute(route, pathname);
			if (params !== null) {
				matches.push({ route, params });
			}
		}
		return matches.length > 0 ? matches : null;
	}

	async loadPage(pathname) {
		const matches = this._matchRoute(pathname);
		if (!matches) return null;

		const results = await Promise.all(
			matches.map(async (m) => {
				const mod = await m.route.loadComponent();
				return {
					component: mod.default || mod.Component,
					params: m.params,
					route: m.route,
				};
			}),
		);

		return results;
	}

	async loadServerModule(pathname) {
		const matches = this._matchRoute(pathname);
		if (!matches) return null;

		const results = await Promise.all(
			matches.map(async (m) => {
				const mod = m.route.loadServer ? await m.route.loadServer() : {};
				return {
					load: mod.load || null,
					actions: mod.actions || null,
					params: m.params,
					route: m.route,
				};
			}),
		);

		return results;
	}

	prefetch(pathname) {
		const matches = this._matchRoute(pathname);
		if (!matches) return;

		for (const m of matches) {
			m.route.loadComponent();
			if (m.route.loadServer) m.route.loadServer();
		}
	}
}

export { createClientRouter } from "./client.js";
