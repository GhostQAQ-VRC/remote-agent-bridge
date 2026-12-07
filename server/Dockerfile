# Build a standalone MeshDesk signaling server.
# This image is optional and has not been exercised in the development environment.

FROM rust:1.100-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p md-server

FROM debian:bookworm-slim
RUN useradd --create-home --uid 10001 meshdesk
COPY --from=build /src/target/release/md-server /usr/local/bin/md-server
USER meshdesk
EXPOSE 21116
ENTRYPOINT ["md-server"]
CMD ["0.0.0.0:21116"]
