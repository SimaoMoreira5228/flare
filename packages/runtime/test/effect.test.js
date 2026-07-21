import { describe, it, expect, vi } from "vitest";
import { $signal, $effect, batch } from "../src/signals.js";

function tick() {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("$effect", () => {
	it("runs immediately", () => {
		const fn = vi.fn();
		$effect(fn);
		expect(fn).toHaveBeenCalledTimes(1);
	});

	it("tracks signal dependencies", async () => {
		const s = $signal(0);
		const fn = vi.fn(() => {
			s();
		});
		$effect(fn);
		fn.mockClear();
		s.set(1);
		await tick();
		expect(fn).toHaveBeenCalledTimes(1);
	});

	it("does not re-run for unrelated signals", async () => {
		const a = $signal(0);
		const b = $signal(0);
		const fn = vi.fn(() => {
			a();
		});
		$effect(fn);
		fn.mockClear();
		b.set(1);
		await tick();
		expect(fn).not.toHaveBeenCalled();
	});

	it("supports cleanup functions", async () => {
		const s = $signal(0);
		const cleanup = vi.fn();
		const fn = vi.fn(() => {
			s();
			return cleanup;
		});
		$effect(fn);
		fn.mockClear();
		s.set(1);
		await tick();
		expect(cleanup).toHaveBeenCalledTimes(1);
	});

	it("tracks new dependencies after re-run", async () => {
		const toggle = $signal(true);
		const a = $signal("a");
		const b = $signal("b");
		const fn = vi.fn(() => (toggle() ? a() : b()));
		$effect(fn);
		fn.mockClear();
		a.set("a2");
		await tick();
		expect(fn).toHaveBeenCalledTimes(1);
		fn.mockClear();
		toggle.set(false);
		await tick();
		expect(fn).toHaveBeenCalledTimes(1);
		fn.mockClear();
		b.set("b2");
		await tick();
		expect(fn).toHaveBeenCalledTimes(1);
		fn.mockClear();
		a.set("a3");
		await tick();
		expect(fn).not.toHaveBeenCalled();
	});

	it("catches errors and logs them", async () => {
		const s = $signal(0);
		const consoleSpy = vi.spyOn(console, "error").mockImplementation(() => {});
		const fn = vi.fn(() => {
			s();
			throw new Error("boom");
		});
		$effect(fn);
		expect(consoleSpy).toHaveBeenCalledWith(
			"[flare] Unhandled effect error:",
			expect.objectContaining({ message: "boom" }),
		);
		consoleSpy.mockRestore();
	});

	it("effect.onError catches errors", async () => {
		const s = $signal(0);
		const handler = vi.fn();
		const safe = $effect.onError(handler);
		safe(() => {
			s();
			throw new Error("caught");
		});
		expect(handler).toHaveBeenCalledWith(
			expect.objectContaining({ message: "caught" }),
		);
	});

	it("effect.onError recovers after error", async () => {
		const s = $signal(0);
		const handler = vi.fn();
		const safe = $effect.onError(handler);
		const fn = vi.fn(() => {
			s();
			if (s() < 2) throw new Error("retry");
		});
		safe(fn);
		await tick();
		expect(handler).toHaveBeenCalledTimes(1);
		fn.mockClear();
		handler.mockClear();
		s.set(2);
		await tick();
		expect(fn).toHaveBeenCalled();
		expect(handler).not.toHaveBeenCalled();
	});

	it("dispose stops effect from re-running", async () => {
		const s = $signal(0);
		const fn = vi.fn(() => {
			s();
		});
		const eff = $effect(fn);
		fn.mockClear();
		eff._dispose();
		s.set(1);
		await tick();
		expect(fn).not.toHaveBeenCalled();
	});
});
