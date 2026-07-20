#!/usr/bin/env node
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { resolve, join } from "node:path";
import { createServer } from "vite";

const [_node, _script, command, ...args] = process.argv;

async function main() {
	switch (command) {
		case "dev":
			return await dev();
		case "build":
			return await build();
		case "create":
			return await createProject(args);
		case "preview":
			return await preview();
		default:
			console.log(`
Flare v0.1.0 — A compiled, signal-reactive web framework

Usage:
  flare dev              Start development server
  flare build            Build for production
  flare preview          Preview production build
  flare create <name>    Create a new project
    --flare              Use .flare template syntax instead of JSX
    --ts                 Add TypeScript config (tsconfig.json)
    --tailwind           Add Tailwind CSS v4 support
    --adapter=node       Use Node.js adapter (default)
    --adapter=cloudflare Use Cloudflare Workers adapter
    --adapter=deno       Use Deno adapter
    --adapter=static     Generate static site
      `);
	}
}

async function dev() {
	const server = await createServer({
		root: process.cwd(),
		plugins: [await import("@flare/vite-plugin").then((m) => m.default())],
		server: { port: 5173 },
	});
	await server.listen();
	server.printUrls();
}

async function build() {
	const { build } = await import("vite");
	const flarePlugin = await import("@flare/vite-plugin").then((m) =>
		m.default(),
	);
	const manifestPlugin = await import("@flare/vite-plugin/server-manifest")
		.then((m) => m.default())
		.catch(() => null);

	console.log("[flare] Building client...");
	await build({
		root: process.cwd(),
		build: { outDir: "dist/client" },
		plugins: [flarePlugin],
	});

	if (manifestPlugin) {
		console.log("[flare] Building server (SSR)...");
		const routesDir = join(process.cwd(), "src", "routes");
		await build({
			root: process.cwd(),
			build: {
				outDir: "dist/server",
				ssr: true,
				ssrEmitAssets: true,
				rollupOptions: {
					input: "virtual:flare-server-manifest",
					preserveEntrySignatures: "allow-extension",
				},
			},
			plugins: [flarePlugin, manifestPlugin(routesDir)],
		});
	}

	console.log("[flare] Build complete: dist/client");
}

async function preview() {
	const { preview } = await import("vite");
	const server = await preview({
		root: process.cwd(),
		preview: { port: 4173 },
	});
	server.printUrls();
}

async function createProject(args) {
	const name = args.find((a) => !a.startsWith("--"));
	const useFlare = args.includes("--flare");
	const useTs = args.includes("--ts");
	const useTailwind = args.includes("--tailwind");
	const adapter = parseAdapter(args);

	if (!name) {
		console.error(
			"Usage: flare create <project-name> [--flare] [--ts] [--adapter=node|cloudflare]",
		);
		process.exit(1);
	}

	const dir = resolve(process.cwd(), name);
	if (existsSync(dir)) {
		console.error(`Directory ${name} already exists.`);
		process.exit(1);
	}

	mkdirSync(dir, { recursive: true });
	mkdirSync(join(dir, "src", "routes"), { recursive: true });
	mkdirSync(join(dir, "public"), { recursive: true });

	const _ext = useTs ? "ts" : "js";
	const pageExt = useFlare ? "flare" : `jsx`;

	writeFileSync(
		join(dir, "package.json"),
		JSON.stringify(
			{
				name,
				version: "0.0.0",
				private: true,
				type: "module",
				scripts: {
					dev: "flare dev",
					build: "flare build",
					preview: "flare preview",
				},
				dependencies: {
					"@flare/runtime": "latest",
					flare: "latest",
					...(adapter === "cloudflare"
						? { "@flare/adapter-cloudflare-workers": "latest" }
						: adapter === "static"
							? { "@flare/adapter-static": "latest" }
							: adapter === "node"
								? { "@flare/server": "latest" }
								: adapter === "deno"
									? { "@flare/adapter-deno": "latest" }
									: { h3: "latest", "@flare/server": "latest" }),
					...(useTs ? { typescript: "^5.0" } : {}),
					...(useTailwind
						? { tailwindcss: "^4.0", "@tailwindcss/vite": "^4.0" }
						: {}),
				},
			},
			null,
			2,
		),
	);

	writeFileSync(
		join(dir, "vite.config.js"),
		`
import { defineConfig } from 'vite'
import flare from '@flare/vite-plugin'
${useTailwind ? "import tailwindcss from '@tailwindcss/vite'" : ""}${adapter === "static" ? "\nimport staticAdapter from '@flare/adapter-static'" : ""}
export default defineConfig({
  plugins: [flare()${useTailwind ? ", tailwindcss()" : ""}],${adapter === "cloudflare" ? "\n  server: { ssr: { external: ['@flare/adapter-cloudflare'] } }," : adapter === "static" ? "\n  adapter: staticAdapter()," : ""}
})`.trimStart(),
	);

	if (useTailwind) {
		writeFileSync(
			join(dir, "src/app.css"),
			`@import "tailwindcss";
`,
		);
	}

	if (adapter === "cloudflare") {
		writeFileSync(
			join(dir, "wrangler.toml"),
			`
name = "${name}"
main = "dist/server/index.js"
compatibility_date = "2026-01-01"

[site.bucket]
bucket = "./dist/client"
`.trimStart(),
		);
	}

	if (adapter === "static") {
		const outDir = join(dir, "dist", "client");
		writeFileSync(
			join(dir, "static.config.js"),
			`export default { outDir: ${JSON.stringify(outDir)} };
`,
		);
	}

	if (adapter === "node") {
		writeFileSync(
			join(dir, "server.js"),
			`
import { createServer } from '@flare/server'

const port = parseInt(process.env.PORT || '3000', 10)

const server = await createServer({
  port,
  clientDir: 'dist/client',
  publicDir: 'public',
})

console.log('Server running on http://localhost:' + server.port)
`.trimStart(),
		);
	} else if (adapter === "deno") {
		writeFileSync(
			join(dir, "server.js"),
			`
import denoAdapter from '@flare/adapter-deno'

const adapter = denoAdapter({ port: parseInt(Deno.env.get('PORT') || '8000', 10) })
const handler = await adapter.createHandler({ manifest: [] })
handler.start()
`.trimStart(),
		);
	} else if (adapter !== "cloudflare" && adapter !== "static") {
		writeFileSync(
			join(dir, "server.js"),
			`
import { createH3Server } from '@flare/server/adapters/h3'

const port = parseInt(process.env.PORT || '3000', 10)
await createH3Server({ port })
`.trimStart(),
		);
	}

	if (useTs) {
		writeFileSync(
			join(dir, "tsconfig.json"),
			`${JSON.stringify(
				{
					compilerOptions: {
						target: "ESNext",
						module: "ESNext",
						moduleResolution: "bundler",
						jsx: "react-jsx",
						jsxImportSource: "flare",
						strict: true,
						noEmit: true,
						isolatedModules: true,
						skipLibCheck: true,
						types: ["@flare/runtime"],
					},
					include: ["src"],
				},
				null,
				2,
			)}\n`,
		);
	}

	if (useFlare) {
		writeFileSync(
			join(dir, `src/routes/page.${pageExt}`),
			`
let count = $signal(0)
let doubled = $derived(() => count() * 2)

<div>
  <h1>Welcome to Flare</h1>
  <p>Count: {count()} — Doubled: {doubled()}</p>
  <button @click={() => count.set(count() + 1)}>
    +1
  </button>
</div>`.trimStart(),
		);
	} else {
		writeFileSync(
			join(dir, `src/routes/page.${pageExt}`),
			`
export default function Home() {
  const count = $signal(0)
  const doubled = $derived(() => count() * 2)
  return (
    <div>
      <h1>Welcome to Flare</h1>
      <p>Count: {count()} — Doubled: {doubled()}</p>
      <button onClick={() => count.set(count() + 1)}>+1</button>
    </div>
  )
}`.trimStart(),
		);
	}

	writeFileSync(
		join(dir, "index.html"),
		`
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>${name}</title>
</head>
<body>
  <div id="app"></div>
  <script type="module" src="/src/main.jsx"></script>
</body>
</html>`.trimStart(),
	);

	writeFileSync(
		join(dir, "src/main.jsx"),
		`
${useTailwind ? "import './app.css'" : ""}
import { mount } from '@flare/runtime'
import Home from './routes/page.${pageExt}'

mount(Home, '#app')`.trimStart(),
	);

	console.log(`\nCreated Flare project: ${name}`);
	console.log(
		`  Format: ${useFlare ? ".flare" : "JSX"}${useTs ? " + TypeScript" : ""}`,
	);
	console.log(`  Adapter: ${adapter}`);
	console.log(`  cd ${name}`);
	console.log(`  npm install`);
	console.log(`  npm run dev`);
}

function parseAdapter(args) {
	for (const a of args) {
		if (a.startsWith("--adapter=")) return a.split("=")[1];
	}
	return "node";
}

main().catch((err) => {
	console.error(err);
	process.exit(1);
});
