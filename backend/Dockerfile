# syntax=docker/dockerfile:1

FROM golang:1.26-alpine AS builder

WORKDIR /src

COPY go.mod go.sum ./
RUN go mod download

COPY . .
RUN CGO_ENABLED=0 GOOS=linux go build -trimpath -ldflags="-s -w" -o /out/kumo-server ./cmd/server

FROM alpine:3.21 AS runtime

RUN addgroup -S kumo && adduser -S -G kumo kumo
WORKDIR /app

COPY --from=builder /out/kumo-server /app/kumo-server

USER kumo
EXPOSE 47821

HEALTHCHECK --interval=10s --timeout=3s --start-period=5s --retries=3 \
  CMD wget -qO- http://127.0.0.1:47821/health || exit 1

ENTRYPOINT ["/app/kumo-server"]
