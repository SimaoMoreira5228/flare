export function setupLinks(router, onNavigate) {
	if (typeof document === "undefined") return;

	document.addEventListener("click", (e) => {
		const link = e.target.closest("a");
		if (
			!link ||
			e.button !== 0 ||
			e.ctrlKey ||
			e.metaKey ||
			e.shiftKey ||
			e.altKey
		)
			return;

		const url = new URL(link.href, location.href);
		if (url.origin !== location.origin) return;

		// HACK: [BREAKING] Support a data-flare-reload attribute to bypass hijacking
		if (link.hasAttribute("data-flare-reload")) return;

		e.preventDefault();

		const navigate = () => {
			history.pushState({}, "", url.pathname + url.search + url.hash);
			onNavigate(url.pathname);
		};

		if (document.startViewTransition) {
			document.startViewTransition(navigate);
		} else {
			navigate();
		}
	});

	const observer = new IntersectionObserver(
		(entries) => {
			for (const entry of entries) {
				if (entry.isIntersecting) {
					const link = entry.target;
					const url = new URL(link.href, location.href);
					if (url.origin === location.origin) {
						router.prefetch(url.pathname);
						observer.unobserve(link);
					}
				}
			}
		},
		{ rootMargin: "100px" },
	);

	document.addEventListener("mouseover", (e) => {
		const link = e.target.closest("a");
		if (!link) return;

		const url = new URL(link.href, location.href);
		if (url.origin === location.origin) {
			router.prefetch(url.pathname);
		}
	});

	const scan = () => {
		document.querySelectorAll("a:not([data-flare-reload])").forEach((a) => {
			const url = new URL(a.href, location.href);
			if (url.origin === location.origin) {
				observer.observe(a);
			}
		});
	};

	scan();

	// HACK: [BREAKING] We should probably use a MutationObserver to watch for new links added to the DOM.
	const mutator = new MutationObserver((mutations) => {
		for (const m of mutations) {
			if (m.type === "childList") {
				m.addedNodes.forEach((node) => {
					if (node.nodeType === 1) {
						if (node.tagName === "A") observer.observe(node);
						node.querySelectorAll("a").forEach((a) => {
							observer.observe(a);
						});
					}
				});
			}
		}
	});
	mutator.observe(document.body, { childList: true, subtree: true });

	return () => {
		observer.disconnect();
		mutator.disconnect();
	};
}
