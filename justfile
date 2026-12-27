py := "python/refix-engine"
minimum_python := justfile_directory() / "target/minimum/venv/bin/python"

# List available recipes
default:
    just --list

# Install or refresh the Python dev environment
sync: && develop
    uv sync --project {{ py }}

# Compile and install the extension module into the venv
develop *args:
    # Python imports a build for its own version before one for the stable ABI, so none is left.
    rm -f {{ py }}/python/refix/_core.*.so
    cd {{ py }} && uv run maturin develop --uv {{ args }}

# Run the Python test suite (benchmarks run once, untimed)
pytest *args:
    uv run --project {{ py }} pytest --benchmark-disable {{ args }}

# Run the Python benchmarks and save the results for comparison
pybench:
    cd {{ py }} && uv run pytest tests/test_benchmarks.py --benchmark-autosave

# Run the Rust benchmarks
bench *args: (_generate-stock "44")
    cargo bench -p refix-message -p refix-session -p refix-fix44 {{ args }}

# Run the benchmarks against other Python FIX libraries
pycompare *args: (develop "--release") (_generate-stock "44")
    PYTHONPATH=python/refix-fix44/src uv run --project {{ py }} \
        pytest benchmarks --benchmark-columns=min,median,iqr,ops,rounds {{ args }}

# Generate the stock packages' code and its fingerprint
generate-stock: (_generate-stock "42") (_generate-stock "44")

# Generate one FIX version's stock packages
_generate-stock version:
    cargo run -q -p refix-cli -- codegen dictionaries/quickfix/FIX{{ version }}.xml \
        --rust crates/refix-fix{{ version }}/src/generated \
        --python python/refix-fix{{ version }}/src/refix_fix{{ version }}
    just _fingerprint {{ version }} > crates/refix-fix{{ version }}/generated.sha256

# Print the fingerprint of one FIX version's generated code
_fingerprint version:
    @just _digest crates/refix-fix{{ version }}/src/generated rs
    @just _digest python/refix-fix{{ version }}/src/refix_fix{{ version }} py

# Print one digest over every file with an extension in a directory
_digest directory extension:
    @find {{ directory }} -name '*.{{ extension }}' \
        | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256 \
        | sed 's|-$|{{ directory }}|'

# Check the stock packages as published
check-stock: (_check-stock "42") (_check-stock "44")

# Check one FIX version's stock packages
_check-stock version: (_generate-stock version)
    git diff --exit-code -- crates/refix-fix{{ version }}/generated.sha256
    cargo clippy -p refix-fix{{ version }} --all-targets -- -D warnings
    cargo test -p refix-fix{{ version }}
    rm -rf target/stock/{{ version }}
    uv build --wheel python/refix-fix{{ version }} -o target/stock/{{ version }}
    cd python/refix-fix{{ version }} && uv run --project ../refix-engine pyright
    uv pip install -q --python {{ py }}/.venv --no-deps \
        target/stock/{{ version }}/refix_fix{{ version }}-*.whl
    cd python/refix-fix{{ version }} && uv run --project ../refix-engine python -m doctest README.md

# Check the examples
check-examples: generate-stock
    cargo clippy -p 'example-*' --all-targets -- -D warnings

# Check generated Python on the oldest refix the stock packages allow
check-minimum-runtime: generate-stock
    rm -rf target/minimum
    uv build --wheel python/refix-fix42 -o target/minimum
    uv build --wheel python/refix-fix44 -o target/minimum
    uv venv target/minimum/venv
    uv pip install --python target/minimum/venv --resolution lowest target/minimum/*.whl
    uv pip install --python target/minimum/venv pytest
    cd python/refix-fix42 && {{ minimum_python }} -m doctest README.md
    cd python/refix-fix44 && {{ minimum_python }} -m doctest README.md
    cd {{ py }} && {{ minimum_python }} -m pytest tests/test_toy_generated.py

# Check the CLI as published, through a wheel built from its sdist
check-cli:
    rm -rf target/cli && uv build python/refix-cli -o target/cli
    uvx --from target/cli/refix_cli-*.whl refix --version

# Run the Rust test suite
cargo-test:
    cargo test --all-features

# Run all tests
test: cargo-test pytest

# Run the Rust test suite with coverage (lcov output for codecov)
coverage-rust:
    cargo llvm-cov --all-features --lcov --output-path target/lcov.info

# Run the Python test suite with coverage (xml output for codecov)
coverage-python:
    cd {{ py }} && uv run pytest --benchmark-disable --cov=refix --cov-report=xml

# Format Rust and Python code
fmt:
    cargo fmt --all
    uv run --project {{ py }} ruff format

# Check formatting and lints without modifying anything
lint:
    cargo fmt --all -- --check
    cargo clippy --all-targets --all-features -- -D warnings
    cargo clippy -p refix-engine --all-targets --all-features -- -D warnings
    cargo fmt --manifest-path fuzz/Cargo.toml --all -- --check
    cargo clippy --manifest-path fuzz/Cargo.toml --all-targets -- -D warnings
    uv run --project {{ py }} ruff format --check
    uv run --project {{ py }} ruff check

# Check the versions of a release against those at a git revision
check-release-versions base:
    python3 .github/scripts/check_release_versions.py {{ base }}

# Type-check the Python layer
typecheck:
    cd {{ py }} && uv run pyright

# Build a release wheel
wheel:
    cd {{ py }} && uv run maturin build --release

# Run a fuzz target (requires nightly and cargo-fuzz)
fuzz target seeds time="60":
    mkdir -p fuzz/corpus/{{ target }}
    cargo +nightly fuzz run {{ target }} \
        fuzz/corpus/{{ target }} fuzz/{{ seeds }} -- -dict=fuzz/dict.txt -max_total_time={{ time }}
