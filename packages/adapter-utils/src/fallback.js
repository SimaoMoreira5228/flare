import { join } from "node:path";
import { writeFileSync } from "node:fs";

export async function writeFallbackPage(server, fallbackPath, outDir) {
	const url = `http://localhost${fallbackPath}`;
	const request = new Request(url);
	const response = await server.handle(request);
	const html = await response.text();
	writeFileSync(join(outDir, "index.html"), html, "utf-8");
}
