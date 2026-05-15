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

export class Router {
	constructor(manifest = []) {
		this.routes = manifest.map((route) => ({
			...route,
			paramNames: segmentize(route.path)
				.filter((s) => s.startsWith(":"))
				.map((s) => s.slice(1)),
		}));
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
		const mod = await match.route.loadComponent();
		return {
			component: mod.default || mod.Component,
			params: match.params,
			route: match.route,
		};
	}

	async loadServerModule(pathname) {
		const match = this._matchRoute(pathname, "page.server");
		if (!match) return null;
		const mod = match.route.loadServer ? await match.route.loadServer() : {};
		return {
			load: mod.load || null,
			actions: mod.actions || null,
			params: match.params,
		};
	}
}
