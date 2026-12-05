# syntax=docker/dockerfile:1

# Baca Manhua — Dockerfile (multi-stage)
# > BELUM PERNAH DI-BUILD di VM ini (tidak ada cargo/docker di sini).
# > Uji `docker build` di mesin dev/CI sebelum dipakai deploy.
# > Binary tunggal Rust melayani API + aset frontend statis.

# ---------- Stage 1: frontend ----------
FROM node:22-alpine AS frontend
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# ---------- Stage 2: backend ----------
FROM rust:1.99 AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock* rust-toolchain.toml ./
# Cache dependensi dulu (gagal bila Cargo.lock belum ada — buat dulu
# dengan `cargo generate-lockfile` di mesin dev, lalu commit).
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs \
  && cargo build --release --locked || true
COPY src/ ./src/
COPY database/ ./database/
RUN cargo build --release --locked \
  && cp target/release/baca-manhua /app/baca-manhua

# ---------- Stage 3: runtime ----------
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=backend /app/baca-manhua ./baca-manhua
COPY --from=frontend /app/frontend/dist ./frontend/dist
# .env TIDAK di-copy — secret lewat environment / Vault di runtime.
ENV APP_ENV=production \
    APP_DEBUG=false \
    DATABASE_URL=postgres://baca:CHANGE_ME@db:5432/bacamanhua
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
  CMD ["/app/baca-manhua", "healthcheck"]
CMD ["./baca-manhua"]
