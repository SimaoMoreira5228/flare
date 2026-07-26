import { defineConfig } from "vite";
import flare from "@flare/vite-plugin";
import staticAdapter from "@flare/adapter-static";

export default defineConfig({
	plugins: [flare(), staticAdapter()],
});
