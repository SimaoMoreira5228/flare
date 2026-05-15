import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));

function findCompiler() {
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
	let compilerProcess = null;
	const pending = new Map();
	let reqId = 0;

	function spawnCompiler() {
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

		let buffer = "";
		proc.stdout.on("data", (data) => {
			buffer += data.toString();
			let idx = buffer.indexOf("\n");
			while (idx !== -1) {
				const line = buffer.slice(0, idx);
				buffer = buffer.slice(idx + 1);
				idx = buffer.indexOf("\n");
				if (!line.trim()) continue;
				try {
					const msg = JSON.parse(line);
					const { resolve } = pending.get(msg.id) || {};
					if (resolve) {
						pending.delete(msg.id);
						resolve(msg);
					}
				} catch {
					// non-JSON output (e.g., log messages) — ignore
				}
			}
		});

		compilerProcess = proc;
		return proc;
	}

	return {
		name: "@flare/vite-plugin",
		enforce: "pre",

		buildStart() {
			spawnCompiler();
		},

		async transform(code, id) {
			const ext = extname(id);
			if (!FLARE_EXTENSIONS.includes(ext)) return null;

			const proc = spawnCompiler();
			if (!proc) {
				console.warn(`[flare] Compiler not found at ${compilerPath}`);
				return {
					code: `// Flare: compiler not found
export default function Component() { return [] }`,
					map: null,
				};
			}

			const idVal = ++reqId;
			return new Promise((resolve, reject) => {
				pending.set(idVal, { resolve, reject });
				const msg = JSON.stringify({ id: idVal, path: id, code });
				proc.stdin.write(`${msg}\n`);
			}).then((result) => ({
				code: result.js_code,
				map: null,
			}));
		},

		handleHotUpdate(ctx) {
			const ext = extname(ctx.file);
			if (FLARE_EXTENSIONS.includes(ext)) {
				ctx.server.ws.send({ type: "full-reload", path: "*" });
			}
		},
	};
}

function extname(path) {
	const idx = path.lastIndexOf(".");
	return idx >= 0 ? path.slice(idx) : "";
}
