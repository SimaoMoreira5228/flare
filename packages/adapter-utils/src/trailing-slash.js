export function normalizePath(path, trailing = "never") {
	if (trailing === "always") {
		return path === "/" ? "/" : path.replace(/\/?$/, "/");
	}
	if (trailing === "never") {
		return path.replace(/\/+$/, "") || "/";
	}
	return path;
}

export function needsRedirect(path, trailing) {
	const normalized = normalizePath(path, trailing);
	return normalized !== path ? normalized : null;
}

export function routeToFile(path, trailing = "never") {
	const p = normalizePath(path, trailing);
	if (p === "/" || p === "") return "index.html";
	return `${p.replace(/\/$/, "")}/index.html`;
}
