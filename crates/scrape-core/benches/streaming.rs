//! Phase 18 streaming performance benchmarks.
//!
//! Measures performance characteristics of streaming HTML parsing:
//! - StreamingSoup initialization overhead
//! - Handler registration performance
//! - Memory overhead (typestate pattern should be zero-cost)
//! - State transition overhead

#![cfg_attr(
    feature = "streaming",
    expect(clippy::unwrap_used, reason = "a benchmark aborts on a broken fixture")
)]

#[cfg(feature = "streaming")]
use std::hint::black_box;

#[cfg(feature = "streaming")]
use criterion::{BenchmarkId, Throughput};
use criterion::{Criterion, criterion_group, criterion_main};
#[cfg(feature = "streaming")]
use scrape_core::StreamingSoup;

#[cfg(feature = "streaming")]
fn bench_initialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("streaming_init");

    group.bench_function("new_default", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            black_box(streaming);
        });
    });

    group.bench_function("with_config", |b| {
        b.iter(|| {
            let config = scrape_core::streaming::StreamingConfig::new().buffer_size(16384);
            let streaming = StreamingSoup::with_config(config);
            black_box(streaming);
        });
    });

    group.finish();
}

#[cfg(feature = "streaming")]
fn bench_handler_registration(c: &mut Criterion) {
    let mut group = c.benchmark_group("handler_registration");

    group.bench_function("single_element", |b| {
        b.iter(|| {
            let mut streaming = StreamingSoup::new();
            streaming.on_element("div", |_el| Ok(())).unwrap();
            black_box(streaming);
        });
    });

    group.bench_function("single_text", |b| {
        b.iter(|| {
            let mut streaming = StreamingSoup::new();
            streaming.on_text("p", |_text| Ok(())).unwrap();
            black_box(streaming);
        });
    });

    group.bench_function("single_end_tag", |b| {
        b.iter(|| {
            let mut streaming = StreamingSoup::new();
            streaming.on_end_tag("div", |_tag| Ok(())).unwrap();
            black_box(streaming);
        });
    });

    // Multiple handlers
    for count in [1, 5, 10, 25, 50] {
        group.bench_with_input(BenchmarkId::new("multiple_element", count), &count, |b, &count| {
            b.iter(|| {
                let mut streaming = StreamingSoup::new();
                for i in 0..count {
                    streaming.on_element(&format!("div.class-{i}"), |_el| Ok(())).unwrap();
                }
                black_box(streaming);
            });
        });
    }

    group.finish();
}

#[cfg(feature = "streaming")]
fn bench_state_transitions(c: &mut Criterion) {
    let mut group = c.benchmark_group("state_transitions");

    group.bench_function("idle_to_processing", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let processor = streaming.start();
            black_box(processor);
        });
    });

    group.bench_function("processing_to_finished", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let processor = streaming.start();
            let finished = processor.end().unwrap();
            black_box(finished);
        });
    });

    group.bench_function("full_lifecycle_empty", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let processor = streaming.start();
            let finished = processor.end().unwrap();
            let stats = finished.stats();
            black_box(stats);
        });
    });

    group.finish();
}

#[cfg(feature = "streaming")]
fn bench_write_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("streaming_write");

    let small_chunk = b"<div>test</div>";
    group.throughput(Throughput::Bytes(small_chunk.len() as u64));
    group.bench_function("single_small_chunk", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let mut processor = streaming.start();
            processor.write(black_box(small_chunk)).unwrap();
            black_box(processor);
        });
    });

    // Test varying chunk sizes
    for size in [100, 1024, 8192, 16384] {
        let chunk = vec![b'<'; size];
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(
            BenchmarkId::new("single_chunk", format!("{size}b")),
            &chunk,
            |b, chunk| {
                b.iter(|| {
                    let streaming = StreamingSoup::new();
                    let mut processor = streaming.start();
                    processor.write(black_box(chunk)).unwrap();
                    black_box(processor);
                });
            },
        );
    }

    // Test multiple chunks
    let chunks: Vec<&[u8]> =
        vec![b"<html>", b"<body>", b"<div>content</div>", b"</body>", b"</html>"];
    let total_size: usize = chunks.iter().map(|c| c.len()).sum();
    group.throughput(Throughput::Bytes(total_size as u64));
    group.bench_function("multiple_small_chunks", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let mut processor = streaming.start();
            for chunk in &chunks {
                processor.write(black_box(chunk)).unwrap();
            }
            black_box(processor);
        });
    });

    group.finish();
}

#[cfg(feature = "streaming")]
fn bench_memory_overhead(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_overhead");

    // Measure allocation overhead of typestate pattern
    group.bench_function("typestate_idle", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            black_box(streaming);
        });
    });

    group.bench_function("typestate_processing", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let processor = streaming.start();
            black_box(processor);
        });
    });

    group.bench_function("typestate_finished", |b| {
        b.iter(|| {
            let streaming = StreamingSoup::new();
            let processor = streaming.start();
            let finished = processor.end().unwrap();
            black_box(finished);
        });
    });

    group.finish();
}

/// Selectors that compare a value, which is decoded and verified when it holds an `&`.
#[cfg(feature = "streaming")]
fn bench_value_selectors(c: &mut Criterion) {
    let mut group = c.benchmark_group("streaming_value_selectors");

    let fixtures = [
        ("all_match", r#"<p class="item"><a href="/p/1">x</a></p>"#),
        ("no_match", r#"<p class="other"><a href="https://e/1">x</a></p>"#),
        ("bare_ampersand", r#"<p class="item [&_p]:mt-0"><a href="/p?id=1&page=2">x</a></p>"#),
    ];

    for (fixture, record) in fixtures {
        let input = record.repeat(1000);
        group.throughput(Throughput::Bytes(input.len() as u64));

        for (name, selector) in [("class", "p.item"), ("href_prefix", r#"a[href^="/"]"#)] {
            let id = BenchmarkId::new(format!("on_element/{name}"), fixture);
            group.bench_with_input(id, &input, |b, input| {
                b.iter(|| {
                    let mut streaming = StreamingSoup::new();
                    streaming.on_element(selector, |_el| Ok(())).unwrap();
                    let mut processor = streaming.start();
                    processor.write(black_box(input.as_bytes())).unwrap();
                    black_box(processor.end().unwrap());
                });
            });

            let id = BenchmarkId::new(format!("on_text/{name}"), fixture);
            group.bench_with_input(id, &input, |b, input| {
                b.iter(|| {
                    let mut streaming = StreamingSoup::new();
                    streaming.on_text(selector, |_text| Ok(())).unwrap();
                    let mut processor = streaming.start();
                    processor.write(black_box(input.as_bytes())).unwrap();
                    black_box(processor.end().unwrap());
                });
            });
        }
    }

    group.finish();
}

/// Many selectors on distinct attributes: the cost of a start tag must not grow with them.
#[cfg(feature = "streaming")]
fn bench_many_registrations(c: &mut Criterion) {
    let mut group = c.benchmark_group("streaming_many_registrations");

    for count in [16, 64] {
        let selectors: Vec<String> = (0..count).map(|i| format!(r#"[data-k{i}="v"]"#)).collect();
        for (fixture, value) in [("plain", "v"), ("ampersand", "v&amp;")] {
            let records: Vec<String> =
                (0..1024).map(|i| format!(r#"<p data-k{}="{value}">x</p>"#, i % count)).collect();
            let input = records.concat();
            group.throughput(Throughput::Bytes(input.len() as u64));
            group.bench_with_input(BenchmarkId::new(fixture, count), &input, |b, input| {
                b.iter(|| {
                    let mut streaming = StreamingSoup::new();
                    for selector in &selectors {
                        streaming.on_element(selector, |_el| Ok(())).unwrap();
                    }
                    let mut processor = streaming.start();
                    processor.write(black_box(input.as_bytes())).unwrap();
                    black_box(processor.end().unwrap());
                });
            });
        }
    }

    group.finish();
}

#[cfg(feature = "streaming")]
criterion_group!(
    benches,
    bench_initialization,
    bench_handler_registration,
    bench_state_transitions,
    bench_write_operations,
    bench_memory_overhead,
    bench_value_selectors,
    bench_many_registrations,
);

#[cfg(not(feature = "streaming"))]
fn dummy_bench(_c: &mut Criterion) {}

#[cfg(not(feature = "streaming"))]
criterion_group!(benches, dummy_bench);

#[cfg(feature = "streaming")]
criterion_main!(benches);

#[cfg(not(feature = "streaming"))]
criterion_main!(benches);
