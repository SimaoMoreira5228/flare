import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { generateManifest } from "./manifest.js";

const __dirname = dirname(fileURLToPath(import.meta.url));

function findCompiler() {
	// TODO: [BREAKING] Hardcoded paths to compiler are brittle. Should support a configurable path via vite config and fallback to a global binary or an environment variable.
	const root = resolve(__dirname, "../../..");
	const candidates = [
		`${root}/target/release/flare-dev`,
		`${root}/target/debug/flare-dev`,
	];
	for (const path of candidates) {
		if (existsSync(path)) return path;
	}
	return null;
}

const FLARE_EXTENSIONS = [".jsx", ".tsx", ".fl", ".remote.ts"];

export default function flarePlugin(opts = {}) {
	const compilerPath = opts.compilerPath || findCompiler();
	const pending = new Map();
	const STYLES = new Map();
	let reqId = 0;
	let config = null;

	function spawnCompiler() {
		// WARN: [BREAKING] Spawning a persistent compiler process per dev server is okay for local dev, but doesn't scale to production builds or multi-project monorepos. We should move towards a proper worker-based or WASM-compiled architecture for the compiler.
		if (compilerProcess) return compilerProcess;
		if (!compilerPath) return null;

		const proc = spawn(compilerPath, ["--watch-json"], {
			stdio: ["pipe", "pipe", "inherit"],
		});

		proc.on("exit", (code) => {
			compilerProcess = null;
			for (const [_id, { reject }] of pending) {
				reject(new Error(`Compiler exited (code ${code})`));
			}
			pending.clear();
		});

		let buffer = Buffer.alloc(0);
		proc.stdout.on("data", (data) => {
			buffer = Buffer.concat([buffer, data]);
			while (buffer.length >= 4) {
				const len = buffer.readUInt32BE(0);
				if (buffer.length >= 4 + len) {
					const payload = buffer.slice(4, 4 + len).toString();
					buffer = buffer.slice(4 + len);
					try {
						const msg = JSON.parse(payload);
						const { resolve } = pending.get(msg.id) || {};
						if (resolve) {
							pending.delete(msg.id);
							resolve(msg);
						}
					} catch (e) {
						// logs or errors
					}
				} else {
					break;
				}
			}
		});

		compilerProcess = proc;
		return proc;
	}

	return {
		name: "@flare/vite-plugin",
		enforce: "pre",

		configResolved(c) {
			config = c;
		},

		buildStart() {
			spawnCompiler();
		},

		resolveId(id) {
			if (id.startsWith("\0virtual:flare-style:")) return id;
			if (id === "virtual:flare-manifest") return "\0virtual:flare-manifest";
		},

		load(id) {
			if (id.startsWith("\0virtual:flare-style:")) {
				return STYLES.get(id) || "";
			}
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

			const proc = spawnCompiler();
			if (!proc) {
				// FIXME: [BREAKING] Every transformation sends a full string over stdin/stdout. This is slow for large codebases. Should use shared buffers or at least a binary protocol instead of JSON-over-JSON-string.
				console.warn(`[flare] Compiler not found at ${compilerPath}`);
				return {
					code: `// Flare: compiler not found\nexport default function Component() { return [] }`,
					map: null,
				};
			}

			const idVal = ++reqId;
			const result = await new Promise((resolve, reject) => {
				pending.set(idVal, { resolve, reject });
				const msg = JSON.stringify({ id: idVal, path: id, code, target });
				const buf = Buffer.from(msg);
				const lenBuf = Buffer.alloc(4);
				lenBuf.writeUInt32BE(buf.length);
				proc.stdin.write(lenBuf);
				proc.stdin.write(buf);
			});

			let js = result.js_code;

			if (result.css_code) {
				const virtualId = `\0virtual:flare-style:${result.file_id}.css`;
				STYLES.set(virtualId, result.css_code);
				js = `import ${JSON.stringify(virtualId)};\n${js}`;
			}

			if (
				!ssr &&
				config?.command === "serve" &&
				(id.endsWith(".fl") || id.endsWith(".jsx") || id.endsWith(".tsx"))
			) {
				js = `
import { hot as __hot } from "@flare/runtime";
${js.replace("export default function", "const __Component = function")}
export default __hot(__Component, ${JSON.stringify(id)});

if (import.meta.hot) {
	import.meta.hot.accept();
}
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
