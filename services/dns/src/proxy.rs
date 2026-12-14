use crate::UpstreamConfigError;
use hickory_resolver::net::runtime::{
    RuntimeProvider, TokioRuntimeProvider, iocompat::AsyncIoTokioAsStd,
};
use std::{env, io, net::SocketAddr, pin::Pin, sync::Arc, time::Duration};
use tokio::{net::TcpStream, time::timeout};
use tokio_socks::tcp::Socks5Stream;

#[derive(Clone, Debug)]
pub(crate) enum Proxy {
    Http(String, u16),
    Socks5(String, u16),
    Direct,
}

impl std::str::FromStr for Proxy {
    type Err = UpstreamConfigError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        use UpstreamConfigError::InvalidProxy;
        if value == "direct" {
            return Ok(Self::Direct);
        }
        let (scheme, address) = value.split_once("://").ok_or(InvalidProxy)?;
        let authority = address
            .strip_suffix('/')
            .unwrap_or(address)
            .parse::<http::uri::Authority>()
            .map_err(|_| InvalidProxy)?;
        let host = authority.host().trim_matches(['[', ']']);
        if host.is_empty() || address.contains('@') {
            return Err(InvalidProxy);
        }
        let port = authority
            .port_u16()
            .filter(|p| *p != 0)
            .ok_or(InvalidProxy)?;
        match scheme {
            "http" => Ok(Self::Http(host.into(), port)),
            "socks5" => Ok(Self::Socks5(host.into(), port)),
            _ => Err(InvalidProxy),
        }
    }
}

fn bypass(host: &str, port: u16, list: &str) -> bool {
    let host = host.to_ascii_lowercase();
    list.split(',').any(|item| {
        let item = item.trim();
        if item == "*" {
            return true;
        }
        let Ok(addr) = item.parse::<http::uri::Authority>() else {
            return false;
        };
        if addr.port_u16().is_some_and(|p| p != port) {
            return false;
        }
        let suffix = addr
            .host()
            .trim_matches(['[', ']'])
            .trim_start_matches('.')
            .to_ascii_lowercase();
        host == suffix
            || host
                .strip_suffix(&suffix)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

impl Proxy {
    pub fn for_https(host: &str, port: u16) -> Result<Self, UpstreamConfigError> {
        let skip = env::var("NO_PROXY")
            .or_else(|_| env::var("no_proxy"))
            .unwrap_or_default();
        if bypass(host, port, &skip) {
            return Ok(Self::Direct);
        }
        match env::var("HTTPS_PROXY").or_else(|_| env::var("https_proxy")) {
            Ok(value) if !value.is_empty() => value.parse(),
            _ => Ok(Self::Direct),
        }
    }

    async fn tunnel(&self, target: &str, port: u16) -> io::Result<TcpStream> {
        let stream = match self {
            Self::Http(host, proxy_port) => {
                let mut stream = TcpStream::connect((host.as_str(), *proxy_port)).await?;
                let authority = if target.contains(':') {
                    format!("[{target}]")
                } else {
                    target.to_owned()
                };
                async_http_proxy::http_connect_tokio(&mut stream, &authority, port)
                    .await
                    .map_err(io::Error::other)?;
                stream
            }
            Self::Socks5(host, proxy_port) => {
                Socks5Stream::connect((host.as_str(), *proxy_port), (target, port))
                    .await
                    .map_err(io::Error::other)?
                    .into_inner()
            }
            Self::Direct => unreachable!("direct connections use the Tokio runtime"),
        };
        stream.set_nodelay(true)?;
        Ok(stream)
    }
}

// One provider per upstream: connect_tcp receives only the address, not the
// original hostname or protocol. Keep those routing decisions outside Hickory.
#[derive(Clone, Default)]
pub(crate) struct Provider {
    inner: TokioRuntimeProvider,
    tunnel: Option<Arc<(Proxy, String)>>,
}

impl Provider {
    pub fn new(proxy: Proxy, target: String) -> Self {
        let tunnel = match proxy {
            Proxy::Direct => None,
            proxy => Some(Arc::new((proxy, target))),
        };
        Self {
            tunnel,
            ..Default::default()
        }
    }
}

impl RuntimeProvider for Provider {
    type Handle = <TokioRuntimeProvider as RuntimeProvider>::Handle;
    type Timer = <TokioRuntimeProvider as RuntimeProvider>::Timer;
    type Tcp = <TokioRuntimeProvider as RuntimeProvider>::Tcp;
    type Udp = <TokioRuntimeProvider as RuntimeProvider>::Udp;

    fn create_handle(&self) -> Self::Handle {
        self.inner.create_handle()
    }

    fn bind_udp(
        &self,
        local: SocketAddr,
        server: SocketAddr,
    ) -> Pin<Box<dyn Future<Output = io::Result<Self::Udp>> + Send>> {
        self.inner.bind_udp(local, server)
    }

    fn connect_tcp(
        &self,
        server: SocketAddr,
        bind: Option<SocketAddr>,
        wait: Option<Duration>,
    ) -> Pin<Box<dyn Future<Output = io::Result<Self::Tcp>> + Send>> {
        let Some(route) = self.tunnel.clone() else {
            return self.inner.connect_tcp(server, bind, wait);
        };
        Box::pin(async move {
            let (proxy, host) = route.as_ref();
            let stream = timeout(
                wait.unwrap_or(Duration::from_secs(5)),
                proxy.tunnel(host, server.port()),
            )
            .await??;
            Ok(AsyncIoTokioAsStd(stream))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_endpoints_and_bypass_rules() {
        for invalid in [
            "https://proxy:443",
            "http://user:secret@proxy:8888",
            "socks5://host:0",
            "http://host:123/path",
        ] {
            assert!(invalid.parse::<Proxy>().is_err());
        }
        assert!(
            matches!("socks5://[::1]:1080".parse(), Ok(Proxy::Socks5(host,1080)) if host == "::1")
        );
        assert!(bypass(
            "dns.example.org",
            443,
            "localhost, .Example.org:443"
        ));
        assert!(!bypass("dns.example.org", 8443, "example.org:443"));
        assert!(!bypass("notexample.org", 443, "example.org"));
        assert!(bypass("::1", 443, "[::1]"));
        assert!(bypass("example.org", 443, "*"));
    }

    #[tokio::test]
    async fn rejected_connect_is_not_a_tunnel() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy: Proxy = format!("http://{}", listener.local_addr().unwrap())
            .parse()
            .unwrap();
        let (result, ()) = tokio::join!(proxy.tunnel("dns.invalid", 443), async {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0; 512];
            assert!(stream.read(&mut buf).await.unwrap() > 0);
            stream
                .write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n")
                .await
                .unwrap();
        });
        assert!(result.is_err());
    }
}
