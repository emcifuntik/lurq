#!/bin/sh
# Builds the demo's library for Android and puts it where Gradle packs it from. ANDROID_NDK_HOME names the NDK.
#
#   ./build-rust.sh                        an arm64 phone
#   ./build-rust.sh x86_64-linux-android   the emulator on an Intel or AMD computer
set -eu
cd "$(dirname "$0")"

target="${1:-aarch64-linux-android}"
case "$target" in
  aarch64-linux-android) abi=arm64-v8a ;;
  x86_64-linux-android) abi=x86_64 ;;
  *) echo "no ABI known for $target" >&2; exit 1 ;;
esac

bin="$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)"
exe=""; script=""
case "$bin" in *windows*) exe=.exe; script=.cmd ;; esac
name="$(echo "$target" | tr - _)"
export "CC_$name=$bin/${target}29-clang$script" "CXX_$name=$bin/${target}29-clang++$script" "AR_$name=$bin/llvm-ar$exe"
export "CARGO_TARGET_$(echo "$name" | tr a-z A-Z)_LINKER=$bin/${target}29-clang$script"

cargo rustc -p mobile_demo --lib --crate-type cdylib --release --target "$target"
libraries="app/src/main/jniLibs/$abi"
mkdir -p "$libraries"
"$bin/llvm-strip$exe" -o "$libraries/libmobile_demo.so" \
  "${CARGO_TARGET_DIR:-../../../target}/$target/release/libmobile_demo.so"
cp "$(dirname "$bin")/sysroot/usr/lib/$target/libc++_shared.so" "$libraries/"
