import { Router } from "./index.js";
import { setupLinks } from "./link.js";
import { rehydrateIslands, disposeAllIslands } from "@flare/runtime";

export function createClientRouter(manifest) {
	const router = new Router(manifest);
	let currentAbort = null;

	function runDeferredScripts(root) {
		for (const s of root.querySelectorAll('script[type="flare/defer"]')) {
			const ns = document.createElement("script");
			ns.type = "flare/defer";
			ns.textContent = s.textContent;
			s.replaceWith(ns);
		}
	}

	function applyHead(headers) {
		const title = headers.get("X-Flare-Title");
		if (title) document.title = title;

		const metaRaw = headers.get("X-Flare-Meta");
		if (metaRaw) {
			try {
				const metas = JSON.parse(metaRaw);
				document.querySelectorAll("meta[data-flare-head]").forEach((el) => {
					el.remove();
				});
				for (const m of metas) {
					const el = document.createElement("meta");
					el.setAttribute("data-flare-head", "");
					if (m.name) el.setAttribute("name", m.name);
					if (m.property) el.setAttribute("property", m.property);
					if (m.content) el.setAttribute("content", m.content);
					document.head.appendChild(el);
				}
			} catch (e) {
				console.warn("[flare] Failed to parse head meta:", e);
			}
		}
	}

	function extractHeadFromDoc(doc) {
		const titleEl = doc.querySelector("title");
		if (titleEl) document.title = titleEl.textContent;

		const csrf = doc.querySelector('meta[name="flare-csrf"]');
		if (csrf) {
			const content = csrf.getAttribute("content");
			if (content) window.__flare_csrf = content;
		}

		const metas = doc.querySelectorAll("meta[data-flare-head]");
		if (metas.length) {
			document.querySelectorAll("meta[data-flare-head]").forEach((el) => {
				el.remove();
			});
			metas.forEach((m) => {
				document.head.appendChild(m.cloneNode());
			});
		}
	}

	async function navigate(pathname) {
		if (currentAbort) {
			currentAbort.abort();
		}
		const abortController = new AbortController();
		currentAbort = abortController;

		const search = location.search;
		const hash = location.hash;
		const urlPath = pathname.includes("?") ? pathname.split("?")[0] : pathname;
		const url = urlPath + search + hash;

		try {
			const res = await fetch(url, {
				signal: abortController.signal,
				headers: { "X-Flare-Navigate": "1" },
			});
			if (!res.ok) {
				if (res.status !== 404) throw new Error("Navigation failed");
				return;
			}

			const app = document.getElementById("app");
			if (!app) {
				window.location.href = url;
				return;
			}

			const isPartial = res.headers.has("X-Flare-Title");

			const updateDOM = async () => {
				disposeAllIslands();

				if (isPartial) {
					const bodyStream = res.body;
					if (bodyStream) {
						const reader = bodyStream.getReader();
						const decoder = new TextDecoder();
						let html = "";
						while (true) {
							const { done, value } = await reader.read();
							if (done) break;
							html += decoder.decode(value, { stream: true });
						}
						app.innerHTML = html;
					}
					applyHead(res.headers);
				} else {
					const html = await res.text();
					const doc = new DOMParser().parseFromString(html, "text/html");
					const src = doc.querySelector("#app");
					if (!src) {
						window.location.href = url;
						return;
					}
					app.innerHTML = src.innerHTML;
					extractHeadFromDoc(doc);
				}

				runDeferredScripts(app);
				rehydrateIslands();
				router.prefetch(pathname);
			};

			try {
				if (document.startViewTransition) {
					const t = document.startViewTransition(() => updateDOM());
					await t.finished;
				} else {
					await updateDOM();
				}
			} catch (viewErr) {
				if (!abortController.signal.aborted) {
					await updateDOM();
				}
			}
		} catch (err) {
			if (err.name === "AbortError") return;
			window.location.href = url;
		}
	}

	const cleanup = setupLinks(router, navigate);

	const onPopState = () => {
		navigate(location.pathname);
	};
	window.addEventListener("popstate", onPopState);
	window.__flare_navigate = navigate;

	return () => {
		cleanup();
		window.removeEventListener("popstate", onPopState);
		delete window.__flare_navigate;
		if (currentAbort) {
			currentAbort.abort();
			currentAbort = null;
		}
	};
}
