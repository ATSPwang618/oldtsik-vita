#!/bin/sh
set -eu
export PATH="/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/../native" && pwd)"
export CARGO_TARGET_DIR=/root/.cache/blueglass-native-target
cargo fmt --all --check
cargo clippy --all-targets --features test-input -- -D warnings > validation/clippy.txt 2>&1
cargo test --features test-input > validation/core-tests.txt 2>&1
cargo run --example audit_affection > validation/affection-native.txt
python3 ../tools/compare_affection.py > validation/affection-data-comparison.txt
cargo run --example audit_chart > validation/chart-catalog.json
python3 ../tools/compare_chart.py > validation/chart-comparison.txt
cargo run --example audit_chart_policy > validation/chart-policy-native.txt
cargo run --example audit_gallery > validation/gallery-catalog.json
python3 ../tools/compare_gallery.py > validation/gallery-comparison.txt
cargo run --example compare_reference > validation/reference-comparison.txt 2>&1
python3 ../tools/verify_branch_reference.py > validation/branch-reference-verification.txt 2>&1
python3 ../tools/verify_audio_reference.py > validation/audio-reference-verification.txt 2>&1
cargo run --release --example audit_routes > validation/route-traversal.txt 2>&1
(cd .. && python3 -m unittest discover -s tests -p 'test_*.py' -v) > validation/compiler-tests.txt 2>&1
(cd .. && python3 -m vita_asset_pipeline.validation) > validation/closure-console.txt
python3 ../tools/audit_source.py > validation/reference-integrity.txt
printf 'Host verification complete (scoped checks only).\n'
