FROM rust:1-bookworm AS build
WORKDIR /build
COPY Cargo.toml ./
COPY src ./src
COPY public ./public
RUN cargo build --release

FROM debian:bookworm-slim
LABEL org.opencontainers.image.source="https://github.com/ESG-200/HomeHub" \
      org.opencontainers.image.description="A lightweight, self-hosted dashboard for your home lab" \
      org.opencontainers.image.licenses="MIT"
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* && useradd --system --uid 10001 --create-home homehub
WORKDIR /app
COPY --from=build /build/target/release/homehub /usr/local/bin/homehub
COPY public ./public
RUN mkdir -p /data && chown -R homehub:homehub /app /data
USER homehub
ENV HOMEHUB_DATA=/data/homehub.json BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
VOLUME ["/data"]
ENTRYPOINT ["/usr/local/bin/homehub"]
