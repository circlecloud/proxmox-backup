FROM rust:1.75-bookworm

# Install mingw-w64 cross-compiler and required build tools
RUN apt-get update && apt-get install -y \
    gcc-mingw-w64-x86-64 \
    g++-mingw-w64-x86-64 \
    pkg-config \
    libssl-dev \
    perl \
    make \
    git \
    && rm -rf /var/lib/apt/lists/*

# Add Windows target
RUN rustup target add x86_64-pc-windows-gnu

# Set up cross-compilation environment variables for OpenSSL
ENV OPENSSL_DIR=/usr/x86_64-w64-mingw32
ENV OPENSSL_STATIC=1
ENV PKG_CONFIG_ALLOW_CROSS=1

WORKDIR /build

# We'll build OpenSSL for Windows from source
RUN cd /tmp && \
    curl -LO https://www.openssl.org/source/openssl-3.2.1.tar.gz && \
    tar xzf openssl-3.2.1.tar.gz && \
    cd openssl-3.2.1 && \
    ./Configure mingw64 --cross-compile-prefix=x86_64-w64-mingw32- \
        --prefix=/usr/x86_64-w64-mingw32 \
        no-shared no-async && \
    make -j$(nproc) && \
    make install_sw && \
    cd / && rm -rf /tmp/openssl*

ENV OPENSSL_LIB_DIR=/usr/x86_64-w64-mingw32/lib64
ENV OPENSSL_INCLUDE_DIR=/usr/x86_64-w64-mingw32/include

CMD ["bash"]
