#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOCAL_PROPS="$ROOT_DIR/local.properties"
TMP_ROOT="$ROOT_DIR/.tmp"
mkdir -p "$TMP_ROOT/tmp"
export TMPDIR="$TMP_ROOT/tmp"

usage() {
  cat <<'EOF'
Usage: ./create_apk.sh [OPTIONS]

Build Bikolpo (com.sajjadamin.bikolpo) Android release APKs and/or Play Store
App Bundle (.aab) with 16 KB ELF alignment checks, native debug symbols
packaging, and optional direct ADB installation (--test).

When run with no target flags, an interactive menu is shown.

Options:
  --aab                 Shorthand for Play Store AAB + native-debug-symbols.zip
  --v8                  Shorthand for arm64-v8a APK
  --v7                  Shorthand for armeabi-v7a APK
  --x64                 Shorthand for x86_64 APK
  --universal           Shorthand for Universal APK (all 3 ABIs)
  --all                 Shorthand for all split APKs + universal + aab
  --abi <targets>       Target architectures/artifacts to build. Supports comma-
                        separated, space-separated, or repeated --abi flags.
                        Tokens: v8, v7, x64, universal, aab, all
  --version <name>      Update VERSION_NAME in local.properties & build (e.g. 1.0.0)
  --code <num>          Update VERSION_CODE in local.properties & build (e.g. 2)
  --test [device_id]    Install matching built APK directly onto an ADB device.
                        Without device_id, auto-detects single connected device
                        and (if --abi is omitted) builds only that device's ABI.
  --output-dir <path>   Destination folder for named release outputs
                        (default: ./releases)
  --dry-run             Print resolved build plan, Gradle commands, ADB plan, and
                        expected filenames without executing Gradle or adb install.
  -h, --help            Show this help message and exit.

Examples:
  ./create_apk.sh
  ./create_apk.sh --aab
  ./create_apk.sh --v8 --aab
  ./create_apk.sh --all
  ./create_apk.sh --version 1.0.1 --code 2 --aab
  ./create_apk.sh --abi v8,v7,x64,universal,aab
  ./create_apk.sh --test
  ./create_apk.sh --dry-run --v8
EOF
}

OUTPUT_DIR="$ROOT_DIR/releases"
DRY_RUN=0
TEST_MODE=0
TEST_DEVICE_ID=""
ABI_EXPLICIT=0
RAW_ABI_TOKENS=()
CLI_VERSION_NAME=""
CLI_VERSION_CODE=""

add_abi_tokens() {
  local raw="$1"
  local part
  IFS=',' read -ra parts <<< "$raw"
  for part in "${parts[@]}"; do
    part="$(printf '%s' "$part" | tr '[:upper:]' '[:lower:]' | xargs)"
    if [[ -n "$part" ]]; then
      RAW_ABI_TOKENS+=("$part")
    fi
  done
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --aab|--v8|--v7|--x64|--universal|--all)
      ABI_EXPLICIT=1
      add_abi_tokens "${1#--}"
      shift
      ;;
    --version)
      if [[ $# -lt 2 ]] || [[ "$2" == -* ]]; then
        echo "ERROR: --version requires a version name (e.g. 1.0.0)." >&2
        exit 1
      fi
      CLI_VERSION_NAME="$2"
      shift 2
      ;;
    --version=*)
      CLI_VERSION_NAME="${1#*=}"
      shift
      ;;
    --code)
      if [[ $# -lt 2 ]] || [[ "$2" == -* ]]; then
        echo "ERROR: --code requires an integer versionCode." >&2
        exit 1
      fi
      CLI_VERSION_CODE="$2"
      shift 2
      ;;
    --code=*)
      CLI_VERSION_CODE="${1#*=}"
      shift
      ;;
    --output-dir)
      if [[ $# -lt 2 ]] || [[ "$2" == -* ]]; then
        echo "ERROR: --output-dir requires a directory path." >&2
        exit 1
      fi
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --output-dir=*)
      OUTPUT_DIR="${1#*=}"
      shift
      ;;
    --abi)
      ABI_EXPLICIT=1
      shift
      if [[ $# -eq 0 ]] || [[ "$1" == -* ]]; then
        echo "ERROR: --abi requires at least one target (v8, v7, x64, universal, aab, all)." >&2
        exit 1
      fi
      while [[ $# -gt 0 ]] && [[ "$1" != -* ]]; do
        add_abi_tokens "$1"
        shift
      done
      ;;
    --abi=*)
      ABI_EXPLICIT=1
      add_abi_tokens "${1#*=}"
      shift
      ;;
    --test)
      TEST_MODE=1
      shift
      if [[ $# -gt 0 ]] && [[ "$1" != -* ]]; then
        TEST_DEVICE_ID="$1"
        shift
      fi
      ;;
    --test=*)
      TEST_MODE=1
      TEST_DEVICE_ID="${1#*=}"
      shift
      ;;
    *)
      echo "ERROR: Unknown argument: $1" >&2
      echo "Run '$0 --help' for usage." >&2
      exit 1
      ;;
  esac
done

# Interactive menu when no target flags and not --test are given
if [[ "$ABI_EXPLICIT" -eq 0 ]] && [[ "$TEST_MODE" -eq 0 ]] && [[ "$DRY_RUN" -eq 0 ]]; then
  echo "====================================================="
  echo "      Bikolpo Android Release Build Script           "
  echo "====================================================="
  echo "1) arm64-v8a Release APK"
  echo "2) armeabi-v7a Release APK"
  echo "3) x86_64 Release APK"
  echo "4) Universal Release APK (arm64-v8a, armeabi-v7a, x86_64)"
  echo "5) All Release APKs (v8 + v7 + x64 + universal)"
  echo "6) Play Store App Bundle (.aab + native-debug-symbols.zip)"
  echo "7) Build EVERYTHING (All APKs + Universal + AAB)"
  read -r -p "Enter choice [1-7] (default: 7): " menu_choice
  menu_choice="${menu_choice:-7}"
  ABI_EXPLICIT=1
  case "$menu_choice" in
    1) RAW_ABI_TOKENS=("v8") ;;
    2) RAW_ABI_TOKENS=("v7") ;;
    3) RAW_ABI_TOKENS=("x64") ;;
    4) RAW_ABI_TOKENS=("universal") ;;
    5) RAW_ABI_TOKENS=("v8" "v7" "x64" "universal") ;;
    6) RAW_ABI_TOKENS=("aab") ;;
    7) RAW_ABI_TOKENS=("all") ;;
    *)
      echo "ERROR: Invalid choice '$menu_choice'." >&2
      exit 1
      ;;
  esac
fi

# Resolve JDK 17+ portably
resolve_java_home() {
  if [[ -n "${JAVA_HOME:-}" ]] && [[ -x "$JAVA_HOME/bin/java" ]]; then
    echo "$JAVA_HOME"
    return
  fi
  if command -v /usr/libexec/java_home >/dev/null 2>&1; then
    local mac_jdk
    mac_jdk="$(/usr/libexec/java_home -v 17 2>/dev/null || /usr/libexec/java_home 2>/dev/null || true)"
    if [[ -n "$mac_jdk" ]] && [[ -x "$mac_jdk/bin/java" ]]; then
      echo "$mac_jdk"
      return
    fi
  fi
  if command -v brew >/dev/null 2>&1; then
    local brew_jdk
    brew_jdk="$(brew --prefix openjdk@17 2>/dev/null || true)"
    if [[ -n "$brew_jdk" ]] && [[ -x "$brew_jdk/bin/java" ]]; then
      echo "$brew_jdk"
      return
    fi
  fi
  return 1
}

RESOLVED_JAVA_HOME="$(resolve_java_home || true)"
if [[ -n "$RESOLVED_JAVA_HOME" ]]; then
  export JAVA_HOME="$RESOLVED_JAVA_HOME"
elif [[ "$DRY_RUN" -eq 0 ]]; then
  if ! command -v java >/dev/null 2>&1; then
    echo "ERROR: JDK 17+ is required. Set JAVA_HOME or install OpenJDK 17." >&2
    exit 1
  fi
fi

if [[ -n "$CLI_VERSION_CODE" ]] && ! [[ "$CLI_VERSION_CODE" =~ ^[1-9][0-9]*$ ]]; then
  echo "ERROR: --code must be a positive integer (got '$CLI_VERSION_CODE')." >&2
  exit 1
fi

if [[ ! -f "$LOCAL_PROPS" ]]; then
  echo "ERROR: $LOCAL_PROPS not found. Copy local.properties.example first." >&2
  exit 1
fi

# Update local.properties when --version / --code are passed (skip in --dry-run)
if [[ "$DRY_RUN" -eq 0 ]] && ([[ -n "$CLI_VERSION_NAME" ]] || [[ -n "$CLI_VERSION_CODE" ]]); then
  python3 - "$LOCAL_PROPS" "$CLI_VERSION_NAME" "$CLI_VERSION_CODE" <<'PY'
import re, sys

props_path, cli_name, cli_code = sys.argv[1:4]
with open(props_path, "r", encoding="utf-8") as f:
    lines = f.read().splitlines(keepends=True)

def set_key(lines_list, key, val):
    if not val:
        return lines_list
    pattern = re.compile(rf'^\s*{re.escape(key)}\s*=')
    out = []
    replaced = False
    for line in lines_list:
        if pattern.match(line):
            if not replaced:
                newline = "\n" if line.endswith("\n") else ""
                out.append(f"{key}={val}{newline}")
                replaced = True
        else:
            out.append(line)
    if not replaced:
        if out and not out[-1].endswith("\n"):
            out[-1] += "\n"
        out.append(f"{key}={val}\n")
    return out

lines = set_key(lines, "VERSION_CODE", cli_code)
lines = set_key(lines, "VERSION_NAME", cli_name)
with open(props_path, "w", encoding="utf-8") as f:
    f.writelines(lines)
PY
fi

# Read metadata & check signing configuration without printing secrets
eval "$(
  python3 - "$LOCAL_PROPS" "$ROOT_DIR" "$CLI_VERSION_NAME" "$CLI_VERSION_CODE" <<'PY'
import os, shlex, sys

props_path, root_dir, cli_ver_name, cli_ver_code = sys.argv[1:5]
props = {}
with open(props_path, "r", encoding="utf-8") as f:
    for line in f:
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        props[k.strip()] = v.strip().replace("\\:", ":").replace("\\\\", "\\")

sdk_dir = props.get("sdk.dir") or os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT") or ""
if not sdk_dir:
    print("ERROR: sdk.dir not set in local.properties or ANDROID_HOME.", file=sys.stderr)
    sys.exit(1)

store_file = props.get("RELEASE_STORE_FILE") or props.get("KEYSTORE_FILE") or os.environ.get("RELEASE_STORE_FILE") or ""
store_pass = props.get("RELEASE_STORE_PASSWORD") or props.get("KEYSTORE_PASSWORD") or os.environ.get("RELEASE_STORE_PASSWORD") or ""
key_alias = props.get("RELEASE_KEY_ALIAS") or props.get("KEY_ALIAS") or os.environ.get("RELEASE_KEY_ALIAS") or ""
key_pass = props.get("RELEASE_KEY_PASSWORD") or props.get("KEY_PASSWORD") or os.environ.get("RELEASE_KEY_PASSWORD") or ""

signing_ready = False
if store_file and store_pass and key_alias and key_pass:
    store_path = store_file if os.path.isabs(store_file) else os.path.normpath(os.path.join(root_dir, store_file))
    signing_ready = os.path.isfile(store_path)

ver_name = cli_ver_name or props.get("VERSION_NAME") or os.environ.get("VERSION_NAME") or "1.0.0"
ver_code = cli_ver_code or props.get("VERSION_CODE") or os.environ.get("VERSION_CODE") or "1"

print(f"SDK_DIR={shlex.quote(sdk_dir)}")
print(f"APP_VER_NAME={shlex.quote(ver_name)}")
print(f"APP_VER_CODE={shlex.quote(ver_code)}")
print(f"SIGNING_READY={1 if signing_ready else 0}")
PY
)"

APP_SLUG="bikolpo"
BUILD_TOOLS_DIR="$(ls -d "$SDK_DIR"/build-tools/* 2>/dev/null | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1 || true)"

map_abi_to_token() {
  case "$1" in
    arm64-v8a) echo "v8" ;;
    armeabi-v7a) echo "v7" ;;
    x86_64) echo "x64" ;;
    *) echo "" ;;
  esac
}

# ADB device detection when --test is requested
RESOLVED_DEVICE_SERIAL=""
RESOLVED_DEVICE_ABI=""
RESOLVED_DEVICE_TOKEN=""

if [[ "$TEST_MODE" -eq 1 ]]; then
  if ! command -v adb >/dev/null 2>&1; then
    if [[ "$DRY_RUN" -eq 0 ]]; then
      echo "ERROR: adb command not found in PATH for --test installation." >&2
      exit 1
    fi
  else
    CONNECTED_DEVICES=()
    while IFS= read -r line; do
      serial="$(awk '{print $1}' <<<"$line")"
      state="$(awk '{print $2}' <<<"$line")"
      if [[ -n "$serial" ]] && [[ "$state" == "device" ]]; then
        CONNECTED_DEVICES+=("$serial")
      fi
    done < <(adb devices -l 2>/dev/null | tail -n +2 | grep -v '^[[:space:]]*$' || true)

    if [[ -n "$TEST_DEVICE_ID" ]]; then
      RESOLVED_DEVICE_SERIAL="$TEST_DEVICE_ID"
    elif [[ "${#CONNECTED_DEVICES[@]}" -eq 1 ]]; then
      RESOLVED_DEVICE_SERIAL="${CONNECTED_DEVICES[0]}"
    elif [[ "$DRY_RUN" -eq 0 ]]; then
      echo "ERROR: Connect exactly 1 ADB device or pass --test <device_id>." >&2
      exit 1
    else
      RESOLVED_DEVICE_SERIAL="<auto-detect-device>"
    fi

    if [[ -n "$RESOLVED_DEVICE_SERIAL" ]] && [[ "$RESOLVED_DEVICE_SERIAL" != \<* ]]; then
      RESOLVED_DEVICE_ABI="$(adb -s "$RESOLVED_DEVICE_SERIAL" shell getprop ro.product.cpu.abi 2>/dev/null | tr -d '\r\n' | xargs || true)"
      RESOLVED_DEVICE_TOKEN="$(map_abi_to_token "$RESOLVED_DEVICE_ABI")"
    fi
  fi
fi

# Resolve requested build targets
BUILD_V8=0
BUILD_V7=0
BUILD_X64=0
BUILD_UNIVERSAL=0
BUILD_AAB=0

if [[ "$ABI_EXPLICIT" -eq 0 ]]; then
  if [[ "$TEST_MODE" -eq 1 ]]; then
    case "$RESOLVED_DEVICE_TOKEN" in
      v8) BUILD_V8=1 ;;
      v7) BUILD_V7=1 ;;
      x64) BUILD_X64=1 ;;
      *)
        if [[ "$DRY_RUN" -eq 1 ]]; then
          BUILD_V8=1
        else
          echo "ERROR: Unsupported device ABI '$RESOLVED_DEVICE_ABI'. Pass --abi explicitly." >&2
          exit 1
        fi
        ;;
    esac
  else
    RAW_ABI_TOKENS=("all")
  fi
fi

for tok in "${RAW_ABI_TOKENS[@]:-}"; do
  case "$tok" in
    all)
      BUILD_V8=1; BUILD_V7=1; BUILD_X64=1; BUILD_UNIVERSAL=1; BUILD_AAB=1
      ;;
    v8|arm64-v8a) BUILD_V8=1 ;;
    v7|armeabi-v7a) BUILD_V7=1 ;;
    x64|x86_64) BUILD_X64=1 ;;
    universal) BUILD_UNIVERSAL=1 ;;
    aab) BUILD_AAB=1 ;;
    "") ;;
    *)
      echo "ERROR: Invalid target '$tok'. Allowed: v8, v7, x64, universal, aab, all." >&2
      exit 1
      ;;
  esac
done

SELECTED_APK_ABIS=()
[[ "$BUILD_V8" -eq 1 ]] && SELECTED_APK_ABIS+=("arm64-v8a")
[[ "$BUILD_V7" -eq 1 ]] && SELECTED_APK_ABIS+=("armeabi-v7a")
[[ "$BUILD_X64" -eq 1 ]] && SELECTED_APK_ABIS+=("x86_64")

HAS_ANY_APK=0
if [[ "${#SELECTED_APK_ABIS[@]}" -gt 0 ]] || [[ "$BUILD_UNIVERSAL" -eq 1 ]]; then
  HAS_ANY_APK=1
fi

if [[ "$TEST_MODE" -eq 1 ]] && [[ "$HAS_ANY_APK" -eq 0 ]]; then
  echo "ERROR: --test requires at least one APK target." >&2
  exit 1
fi

if [[ "$HAS_ANY_APK" -eq 0 ]] && [[ "$BUILD_AAB" -eq 0 ]]; then
  echo "ERROR: No build targets selected." >&2
  exit 1
fi

PLANNED_OUTPUTS=()
for abi in "${SELECTED_APK_ABIS[@]:-}"; do
  [[ -n "$abi" ]] && PLANNED_OUTPUTS+=("$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}-${abi}.apk")
done
[[ "$BUILD_UNIVERSAL" -eq 1 ]] && PLANNED_OUTPUTS+=("$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}-universal.apk")
if [[ "$BUILD_AAB" -eq 1 ]]; then
  PLANNED_OUTPUTS+=("$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}.aab")
  PLANNED_OUTPUTS+=("$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}-native-debug-symbols.zip")
fi

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "=== Bikolpo Android Release Build Plan (DRY RUN) ==="
  echo "Version         : v${APP_VER_NAME} (versionCode=${APP_VER_CODE})"
  echo "Release Signing : $([[ "$SIGNING_READY" -eq 1 ]] && echo "configured" || echo "not configured (debug fallback)")"
  echo "Output Dir      : $OUTPUT_DIR"
  echo "Planned Outputs :"
  for out in "${PLANNED_OUTPUTS[@]}"; do
    echo "  - ${out#"$ROOT_DIR"/}"
  done
  if [[ "$TEST_MODE" -eq 1 ]]; then
    echo "ADB Target      : $RESOLVED_DEVICE_SERIAL"
  fi
  exit 0
fi

# Rebuild native .so libraries only if missing
for abi in arm64-v8a armeabi-v7a x86_64; do
  if [[ ! -f "$ROOT_DIR/app/src/main/jniLibs/$abi/libbikolpo_jni.so" ]] || [[ ! -f "$TMP_ROOT/native-debug-symbols/$abi/libbikolpo_jni.so" ]]; then
    echo "==> Native libraries or symbols missing; running ./build_native.sh..."
    "$ROOT_DIR/build_native.sh"
    break
  fi
done

mkdir -p "$OUTPUT_DIR"
cd "$ROOT_DIR"

echo "==> Running unit tests..."
./gradlew testDebugUnitTest --no-daemon

APK_DIR="$ROOT_DIR/app/build/outputs/apk/release"
AAB_PATH="$ROOT_DIR/app/build/outputs/bundle/release/app-release.aab"
FINAL_ARTIFACTS=()
BUILT_APKS=()

if [[ "$BUILD_AAB" -eq 1 ]]; then
  echo "==> Building Play Store AAB..."
  ./gradlew bundleRelease --no-daemon
  if [[ ! -f "$AAB_PATH" ]]; then
    echo "ERROR: Release AAB not found at $AAB_PATH" >&2
    exit 1
  fi
  OUT_AAB="$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}.aab"
  OUT_SYM_ZIP="$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}-native-debug-symbols.zip"
  cp "$AAB_PATH" "$OUT_AAB"

  STAGE_DIR="$TMP_ROOT/debug-symbols-stage"
  rm -rf "$STAGE_DIR"
  mkdir -p "$STAGE_DIR"
  for abi in arm64-v8a armeabi-v7a x86_64; do
    mkdir -p "$STAGE_DIR/$abi"
    cp "$TMP_ROOT/native-debug-symbols/$abi/libbikolpo_jni.so" "$STAGE_DIR/$abi/libbikolpo_jni.so"
  done
  rm -f "$OUT_SYM_ZIP"
  (cd "$STAGE_DIR" && zip -q -r -9 "$OUT_SYM_ZIP" .)
  rm -rf "$STAGE_DIR"
  FINAL_ARTIFACTS+=("$OUT_AAB" "$OUT_SYM_ZIP")
fi

if [[ "$HAS_ANY_APK" -eq 1 ]]; then
  echo "==> Building Release APKs..."
  ./gradlew assembleRelease --no-daemon

  for abi in "${SELECTED_APK_ABIS[@]:-}"; do
    [[ -z "$abi" ]] && continue
    src_apk="$APK_DIR/app-${abi}-release.apk"
    [[ -f "$src_apk" ]] || { echo "ERROR: Missing $src_apk" >&2; exit 1; }
    dst_apk="$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}-${abi}.apk"
    cp "$src_apk" "$dst_apk"
    BUILT_APKS+=("$dst_apk")
    FINAL_ARTIFACTS+=("$dst_apk")
  done

  if [[ "$BUILD_UNIVERSAL" -eq 1 ]]; then
    src_uni="$APK_DIR/app-universal-release.apk"
    [[ -f "$src_uni" ]] || { echo "ERROR: Missing $src_uni" >&2; exit 1; }
    dst_uni="$OUTPUT_DIR/${APP_SLUG}-v${APP_VER_NAME}-universal.apk"
    cp "$src_uni" "$dst_uni"
    BUILT_APKS+=("$dst_uni")
    FINAL_ARTIFACTS+=("$dst_uni")
  fi

  if [[ -n "$BUILD_TOOLS_DIR" ]] && [[ -x "$BUILD_TOOLS_DIR/zipalign" ]]; then
    for apk in "${BUILT_APKS[@]}"; do
      "$BUILD_TOOLS_DIR/zipalign" -c -P 16 4 "$apk" >/dev/null
    done
  fi
fi

echo ""
echo "==> Release Artifacts Summary:"
printf "%-56s %-8s %s\n" "Artifact" "Size" "SHA-256"
printf "%-56s %-8s %s\n" "--------" "----" "-------"
for item in "${FINAL_ARTIFACTS[@]}"; do
  size_h="$(ls -lh "$item" | awk '{print $5}')"
  sha="$(shasum -a 256 "$item" | awk '{print $1}')"
  rel_path="${item#"$ROOT_DIR"/}"
  printf "%-56s %-8s %s\n" "$rel_path" "$size_h" "$sha"
done

if [[ "$TEST_MODE" -eq 1 ]] && [[ "${#BUILT_APKS[@]}" -gt 0 ]]; then
  TARGET_APK="${BUILT_APKS[0]}"
  if [[ -n "$RESOLVED_DEVICE_ABI" ]]; then
    for apk in "${BUILT_APKS[@]}"; do
      if [[ "$apk" == *"-${RESOLVED_DEVICE_ABI}.apk" ]]; then
        TARGET_APK="$apk"
        break
      fi
    done
  fi
  echo "==> Installing $(basename "$TARGET_APK") onto $RESOLVED_DEVICE_SERIAL..."
  adb -s "$RESOLVED_DEVICE_SERIAL" install -r "$TARGET_APK"
fi
