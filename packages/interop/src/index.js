const FRAMEWORK_ISLAND_REGISTRY = new Map();
if (typeof window !== "undefined") {
	window.__flare_framework_islands = FRAMEWORK_ISLAND_REGISTRY;
}

const _mounters = new Map();
const _defaultMounter = () => () => {};

export function registerFramework(name, mountFn, unmountFn) {
	_mounters.set(name, { mount: mountFn, unmount: unmountFn });
}

function lazyImport(pkg) {
	return import(pkg);
}

registerFramework("react", async (el, Component, props) => {
	const { createElement } = await import("react");
	const mod = "react-dom/client";
	const { createRoot } = await lazyImport(mod);
	const root = createRoot(el);
	root.render(createElement(Component, props));
	return () => {
		root.unmount();
		el.innerHTML = "";
	};
});

registerFramework("solid", async (el, Component, props) => {
	const { render, createComponent } = await import("solid-js/web");
	const dispose = render(() => createComponent(Component, props || {}), el);
	return dispose;
});

registerFramework("svelte", async (el, Component, props) => {
	const { mount } = await import("svelte");
	const component = mount(Component, { target: el, props: props || {} });
	return () => {
		component.destroy();
		el.innerHTML = "";
	};
});

registerFramework("vue", async (el, Component, props) => {
	const { createApp, h } = await import("vue");
	const app = createApp({ render: () => h(Component, props || {}) });
	app.mount(el);
	return () => {
		app.unmount();
		el.innerHTML = "";
	};
});

export function wrap(importer, opts = {}) {
	const { framework = "react", props: defaultProps = {} } = opts;

	const Component = (_props) => {
		const mergedProps = { ...defaultProps, ...(_props || {}) };
		const ssr = typeof document === "undefined";
		if (ssr) {
			return [
				{
					tag: "div",
					attrs: {
						"data-flare-framework": framework,
						"data-flare-import": typeof importer === "function" ? "" : importer,
						...(mergedProps && Object.keys(mergedProps).length > 0
							? {
									"data-flare-props": encodeURIComponent(
										JSON.stringify(mergedProps),
									),
								}
							: {}),
					},
					children: [],
				},
			];
		}
		return [
			{
				tag: "div",
				attrs: {
					"data-flare-framework": framework,
					"data-flare-import": "",
				},
				children: [],
			},
		];
	};

	Component._framework = framework;
	Component._importer = importer;
	Component._defaultProps = defaultProps;

	if (typeof document !== "undefined") {
		queueMicrotask(() => bootstrapIslands(framework, importer, defaultProps));
	}

	return Component;
}

export async function bootstrapIslands(framework, importer, defaultProps = {}) {
	const els = document.querySelectorAll(
		`[data-flare-framework="${framework}"]:not([data-flare-hydrated])`,
	);
	if (els.length === 0) return;

	const mod = await (typeof importer === "function" ? importer() : importer);
	const Component = mod.default || mod.Component || Object.values(mod)[0];
	const entry = _mounters.get(framework);
	if (!entry) {
		console.warn(`[flare] Unknown framework: ${framework}`);
		return;
	}

	for (const el of els) {
		if (el.__flare_dispose) continue;
		el.setAttribute("data-flare-hydrated", "");
		let props = defaultProps;
		const propsAttr = el.getAttribute("data-flare-props");
		if (propsAttr) {
			try {
				const decoded = JSON.parse(decodeURIComponent(propsAttr));
				props = { ...defaultProps, ...decoded };
			} catch {}
		}
		const dispose = await entry.mount(el, Component, props);
		if (typeof dispose === "function") {
			FRAMEWORK_ISLAND_REGISTRY.set(el, dispose);
		}
	}
}

export function disposeFrameworkIslands() {
	for (const [el, dispose] of FRAMEWORK_ISLAND_REGISTRY) {
		if (typeof dispose === "function") dispose();
	}
	FRAMEWORK_ISLAND_REGISTRY.clear();
}
