import { Window } from "happy-dom";
import {
	$signal,
	$derived,
	$effect,
	$if,
	$each,
	$await,
	$head,
} from "@flare/runtime";
import { h, renderComponent } from "@flare/runtime/server";

export { $signal, $derived, $effect, h, $if, $each, $await, $head };

let currentCleanup = null;

export async function render(Component, { props = {} } = {}) {
	cleanup();

	const vnodes = typeof Component === "function" ? Component(props) : Component;

	const win = new Window();
	const doc = win.document;
	const app = doc.createElement("div");
	app.id = "app";
	doc.body.appendChild(app);

	const html = await renderVNodesToString(vnodes);
	app.innerHTML = html;

	currentCleanup = () => {
		app.innerHTML = "";
	};

	const queries = createQueries(app);

	return {
		container: app,
		...queries,
		debug: () => console.log(app.innerHTML),
		unmount: () => {
			cleanup();
		},
	};
}

async function renderVNodesToString(vnodes) {
	let html = "";
	const gen = renderComponent(() => vnodes, {});
	for await (const chunk of gen) {
		html += chunk;
	}
	return html;
}

function cleanup() {
	if (currentCleanup) {
		currentCleanup();
		currentCleanup = null;
	}
}

function createQueries(container) {
	function getByText(text) {
		const el = findElement(
			container,
			(n) => n.nodeType === 3 && n.textContent.trim().includes(text),
		);
		if (!el) throw new Error(`Unable to find text "${text}"`);
		return el.parentElement || el;
	}

	function getByRole(role) {
		const el = container.querySelector(`[role="${role}"]`);
		if (!el) throw new Error(`Unable to find role "${role}"`);
		return el;
	}

	function getByTestId(id) {
		const el = container.querySelector(`[data-testid="${id}"]`);
		if (!el) throw new Error(`Unable to find testId "${id}"`);
		return el;
	}

	function getByLabel(label) {
		const el = container.querySelector(`[aria-label="${label}"]`);
		if (el) return el;
		const labelEl = findLabelByText(container, label);
		if (labelEl) {
			const forAttr = labelEl.getAttribute("for");
			if (forAttr) {
				const input = container.querySelector(`#${forAttr}`);
				if (input) return input;
			}
		}
		throw new Error(`Unable to find label "${label}"`);
	}

	function queryByText(text) {
		try {
			return getByText(text);
		} catch {
			return null;
		}
	}

	function queryByRole(role) {
		try {
			return getByRole(role);
		} catch {
			return null;
		}
	}

	async function findByText(text, opts = {}) {
		return waitFor(() => getByText(text), opts);
	}

	async function findByRole(role, opts = {}) {
		return waitFor(() => getByRole(role), opts);
	}

	return {
		getByText,
		getByRole,
		getByTestId,
		getByLabel,
		queryByText,
		queryByRole,
		findByText,
		findByRole,
	};
}

function findLabelByText(root, text) {
	for (const el of root.querySelectorAll("label")) {
		if (el.textContent.trim().includes(text)) return el;
	}
	return null;
}

function findElement(root, predicate) {
	const walker = (root.ownerDocument || document).createTreeWalker(
		root,
		4,
		null,
	);
	while (walker.nextNode()) {
		if (predicate(walker.currentNode)) return walker.currentNode;
	}
	return null;
}

export async function waitFor(callback, opts = {}) {
	const { timeout = 1000, interval = 50 } = opts;
	const start = Date.now();
	while (Date.now() - start < timeout) {
		try {
			return callback();
		} catch {
			await sleep(interval);
		}
	}
	return callback();
}

function sleep(ms) {
	return new Promise((r) => setTimeout(r, ms));
}

export function fireEvent(el, event, detail = {}) {
	const ev = new (el.ownerDocument.defaultView || window).Event(event, {
		bubbles: true,
		cancelable: true,
		...detail,
	});
	el.dispatchEvent(ev);
}
