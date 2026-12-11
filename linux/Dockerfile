# PlayRO for Linux (docs/modern/ai.md): the build image. Ubuntu 20.04 x86_64 (glibc 2.31, libstdc++ of GCC 10), so
# what it builds runs on SteamOS 3 (glibc 2.37+) and on every common distro from 2020 on. On the Mac it runs as
# linux/amd64 under Docker Desktop's emulation (Rosetta). linux/build.sh makes it (tag playro-linux-build:<hash of
# this file>) and runs every compile in it; nothing of the Mac's toolchain is used.
FROM ubuntu:20.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
	&& apt-get install -y --no-install-recommends \
		ca-certificates curl git pkg-config make cmake gcc-10 g++-10 python3 sqlite3 file patchelf \
		zlib1g-dev libudev-dev libasound2-dev libdbus-1-dev libxkbcommon-dev libx11-dev libwayland-dev \
		squashfs-tools zstd \
	&& update-alternatives --install /usr/bin/gcc gcc /usr/bin/gcc-10 100 \
	&& update-alternatives --install /usr/bin/g++ g++ /usr/bin/g++-10 100 \
	&& update-alternatives --install /usr/bin/cc cc /usr/bin/gcc-10 100 \
	&& update-alternatives --install /usr/bin/c++ c++ /usr/bin/g++-10 100 \
	&& rm -rf /var/lib/apt/lists/*
# Rust: the toolchain client pins (rust-toolchain.toml), installed in the image; CARGO_HOME's registry is a
# volume of its own at run time (linux/build.sh), the toolchain stays here
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.97.1 --no-modify-path \
	&& rustc --version
# AppImage's type-2 runtime: static (no libfuse2 on the machine needed; it mounts with fusermount/fusermount3, or
# --appimage-extract-and-run without FUSE). Pinned to one release, checked by its sha256 (linux/build.sh passes both)
ARG RUNTIME_URL
ARG RUNTIME_SHA256
RUN curl -sSfL -o /opt/runtime-x86_64 "$RUNTIME_URL" \
	&& echo "$RUNTIME_SHA256  /opt/runtime-x86_64" | sha256sum -c - \
	&& chmod 755 /opt/runtime-x86_64
