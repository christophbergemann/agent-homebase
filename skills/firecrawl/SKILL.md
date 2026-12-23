---
name: firecrawl
description: Discover web sources with Firecrawl search, scrape selected pages, and parse PDFs locally.
---

# Firecrawl search and scrape

Firecrawl is enabled for **search and scrape only**. Do not use `firecrawl parse`, `crawl`,
`map`, `interact`, `agent`, `monitor`, `batch-scrape`, or `research`: those are expensive and are
not needed here.

The `firecrawl` CLI is already installed. If `FIRECRAWL_API_KEY` is configured it is used
automatically; if not, `search` and `scrape` use the rate-limited keyless free tier. Do not run
`firecrawl init`, `firecrawl login`, `firecrawl config`, or reinstall the CLI. Do not print or
store the API key.

Keep working files under `/workspace/.firecrawl/`.

## Search first

```bash
firecrawl search "your query" --limit 5 --json -o .firecrawl/search.json
```

Search results give you URLs and snippets. Do not add `--scrape` for broad discovery; scrape
only the specific URLs that matter so you keep credit use under control.

## Scrape selected pages

```bash
firecrawl scrape "https://example.com/page" -f markdown -o .firecrawl/page.md
```

Ask a question about a specific page:

```bash
firecrawl scrape "https://example.com/page" -Q "What are the key facts?" -o .firecrawl/answer.md
```

Useful formats include `markdown`, `html`, `links`, `images`, and `summary`. Prefer markdown for
reading and citing. Do not crawl a whole site when a few scrapes will answer the question.

## Parse PDFs locally

**Never use `firecrawl parse` for PDFs.** Use the local `pdftotext` command, which is installed
in the image:

```bash
pdftotext -layout ./document.pdf .firecrawl/document.txt
```

For a public PDF URL, download it first and then parse it locally:

```bash
curl -L --fail --silent --show-error "https://example.com/document.pdf" -o .firecrawl/document.pdf
pdftotext -layout .firecrawl/document.pdf .firecrawl/document.txt
```

For a long PDF, extract a page range first:

```bash
pdftotext -f 1 -l 20 -layout .firecrawl/document.pdf .firecrawl/document-p1-20.txt
```

If `pdftotext` returns empty text, the PDF is probably scanned images; report that limitation
instead of switching to an expensive Firecrawl parse.

## Store evidence

- Save search results, scraped pages, and extracted text under `/workspace/.firecrawl/`.
- Cite source URLs in the report or page copy.
- The final site is sandboxed and cannot call `fetch`/XHR, so embed the data you retrieved.
- Never put API keys, cookies, or private credentials in the site.
