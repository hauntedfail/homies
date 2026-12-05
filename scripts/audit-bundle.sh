#!/usr/bin/env bash
# Audit built Homies desktop artifacts for clean dynamic library dependencies,
# zero external HTML URLs, and strict LF SHA256SUMS.txt generation.
set -euo pipefail

MODE=""
TARGET_PATH=""
HTML_PATH=""
CHECKSUM_DIR=""

usage() {
  cat <<'EOF'
Usage:
  scripts/audit-bundle.sh --macho PATH      Audit Mach-O binary or .dylib (@rpath, no /opt/homebrew or /usr/local leaks)
  scripts/audit-bundle.sh --pe PATH         Audit Windows PE binary or .dll dependencies
  scripts/audit-bundle.sh --html PATH       Verify zero remote http:// or https:// URLs in built HTML
  scripts/audit-bundle.sh --checksums DIR   Generate LF-only SHA256SUMS.txt for all release artifacts in DIR
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --macho)
      MODE="macho"
      TARGET_PATH="$2"
      shift 2
      ;;
    --pe)
      MODE="pe"
      TARGET_PATH="$2"
      shift 2
      ;;
    --html)
      MODE="html"
      HTML_PATH="$2"
      shift 2
      ;;
    --checksums)
      MODE="checksums"
      CHECKSUM_DIR="$2"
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

if [[ -z "$MODE" ]]; then
  usage >&2
  exit 2
fi

audit_macho() {
  local binary="$1"
  if [[ ! -f "$binary" ]]; then
    echo "Mach-O target not found: $binary" >&2
    exit 1
  fi
  if ! command -v otool >/dev/null 2>&1; then
    echo "otool is required for --macho audits on macOS" >&2
    exit 1
  fi

  echo "Auditing Mach-O dependencies for: $binary"
  local deps
  deps="$(otool -L "$binary")"
  echo "$deps"

  if echo "$deps" | grep -E '(/opt/homebrew/|/usr/local/opt/|/usr/local/Cellar/)' >/dev/null 2>&1; then
    echo "ERROR: Unbundled Homebrew/local library dependency detected in $binary" >&2
    exit 1
  fi

  if [[ "$(basename "$binary")" == *.dylib ]]; then
    local install_id
    install_id="$(otool -D "$binary" | tail -n +2 | head -n 1 | tr -d '[:space:]')"
    if [[ "$install_id" != @rpath/* ]]; then
      echo "ERROR: Expected @rpath install name for $binary, got: ${install_id:-<empty>}" >&2
      exit 1
    fi
  fi

  echo "Mach-O audit PASSED: $binary"
}

audit_pe() {
  local binary="$1"
  if [[ ! -f "$binary" ]]; then
    echo "PE target not found: $binary" >&2
    exit 1
  fi

  echo "Auditing PE DLL imports for: $binary"
  local imports=""
  if command -v objdump >/dev/null 2>&1; then
    imports="$(objdump -p "$binary" | grep -i 'DLL Name:' || true)"
  elif command -v llvm-objdump >/dev/null 2>&1; then
    imports="$(llvm-objdump -p "$binary" | grep -i 'DLL Name:' || true)"
  elif command -v dumpbin >/dev/null 2>&1; then
    imports="$(dumpbin /dependents "$binary" || true)"
  else
    echo "ERROR: Neither objdump, llvm-objdump, nor dumpbin is available to inspect $binary" >&2
    exit 1
  fi

  echo "$imports"
  if echo "$imports" | grep -iE '(msys-|cygwin|libstdc\+\+|libgcc_s)' >/dev/null 2>&1; then
    echo "ERROR: Non-portable runtime DLL detected in $binary" >&2
    exit 1
  fi

  echo "PE audit PASSED: $binary"
}

audit_html() {
  local html="$1"
  if [[ ! -f "$html" ]]; then
    echo "HTML file not found: $html" >&2
    exit 1
  fi
  if grep -E 'https?://' "$html" >/dev/null 2>&1; then
    echo "ERROR: External http(s) URL found in $html" >&2
    exit 1
  fi
  echo "HTML self-containment audit PASSED: $html"
}

generate_checksums() {
  local dir="$1"
  if [[ ! -d "$dir" ]]; then
    echo "Checksum directory not found: $dir" >&2
    exit 1
  fi

  local abs_dir
  abs_dir="$(cd "$dir" && pwd)"
  local out_file="$abs_dir/SHA256SUMS.txt"
  rm -f "$out_file"

  local hash_cmd=""
  if command -v sha256sum >/dev/null 2>&1; then
    hash_cmd="sha256sum"
  elif command -v shasum >/dev/null 2>&1; then
    hash_cmd="shasum -a 256"
  else
    echo "ERROR: Neither sha256sum nor shasum is installed" >&2
    exit 1
  fi

  (
    cd "$dir"
    local files=()
    while IFS= read -r f; do
      [[ -z "$f" ]] && continue
      if [[ "$f" == *" "* ]]; then
        echo "ERROR: Release artifact filename contains spaces: $f" >&2
        exit 1
      fi
      files+=("$f")
    done < <(find . -maxdepth 1 -type f ! -name 'SHA256SUMS.txt' -printf '%f\n' 2>/dev/null | sort || ls -1A | grep -v '^SHA256SUMS.txt$' | sort)

    if [[ "${#files[@]}" -eq 0 ]]; then
      echo "ERROR: No release artifacts found in $dir" >&2
      exit 1
    fi

    for f in "${files[@]}"; do
      $hash_cmd "$f"
    done | tr -d '\r' > "$out_file"
  )

  echo "Generated LF SHA256SUMS.txt at $out_file"
}

case "$MODE" in
  macho) audit_macho "$TARGET_PATH" ;;
  pe) audit_pe "$TARGET_PATH" ;;
  html) audit_html "$HTML_PATH" ;;
  checksums) generate_checksums "$CHECKSUM_DIR" ;;
esac
