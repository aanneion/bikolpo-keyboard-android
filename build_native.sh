#!/bin/bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TMP_ROOT="$ROOT_DIR/.tmp"
SYMBOLS_DIR="$TMP_ROOT/native-debug-symbols"
LOCAL_PROPS="$ROOT_DIR/local.properties"
mkdir -p "$TMP_ROOT/tmp" "$TMP_ROOT/cargo-target" "$SYMBOLS_DIR"

export TMPDIR="$TMP_ROOT/tmp"
export CARGO_TARGET_DIR="$TMP_ROOT/cargo-target"

read_local_prop() {
    local key="$1"
    [ -f "$LOCAL_PROPS" ] || return 0
    awk -F'=' -v k="$key" '
        /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
        {
            raw_k = $1
            gsub(/^[[:space:]]+|[[:space:]]+$/, "", raw_k)
            if (raw_k == k) {
                val = substr($0, index($0, "=") + 1)
                gsub(/^[[:space:]]+|[[:space:]]+$/, "", val)
                gsub(/\\:/, ":", val)
                gsub(/\\\\/, "\\", val)
                print val
                exit
            }
        }
    ' "$LOCAL_PROPS"
}

resolve_ndk_home() {
    if [ -n "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_NDK_HOME" ]; then
        echo "$ANDROID_NDK_HOME"
        return 0
    fi
    if [ -n "${ANDROID_NDK_ROOT:-}" ] && [ -d "$ANDROID_NDK_ROOT" ]; then
        echo "$ANDROID_NDK_ROOT"
        return 0
    fi

    local props_ndk
    props_ndk="$(read_local_prop "ndk.dir")"
    if [ -n "$props_ndk" ] && [ -d "$props_ndk" ]; then
        echo "$props_ndk"
        return 0
    fi

    local sdk_dir=""
    local props_sdk
    props_sdk="$(read_local_prop "sdk.dir")"
    if [ -n "$props_sdk" ] && [ -d "$props_sdk" ]; then
        sdk_dir="$props_sdk"
    elif [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME" ]; then
        sdk_dir="$ANDROID_HOME"
    elif [ -n "${ANDROID_SDK_ROOT:-}" ] && [ -d "$ANDROID_SDK_ROOT" ]; then
        sdk_dir="$ANDROID_SDK_ROOT"
    fi

    if [ -n "$sdk_dir" ] && [ -d "$sdk_dir/ndk" ]; then
        local candidates=()
        local dir
        for dir in "$sdk_dir"/ndk/*; do
            if [ -d "$dir/toolchains/llvm/prebuilt" ]; then
                candidates+=("$(basename "$dir")")
            fi
        done
        if [ "${#candidates[@]}" -gt 0 ]; then
            local best_ver
            best_ver="$(printf '%s\n' "${candidates[@]}" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)"
            if [ -n "$best_ver" ] && [ -d "$sdk_dir/ndk/$best_ver" ]; then
                echo "$sdk_dir/ndk/$best_ver"
                return 0
            fi
        fi
    fi

    return 1
}

resolve_ndk_bin() {
    local ndk_home="$1"
    local prebuilt_root="$ndk_home/toolchains/llvm/prebuilt"
    local os_name arch_name
    os_name="$(uname -s)"
    arch_name="$(uname -m)"

    local host_candidates=()
    case "$os_name:$arch_name" in
        Darwin:arm64) host_candidates=("darwin-arm64" "darwin-x86_64") ;;
        Darwin:*)     host_candidates=("darwin-x86_64" "darwin-arm64") ;;
        Linux:aarch64|Linux:arm64) host_candidates=("linux-aarch64" "linux-x86_64") ;;
        Linux:*)      host_candidates=("linux-x86_64") ;;
        *)            host_candidates=("darwin-x86_64" "darwin-arm64" "linux-x86_64") ;;
    esac

    local tag
    for tag in "${host_candidates[@]}"; do
        if [ -d "$prebuilt_root/$tag/bin" ]; then
            echo "$prebuilt_root/$tag/bin"
            return 0
        fi
    done

    return 1
}

if ! ANDROID_NDK_HOME="$(resolve_ndk_home)"; then
    echo "ERROR: Android NDK not found." >&2
    echo "Set ANDROID_NDK_HOME / ANDROID_NDK_ROOT, add ndk.dir to local.properties," >&2
    echo "or install an NDK (28+ recommended) inside sdk.dir/ANDROID_HOME." >&2
    exit 1
fi
export ANDROID_NDK_HOME

if ! NDK_BIN="$(resolve_ndk_bin "$ANDROID_NDK_HOME")"; then
    echo "ERROR: Could not locate LLVM prebuilt bin directory under $ANDROID_NDK_HOME/toolchains/llvm/prebuilt" >&2
    exit 1
fi

LLVM_STRIP="$NDK_BIN/llvm-strip"
LLVM_READELF="$NDK_BIN/llvm-readelf"

TINYASR_SRC="$TMP_ROOT/tinyasr"
if [ ! -d "$TINYASR_SRC" ]; then
    echo "Cloning dkaraush/tinyasr into $TINYASR_SRC..."
    git clone --depth 1 --branch main https://github.com/dkaraush/tinyasr.git "$TINYASR_SRC"
fi

RITI_SRC="$TMP_ROOT/riti"
if [ ! -d "$RITI_SRC" ]; then
    echo "Cloning OpenBangla/riti into $RITI_SRC..."
    git clone --depth 1 --recurse-submodules --shallow-submodules https://github.com/OpenBangla/riti.git "$RITI_SRC"
fi

echo "Building unstripped libbikolpo_jni.so with NDK: $ANDROID_NDK_HOME"
cd "$ROOT_DIR/rust-jni"
cargo ndk \
    -t arm64-v8a \
    -t armeabi-v7a \
    -t x86_64 \
    -P 24 \
    -o "$ROOT_DIR/app/src/main/jniLibs" \
    build --release

echo "Staging unstripped debug symbols and stripping jniLibs..."
for abi in arm64-v8a armeabi-v7a x86_64; do
    JNI_SO="$ROOT_DIR/app/src/main/jniLibs/$abi/libbikolpo_jni.so"
    SYM_SO="$SYMBOLS_DIR/$abi/libbikolpo_jni.so"
    mkdir -p "$SYMBOLS_DIR/$abi"
    cp "$JNI_SO" "$SYM_SO"
    "$LLVM_STRIP" --strip-all "$JNI_SO"

    UNSTRIPPED_ID=$("$LLVM_READELF" -n "$SYM_SO" | awk '/Build ID:/{print $3}')
    STRIPPED_ID=$("$LLVM_READELF" -n "$JNI_SO" | awk '/Build ID:/{print $3}')
    if [ -z "$UNSTRIPPED_ID" ] || [ "$UNSTRIPPED_ID" != "$STRIPPED_ID" ]; then
        echo "ERROR: Build ID mismatch for $abi (unstripped=$UNSTRIPPED_ID, stripped=$STRIPPED_ID)"
        exit 1
    fi

    SECTIONS=$("$LLVM_READELF" -S "$SYM_SO")
    if ! echo "$SECTIONS" | grep -q '\.symtab' || ! echo "$SECTIONS" | grep -q '\.debug_line'; then
        echo "ERROR: Missing .symtab or .debug_line in unstripped $SYM_SO"
        exit 1
    fi

    if [ "$abi" = "arm64-v8a" ] || [ "$abi" = "x86_64" ]; then
        BAD_ALIGN=$("$LLVM_READELF" -l "$JNI_SO" | awk '/LOAD/{getline; if ($0 !~ /0x4000/) print $0}')
        if [ -n "$BAD_ALIGN" ]; then
            echo "ERROR: Non-16KB LOAD segment alignment in $JNI_SO:"
            echo "$BAD_ALIGN"
            exit 1
        fi
    fi

    echo "  [$abi] Build-ID=$STRIPPED_ID | stripped=$(du -h "$JNI_SO" | cut -f1) | debug=$(du -h "$SYM_SO" | cut -f1)"
done
