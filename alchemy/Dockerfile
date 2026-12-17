ARG ALPINE_IMAGE=alpine@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
ARG SOURCE_TREE=unknown

FROM ${ALPINE_IMAGE} AS web-builder
RUN apk add --no-cache nodejs npm
WORKDIR /src/Pipboy-Transfer
COPY Pipboy-Transfer/package.json Pipboy-Transfer/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY Pipboy-Transfer/ ./
RUN npm run check && npm run build

FROM ${ALPINE_IMAGE} AS rust-builder
ARG SOURCE_TREE=unknown
RUN apk add --no-cache rust cargo gcc musl-dev libbluray-dev ffmpeg python3
WORKDIR /src
COPY LICENSE ./
COPY alchemy ./alchemy
COPY --from=web-builder /src/Pipboy-Transfer ./Pipboy-Transfer
RUN cd /src/alchemy && \
    if [ -f .cargo/config.toml ]; then \
        cargo test --locked --offline -- --test-threads=1 && \
        RUSTFLAGS="--remap-path-prefix=/src=/build" cargo build --locked --offline --release; \
    else \
        cargo fetch --locked --target x86_64-unknown-linux-gnu && \
        cargo test --locked -- --test-threads=1 && \
        RUSTFLAGS="--remap-path-prefix=/root/.cargo=/cargo --remap-path-prefix=/src=/build" cargo build --locked --release; \
    fi
RUN cc -O2 -Wall -Wextra -ffile-prefix-map=/src=/build /src/alchemy/reader.c -lbluray -o /src/alchemy-bd
RUN python3 /src/alchemy/notices.py /src/Pipboy-Transfer /src/THIRD-PARTY.txt && \
    rm -f /src/Pipboy-Transfer/dist/public/client-licenses.json
RUN if [ -f /src/alchemy/LGPL-2.1-only.txt ]; then \
        cp /src/alchemy/LGPL-2.1-only.txt /src/LGPL-2.1-only.txt; \
    elif [ -f /usr/share/licenses/spdx/LGPL-2.1-only.txt ]; then \
        cp /usr/share/licenses/spdx/LGPL-2.1-only.txt /src/LGPL-2.1-only.txt; \
    else \
        echo "Falta LGPL-2.1-only.txt: executa alchemy/package-docker.sh" >&2; exit 1; \
    fi
RUN printf '%s\n' "$SOURCE_TREE" > /src/SOURCE_TREE

FROM ${ALPINE_IMAGE}
ARG SOURCE_TREE=unknown
LABEL org.opencontainers.image.title="4Xlabs Alchemy" \
      org.opencontainers.image.description="4Xlabs Alchemy · Media Processing Suite (beta tancada 1)" \
      org.opencontainers.image.version="0.1.0-beta.1" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.revision="${SOURCE_TREE}"

RUN apk add --no-cache ffmpeg libbluray libgcc ca-certificates tzdata && \
    install -d -o 1000 -g 1000 -m 755 /config /data

COPY --from=rust-builder /src/alchemy/target/release/4xlabs-alchemy /usr/bin/4xlabs-alchemy
COPY --from=rust-builder /src/alchemy-bd /usr/bin/alchemy-bd
COPY alchemy/docker-entrypoint.sh /usr/bin/4xlabs-alchemy-entrypoint
COPY --from=rust-builder /src/Pipboy-Transfer/dist/public /usr/share/4xlabs-alchemy/public
COPY --from=rust-builder /src/alchemy/presets.json /src/alchemy/README.md /src/alchemy/BETA.md /src/SOURCE_TREE /usr/share/4xlabs-alchemy/
COPY --from=rust-builder /src/LICENSE /src/THIRD-PARTY.txt /src/alchemy/CREDITS.md /src/LGPL-2.1-only.txt /usr/share/licenses/4xlabs-alchemy/
RUN chmod 0755 /usr/bin/4xlabs-alchemy /usr/bin/alchemy-bd /usr/bin/4xlabs-alchemy-entrypoint

ENV HOME=/config \
    XDG_CONFIG_HOME=/config/config \
    XDG_DATA_HOME=/config/data \
    XDG_STATE_HOME=/config/state \
    XDG_CACHE_HOME=/config/cache \
    ALCHEMY_PORT=1313 \
    ALCHEMY_ROOT=/data \
    ALCHEMY_SUPERVISED_LAN=1 \
    ALCHEMY_HOST_PATHS=1

USER 1000:1000
WORKDIR /data
EXPOSE 1313
VOLUME ["/config", "/data"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD sh -c 'wget -qO- "http://127.0.0.1:${ALCHEMY_PORT:-1313}/api/status" | grep -q "\"pipeline\""'

ENTRYPOINT ["/usr/bin/4xlabs-alchemy-entrypoint"]
CMD ["serve"]
