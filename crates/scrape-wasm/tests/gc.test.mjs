/**
 * A stream that is dropped without `end()` is collected, also when a handler or a closure that
 * shares its scope refers to it.
 *
 * Needs the built package: `mise run wasm:build`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import v8 from "node:v8";
import vm from "node:vm";

import { initSync, StreamingSoup } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

v8.setFlagsFromString("--expose-gc");
const gc = vm.runInNewContext("gc");

const STREAMS = 50;

async function collected(make) {
	let count = 0;
	const registry = new FinalizationRegistry(() => {
		count += 1;
	});
	for (let i = 0; i < STREAMS; i += 1) {
		registry.register(make(), i);
	}
	for (let round = 0; round < 20 && count < STREAMS; round += 1) {
		await sleep(5);
		gc();
	}
	return count;
}

const chunk = new TextEncoder().encode("<p>a</p>");

const registrations = {
	onElement: (stream, handler) => stream.onElement("p", handler),
	onText: (stream, handler) => stream.onText("p", handler),
	onDoctype: (stream, handler) => stream.onDoctype(handler),
	onComment: (stream, handler) => stream.onComment(handler),
	onDocumentEnd: (stream, handler) => stream.onDocumentEnd(handler),
};

describe("StreamingSoup that is never ended", () => {
	for (const [name, register] of Object.entries(registrations)) {
		for (const written of [false, true]) {
			const state = written ? "after a write" : "before a write";
			it(`is collected when an ${name} handler refers to it, ${state}`, async () => {
				const count = await collected(() => {
					const owner = { stream: new StreamingSoup() };
					register(owner.stream, () => owner);
					if (written) owner.stream.write(chunk);
					return owner;
				});

				assert.strictEqual(count, STREAMS);
			});
		}
	}

	it("is collected when a sibling closure of the handler refers to it", async () => {
		const count = await collected(() => {
			const stream = new StreamingSoup();
			const feed = () => stream.write(chunk);
			stream.onElement("p", () => {});
			feed();
			return stream;
		});

		assert.strictEqual(count, STREAMS);
	});

	it("keeps its handlers while it is reachable", async () => {
		let seen = 0;
		const stream = new StreamingSoup();
		stream.onElement("p", () => {
			seen += 1;
		});
		stream.onText("p", () => {
			seen += 1;
		});
		await sleep(5);
		gc();

		stream.write(chunk);
		stream.end();

		assert.strictEqual(seen, 2);
	});
});
