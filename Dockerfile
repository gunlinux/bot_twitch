# syntax=docker/dockerfile:1

# ---------- Stage 1: builder — install dependencies with uv ----------
FROM python:3.13-slim AS builder

COPY --from=ghcr.io/astral-sh/uv:latest /uv /uvx /bin/

RUN apt-get update \
    && apt-get install -y --no-install-recommends git ca-certificates \
    && rm -rf /var/lib/apt/lists/*

ENV UV_PYTHON_DOWNLOADS=never \
    UV_LINK_MODE=copy

WORKDIR /app

COPY pyproject.toml uv.lock .python-version ./
RUN uv sync --frozen --no-dev --no-install-project

COPY retwitch ./retwitch
COPY commander ./commander
COPY commands ./commands
COPY retwitch_getter.py retwitch_sender.py retwitch_worker.py ./

# ---------- Stage 2: runtime — minimal image, no uv, no build tools ----------
FROM python:3.13-slim AS runtime

ENV PYTHONUNBUFFERED=1 \
    PATH="/app/.venv/bin:$PATH" \
    FILE_LOG=

WORKDIR /app

COPY --from=builder /app/.venv /app/.venv
COPY --from=builder /app/retwitch /app/retwitch
COPY --from=builder /app/commander /app/commander
COPY --from=builder /app/commands /app/commands
COPY --from=builder /app/retwitch_getter.py /app/retwitch_sender.py /app/retwitch_worker.py ./

USER 1000:1000

CMD ["python", "retwitch_worker.py"]
