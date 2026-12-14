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
