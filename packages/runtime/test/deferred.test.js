// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import {
	initDeferredResolver,
	resetDeferredInit,
	getDeferredData,
	onDeferredData,
} from "../src/deferred.js";

beforeEach(() => {
	delete window.__flare_deferred;
	resetDeferredInit();
});

describe("getDeferredData", () => {
	it("returns data when key exists", () => {
		window.__flare_deferred = { foo: { x: 1 } };
		expect(getDeferredData("foo")).toEqual({ x: 1 });
	});

	it("deletes the key after reading", () => {
		window.__flare_deferred = { foo: 42 };
		getDeferredData("foo");
		expect(window.__flare_deferred.foo).toBeUndefined();
	});

	it("returns undefined for missing key", () => {
		window.__flare_deferred = { foo: 1 };
		expect(getDeferredData("bar")).toBeUndefined();
	});

	it("returns undefined when no deferred data exists", () => {
		expect(getDeferredData("foo")).toBeUndefined();
	});
});

describe("onDeferredData", () => {
	it("calls callback immediately if data already available", () => {
		window.__flare_deferred = { key1: "value1" };
		const cb = vi.fn();
		onDeferredData("key1", cb);
		expect(cb).toHaveBeenCalledWith("value1");
	});

	it("listens for flare:deferred event if data not yet available", () => {
		const cb = vi.fn();
		onDeferredData("future", cb);
		expect(cb).not.toHaveBeenCalled();
		document.dispatchEvent(
			new CustomEvent("flare:deferred", {
				detail: { key: "future", data: "val" },
			}),
		);
		expect(cb).toHaveBeenCalledWith("val");
	});

	it("removes event listener after first match", () => {
		const cb = vi.fn();
		onDeferredData("once", cb);
		document.dispatchEvent(
			new CustomEvent("flare:deferred", { detail: { key: "once", data: "a" } }),
		);
		document.dispatchEvent(
			new CustomEvent("flare:deferred", { detail: { key: "once", data: "b" } }),
		);
		expect(cb).toHaveBeenCalledTimes(1);
	});

	it("does not fire for different keys", () => {
		const cb = vi.fn();
		onDeferredData("wanted", cb);
		document.dispatchEvent(
			new CustomEvent("flare:deferred", {
				detail: { key: "other", data: "x" },
			}),
		);
		expect(cb).not.toHaveBeenCalled();
	});
});

describe("initDeferredResolver", () => {
	it("parses inline flare/defer script elements", () => {
		const script = document.createElement("script");
		script.type = "flare/defer";
		script.textContent = '{"key":"a","data":1}\n{"key":"b","data":2}';
		document.body.appendChild(script);
		window.__flare_deferred = {};
		initDeferredResolver();
		expect(window.__flare_deferred.a).toBe(1);
		expect(window.__flare_deferred.b).toBe(2);
		expect(
			document.body.querySelector('script[type="flare/defer"]'),
		).toBeNull();
	});

	it("is idempotent", () => {
		const script = document.createElement("script");
		script.type = "flare/defer";
		script.textContent = '{"key":"x","data":1}';
		document.body.appendChild(script);
		window.__flare_deferred = {};
		initDeferredResolver();
		initDeferredResolver();
		initDeferredResolver();
		expect(window.__flare_deferred.x).toBe(1);
	});
});
