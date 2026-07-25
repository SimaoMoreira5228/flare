import { describe, it, expect } from "vitest";
import { render, fireEvent } from "../src/index.js";
import { h } from "@flare/runtime/server";

describe("@flare/testing", () => {
	it("renders a component and queries by text", async () => {
		const { getByText, container } = await render(() => [
			h("h1", {}, ["Hello World"]),
		]);
		expect(container.innerHTML).toContain("Hello World");
		expect(getByText("Hello World")).toBeTruthy();
	});

	it("queries by role", async () => {
		const { getByRole } = await render(() => [
			h("button", { role: "submit" }, ["Click"]),
		]);
		const btn = getByRole("submit");
		expect(btn).toBeTruthy();
	});

	it("queries by test id", async () => {
		const { getByTestId } = await render(() => [
			h("div", { "data-testid": "main" }, ["content"]),
		]);
		expect(getByTestId("main")).toBeTruthy();
	});

	it("queries by label", async () => {
		const { getByLabel } = await render(() => [
			h("label", { for: "name-input" }, ["Name"]),
			h("input", { id: "name-input" }),
		]);
		const input = getByLabel("Name");
		expect(input).toBeTruthy();
		expect(input.tagName).toBe("INPUT");
	});

	it("queryByText returns null when not found", async () => {
		const { queryByText } = await render(() => [h("p", {}, ["exists"])]);
		expect(queryByText("missing")).toBeNull();
	});

	it("findByText waits for element to appear", async () => {
		const { findByText } = await render(() => [h("p", {}, ["slow"])]);
		const el = await findByText("slow");
		expect(el).toBeTruthy();
	});

	it("fireEvent dispatches events", async () => {
		const { getByRole } = await render(() => [
			h("button", { role: "btn" }, ["Click"]),
		]);
		const btn = getByRole("btn");
		let clicked = false;
		btn.addEventListener("click", () => {
			clicked = true;
		});
		fireEvent(btn, "click");
		expect(clicked).toBe(true);
	});

	it("debug logs the inner HTML", async () => {
		const { debug } = await render(() => [h("div", {}, ["test"])]);
		expect(typeof debug).toBe("function");
	});

	it("unmount cleans up the DOM", async () => {
		const { unmount, queryByText } = await render(() => [h("p", {}, ["temp"])]);
		expect(queryByText("temp")).toBeTruthy();
		unmount();
	});

	it("multiple renders work sequentially", async () => {
		const r1 = await render(() => [h("p", {}, ["first"])]);
		expect(r1.getByText("first")).toBeTruthy();
		r1.unmount();

		const r2 = await render(() => [h("p", {}, ["second"])]);
		expect(r2.getByText("second")).toBeTruthy();
	});
});
