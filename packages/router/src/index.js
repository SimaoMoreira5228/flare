function segmentize(path) {
	return path.split("/").filter(Boolean);
}

function isCatchAll(segment) {
	return (
		segment.endsWith("*") ||
		(segment.startsWith("[...") && segment.endsWith("]"))
	);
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
			const seg = routeSegs[i];
			const name = seg.startsWith("[...")
				? seg.slice(4, -1)
				: seg.endsWith("*")
					? seg.slice(0, -1)
					: seg.slice(1, -1);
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

function coerceParam(value, type) {
	switch (type) {
		case "number": {
			const n = Number(value);
			return isNaN(n)
				? { error: `Expected number, got "${value}"` }
				: { value: n };
		}
		case "boolean": {
			if (value === "true" || value === "1") return { value: true };
			if (value === "false" || value === "0") return { value: false };
			return { error: `Expected boolean, got "${value}"` };
		}
		default:
			return { value };
	}
}

export class Router {
	constructor(manifest = []) {
		const errorRoutes = [];
		const normalRoutes = [];

		for (const route of manifest) {
			const segments = segmentize(route.path);
			const hasCatchAll =
				segments.length > 0 && isCatchAll(segments[segments.length - 1]);
			const enriched = {
				...route,
				segments,
				hasCatchAll,
				paramNames: segments
					.filter((s) => s.startsWith(":"))
					.map((s) => s.slice(1)),
			};
			if (route.kind === "error") {
				errorRoutes.push(enriched);
			} else {
				normalRoutes.push(enriched);
			}
		}

		this.errorRoutes = errorRoutes;
		this.routes = normalRoutes.sort((a, b) => {
			if (a.hasCatchAll !== b.hasCatchAll) return a.hasCatchAll ? 1 : -1;
			return b.segments.length - a.segments.length;
		});
	}

	_coerceParams(route, rawParams) {
		const types = route.paramTypes || {};
		const coerced = {};
		for (const [key, raw] of Object.entries(rawParams)) {
			const type = types[key];
			if (type) {
				const result = coerceParam(raw, type);
				if (result.error) {
					return { error: result.error };
				}
				coerced[key] = result.value;
			} else {
				coerced[key] = raw;
			}
		}
		return { params: coerced };
	}

	_matchRoute(pathname) {
		const matches = [];
		for (const route of this.routes) {
			const rawParams = matchRoute(route, pathname);
			if (rawParams !== null) {
				const coerced = this._coerceParams(route, rawParams);
				if (coerced.error) {
					console.warn(
						`[flare] Route param coercion error for ${route.path}: ${coerced.error}`,
					);
					continue;
				}
				matches.push({ route, params: coerced.params });
			}
		}
		return matches.length > 0 ? matches : null;
	}

	async resolve(pathname) {
		const matches = this._matchRoute(pathname);
		if (!matches) return null;

		return await Promise.all(
			matches.map(async (m) => {
				const compMod = await m.route.loadComponent();
				return {
					component: compMod.default || compMod.Component,
					params: m.params,
					route: m.route,
				};
			}),
		);
	}

	async resolveError(pathname) {
		const parts = pathname.split("/").filter(Boolean);
		for (let i = parts.length; i >= 0; i--) {
			const prefix = `/${parts.slice(0, i).join("/")}`;
			const match = this.errorRoutes.find(
				(r) =>
					r.path === prefix.replace(/\/$/, "") ||
					(prefix === "/" && r.path === "/"),
			);
			if (match) {
				const compMod = await match.loadComponent();
				return compMod.default || compMod.Component;
			}
		}
		return null;
	}

	prefetch(pathname) {
		const matches = this._matchRoute(pathname);
		if (!matches) return;

		for (const m of matches) {
			m.route.loadComponent();
		}
	}
}

export { createClientRouter } from "./client.js";
