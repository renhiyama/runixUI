#!/bin/bash
RUSTC=$1
shift

ARGS=("$@")

IS_RELEASE=false
IS_LIB=false
for arg in "${ARGS[@]}"; do
    if [[ "$arg" =~ opt-level=[123sz] ]] || [[ "$arg" =~ --release ]]; then
        IS_RELEASE=true
    fi
    if [[ "$arg" == "--crate-type" ]]; then
        # Check the next arg
        IS_LIB=true
    fi
done

if [ "$IS_RELEASE" = true ]; then
    # RELEASE MODE
    FINAL_ARGS=()
    # If it's a binary (not a library/proc-macro), inject panic=abort
    if [ "$IS_LIB" = false ]; then
        FINAL_ARGS+=("-C" "panic=abort")
    fi

    for ((i=0; i<${#ARGS[@]}; i++)); do
        arg="${ARGS[$i]}"
        # Ensure we don't link against .so files in release to keep it static
        if [[ "$arg" == "--extern" ]]; then
            next_idx=$((i+1))
            next_arg="${ARGS[$next_idx]}"
            if [[ "$next_arg" == runix_*=*.so ]]; then
                ((i++))
                continue
            fi
        fi
        if [[ "$arg" == --extern=runix_*=*.so ]]; then
             continue
        fi
        FINAL_ARGS+=("$arg")
    done
    exec "$RUSTC" "${FINAL_ARGS[@]}"
else
    # DEV MODE
    if [[ "$*" =~ "proc-macro" ]]; then
        exec "$RUSTC" "${ARGS[@]}"
    else
        # Just use prefer-dynamic for dev speed
        exec "$RUSTC" -C prefer-dynamic "${ARGS[@]}"
    fi
fi
