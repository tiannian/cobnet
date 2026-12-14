# cobnet

Initial project repository for cobnet.

## UDP DNS listener

Run `cargo run -p cobnetd` to listen on `127.0.0.1:5353`. Set
`--dns-listen IP:PORT` or `DNS_LISTEN` to change the bind address.
Only bind to a trusted network. The listener has no client access controls.

By default, only local records in `dns.redb` are available. To forward
unmatched queries to a resolver, start the daemon with an upstream configured.

```sh
cargo run -p cobnetd -- --dns-listen 127.0.0.1:5300 --upstream-dns-servers udp://1.1.1.1:53
```

From another terminal, run `dig @127.0.0.1 -p 5300 example.org A`.
The listener accepts single-question UDP queries. Large replies are truncated
at 512 bytes without EDNS or at the advertised limit up to 1232 bytes with EDNS.
There is no TCP listener. Upstream NXDOMAIN responses retain their
response code. A query with no matching records (NODATA) returns NOERROR with
an empty answer section. Without an upstream, local misses also return NODATA.

## Proxying encrypted DNS upstreams

Use `--proxy` (or `DNS_PROXY`, or the `proxy` field in the DNS configuration)
to route DoH and DoT through an unauthenticated HTTP CONNECT or SOCKS5
proxy. Provide a host and port. Plain DNS over UDP and TCP always goes directly
to the configured resolver.

```sh
cargo run -p cobnetd -- --proxy http://127.0.0.1:8080 \
  --upstream-dns-servers https://cloudflare-dns.com/dns-query

cargo run -p cobnetd -- --proxy socks5://127.0.0.1:1080 \
  --upstream-dns-servers 'tls://1.1.1.1:853#cloudflare-dns.com'
```

Without an explicit proxy, DoH uses `HTTPS_PROXY` or `https_proxy` and
respects `NO_PROXY` or `no_proxy` (comma-separated hosts, domain suffixes,
optional ports, or `*`). DoT defaults to direct connections. Use `--proxy direct`
to ignore environment proxies. Explicit proxy settings override bypass rules.
A failed tunnel never falls back to a direct connection to that resolver.

The proxy resolves DoH hostnames. DoT tunnels to the configured IP address
and checks the certificate against the configured server name. All TLS
connections use the operating system's certificate trust store. Proxy hosts
must be reachable and resolvable independently of cobnetd.
