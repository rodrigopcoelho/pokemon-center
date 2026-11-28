# Reproducible Linux (x86_64) build environment for the Steam Deck AppImage.
# Ubuntu 22.04 (glibc 2.35) so the binary also runs on newer glibc (SteamOS 3.x).
FROM ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential curl wget file ca-certificates git pkg-config xz-utils rsync \
      libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
      libgtk-3-dev libsoup-3.0-dev \
      xvfb xauth dbus-x11 procps \
    && rm -rf /var/lib/apt/lists/*
# Node.js 22 (official tarball)
RUN curl -fsSL https://nodejs.org/dist/v22.12.0/node-v22.12.0-linux-x64.tar.xz | tar -xJ -C /usr/local --strip-components=1
# Rust (stable)
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
# linuxdeploy (used by the AppImage bundler) needs FUSE; extract-and-run avoids it in containers.
ENV APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
WORKDIR /build
