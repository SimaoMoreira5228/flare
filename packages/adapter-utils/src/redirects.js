import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";

export function writeHtmlRedirect(from, to, _status, outDir) {
	const filePath = join(outDir, from.replace(/\/$/, ""), "index.html");
	const dir = dirname(filePath);
	if (!existsSync(dir)) mkdirSync(dir, { recursive: true });

	const html = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="refresh" content="0; url=${to}">
<script>location.href=${JSON.stringify(to)}</script>
<title>Redirecting to ${to}</title>
</head>
<body>
<a href="${to}">Redirecting to ${to}</a>
</body>
</html>`;
	writeFileSync(filePath, html, "utf-8");
}

export function writeRedirectsFile(redirects, outDir) {
	if (redirects.length === 0) return;

	const lines = redirects.map((r) => `${r.from}\t${r.to}\t${r.status || 302}`);
	const content = `${lines.join("\n")}\n`;
	writeFileSync(join(outDir, "_redirects"), content, "utf-8");
}
