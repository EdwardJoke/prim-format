#!/usr/bin/env bash
set -euo pipefail

CLI="${CLI:-packages/cli/target/release/prim}"
JSON_DIR="${JSON_DIR:-benchmarks/json}"
EXPECT_DIR="${EXPECT_DIR:-benchmarks/expected}"
TMP="${TMP:-/tmp/prim-test}"
MODE="${1:-all}"

mkdir -p "$TMP"

test_json_to_prim() {
    echo "=== JSON → PRIM conversion accuracy ==="
    local failed=0
    for json in "$JSON_DIR"/*.json; do
        local name
        name="$(basename "$json" .json)"
        local expected="$EXPECT_DIR/$name.prim"
        local actual="$TMP/$name.prim"
        "$CLI" -i "$json" -o "$actual" 2>/dev/null
        if diff -u "$expected" "$actual" > "$TMP/$name.diff" 2>&1; then
            echo "  PASS  $name  JSON->PRIM"
        else
            echo "  FAIL  $name  JSON->PRIM"
            cat "$TMP/$name.diff"
            failed=$((failed + 1))
        fi
    done
    if [ "$failed" -gt 0 ]; then
        echo ""
        echo "$failed test(s) FAILED."
        return 1
    else
        echo ""
        echo "All JSON->PRIM tests PASSED."
    fi
}

test_prim_to_json() {
    echo "=== PRIM → JSON conversion accuracy ==="
    local failed=0
    local total_files=0

    for prim in "$EXPECT_DIR"/*.prim; do
        local name
        name="$(basename "$prim" .prim)"
        local json_src="$JSON_DIR/$name.json"
        local actual="$TMP/$name.actual.json"
        "$CLI" -i "$prim" -o "$actual" 2>/dev/null

        # Count leaf scalars in both
        local src_leaves actual_leaves
        src_leaves=$(jq '[.. | scalars] | length' "$json_src" 2>/dev/null || echo 0)
        actual_leaves=$(jq '[.. | scalars] | length' "$actual" 2>/dev/null || echo 0)

        # Count source values missing from actual (set difference, value-only)
        local missing
        missing=$(jq -s 'def all_scalars: [.. | scalars]; (.[0] | all_scalars) - (.[1] | all_scalars) | length' "$json_src" "$actual" 2>/dev/null || echo -1)

        # Count actual values missing from source (extra values)
        local extra
        extra=$(jq -s 'def all_scalars: [.. | scalars]; (.[1] | all_scalars) - (.[0] | all_scalars) | length' "$json_src" "$actual" 2>/dev/null || echo -1)

        if [ "$missing" -eq 0 ] && [ "$extra" -eq 0 ] && [ "$src_leaves" -eq "$actual_leaves" ]; then
            echo "  PASS  $name  PRIM->JSON [$src_leaves leaves, full match]"
        elif [ "$missing" -eq 0 ] && [ "$extra" -eq 0 ]; then
            echo "  PASS  $name  PRIM->JSON [$src_leaves/$actual_leaves leaves, values intact — structure reordered]"
        elif [ "$missing" -eq 0 ]; then
            echo "  WARN  $name  PRIM->JSON [all $src_leaves src values preserved, +$extra extra values]"
        else
            echo "  FAIL  $name  PRIM->JSON [$missing values lost, $extra extra, $src_leaves expected]"
            echo "        diff: $TMP/$name.p2j.diff"
            diff -u \
                <(jq -S '.' "$json_src" 2>/dev/null || echo "{}") \
                <(jq -S '.' "$actual" 2>/dev/null || echo "{}") \
                > "$TMP/$name.p2j.diff" 2>&1 || true
            failed=$((failed + 1))
        fi

        total_files=$((total_files + 1))
    done

    echo ""
    if [ "$failed" -gt 0 ]; then
        echo "$failed/$total_files test(s) FAILED — data loss detected."
        return 1
    else
        echo "All $total_files PRIM->JSON tests PASSED — no data loss."
    fi
}

case "$MODE" in
    json-to-prim)  test_json_to_prim ;;
    prim-to-json)  test_prim_to_json ;;
    all)
        test_json_to_prim
        echo ""
        test_prim_to_json
        ;;
    *)
        echo "Usage: $0 {json-to-prim|prim-to-json|all}"
        exit 1
        ;;
esac
