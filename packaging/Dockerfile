# Builds Pawntale for Linux and Windows. An arm computer such as a Mac can build for both processors, an Intel computer
# only for its own.
# Debian 12 is old on purpose: a program built there also runs on older Linux systems.
# Exactly this compiler, so that a new one never gets into a release by itself. With Rust 1.101, the game for Windows crashes
# at once on a real Windows: its thread-local storage is native there now, and the mingw-w64 of Debian 12 is too old for it.
FROM rust:1.100.1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d
RUN dpkg --add-architecture amd64 && dpkg --add-architecture arm64 && apt-get update && apt-get install -y --no-install-recommends \
    pkg-config file xz-utils zstd mingw-w64 nsis squashfs-tools desktop-file-utils $([ "$(dpkg --print-architecture)" = amd64 ] || echo crossbuild-essential-amd64) \
    libasound2-dev:amd64 libudev-dev:amd64 libwayland-dev:amd64 libasound2-dev:arm64 libudev-dev:arm64 libwayland-dev:arm64 \
 && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-pc-windows-gnu
RUN cargo install cargo-packager --version 0.11.8 --locked
# The AppImage tools for Intel run under emulation and need these.
RUN apt-get update && apt-get install -y --no-install-recommends zlib1g:amd64 libstdc++6:amd64 && rm -rf /var/lib/apt/lists/*
# There is no FUSE in a container, so AppImage tools have to unpack themselves.
ENV APPIMAGE_EXTRACT_AND_RUN=1
