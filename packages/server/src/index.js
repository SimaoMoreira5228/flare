export { createServer, createRequestHandler } from "./adapters/node.js";
export { FlareServer } from "./core.js";
export { Router } from "@flare/router";
export {
	query,
	command,
	form,
	prerender,
	redirect,
} from "./remote.js";

export class FlareError extends Error {
	constructor(status, message) {
		super(message);
		this.status = status;
		this.name = "FlareError";
	}
}

export function flare(status, message) {
	return new FlareError(status, message);
}
