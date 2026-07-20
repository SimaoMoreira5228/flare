import { describe, it, expect, vi } from "vitest";
import { $signal, $effect, root } from "../src/signals.js";

describe("root", () => {
	it("creates an ownership scope", () => {
		let _dispose;
		let s;
		root((d) => {
			_dispose = d;
			s = $signal(0);
		});
		expect(s()).toBe(0);
		expect(s._dispose).toBeDefined();
	});

	it("dispose cleans up signal subscribers", () => {
		let dispose;
		let s;
		const eff = vi.fn();
		root((_dispose) => {
			dispose = _dispose;
			s = $signal(0);
			$effect(() => {
				s();
				eff();
			});
		});
		eff.mockClear();
		dispose();
		s.set(1);
		expect(eff).not.toHaveBeenCalled();
	});

	it("nested root creates independent scope", () => {
		const order = [];
		let _innerDispose;
		let innerS;
		root((outerDispose) => {
			order.push("outer");
			root((d) => {
				_innerDispose = d;
				innerS = $signal(0);
				order.push("inner");
			});
			outerDispose();
		});
		expect(order).toEqual(["outer", "inner"]);
		expect(innerS._dispose).toBeDefined();
	});
});
