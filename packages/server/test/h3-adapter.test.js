import { describe, it, expect } from "vitest";
import { fromH3, toH3Handler } from "../src/adapters/h3.js";
import { FlareServer } from "../src/index.js";

function makeManifest(routes) {
	return routes.map((r) => ({
		path: r.path,
		kind: r.kind || "page",
		loadComponent: () =>
			Promise.resolve({
				default: r.component || (() => ["<!--component-->"]),
			}),
	}));
}

describe("h3 adapter", () => {
	it("fromH3 returns a function", async () => {
		const server = new FlareServer(makeManifest([{ path: "/" }]));
		const handler = fromH3(server);
		expect(typeof handler).toBe("function");
	});

	it("toH3Handler creates handler from manifest", async () => {
		const manifest = makeManifest([{ path: "/" }]);
		const handler = await toH3Handler(manifest);
		expect(typeof handler).toBe("function");
	});

	it("fromH3 handler accepts h3 event-like argument", async () => {
		const server = new FlareServer(makeManifest([{ path: "/" }]));
		const handler = fromH3(server);

		const mockEvent = {
			node: {
				req: {
					url: "/",
					headers: { host: "localhost" },
					method: "GET",
				},
				res: {
					statusCode: 0,
					setHeader() {},
					end() {},
				},
			},
		};
		mockEvent.node.res.end = (body) => {
			expect(body).toBeTruthy();
		};
		mockEvent.body = null;
		await handler(mockEvent);
	});
});
