#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
#
# 构建期唯一的网络访问（手册 §6.7.2）：下载 ffmpeg 7.1 源码与 7-Zip mac 发行包、
# 校验 SHA256、本地编译 ffmpeg（LGPL 构建）、把四个 target-triple 命名的二进制
# 放进 src-tauri/binaries/（不入 git，由 Tauri sidecar 打进 .app）。
#
# 运行：bash scripts/fetch-binaries.sh
# 幂等：已存在的产物跳过，不重复下载与编译。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/src-tauri/binaries"
CACHE="${NOVAKIT_BIN_CACHE:-$ROOT/target/binaries-cache}"

FFMPEG_VERSION="7.1"
FFMPEG_URL="https://ffmpeg.org/releases/ffmpeg-${FFMPEG_VERSION}.tar.xz"
FFMPEG_SHA256="40973d44970dbc83ef302b0609f2e74982be2d85916dd2ee7472d30678a7abe6"

# 手册原写 7z 24.09，但官方 mac 发行版没有 24.09（7z2409-mac.tar.xz → HTTP 404），
# 实测可用的是 25.01（7z2501-mac.tar.xz）。版本差异记在 docs/STATE.json 的 openItems。
SEVENZIP_VERSION="25.01"
SEVENZIP_URL="https://www.7-zip.org/a/7z2501-mac.tar.xz"
SEVENZIP_SHA256="26aa75bc262bb10bf0805617b95569c3035c2c590a99f7db55c7e9607b2685e0"

mkdir -p "$DEST" "$CACHE"

verify() {
  local file="$1" expected="$2" actual
  actual="$(shasum -a 256 "$file" | awk '{print $1}')"
  if [ "$actual" != "$expected" ]; then
    echo "SHA256 不符：$file" >&2
    echo "  期望 $expected" >&2
    echo "  实际 $actual" >&2
    exit 1
  fi
}

fetch() {
  local url="$1" out="$2" sha="$3"
  if [ ! -f "$out" ]; then
    echo "下载 $url"
    curl -sSL --fail --retry 3 -o "$out" "$url"
  fi
  verify "$out" "$sha"
}

# build_ffmpeg <arch> <前缀> [额外的 configure 参数...]
build_ffmpeg() {
  local arch="$1" prefix="$2"
  shift 2
  local src="$CACHE/ffmpeg-$arch-src"
  if [ -x "$prefix/bin/ffmpeg" ] && [ -x "$prefix/bin/ffprobe" ]; then
    echo "已编译 ${arch}，跳过"
    return 0
  fi
  echo "编译 ffmpeg ${FFMPEG_VERSION}（${arch}，LGPL）"
  rm -rf "$src"
  mkdir -p "$src"
  tar xf "$CACHE/ffmpeg-$FFMPEG_VERSION.tar.xz" -C "$src" --strip-components=1
  (
    cd "$src"
    ./configure \
      --disable-gpl --disable-nonfree \
      --disable-shared --enable-static \
      --disable-doc --disable-debug --disable-ffplay \
      --arch="$arch" --target-os=darwin \
      --prefix="$prefix" "$@" >/dev/null
    make -j"$(sysctl -n hw.ncpu)" >/dev/null
    make install >/dev/null
  )
}

fetch "$FFMPEG_URL" "$CACHE/ffmpeg-$FFMPEG_VERSION.tar.xz" "$FFMPEG_SHA256"
fetch "$SEVENZIP_URL" "$CACHE/7z-$SEVENZIP_VERSION-mac.tar.xz" "$SEVENZIP_SHA256"

build_ffmpeg arm64 "$CACHE/out-arm64"
build_ffmpeg x86_64 "$CACHE/out-x86_64" \
  --enable-cross-compile --disable-x86asm \
  --extra-cflags="-arch x86_64" --extra-ldflags="-arch x86_64"

SEVENZIP_DIR="$CACHE/7z-$SEVENZIP_VERSION"
if [ ! -x "$SEVENZIP_DIR/7zz" ]; then
  mkdir -p "$SEVENZIP_DIR"
  tar xf "$CACHE/7z-$SEVENZIP_VERSION-mac.tar.xz" -C "$SEVENZIP_DIR" 7zz
fi

install -m 0755 "$CACHE/out-arm64/bin/ffmpeg" "$DEST/ffmpeg-aarch64-apple-darwin"
install -m 0755 "$CACHE/out-x86_64/bin/ffmpeg" "$DEST/ffmpeg-x86_64-apple-darwin"
install -m 0755 "$SEVENZIP_DIR/7zz" "$DEST/7z-aarch64-apple-darwin"
install -m 0755 "$SEVENZIP_DIR/7zz" "$DEST/7z-x86_64-apple-darwin"

echo "自检："
"$DEST/ffmpeg-aarch64-apple-darwin" -version | head -1
if [ "$("$DEST/ffmpeg-aarch64-apple-darwin" -version | grep -c 'enable-gpl')" != "0" ]; then
  echo "ffmpeg 带 --enable-gpl，许可不合规" >&2
  exit 1
fi
"$DEST/7z-aarch64-apple-darwin" | head -2
ls -l "$DEST"
