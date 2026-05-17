let currentHeadCtx = null;

export function setHeadContext(ctx) {
	currentHeadCtx = ctx;
}

export function getHeadContext() {
	const c = currentHeadCtx;
	currentHeadCtx = null;
	return c;
}

export function $head(tags) {
	if (currentHeadCtx) {
		if (tags.title != null) currentHeadCtx.title = tags.title;
		if (tags.meta) currentHeadCtx.meta.push(...tags.meta);
		if (tags.links) currentHeadCtx.links.push(...tags.links);
		return;
	}
	if (tags.title != null) document.title = tags.title;
	if (tags.meta) {
		for (const m of tags.meta) {
			const key = m.name ? `name="${m.name}"` : `property="${m.property}"`;
			let el = document.head.querySelector(`meta[${key}]`);
			if (!el) {
				el = document.createElement("meta");
				if (m.name) el.setAttribute("name", m.name);
				if (m.property) el.setAttribute("property", m.property);
				el.setAttribute("data-flare-head", "");
				document.head.appendChild(el);
			}
			if (m.content != null) el.setAttribute("content", m.content);
		}
	}
	if (tags.links) {
		for (const l of tags.links) {
			let el = document.head.querySelector(`link[rel="${l.rel}"]`);
			if (!el) {
				el = document.createElement("link");
				el.setAttribute("rel", l.rel);
				el.setAttribute("data-flare-head", "");
				document.head.appendChild(el);
			}
			if (l.href) el.setAttribute("href", l.href);
		}
	}
}
