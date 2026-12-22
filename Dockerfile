# The game server alone. See docs/hosting.md.
FROM rust:1.99.0-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo build --release --locked -p barrow-road

FROM debian:bookworm-slim
RUN useradd --system --no-create-home barrow
COPY --from=build /src/target/release/barrow-road /usr/local/bin/barrow-road
ENV BARROW_ADDR=0.0.0.0:7070 BARROW_SAVES=/data BARROW_REQUIRE_PASSWORD=1
EXPOSE 7070
# A new volume belongs to root, so it is handed over before the server starts
# as a user of its own.
CMD ["sh", "-c", "mkdir -p /data && chown -R barrow /data && exec setpriv --reuid=barrow --regid=barrow --clear-groups --no-new-privs barrow-road"]
