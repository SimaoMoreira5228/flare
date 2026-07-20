export interface CodegenOutput {
	file_id: string;
	js_code: string;
	js_map: string | null;
	dts_code: string | null;
	css_code: string | null;
	props: string[];
}

export function initCompiler(): Promise<void>;

export function compile(
	sourceType: "jsx" | "flare" | "md" | "remote",
	path: string,
	content: string,
	target?: "client" | "server",
	routeParams?: string[],
): CodegenOutput;
