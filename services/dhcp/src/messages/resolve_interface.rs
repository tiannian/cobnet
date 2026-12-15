use super::{ClientInterface, DhcpError, DhcpResult, InterfaceId};
use crate::DHCPService;
use async_trait::async_trait;
use serviceless::{Context, Handler, Message};
use std::collections::HashMap;
use uuid::Uuid;

/// Resolve known identifiers or register a new interface in this service instance.
/// Supply a shared identifier to associate IPv4 and IPv6 observations.
#[derive(Clone, Debug, Message)]
#[message(result = DhcpResult<InterfaceId>)]
pub struct ResolveInterface {
    pub interface: ClientInterface,
}

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Mac([u8; 6]),
    ClientId(Vec<u8>),
    Association(Vec<u8>, u32),
}

#[derive(Default)]
pub(crate) struct InterfaceRegistry {
    aliases: HashMap<Key, InterfaceId>,
    by_id: HashMap<InterfaceId, ClientInterface>,
}

impl InterfaceRegistry {
    pub(super) fn get(&self, id: InterfaceId) -> Option<&ClientInterface> {
        self.by_id.get(&id)
    }

    fn resolve(&mut self, interface: ClientInterface) -> DhcpResult<InterfaceId> {
        let keys = [
            interface.mac.map(Key::Mac),
            interface
                .client_id
                .filter(|id| !id.is_empty())
                .map(Key::ClientId),
            interface
                .duid
                .filter(|id| !id.is_empty())
                .zip(interface.iaid)
                .map(|(duid, iaid)| Key::Association(duid, iaid)),
        ];
        if keys.iter().all(Option::is_none) {
            return Err(DhcpError::InvalidInterface);
        }

        // Check all known aliases before adding any new ones.
        let mut matches = keys
            .iter()
            .flatten()
            .filter_map(|key| self.aliases.get(key).copied());
        let id = matches
            .next()
            .unwrap_or_else(|| InterfaceId(Uuid::new_v4()));
        if matches.any(|other| other != id) {
            return Err(DhcpError::InterfaceConflict);
        }
        let stored = self.by_id.entry(id).or_default();
        for key in keys.into_iter().flatten() {
            match &key {
                Key::Mac(mac) => stored.mac = Some(*mac),
                Key::ClientId(client_id) => stored.client_id = Some(client_id.clone()),
                Key::Association(duid, iaid) => {
                    stored.duid = Some(duid.clone());
                    stored.iaid = Some(*iaid);
                }
            }
            self.aliases.insert(key, id);
        }
        Ok(id)
    }
}

#[async_trait]
impl Handler<ResolveInterface> for DHCPService {
    async fn handle(
        &mut self,
        message: ResolveInterface,
        _ctx: &mut Context<Self>,
    ) -> DhcpResult<InterfaceId> {
        self.interfaces.resolve(message.interface)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_id_across_protocols_and_distinguishes_associations() {
        let mut registry = InterfaceRegistry::default();
        let mut interface = ClientInterface {
            mac: Some([2, 0, 0, 0, 0, 1]),
            client_id: Some(vec![1]),
            ..Default::default()
        };
        let id = registry.resolve(interface.clone()).unwrap();
        interface.mac = None;
        assert_eq!(registry.resolve(interface.clone()).unwrap(), id);
        interface.duid = Some(vec![2]);
        interface.iaid = Some(1);
        assert_eq!(registry.resolve(interface.clone()).unwrap(), id);
        interface.client_id = None;
        assert_eq!(registry.resolve(interface.clone()).unwrap(), id);
        let stored = registry.get(id).unwrap();
        assert_eq!(stored.mac, Some([2, 0, 0, 0, 0, 1]));
        assert_eq!(stored.client_id, Some(vec![1]));
        assert_eq!(stored.duid, Some(vec![2]));
        assert_eq!(stored.iaid, Some(1));
        interface.iaid = Some(2);
        assert_ne!(registry.resolve(interface.clone()).unwrap(), id);
        interface.iaid = None;
        assert!(matches!(
            registry.resolve(interface),
            Err(DhcpError::InvalidInterface)
        ));
    }

    #[test]
    fn conflicts_do_not_register_new_aliases() {
        let mut registry = InterfaceRegistry::default();
        let mac = Some([2, 0, 0, 0, 0, 1]);
        let client_id = Some(vec![1]);
        registry
            .resolve(ClientInterface {
                mac,
                ..Default::default()
            })
            .unwrap();
        registry
            .resolve(ClientInterface {
                client_id: client_id.clone(),
                ..Default::default()
            })
            .unwrap();
        let conflict = ClientInterface {
            mac,
            client_id,
            duid: Some(vec![2]),
            iaid: Some(1),
        };
        assert!(matches!(
            registry.resolve(conflict),
            Err(DhcpError::InterfaceConflict)
        ));
        assert_eq!(registry.aliases.len(), 2);
    }
}
