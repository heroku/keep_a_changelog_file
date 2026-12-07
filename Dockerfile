FROM rust:1.99-alpine AS builder
WORKDIR /app
COPY . .
RUN cargo install --locked --path action --root /usr/local

FROM alpine:3.25
# git is used to read the changelogs from the pull request's base branch
RUN apk add --no-cache git
COPY --from=builder /usr/local/bin/action /usr/local/bin/changelog-action
ENTRYPOINT ["/usr/local/bin/changelog-action"]
