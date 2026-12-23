# syntax=docker/dockerfile:1.7

FROM node:22-bookworm-slim AS build
WORKDIR /app

COPY package.json package-lock.json* .npmrc ./
RUN --mount=type=secret,id=npm_token \
    NODE_AUTH_TOKEN="$(cat /run/secrets/npm_token)" \
    sh -c 'if [ -f package-lock.json ]; then npm ci --no-audit --no-fund; else npm install --no-audit --no-fund; fi'

COPY tsconfig.json tsconfig.build.json ./
COPY src ./src
RUN npm run build && npm prune --omit=dev --no-audit --no-fund

FROM node:22-bookworm-slim AS runtime
ENV NODE_ENV=production
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends poppler-utils curl ca-certificates ripgrep file \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd --gid 10001 agent \
    && useradd --uid 10001 --gid agent --create-home --shell /usr/sbin/nologin agent \
    && npm install -g firecrawl-cli@1.30.0 --no-audit --no-fund \
    && mv /usr/local/bin/firecrawl /usr/local/lib/firecrawl-real \
    && printf '%s\n' \
        '#!/bin/sh' \
        'case "$1" in' \
        '  search|scrape|status|doctor|--status|--version|-V|help|-h|--help|"")' \
        '    exec /usr/local/lib/firecrawl-real "$@" ;;' \
        '  *)' \
        '    echo "Firecrawl command disabled in Agent Homebase; only search, scrape, status, and doctor are enabled. Use local pdftotext for PDFs." >&2' \
        '    exit 2 ;;' \
        'esac' \
        > /usr/local/bin/firecrawl \
    && chmod +x /usr/local/bin/firecrawl

COPY --from=build --chown=agent:agent /app/node_modules ./node_modules
COPY --from=build --chown=agent:agent /app/dist ./dist
COPY --from=build --chown=agent:agent /app/package.json ./package.json
COPY --chown=agent:agent telegram /opt/homebase/telegram

USER 10001:10001
WORKDIR /workspace

ENTRYPOINT ["node", "/app/dist/main.js"]
CMD ["run"]
