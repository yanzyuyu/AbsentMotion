#!/usr/bin/env bash
set -euo pipefail

ABI="${1:-arm64-v8a}"
case "$ABI" in
  arm64-v8a)
    TRIPLE="aarch64-linux-android"
    CLANG_PREFIX="aarch64-linux-android26"
    CARGO_ENV="AARCH64_LINUX_ANDROID"
    ;;
  armeabi-v7a)
    TRIPLE="armv7-linux-androideabi"
    CLANG_PREFIX="armv7a-linux-androideabi26"
    CARGO_ENV="ARMV7_LINUX_ANDROIDEABI"
    ;;
  x86_64)
    TRIPLE="x86_64-linux-android"
    CLANG_PREFIX="x86_64-linux-android26"
    CARGO_ENV="X86_64_LINUX_ANDROID"
    ;;
  *)
    echo "Unsupported ABI: $ABI" >&2
    exit 1
    ;;
esac

NDK_ROOT="${ANDROID_NDK:-${ANDROID_NDK_HOME:-}}"
if [ -z "$NDK_ROOT" ]; then
  echo "ANDROID_NDK is not set" >&2
  exit 1
fi

TOOLCHAIN_BIN="$(echo "$NDK_ROOT"/toolchains/llvm/prebuilt/*/bin)"
export "CARGO_TARGET_${CARGO_ENV}_LINKER=${TOOLCHAIN_BIN}/${CLANG_PREFIX}-clang"
export "CC_${TRIPLE//-/_}=${TOOLCHAIN_BIN}/${CLANG_PREFIX}-clang"
export "AR_${TRIPLE//-/_}=${TOOLCHAIN_BIN}/llvm-ar"

cargo build --release --manifest-path shared/rust/amrust/Cargo.toml --target "$TRIPLE"
