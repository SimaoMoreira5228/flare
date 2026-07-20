import { describe, it, expect } from "vitest";
import { FlareServer, FlareError } from "../src/index.js";
import { h } from "@flare/runtime/server";

function makeManifest(routes) {
	return routes.map((r) => ({
		path: r.path,
		kind: r.kind || "page",
		loadComponent: () =>
			Promise.resolve({
				default: r.component || (() => []),
			}),
	}));
}

describe("FlareServer", () => {
	it("renders a matched route", async () => {
		const server = new FlareServer(
			makeManifest([
				{
					path: "/",
					component: () => [h("h1", {}, ["Hello"])],
				},
			]),
		);
		const response = await server.handle(new Request("http://localhost/"));
		expect(response.status).toBe(200);
		const text = await response.text();
		expect(text).toContain("<h1>Hello</h1>");
		expect(text).toContain("<!DOCTYPE html>");
	});

	it("returns 404 for unmatched route", async () => {
		const server = new FlareServer(makeManifest([{ path: "/" }]));
		const response = await server.handle(
			new Request("http://localhost/missing"),
		);
		expect(response.status).toBe(404);
		const text = await response.text();
		expect(text).toContain("Not Found");
	});

	it("renders with layout and page nesting", async () => {
		const server = new FlareServer(
			makeManifest([
				{
					path: "/",
					kind: "layout",
					component: (props) => [h("nav", {}, props.children || [])],
				},
				{
					path: "/",
					component: () => [h("main", {}, ["Home"])],
				},
			]),
		);
		const response = await server.handle(new Request("http://localhost/"));
		const text = await response.text();
		expect(text).toContain("<nav>");
		expect(text).toContain("<main>Home</main>");
		expect(text).toContain("</nav>");
	});

	it("passes dynamic params to component", async () => {
		const server = new FlareServer(
			makeManifest([
				{
					path: "/:slug",
					component: (props) => [h("h1", {}, [props.slug])],
				},
			]),
		);
		const response = await server.handle(
			new Request("http://localhost/hello-world"),
		);
		const text = await response.text();
		expect(text).toContain("hello-world");
	});

	it("renders error page when component throws FlareError", async () => {
		const server = new FlareServer(
			makeManifest([
				{
					path: "/",
					kind: "error",
					component: (props) => [h("p", {}, [`Error: ${props.error.message}`])],
				},
				{
					path: "/",
					component: () => {
						throw new FlareError(403, "Forbidden");
					},
				},
			]),
		);
		const response = await server.handle(new Request("http://localhost/"));
		const text = await response.text();
		expect(text).toContain("Forbidden");
	});

	it("returns 500 for non-FlareError exceptions", async () => {
		const server = new FlareServer(
			makeManifest([
				{
					path: "/",
					component: () => {
						throw new Error("crash");
					},
				},
			]),
		);
		const response = await server.handle(new Request("http://localhost/"));
		expect(response.status).toBe(500);
	});

	it("returns partial HTML for X-Flare-Navigate requests", async () => {
		const server = new FlareServer(makeManifest([{ path: "/" }]));
		const response = await server.handle(
			new Request("http://localhost/", {
				headers: { "X-Flare-Navigate": "1" },
			}),
		);
		expect(response.status).toBe(200);
		expect(response.headers.get("X-Flare-Title")).toBe("");
	});

	it("rejects oversized payloads", async () => {
		const server = new FlareServer(makeManifest([{ path: "/" }]));
		const largeBody = "x".repeat(1048577);
		const response = await server.handle(
			new Request("http://localhost/", {
				method: "POST",
				headers: { "content-length": "1048577" },
				body: largeBody,
			}),
		);
		expect(response.status).toBe(413);
	});
});
