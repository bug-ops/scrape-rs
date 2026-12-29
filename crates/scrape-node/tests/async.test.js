/** Arguments and cancellation of the promise-returning parse functions (#361). */

const { describe, it } = require("node:test");
const assert = require("node:assert");

const { Soup, parseBatchAsync } = require("..");

describe("async parsing arguments", () => {
	it("throws synchronously for a rejected argument", () => {
		for (const call of [
			() => Soup.parseAsync(5),
			() => Soup.parseAsync("<p>", { maxDepth: -1 }),
			() => Soup.parseAsync("<p>", "config"),
			() => Soup.parseAsync("<p>", undefined, 5),
			() => Soup.fromFileAsync(null),
			() => parseBatchAsync("<p>"),
			() => parseBatchAsync([5]),
		]) {
			assert.throws(call, `${call}`);
		}
	});

	it("rejects with an abort error for an aborted signal", async () => {
		const controller = new AbortController();
		controller.abort();
		const { signal } = controller;

		for (const promise of [
			Soup.parseAsync("<p>", null, signal),
			Soup.fromFileAsync(__filename, null, signal),
			parseBatchAsync(["<p>"], null, signal),
		]) {
			await assert.rejects(promise, { name: "AbortError" });
		}
	});
});
