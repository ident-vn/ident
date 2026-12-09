# ident.vn

**ident.vn** tells you your public IP address. Ask it from a terminal and you get one line of plain text. Open it in a browser and you get a page with your IPv4 and IPv6 addresses, connection details and browser data.

```console
$ curl ident.vn
2001:db8:85a3::8a2e:370:7334

$ curl 4.ident.vn
203.0.113.42

$ curl 6.ident.vn
2001:db8:85a3::8a2e:370:7334
```

It is a single small Rust binary (about 1.6 MB as a Docker image) with no database and no request logging.

## Features

| Endpoint | Returns |
|---|---|
| `ident.vn` | Your preferred IP: IPv6 if your network has it, otherwise IPv4 |
| `4.ident.vn` | IPv4 only (the hostname has an A record only) |
| `6.ident.vn` | IPv6 only (the hostname has an AAAA record only) |
| `/json` | `{"ip":"…","version":4}` or `6`, on any of the three hostnames |
| `/health` | `ok`, for health checks |

- **Terminals get plain text.** Any client that does not ask for HTML (curl, wget, httpie, PowerShell, scripts) receives `text/plain` with your IP and a newline. Plain HTTP works too, with no redirect, so `curl ident.vn` just works.
- **Browsers get a web page.** Requests that accept `text/html` get the page, and browsers on plain HTTP are redirected to HTTPS. The page:
  - shows your IP in large type; click it to copy it;
  - checks `4.ident.vn` and `6.ident.vn` and labels your network as dual stack, IPv4 only or IPv6 only;
  - shows connection details the server sees (IP version, HTTP and TLS version, `Accept-Language`, `User-Agent`);
  - shows browser data read locally with JavaScript (timezone, screen, viewport, languages, CPU cores, WebGL renderer, ad blocker and more).
- **CORS enabled** on the plain text and JSON responses, so other sites can call the API from the browser.
- **IPv4 and IPv6 handled cleanly.** IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) are reported as IPv4.
- **Safe behind a proxy.** The client IP is read from `X-Real-IP` only when the request comes from a trusted proxy address.

## Running with Docker Compose

The stack uses two public images: `ghcr.io/ident-vn/ident` and `caddy`. Caddy terminates TLS and gets certificates from Let's Encrypt automatically. Everything is in one file, `compose.yaml`.

### 1. DNS

Point the three hostnames at your server:

| Name | Type | Value |
|---|---|---|
| `ident.vn` | A | server IPv4 |
| `ident.vn` | AAAA | server IPv6 |
| `4.ident.vn` | A | server IPv4 |
| `6.ident.vn` | AAAA | server IPv6 |

`4.` must have **no** AAAA record and `6.` must have **no** A record, so that each one can only be reached over its own protocol.

### 2. Server

- Linux with Docker and Docker Compose v2.23 or newer.
- A working public IPv6 address on the host.
- Ports 80 and 443 open for TCP (443 also for UDP if you want HTTP/3), on both IPv4 and IPv6.

Both containers use `network_mode: host`. This is on purpose: it is the simplest reliable way for the app to see real client addresses, including IPv6, without Docker NAT in between. Host networking is not supported by Docker Desktop on macOS or Windows; run it on a Linux server.

### 3. Start

```sh
curl -O https://raw.githubusercontent.com/ident-vn/ident/main/compose.yaml
docker compose up -d
```

To serve a different domain, set `DOMAIN`:

```sh
DOMAIN=example.com docker compose up -d
```

or put `DOMAIN=example.com` in a `.env` file next to `compose.yaml`.

The app listens on `127.0.0.1:9480` and only Caddy talks to it. If that port is taken on your host, pick another one with `IDENT_PORT`:

```sh
IDENT_PORT=9500 docker compose up -d
```

### 4. Check

```sh
curl ident.vn
curl -4 ident.vn
curl -6 ident.vn
curl 4.ident.vn
curl 6.ident.vn
curl https://ident.vn/json
```

### Update

```sh
docker compose pull
docker compose up -d
```

## Configuration

The `ident` binary reads these environment variables:

| Variable | Default | Description |
|---|---|---|
| `LISTEN_ADDR` | `[::]:8080` | Address and port to listen on. `[::]` accepts both IPv4 and IPv6. |
| `DOMAIN` | `ident.vn` | Base domain; the page links to `4.<DOMAIN>` and `6.<DOMAIN>`. |
| `TRUSTED_PROXIES` | `127.0.0.1/8,::1/128` | Comma-separated IPs or CIDRs allowed to set the client IP. |
| `HTTPS_REDIRECT` | `true` | Redirect browsers from HTTP to HTTPS. Terminal clients are never redirected. |

### Using your own reverse proxy

If you already run nginx, Traefik or another proxy, run only the `ident` container. Make sure your proxy:

1. serves the three hostnames over **both HTTP and HTTPS**, without forcing a redirect to HTTPS;
2. replaces (not appends to) these request headers:
   - `X-Real-IP`: the client address (required);
   - `X-Forwarded-Proto`: `http` or `https` (required for the browser redirect);
   - `X-Client-Protocol`: for example `HTTP/2.0` (optional, shown on the page);
   - `X-Client-TLS`: for example `tls1.3` (optional, shown on the page);
3. connects from an address listed in `TRUSTED_PROXIES`.

Example for nginx:

```nginx
location / {
    proxy_pass http://127.0.0.1:8080;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Client-Protocol $server_protocol;
    proxy_set_header X-Client-TLS $ssl_protocol;
}
```

The app can also run without any proxy. Set `LISTEN_ADDR=[::]:80` and it reports the address of the TCP connection directly, over plain HTTP only.

## Development

```sh
cargo run
curl localhost:8080
curl -H "Accept: text/html" localhost:8080

cargo test
cargo clippy --all-targets
```

Build the image locally:

```sh
docker build -t ghcr.io/ident-vn/ident:latest .
```

On every push to `main`, GitHub Actions runs the tests and publishes a multi-arch image (`linux/amd64`, `linux/arm64`) to `ghcr.io/ident-vn/ident:latest`. Tags `v*` also publish versioned images such as `ghcr.io/ident-vn/ident:0.1.0`.

## Project layout

```
src/main.rs        server start-up, graceful shutdown, `ident healthcheck`
src/config.rs      environment configuration, CIDR matching
src/client.rs      client IP resolution and browser detection
src/handlers.rs    HTTP handlers for /, /json, /health
src/page.rs        HTML rendering with escaping
templates/         the web page
compose.yaml       production stack: ident + Caddy
Dockerfile         static musl build on a scratch image
```

## License

[MIT](LICENSE)
