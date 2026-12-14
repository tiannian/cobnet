use dns::{DnsConfig, DnsRecord, DnsService, RecordClass, RecordType, SetRecord};
use hickory_proto::{
    op::{Message, MessageType, OpCode, Query, ResponseCode},
    rr::{Name, RData, rdata::A},
};
use listener::{ListenerConfig, ListenerService};
use serviceless::Context;
use tokio::{
    net::UdpSocket,
    time::{Duration, timeout},
};

async fn exchange(client: &UdpSocket, msg: &Message) -> Message {
    client.send(&msg.to_vec().unwrap()).await.unwrap();
    let mut buf = [0; 1500];
    let len = timeout(Duration::from_secs(2), client.recv(&mut buf))
        .await
        .unwrap()
        .unwrap();
    Message::from_vec(&buf[..len]).unwrap()
}

#[tokio::test]
async fn serves_dns_and_releases_udp_port() {
    let dir = tempfile::tempdir().unwrap();
    let dns = DnsService::new(DnsConfig {
        record_database: Some(dir.path().join("dns.redb")),
        ..Default::default()
    })
    .await
    .unwrap();
    let (addr, run) = Context::new(&dns).run(dns);
    let dns_task = tokio::spawn(run);
    let name = "test.example.";
    let mut txt = vec![255];
    txt.extend([b'x'; 255]);
    for (record_type, data) in [
        (RecordType::A, vec![192, 0, 2, 1]),
        (RecordType::TXT, txt.repeat(2)),
    ] {
        addr.call(SetRecord {
            record: DnsRecord {
                name: name.into(),
                record_type,
                class: RecordClass::IN,
                ttl: 60,
                data: data.into(),
            },
        })
        .await
        .unwrap()
        .unwrap();
    }
    let listener = ListenerService::new(
        ListenerConfig {
            dns_listen: Some("127.0.0.1:0".parse().unwrap()),
        },
        addr.clone(),
    )
    .await
    .unwrap();
    let bind = listener.local_addr().unwrap();
    let (control, run) = Context::new(&listener).run(listener);
    let task = tokio::spawn(run);
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    client.connect(bind).await.unwrap();
    client.send(&[1, 2, 3]).await.unwrap();
    client
        .send(&Message::response(9, OpCode::Query).to_vec().unwrap())
        .await
        .unwrap();
    let mut msg = Message::new(42, MessageType::Query, OpCode::Query);
    assert_eq!(
        exchange(&client, &msg).await.metadata.response_code,
        ResponseCode::FormErr
    );
    msg.metadata.recursion_desired = true;
    msg.add_query(Query::query(
        Name::from_ascii(name).unwrap(),
        hickory_proto::rr::RecordType::A,
    ));
    let reply = exchange(&client, &msg).await;
    assert_eq!(reply.metadata.id, 42);
    assert_eq!(reply.metadata.message_type, MessageType::Response);
    assert!(reply.metadata.recursion_desired);
    assert_eq!(reply.queries, msg.queries);
    assert_eq!(reply.answers[0].data, RData::A(A::new(192, 0, 2, 1)));
    assert_eq!(reply.answers[0].ttl, 60);
    msg.queries[0].query_type = hickory_proto::rr::RecordType::TXT;
    assert!(exchange(&client, &msg).await.metadata.truncation);
    let mut edns = hickory_proto::op::Edns::new();
    edns.set_max_payload(1232);
    msg.set_edns(edns);
    let full = exchange(&client, &msg).await;
    assert!(!full.metadata.truncation);
    assert_eq!(full.answers.len(), 1);
    addr.close_service();
    dns_task.await.unwrap();
    assert_eq!(
        exchange(&client, &msg).await.metadata.response_code,
        ResponseCode::ServFail
    );
    control.close_service();
    timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    UdpSocket::bind(bind).await.unwrap();
}

#[tokio::test]
async fn distinguishes_nxdomain_from_nodata_over_udp() {
    let dir = tempfile::tempdir().unwrap();
    let upstream = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let dns = DnsService::new(DnsConfig {
        record_database: Some(dir.path().join("dns.redb")),
        upstream_dns_servers: Some(vec![dns::UpstreamDnsServer::Udp(
            upstream.local_addr().unwrap(),
        )]),
        ..Default::default()
    })
    .await
    .unwrap();
    let (addr, run_dns) = Context::new(&dns).run(dns);
    let listener = ListenerService::new(
        ListenerConfig {
            dns_listen: Some("127.0.0.1:0".parse().unwrap()),
        },
        addr,
    )
    .await
    .unwrap();
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    client
        .connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let (_, run_listener) = Context::new(&listener).run(listener);
    let mut msg = Message::new(123, MessageType::Query, OpCode::Query);
    msg.add_query(Query::query(
        Name::from_ascii("lookup.example.").unwrap(),
        hickory_proto::rr::RecordType::A,
    ));
    let check = async {
        for code in [ResponseCode::NXDomain, ResponseCode::NoError] {
            let (reply, ()) = tokio::join!(exchange(&client, &msg), async {
                let mut buf = [0; 1500];
                let (len, peer) = upstream.recv_from(&mut buf).await.unwrap();
                let mut response = Message::from_vec(&buf[..len]).unwrap().into_response();
                response.metadata.response_code = code;
                upstream
                    .send_to(&response.to_vec().unwrap(), peer)
                    .await
                    .unwrap();
            });
            assert_eq!(reply.metadata.response_code, code);
            assert_eq!(reply.metadata.id, msg.metadata.id);
            assert_eq!(reply.queries, msg.queries);
            assert!(reply.answers.is_empty());
        }
    };
    tokio::select! {
        result = timeout(Duration::from_secs(5), check) => result.unwrap(),
        _ = run_dns => panic!("DNS service stopped"),
        _ = run_listener => panic!("listener stopped"),
    }
}
