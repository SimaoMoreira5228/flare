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
  flare create <name>    Create a new project (--fl, --ts, --adapter=node|cloudflare)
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
	await build({
		root: process.cwd(),
		plugins: [await import("@flare/vite-plugin").then((m) => m.default())],
	});
	console.log("Flare build complete.");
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
	const useFl = args.includes("--fl");
	const useTs = args.includes("--ts");
	const adapter = parseAdapter(args);

	if (!name) {
		console.error(
			"Usage: flare create <project-name> [--fl] [--ts] [--adapter=node|cloudflare]",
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
	const pageExt = useFl ? "fl" : `jsx`;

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

export default defineConfig({
  plugins: [flare()],
})`.trimStart(),
	);

	if (useFl) {
		writeFileSync(
			join(dir, `src/routes/+page.${pageExt}`),
			`
<script>
  let count = $signal(0)
  let doubled = $derived(() => count() * 2)
</script>

<div>
  <h1>Welcome to Flare</h1>
  <p>Count: {count()} — Doubled: {doubled()}</p>
  <button on:click={() => count.set(count() + 1)}>
    +1
  </button>
</div>`.trimStart(),
		);
	} else {
		writeFileSync(
			join(dir, `src/routes/+page.${pageExt}`),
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
import { mount } from '@flare/runtime'
import Home from './routes/+page.${pageExt}'

mount(Home, '#app')`.trimStart(),
	);

	console.log(`\nCreated Flare project: ${name}`);
	console.log(
		`  Format: ${useFl ? ".fl" : "JSX"}${useTs ? " + TypeScript" : ""}`,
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
