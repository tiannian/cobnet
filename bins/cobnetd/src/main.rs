use clap::Parser;
use config::Config;
use dns::DnsService;
use listener::ListenerService;
use serviceless::Context;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::parse();
    let dns = DnsService::new(config.dns).await?;
    let (address, run_dns) = Context::new(&dns).run(dns);
    let listener = ListenerService::new(config.listener, address).await?;
    eprintln!("Listening for DNS over UDP on {}", listener.local_addr()?);
    let (_, run_listener) = Context::new(&listener).run(listener);
    tokio::select! {
        () = run_dns => Err("DNS service stopped".into()),
        () = run_listener => Err("listener stopped".into()),
    }
}
