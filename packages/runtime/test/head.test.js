// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { $head, setHeadContext, getHeadContext } from "../src/head.js";

beforeEach(() => {
	document.title = "";
	document.head
		.querySelectorAll("meta[data-flare-head], link[data-flare-head]")
		.forEach((el) => {
			el.remove();
		});
});

describe("setHeadContext / getHeadContext", () => {
	it("stores and retrieves head context", () => {
		const ctx = {
			title: "Test",
			meta: [{ name: "desc", content: "x" }],
			links: [],
		};
		setHeadContext(ctx);
		expect(getHeadContext()).toBe(ctx);
	});
});

describe("$head (CSR mode — no SSR context)", () => {
	it("sets document.title", () => {
		$head({ title: "My Page" });
		expect(document.title).toBe("My Page");
	});

	it("creates meta elements with data-flare-head", () => {
		$head({ meta: [{ name: "description", content: "desc" }] });
		const meta = document.head.querySelector('meta[name="description"]');
		expect(meta).not.toBeNull();
		expect(meta.getAttribute("content")).toBe("desc");
		expect(meta.hasAttribute("data-flare-head")).toBe(true);
	});

	it("creates meta elements with property attribute", () => {
		$head({ meta: [{ property: "og:title", content: "OG Title" }] });
		const meta = document.head.querySelector('meta[property="og:title"]');
		expect(meta).not.toBeNull();
		expect(meta.getAttribute("content")).toBe("OG Title");
	});

	it("creates link elements with data-flare-head", () => {
		$head({ links: [{ rel: "prefetch", href: "/page" }] });
		const link = document.head.querySelector('link[rel="prefetch"]');
		expect(link).not.toBeNull();
		expect(link.getAttribute("href")).toBe("/page");
		expect(link.hasAttribute("data-flare-head")).toBe(true);
	});

	it("replaces existing title", () => {
		$head({ title: "First" });
		$head({ title: "Second" });
		expect(document.title).toBe("Second");
	});

	it("replaces existing meta elements on subsequent calls", () => {
		$head({ meta: [{ name: "desc", content: "old" }] });
		$head({ meta: [{ name: "desc", content: "new" }] });
		const metas = document.head.querySelectorAll('meta[name="desc"]');
		expect(metas.length).toBe(1);
		expect(metas[0].getAttribute("content")).toBe("new");
	});

	it("handles empty options gracefully", () => {
		expect(() => $head({})).not.toThrow();
	});
});
