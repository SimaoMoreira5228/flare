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

		config(c) {
			c.resolve ??= {};
			c.resolve.extensions ??= [];
			for (const ext of [".flare", ".md", ".remote.ts"]) {
				if (!c.resolve.extensions.includes(ext)) c.resolve.extensions.push(ext);
			}
		},

		configResolved(c) {
			config = c;
		},

		buildStart() {
			compiler.spawn();
		},

		async buildEnd() {
			compiler.cleanup();
		},

		transformIndexHtml(html, ctx) {
			const hasApp = html.includes('id="app"') || html.includes("id='app'");
			const hasScript = /<script[^>]*src=["'].*\/src\/main\./.test(html);
			if (hasScript) return html;

			const appDiv = '<div id="app"></div>';

			let result = html;
			if (!hasApp) {
				result = result.replace("</body>", `  ${appDiv}\n</body>`);
			}
			if (!hasScript) {
				const routesDir = join(config.root, "src/routes");
				const manifest = generateManifest(routesDir);

				const requestPath = ctx?.originalUrl || ctx?.path || "/";
				let route = manifest.find(
					(r) => r.kind === "page" && r.path === requestPath,
				);
				if (!route) {
					route = manifest.find((r) => r.kind === "page" && r.path === "/");
				}

				if (route) {
					const pageRef = "/" + relative(config.root, route.file);
					result = result.replace(
						"</head>",
						`  <script type="module" src="${pageRef}?import&t=${Date.now()}"><\/script>\n</head>`,
					);
				}
			}
			return result;
		},

		resolveId(id) {
			if (id.startsWith("\0virtual:flare-style:")) return id;
			if (id === "virtual:flare-manifest") return "\0virtual:flare-manifest";
			if (id.startsWith("\0virtual:flare-dts:")) return id;
		},

		load(id) {
			if (id.startsWith("\0virtual:flare-style:")) return STYLES.get(id) || "";
			if (id.startsWith("\0virtual:flare-dts:")) return ""; // DTS served as side-channel asset
			if (id === "\0virtual:flare-manifest") {
				const routesDir = join(config.root, "src/routes");
				const manifest = generateManifest(routesDir);
				let code = "export const manifest = [\n";
				for (const route of manifest) {
					const hasTypes =
						route.paramTypes && Object.keys(route.paramTypes).length > 0;
					code += `  {
    path: ${JSON.stringify(route.path)},
    kind: ${JSON.stringify(route.kind)},
    loadComponent: () => import(${JSON.stringify(route.file)}),${hasTypes ? `\n    paramTypes: ${JSON.stringify(route.paramTypes)},` : ""}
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
				const patterns = [
					/process\.env\.SERVER_\w+/g,
					/process\.env\[["']SERVER_\w+["']\]/g,
					/import\s*{\s*[^}]*SERVER_\w+/g,
				];
				const matches = [];
				for (const re of patterns) {
					let m = re.exec(code);
					while (m !== null) {
						matches.push(m[0].trim());
						m = re.exec(code);
					}
				}
				if (matches.length > 0) {
					const unique = [...new Set(matches)];
					const msg = `[flare] ${id} references server-only env vars: ${unique.join(", ")}. These will be exposed to the client at build time. Use a .server.flare file to keep secrets server-side.`;
					if (
						process.env.NODE_ENV === "production" ||
						config?.command === "build"
					) {
						console.error(msg);
					} else {
						console.warn(msg);
					}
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
			let result;
			try {
				result = await compiler.send(idVal, id, code, target, routeParams);
			} catch (e) {
				console.error(`[flare] Compiler error for ${id}:`, e.message);
				return { code: `export default function() { return [] }`, map: null };
			}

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
				const dtsPath = relPath.replace(
					/\.(flare|jsx|tsx|md|remote\.ts)$/,
					".d.ts",
				);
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
				if (js.includes("__flare_comp")) {
					js = `
import { hot as __hot } from "@flare/runtime/hot";
${js.replace("export default __flare_comp", "const __Component = __flare_comp")}
export default __hot(__Component, ${JSON.stringify(id)});
if (import.meta.hot) { import.meta.hot.accept(); }
`;
				} else {
					js = `
import { hot as __hot } from "@flare/runtime/hot";
${js.replace("export default function", "const __Component = function")}
export default __hot(__Component, ${JSON.stringify(id)});
if (import.meta.hot) { import.meta.hot.accept(); }
`;
				}
			}

			if (config && !ssr && result.file_id) {
				const routesDir = join(config.root, "src/routes");
				const manifest = generateManifest(routesDir);
				const isPage = manifest.some((r) => r.kind === "page" && r.file === id);
				if (isPage) {
					const componentRef = js.includes("__flare_comp")
						? "__flare_comp"
						: "__Component";
					js += `\nimport { mount } from '@flare/runtime';\nconst __root = typeof ${componentRef} !== 'undefined' ? ${componentRef} : void 0;\nif (__root) mount(__root, '#app');\n`;
				}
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
