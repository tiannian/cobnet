use dns::{DnsRecord, DnsService, QueryRecord, QueryResult};
use hickory_proto::{
    op::{Message, MessageType, OpCode, ResponseCode},
    rr::{Name, RData, Record},
    serialize::binary::{BinDecoder, Restrict},
};
use serviceless::ServiceAddress;

pub fn parse(bytes: &[u8]) -> Option<Message> {
    let message = Message::from_vec(bytes).ok()?;
    (message.metadata.message_type == MessageType::Query).then_some(message)
}

fn decode(record: DnsRecord) -> Option<Record> {
    let len = u16::try_from(record.data.len()).ok()?;
    let data = RData::read(
        &mut BinDecoder::new(&record.data),
        u16::from(record.record_type).into(),
        Restrict::new(len),
    )
    .ok()?;
    let mut answer = Record::from_rdata(Name::from_ascii(record.name).ok()?, record.ttl, data);
    answer.dns_class = u16::from(record.class).into();
    Some(answer)
}

pub async fn respond(request: Message, dns: &ServiceAddress<DnsService>) -> Option<Vec<u8>> {
    let limit = usize::from(request.max_payload().clamp(512, 1232));
    let header = request.metadata;
    let mut reply = Message::response(header.id, header.op_code);
    if request.edns.is_some() {
        reply.set_edns(hickory_proto::op::Edns::new().set_max_payload(1232).clone());
    }
    reply.metadata.recursion_desired = header.recursion_desired;
    reply.metadata.recursion_available = true;
    if header.op_code != OpCode::Query {
        reply.metadata.response_code = ResponseCode::NotImp;
    } else if let [question] = request.queries.as_slice() {
        reply.add_query(question.clone());
        let query = QueryRecord {
            name: question.name.to_ascii(),
            record_type: u16::from(question.query_type).into(),
            class: u16::from(question.query_class).into(),
        };
        match dns.call(query).await {
            Ok(Ok(QueryResult::NxDomain)) => reply.metadata.response_code = ResponseCode::NXDomain,
            Ok(Ok(QueryResult::NoData)) => {}
            Ok(Ok(QueryResult::Answer(records))) => {
                match records.into_iter().map(decode).collect::<Option<Vec<_>>>() {
                    Some(answers) => reply.answers = answers,
                    None => reply.metadata.response_code = ResponseCode::ServFail,
                }
            }
            Ok(Err(_)) | Err(_) => reply.metadata.response_code = ResponseCode::ServFail,
        }
    } else {
        reply.metadata.response_code = ResponseCode::FormErr;
    }
    match reply.to_vec() {
        Ok(bytes) if bytes.len() <= limit => Some(bytes),
        _ => reply.truncate().to_vec().ok(),
    }
}
