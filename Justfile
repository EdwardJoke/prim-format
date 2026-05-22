# ---------------------------------------------------------------------------
# Prim format converter — accuracy benchmarks
# ---------------------------------------------------------------------------

CLI        := "packages/cli/target/release/prim"
JSON_DIR   := "benchmarks/json"
EXPECT_DIR := "benchmarks/expected"
TMP        := "/tmp/prim-test"

@_assert-tools:
    @which jq >/dev/null 2>&1 || { echo "ERROR: jq required (brew install jq)"; exit 1; }
    @test -x {{CLI}} || { echo "ERROR: prim CLI not built — run: just build"; exit 1; }

# ---------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------

build:
    cd packages/cli && cargo build --release

# ---------------------------------------------------------------------------
# Test: JSON → PRIM conversion accuracy (exact match)
# ---------------------------------------------------------------------------

test-json-to-prim: _assert-tools
    CLI={{CLI}} JSON_DIR={{JSON_DIR}} EXPECT_DIR={{EXPECT_DIR}} TMP={{TMP}} bash benchmarks/test.sh json-to-prim

# ---------------------------------------------------------------------------
# Test: PRIM → JSON conversion accuracy (semantic via jq deep-sort)
# ---------------------------------------------------------------------------

test-prim-to-json: _assert-tools
    CLI={{CLI}} JSON_DIR={{JSON_DIR}} EXPECT_DIR={{EXPECT_DIR}} TMP={{TMP}} bash benchmarks/test.sh prim-to-json

# ---------------------------------------------------------------------------
# Run all accuracy tests
# ---------------------------------------------------------------------------

test: test-json-to-prim test-prim-to-json

# ---------------------------------------------------------------------------
# Update expected PRIM outputs from current JSON sources
# ---------------------------------------------------------------------------

@update-expected:
    @for json in {{JSON_DIR}}/*.json; do \
        name="$$(basename $$json .json)"; \
        {{CLI}} -i "$$json" -o "{{EXPECT_DIR}}/$$name.prim"; \
        echo "  updated  {{EXPECT_DIR}}/$$name.prim"; \
    done
    @echo "Expected PRIM files regenerated."

# ---------------------------------------------------------------------------
# Clean generated test artifacts
# ---------------------------------------------------------------------------

@clean:
    rm -rf {{TMP}}
    echo "Cleaned test artifacts."
