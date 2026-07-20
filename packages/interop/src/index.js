const FRAMEWORK_ISLAND_REGISTRY = new Map();
if (typeof window !== "undefined") {
	window.__flare_framework_islands = FRAMEWORK_ISLAND_REGISTRY;
}

export function wrap(importer, opts = {}) {
	const { framework = "react" } = opts;

	const Component = (_props) => {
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

	if (typeof document !== "undefined") {
		queueMicrotask(() => bootstrapIslands(framework, importer));
	}

	return Component;
}

export async function bootstrapIslands(framework, importer) {
	const els = document.querySelectorAll(
		`[data-flare-framework="${framework}"]:not([data-flare-hydrated])`,
	);
	if (els.length === 0) return;

	const mod = await (typeof importer === "function" ? importer() : importer);
	const mount = getMounter(framework, mod);

	for (const el of els) {
		if (el.__flare_dispose) continue;
		el.setAttribute("data-flare-hydrated", "");
		const dispose = mount(el);
		if (typeof dispose === "function") {
			FRAMEWORK_ISLAND_REGISTRY.set(el, dispose);
		}
	}
}

function getMounter(framework, mod) {
	const Component = mod.default || mod.Component || Object.values(mod)[0];
	switch (framework) {
		case "react": {
			return async (el) => {
				const { createElement } = await import("react");
				const { createRoot } = await import("react-dom/client");
				const root = createRoot(el);
				root.render(createElement(Component));
				return () => {
					root.unmount();
					el.innerHTML = "";
				};
			};
		}
		case "solid": {
			return async (el) => {
				const { render } = await import("solid-js/web");
				const dispose = render(() => Component({}), el);
				return dispose;
			};
		}
		default:
			return () => {};
	}
}
