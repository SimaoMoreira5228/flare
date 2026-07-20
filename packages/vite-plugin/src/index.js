import { join, relative } from "node:path";
import { generateManifest, getRouteParams } from "./manifest.js";
import { findCompiler, createCompilerClient } from "./compiler.js";

const FLARE_EXTENSIONS = [".jsx", ".tsx", ".flare", ".md", ".remote.ts"];

export default function flarePlugin(opts = {}) {
	const compilerPath = findCompiler(opts.compilerPath);
	const STYLES = new Map();
	let config = null;

	const compiler = createCompilerClient({
		compilerPath,
		tempDir: opts.tempDir,
		onRestart: () => config?.command === "serve",
	});

	return {
		name: "@flare/vite-plugin",
		enforce: "pre",

		configResolved(c) {
			config = c;
		},

		buildStart() {
			compiler.spawn();
		},

		async buildEnd() {
			compiler.cleanup();
		},

		transformIndexHtml(html) {
			if (html.includes('id="app"') || html.includes("id='app'")) return html;
			const hasScript = /<script[^>]*src=["']\/src\/main\./.test(html);
			if (hasScript) return html;

			const appDiv = '<div id="app"></div>';
			const entryScript = '<script type="module" src="/src/main.jsx"></script>';

			let result = html;
			if (!html.includes(appDiv)) {
				result = result.replace("</body>", `  ${appDiv}\n</body>`);
			}
			if (!html.includes(entryScript)) {
				result = result.replace("</head>", `  ${entryScript}\n</head>`);
			}
			return result;
		},

		resolveId(id) {
			if (id.startsWith("\0virtual:flare-style:")) return id;
			if (id === "virtual:flare-manifest") return "\0virtual:flare-manifest";
		},

		load(id) {
			if (id.startsWith("\0virtual:flare-style:")) return STYLES.get(id) || "";
			if (id === "\0virtual:flare-manifest") {
				const routesDir = join(config.root, "src/routes");
				const manifest = generateManifest(routesDir);
				let code = "export const manifest = [\n";
				for (const route of manifest) {
					code += `  {
    path: ${JSON.stringify(route.path)},
    kind: ${JSON.stringify(route.kind)},
    loadComponent: () => import(${JSON.stringify(route.file)}),
  },\n`;
				}
				code += "];\n";
				return code;
			}
		},

		async transform(code, id, options) {
			const ext = extname(id);
			if (!FLARE_EXTENSIONS.includes(ext)) return null;

			const ssr = !!options?.ssr;
			const target = ssr ? "server" : "client";

			if (!ssr) {
				const serverEnvMatch = code.match(/process\.env\.SERVER_(\w+)/g);
				if (serverEnvMatch) {
					const unique = [...new Set(serverEnvMatch)];
					console.warn(
						`[flare] WARN: ${id} references server-only env vars: ${unique.join(", ")}. These will be exposed to the client at build time. Use a load function or server action to keep them server-side.`,
					);
				}
			}

			const proc = compiler.spawn();
			if (!proc) {
				console.warn(`[flare] Compiler not found at ${compilerPath}`);
				return {
					code: `// Flare: compiler not found\nexport default function Component() { return [] }`,
					map: null,
				};
			}

			const idVal = compiler.getReqId();
			const routesDir = config ? join(config.root, "src/routes") : null;
			const routeParams = routesDir ? getRouteParams(routesDir, id) : [];
			const result = await compiler.send(idVal, id, code, target, routeParams);

			if (result.error) {
				console.error(`[flare] Compile error for ${id}:`, result.error);
				return { code: `export default function() { return [] }`, map: null };
			}

			let js = result.js_code;

			if (result.css_code) {
				const virtualId = `\0virtual:flare-style:${result.file_id}.css`;
				STYLES.set(virtualId, result.css_code);
				js = `import ${JSON.stringify(virtualId)};\n${js}`;
			}

			if (result.dts_code && config?.command === "build") {
				const relPath = relative(config.root, id);
				const dtsPath = relPath.replace(/\.(flare|jsx|tsx|md)$/, ".d.ts");
				this.emitFile({
					type: "asset",
					fileName: dtsPath,
					source: result.dts_code,
				});
			}

			if (
				!ssr &&
				config?.command === "serve" &&
				FLARE_EXTENSIONS.includes(ext)
			) {
				js = `
import { hot as __hot } from "@flare/runtime";
${js.replace("export default function", "const __Component = function")}
export default __hot(__Component, ${JSON.stringify(id)});
if (import.meta.hot) { import.meta.hot.accept(); }
`;
			}

			return {
				code: js,
				map: result.js_map ? JSON.parse(result.js_map) : null,
			};
		},
	};
}

function extname(path) {
	const idx = path.lastIndexOf(".");
	return idx >= 0 ? path.slice(idx) : "";
}
