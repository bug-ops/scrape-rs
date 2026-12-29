/** Argument checks of the native addon (#430); the WASM runner reads the same case list. */

const { runArgumentCases } = require("../../../tests/shared/js_arguments.cjs");

const { Soup, CompiledSelector, parseBatch, parseBatchBytes } = require("..");

runArgumentCases({
	runtime: "node",
	file: __filename,
	Soup,
	CompiledSelector,
	parseBatch,
	parseBatchBytes,
});
