#!/usr/bin/env bash
# kskbl 一键安装脚本
# 用法: curl -fsSL https://raw.githubusercontent.com/yuanjingINT/kskbl/main/install.sh | bash
set -euo pipefail

REPO="yuanjingINT/kskbl"
INSTALL_DIR="${HOME}/.local/bin"
BIN="kskbl"

say()  { printf '\033[1;33m[kskbl]\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31m[kskbl]\033[0m %s\n' "$*" >&2; exit 1; }

# ---------- 检测平台 ----------
detect_triple() {
    local os arch
    case "$(uname -s)" in
        Linux)  os="unknown-linux-gnu" ;;
        Darwin) os="apple-darwin" ;;
        MINGW*|MSYS*|CYGWIN*) os="pc-windows-msvc" ;;
        *) fail "不支持的系统: $(uname -s)" ;;
    esac
    case "$(uname -m)" in
        x86_64|amd64) arch="x86_64" ;;
        aarch64|arm64) arch="aarch64" ;;
        *) fail "不支持的架构: $(uname -m)" ;;
    esac
    printf '%s-%s' "$arch" "$os"
}

TRIPLE="$(detect_triple)"
say "平台: $TRIPLE"

# ---------- 尝试从 GitHub Releases 下载 ----------
download_binary() {
    command -v curl >/dev/null 2>&1 || { say "未找到 curl，跳过下载"; return 1; }
    local tag url tmp
    tag="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
            | grep -m1 '"tag_name"' | sed 's/.*: *"\(.*\)".*/\1/')" \
        || { say "获取最新版本失败"; return 1; }
    [ -n "$tag" ] || { say "没有可用的 Release"; return 1; }
    local ext=""
    case "$TRIPLE" in *windows*) ext=".exe" ;; esac
    url="https://github.com/${REPO}/releases/download/${tag}/${BIN}-${TRIPLE}${ext}"
    tmp="$(mktemp)"
    say "下载 ${url} ..."
    curl -fsSL "$url" -o "$tmp" || { rm -f "$tmp"; say "下载失败"; return 1; }
    mkdir -p "$INSTALL_DIR"
    mv "$tmp" "${INSTALL_DIR}/${BIN}${ext}"
    chmod +x "${INSTALL_DIR}/${BIN}${ext}"
    return 0
}

# ---------- 回退：源码编译 ----------
build_from_source() {
    command -v cargo >/dev/null 2>&1 || fail "既没有预编译产物，也没有 cargo。请安装 Rust: https://rustup.rs"
    say "使用 cargo 源码编译 ..."
    local dir
    dir="$(mktemp -d)"
    if command -v git >/dev/null 2>&1; then
        git clone --depth 1 "https://github.com/${REPO}.git" "$dir/repo" >/dev/null 2>&1
    else
        fail "需要 git 或预编译产物"
    fi
    (cd "$dir/repo" && cargo build --release)
    mkdir -p "$INSTALL_DIR"
    local ext=""
    case "$TRIPLE" in *windows*) ext=".exe" ;; esac
    cp "$dir/repo/target/release/${BIN}${ext}" "${INSTALL_DIR}/${BIN}${ext}"
    chmod +x "${INSTALL_DIR}/${BIN}${ext}"
    rm -rf "$dir"
}

if download_binary; then
    say "二进制安装完成: ${INSTALL_DIR}/${BIN}"
else
    build_from_source
    say "源码编译安装完成: ${INSTALL_DIR}/${BIN}"
fi

# ---------- PATH 提示 ----------
case ":$PATH:" in
    *":${INSTALL_DIR}:"*) ;;
    *) say "提示: ${INSTALL_DIR} 不在 PATH 中，请添加:"
       say "  export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

say "安装成功！跑一把: kskbl  （康神开播了！）"