# Builds one static binary and ships nothing else.
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY web web
ARG JOBS=4
ARG FEATURES=""
RUN cargo build --release --locked -j "$JOBS" --features "$FEATURES"

FROM scratch
COPY --from=build /src/target/release/rumbo /rumbo
USER 1001:1001
ENV RUMBO_DATA=/data RUMBO_BIND=0.0.0.0:5070
EXPOSE 5070
ENTRYPOINT ["/rumbo"]
CMD ["serve"]
