// Compare the hand-written declarations with those wasm-pack generates from the Rust exports.
// Usage: node check-dts.mjs <generated.d.ts> <handwritten.d.ts>
// Exit codes: 0 same names, 1 names differ, 2 unusable input.
import { existsSync, readFileSync } from "node:fs";

const IGNORED_MEMBERS = new Set(["free", "constructor", "[Symbol.dispose]"]);
// The loader glue that only wasm-pack emits, plus whatever a file exports as default.
const IGNORED_EXPORTS = new Set([
	"default",
	"initSync",
	"InitInput",
	"InitOutput",
	"SyncInitInput",
]);

const EXPORT =
	/^export\s+(?:declare\s+)?(default\s+)?(class|function)\s+([\w$]+)/;
const MEMBER =
	/^(?:(?:public|static|readonly|get|set)\s+)*(\[Symbol\.dispose\]|[\w$]+)\s*(?:\?\s*)?[(:<]/;

/** Returns the exported class and function names, and `Class.member` for every class member. */
function declaredNames(path) {
	if (!existsSync(path)) {
		console.error(`error: ${path} does not exist`);
		process.exit(2);
	}
	const source = readFileSync(path, "utf8").replace(
		/\/\*[\s\S]*?\*\/|\/\/.*$/gm,
		"",
	);
	const names = new Set();
	let className;
	let depth = 0;
	for (const line of source.split("\n").map((raw) => raw.trim())) {
		if (depth === 0) {
			const [, isDefault, kind, name] = EXPORT.exec(line) ?? [];
			const exported = isDefault ? "default" : name;
			className = kind === "class" ? name : undefined;
			if (exported !== undefined && !IGNORED_EXPORTS.has(exported)) {
				names.add(exported);
			}
		} else if (
			depth === 1 &&
			className !== undefined &&
			!line.startsWith("private ")
		) {
			const member = MEMBER.exec(line)?.[1];
			if (member !== undefined && !IGNORED_MEMBERS.has(member)) {
				names.add(`${className}.${member}`);
			}
		}
		// Parentheses count too, so that wrapped parameter lists are not read as members.
		depth +=
			(line.match(/[{(]/g)?.length ?? 0) - (line.match(/[})]/g)?.length ?? 0);
	}
	if (names.size === 0) {
		console.error(`error: ${path} declares no exported class or function`);
		process.exit(2);
	}
	return names;
}

const paths = process.argv.slice(2);
if (paths.length !== 2) {
	console.error(
		"usage: node check-dts.mjs <generated.d.ts> <handwritten.d.ts>",
	);
	process.exit(2);
}
const [generated, handwritten] = paths.map(declaredNames);

for (const [from, to, path] of [
	[generated, handwritten, paths[1]],
	[handwritten, generated, paths[0]],
]) {
	const missing = [...from].filter((name) => !to.has(name)).sort();
	if (missing.length > 0) {
		console.error(`error: missing from ${path}:\n  ${missing.join("\n  ")}`);
		process.exitCode = 1;
	}
}
