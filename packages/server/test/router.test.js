import { describe, it, expect } from "vitest";
import { Router } from "@flare/router";

function makeManifest(routes) {
	return routes.map((r) => {
		const entry = {
			path: r.path,
			kind: r.kind || "page",
			loadComponent: () =>
				Promise.resolve({
					default: r.component || (() => "<!--component-->"),
				}),
		};
		if (r.paramTypes) entry.paramTypes = r.paramTypes;
		return entry;
	});
}

describe("Router", () => {
	it("matches static route", async () => {
		const router = new Router(makeManifest([{ path: "/", kind: "page" }]));
		const matches = await router.resolve("/");
		expect(matches).not.toBeNull();
		expect(matches).toHaveLength(1);
	});

	it("returns null for unmatched route", async () => {
		const router = new Router(makeManifest([{ path: "/" }]));
		const matches = await router.resolve("/nonexistent");
		expect(matches).toBeNull();
	});

	it("matches dynamic param", async () => {
		const router = new Router(
			makeManifest([{ path: "/blog/:slug", kind: "page" }]),
		);
		const matches = await router.resolve("/blog/hello-world");
		expect(matches).not.toBeNull();
		expect(matches[0].params).toEqual({ slug: "hello-world" });
	});

	it("matches multiple segments with dynamic params", async () => {
		const router = new Router(
			makeManifest([{ path: "/:lang/posts/:id", kind: "page" }]),
		);
		const matches = await router.resolve("/en/posts/42");
		expect(matches).not.toBeNull();
		expect(matches[0].params).toEqual({ lang: "en", id: "42" });
	});

	it("matches catch-all route with [...slug] pattern", async () => {
		const router = new Router(
			makeManifest([{ path: "/docs/[...slug]", kind: "page" }]),
		);
		const matches = await router.resolve("/docs/a/b/c");
		expect(matches).not.toBeNull();
		expect(matches[0].params).toEqual({ slug: "a/b/c" });
	});

	it("matches layout and page for nested route", async () => {
		const router = new Router(
			makeManifest([
				{ path: "/", kind: "layout" },
				{ path: "/", kind: "page" },
			]),
		);
		const matches = await router.resolve("/");
		expect(matches).not.toBeNull();
		expect(matches).toHaveLength(2);
	});

	it("sorts longer routes before shorter", async () => {
		const router = new Router(
			makeManifest([
				{ path: "/", kind: "page", component: () => "root" },
				{ path: "/blog/foo", kind: "page", component: () => "foo" },
				{ path: "/blog/:slug", kind: "page", component: () => "slug" },
			]),
		);
		const matches = await router.resolve("/blog/foo");
		expect(matches).not.toBeNull();
		const paths = matches.map((m) => m.route.path);
		expect(paths[0]).toBe("/blog/foo");
	});

	it("resolves error route walking up path", async () => {
		const router = new Router(
			makeManifest([
				{ path: "/", kind: "error" },
				{ path: "/blog", kind: "error" },
			]),
		);
		const errComp = await router.resolveError("/blog/deep/post");
		expect(errComp).toBeTruthy();
	});

	it("resolves root error when no specific match", async () => {
		const router = new Router(makeManifest([{ path: "/", kind: "error" }]));
		const errComp = await router.resolveError("/some/deep/path");
		expect(errComp).toBeTruthy();
	});

	it("coerces number param type", async () => {
		const router = new Router(
			makeManifest([
				{
					path: "/post/:id",
					paramTypes: { id: "number" },
				},
			]),
		);
		const matches = await router.resolve("/post/42");
		expect(matches).not.toBeNull();
		expect(typeof matches[0].params.id).toBe("number");
		expect(matches[0].params.id).toBe(42);
	});

	it("coerces boolean param type", async () => {
		const router = new Router(
			makeManifest([
				{
					path: "/active/:flag",
					paramTypes: { flag: "boolean" },
				},
			]),
		);
		const matches = await router.resolve("/active/true");
		expect(matches).not.toBeNull();
		expect(matches[0].params.flag).toBe(true);
	});

	it("skips route on coercion failure", async () => {
		const router = new Router(
			makeManifest([
				{
					path: "/post/:id",
					paramTypes: { id: "number" },
				},
			]),
		);
		const matches = await router.resolve("/post/abc");
		expect(matches).toBeNull();
	});

	it("keeps string params uncoerced", async () => {
		const router = new Router(makeManifest([{ path: "/:slug" }]));
		const matches = await router.resolve("/hello");
		expect(matches).not.toBeNull();
		expect(matches[0].params.slug).toBe("hello");
	});
});
