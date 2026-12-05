#!/usr/bin/env bash
# Build pinned TDLib 1.8.71 (tdjson) with LTO enabled for macOS and Linux.
set -euo pipefail

TDLIB_REPO="https://github.com/tdlib/td.git"
TDLIB_COMMIT="d18edaa2992e9caf2968d44b5fb8bec52ebd1e66"
TDLIB_VERSION="1.8.71"

OUT_DIR="${OUT_DIR:-build/tdlib}"
WORK_DIR="${WORK_DIR:-build/tdlib-src}"
TARGET_ARCH="${TARGET_ARCH:-$(uname -m)}"
JOBS="${JOBS:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)}"

usage() {
  cat <<'EOF'
Usage: scripts/build-tdlib.sh [--out-dir DIR] [--work-dir DIR] [--arch arm64|x86_64] [--jobs N]

Builds pinned TDLib 1.8.71 (commit d18edaa2992e9caf2968d44b5fb8bec52ebd1e66)
with LTO enabled and copies libtdjson into --out-dir.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --out-dir)
      OUT_DIR="$2"
      shift 2
      ;;
    --work-dir)
      WORK_DIR="$2"
      shift 2
      ;;
    --arch)
      TARGET_ARCH="$2"
      shift 2
      ;;
    --jobs)
      JOBS="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

mkdir -p "$OUT_DIR" "$WORK_DIR"
ABS_OUT_DIR="$(cd "$OUT_DIR" && pwd)"
ABS_WORK_DIR="$(cd "$WORK_DIR" && pwd)"
SRC_DIR="$ABS_WORK_DIR/td"
BUILD_DIR="$ABS_WORK_DIR/build-${TARGET_ARCH}"
INSTALL_DIR="$ABS_WORK_DIR/install-${TARGET_ARCH}"

if [[ ! -d "$SRC_DIR/.git" ]]; then
  git init "$SRC_DIR"
  git -C "$SRC_DIR" remote add origin "$TDLIB_REPO"
fi

echo "Fetching pinned TDLib ${TDLIB_VERSION} (${TDLIB_COMMIT})..."
git -C "$SRC_DIR" fetch --depth 1 origin "$TDLIB_COMMIT"
git -C "$SRC_DIR" checkout --force FETCH_HEAD

ACTUAL_COMMIT="$(git -C "$SRC_DIR" rev-parse HEAD)"
if [[ "$ACTUAL_COMMIT" != "$TDLIB_COMMIT" ]]; then
  echo "TDLib commit mismatch: expected ${TDLIB_COMMIT}, got ${ACTUAL_COMMIT}" >&2
  exit 1
fi

CMAKE_ARGS=(
  -S "$SRC_DIR"
  -B "$BUILD_DIR"
  -DCMAKE_BUILD_TYPE=Release
  -DCMAKE_INSTALL_PREFIX="$INSTALL_DIR"
  -DTD_ENABLE_LTO=ON
  -DTD_ENABLE_DOTNET=OFF
  -DTD_ENABLE_JNI=OFF
)

OS_NAME="$(uname -s)"
if [[ "$OS_NAME" == "Darwin" ]]; then
  if [[ "$TARGET_ARCH" == "arm64" || "$TARGET_ARCH" == "x86_64" ]]; then
    CMAKE_ARGS+=(-DCMAKE_OSX_ARCHITECTURES="$TARGET_ARCH")
  fi
  CMAKE_ARGS+=(-DCMAKE_OSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}")

  if [[ -n "${OPENSSL_ROOT_DIR:-}" ]]; then
    CMAKE_ARGS+=(-DOPENSSL_ROOT_DIR="$OPENSSL_ROOT_DIR")
  elif command -v brew >/dev/null 2>&1; then
    BREW_OPENSSL="$(brew --prefix openssl@3 2>/dev/null || true)"
    if [[ -n "$BREW_OPENSSL" ]]; then
      CMAKE_ARGS+=(-DOPENSSL_ROOT_DIR="$BREW_OPENSSL")
      if [[ -f "$BREW_OPENSSL/lib/libssl.a" && -f "$BREW_OPENSSL/lib/libcrypto.a" ]]; then
        CMAKE_ARGS+=(
          -DOPENSSL_USE_STATIC_LIBS=ON
          -DOPENSSL_SSL_LIBRARY="$BREW_OPENSSL/lib/libssl.a"
          -DOPENSSL_CRYPTO_LIBRARY="$BREW_OPENSSL/lib/libcrypto.a"
        )
      fi
    fi
  fi
fi

echo "Configuring TDLib (${OS_NAME}/${TARGET_ARCH})..."
cmake "${CMAKE_ARGS[@]}"

echo "Building tdjson with ${JOBS} parallel jobs..."
cmake --build "$BUILD_DIR" --target tdjson --parallel "$JOBS"

if [[ "$OS_NAME" == "Darwin" ]]; then
  BUILT_LIB="$(find "$BUILD_DIR" -maxdepth 2 -name 'libtdjson*.dylib' -type f | head -n 1)"
  if [[ -z "$BUILT_LIB" ]]; then
    echo "Failed to locate built libtdjson.dylib in ${BUILD_DIR}" >&2
    exit 1
  fi
  cp -f "$BUILT_LIB" "$ABS_OUT_DIR/libtdjson.dylib"
  install_name_tool -id "@rpath/libtdjson.dylib" "$ABS_OUT_DIR/libtdjson.dylib"
  if command -v strip >/dev/null 2>&1; then
    strip -x "$ABS_OUT_DIR/libtdjson.dylib" || true
  fi
  echo "Built ${ABS_OUT_DIR}/libtdjson.dylib"
else
  BUILT_LIB="$(find "$BUILD_DIR" -maxdepth 2 -name 'libtdjson.so*' -type f | head -n 1)"
  if [[ -z "$BUILT_LIB" ]]; then
    echo "Failed to locate built libtdjson.so in ${BUILD_DIR}" >&2
    exit 1
  fi
  cp -f "$BUILT_LIB" "$ABS_OUT_DIR/libtdjson.so"
  if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$ABS_OUT_DIR/libtdjson.so" || true
  fi
  echo "Built ${ABS_OUT_DIR}/libtdjson.so"
fi

printf '%s  %s\n' "$TDLIB_COMMIT" "$TDLIB_VERSION" > "$ABS_OUT_DIR/TDLIB_VERSION.txt"
