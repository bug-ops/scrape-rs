import { globSync } from "node:fs";
import { resolve } from "node:path";
import { run } from "node:test";
import { spec } from "node:test/reporters";

// Globbing here instead of in the npm script: cmd.exe passes quotes through to node.
const files = globSync("tests/**/*.test.js");
if (files.length === 0) {
	console.error("error: no test files match tests/**/*.test.js");
	process.exit(1);
}

let executed = 0;
const stream = run({ files });
const count = ({ name, file, details, skip, todo }) => {
	// A file that declares no test is itself reported as one passing test, named by its path.
	const isFile = file !== undefined && resolve(name) === resolve(file);
	if (!isFile && details.type !== "suite" && skip === undefined && todo === undefined) {
		executed += 1;
	}
};
stream.on("test:pass", count);
stream.on("test:fail", (event) => {
	count(event);
	if (event.todo === undefined) {
		process.exitCode = 1;
	}
});
stream.compose(spec).pipe(process.stdout);
stream.on("end", () => {
	if (executed === 0) {
		console.error("error: no test was executed");
		process.exitCode = 1;
	}
});
