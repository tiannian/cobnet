mod protocol;

use dns::DnsService;
use serviceless::{Context, Service, ServiceAddress, service};
use std::{io, net::SocketAddr, sync::Arc};
use tokio::{net::UdpSocket, sync::Notify, task::JoinSet};

#[derive(
    Clone, Debug, Default, PartialEq, Eq, clap::Args, serde::Serialize, serde::Deserialize,
)]
pub struct ListenerConfig {
    /// UDP DNS bind address (default 127.0.0.1:5353).
    #[arg(long, env = "DNS_LISTEN")]
    pub dns_listen: Option<SocketAddr>,
}

pub struct ListenerService {
    socket: Arc<UdpSocket>,
    dns: ServiceAddress<DnsService>,
    shutdown: Arc<Notify>,
}

impl ListenerService {
    pub async fn new(config: ListenerConfig, dns: ServiceAddress<DnsService>) -> io::Result<Self> {
        let addr = config
            .dns_listen
            .unwrap_or_else(|| ([127, 0, 0, 1], 5353).into());
        Ok(Self {
            socket: Arc::new(UdpSocket::bind(addr).await?),
            dns,
            shutdown: Arc::new(Notify::new()),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }
}

#[service(name = "listener")]
impl Service for ListenerService {
    async fn started(&mut self, ctx: &mut Context<Self>) {
        let socket = self.socket.clone();
        let dns = self.dns.clone();
        let shutdown = self.shutdown.clone();
        let address = ctx.addr();
        ctx.spawn(async move {
            tokio::select! {
                _ = shutdown.notified() => {}
                Err(err) = receive(socket, dns) => {
                    eprintln!("UDP receive failed: {err}");
                    address.close_service();
                }
            }
        });
    }

    async fn stopped(&mut self, _: &mut Context<Self>) {
        self.shutdown.notify_one();
    }
}

async fn receive(socket: Arc<UdpSocket>, dns: ServiceAddress<DnsService>) -> io::Result<()> {
    const MAX_IN_FLIGHT: usize = 128;
    let mut tasks = JoinSet::new();
    let mut buf = vec![0; 65535];
    loop {
        tokio::select! {
            _ = tasks.join_next(), if !tasks.is_empty() => {}
            packet = socket.recv_from(&mut buf), if tasks.len() < MAX_IN_FLIGHT => {
                let (len, peer) = packet?;
                let Some(request) = protocol::parse(&buf[..len]) else { continue };
                let socket = socket.clone();
                let dns = dns.clone();
                tasks.spawn(async move {
                    if let Some(bytes) = protocol::respond(request, &dns).await {
                        // A failed reply to one peer must not stop the listener.
                        let _ = socket.send_to(&bytes, peer).await;
                    }
                });
            }
        }
    }
}
