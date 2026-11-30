# MunimJi API (Rust). The NLP model is a public download (Hugging Face) fetched at build time — no keys.
# ---- build (Debian 13: its GCC 14 C++ library matches the prebuilt ONNX Runtime that `ort` links)
FROM rust:1.99-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends clang cmake curl ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY tests ./tests
COPY scripts ./scripts
RUN cargo build --release --bin munimji --bin train_intent
# multilingual-e5-base (int8 ONNX, ~280 MB) + the trained second-opinion head (~1 min, optional).
RUN ./scripts/download-model.sh base \
 && (MODEL_DIR=/app/models/multilingual-e5-base ./target/release/train_intent || echo "head not trained — k-NN only") \
 && mkdir -p /out/lib && (find /app/target/release -name 'libonnxruntime*.so*' -exec cp {} /out/lib/ \; || true)

# ---- run
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libstdc++6 libgcc-s1 && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/munimji /usr/local/bin/munimji
COPY --from=build /app/models /models
COPY --from=build /out/lib /usr/local/lib/munimji
ENV LD_LIBRARY_PATH=/usr/local/lib/munimji \
    MODEL_DIR=/models/multilingual-e5-base \
    PORT=4000 \
    DYNAMO_ENDPOINT=http://dynamodb:8000 \
    XLIT_URL=http://xlit:4100 \
    RUST_LOG=info
EXPOSE 4000
CMD ["munimji"]
