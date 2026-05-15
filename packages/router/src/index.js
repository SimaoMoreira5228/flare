function segmentize(path) {
	return path.split("/").filter(Boolean);
}

function _matchSegments(routeSegs, pathSegs) {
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
		this.routes = manifest
			.map((route) => {
				const segments = segmentize(route.path);
				return {
					...route,
					segments,
					paramNames: segments
						.filter((s) => s.startsWith(":"))
						.map((s) => s.slice(1)),
				};
			})
			.sort((a, b) => a.segments.length - b.segments.length);
	}

	_matchRoute(pathname) {
		const pathSegs = segmentize(pathname);
		const matches = [];

		for (const route of this.routes) {
			const routeSegs = route.segments;
			if (route.kind === "page" && routeSegs.length !== pathSegs.length)
				continue;
			if (route.kind === "layout" && routeSegs.length > pathSegs.length)
				continue;

			const params = {};
			let match = true;
			for (let i = 0; i < routeSegs.length; i++) {
				if (routeSegs[i].startsWith(":")) {
					params[routeSegs[i].slice(1)] = pathSegs[i];
				} else if (routeSegs[i] !== pathSegs[i]) {
					match = false;
					break;
				}
			}

			if (match) {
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
