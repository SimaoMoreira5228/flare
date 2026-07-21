export function setupGlobalErrorHandler() {
	if (typeof window === "undefined") return;

	window.addEventListener("error", (event) => {
		console.error("[flare] Uncaught error:", event.error || event.message);
	});

	window.addEventListener("unhandledrejection", (event) => {
		console.error("[flare] Unhandled promise rejection:", event.reason);
	});
}
