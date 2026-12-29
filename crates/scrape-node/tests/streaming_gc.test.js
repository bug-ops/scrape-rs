/**
 * A stream that is dropped without `end()` is collected, also when a handler or a closure that
 * shares its scope refers to it.
 */

const assert = require("node:assert");
const { describe, it } = require("node:test");
const { setTimeout: sleep } = require("node:timers/promises");
const v8 = require("node:v8");
const vm = require("node:vm");

const { StreamingSoup } = require("..");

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

const chunk = Buffer.from("<p>a</p>");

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

	it("does not keep the handler of a refused registration", async () => {
		const unwritten = new StreamingSoup();
		const written = new StreamingSoup();
		written.write(chunk);
		const refusals = [
			(handler) => unwritten.onElement("a b", handler),
			(handler) => unwritten.onText("a b", handler),
			(handler) => written.onDoctype(handler),
			(handler) => written.onComment(handler),
			(handler) => written.onDocumentEnd(handler),
		];

		for (const refuse of refusals) {
			const count = await collected(() => {
				const handler = () => {};
				assert.throws(() => refuse(handler));
				return handler;
			});

			assert.strictEqual(count, STREAMS, refuse.toString());
		}

		unwritten.end();
		written.end();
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
