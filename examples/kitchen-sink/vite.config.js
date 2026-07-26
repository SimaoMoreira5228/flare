import { defineConfig } from "vite";
import flare from "@flare/vite-plugin";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import vue from "@vitejs/plugin-vue";

export default defineConfig({
	plugins: [flare(), svelte(), vue()],
});
