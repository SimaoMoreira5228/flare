import { createServer } from "@flare/server/node";

createServer({
	manifest: [],
	clientDir: "dist/client",
	port: process.env.PORT || 3000,
});
