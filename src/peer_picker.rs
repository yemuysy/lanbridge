//! An advertisement is an address, never a pairing credential.
use crate::{nearby, networks, Network, Result};
use serde::Serialize;
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const LIFETIME: Duration = Duration::from_secs(30);
const STALE: &str = "peerExpired";

#[derive(Serialize)]
pub struct Discovery {
    batch: u32,
    urls: Vec<String>,
}

struct Results {
    network: Network,
    addresses: Vec<SocketAddrV4>,
    at: Instant,
}

#[derive(Default)]
struct List {
    batch: u32,
    results: Option<Results>,
}

#[derive(Default, Clone)]
pub struct PeerPicker(Arc<Mutex<List>>);

impl List {
    fn start(&mut self) -> Result<u32> {
        self.results = None;
        self.batch = self.batch.checked_add(1).ok_or(STALE)?;
        Ok(self.batch)
    }
    fn finish(
        &mut self,
        batch: u32,
        network: Network,
        urls: Vec<String>,
        at: Instant,
    ) -> Result<Discovery> {
        if self.batch != batch {
            return Err(STALE);
        }
        let mut addresses = Vec::new();
        for url in urls.into_iter().take(32) {
            // Keep numeric endpoints only. Never pass a URL from the WebView to the OS.
            let Some(address) = url
                .strip_prefix("https://")
                .and_then(|s| s.parse::<SocketAddrV4>().ok())
            else {
                continue;
            };
            let ip = *address.ip();
            if network.accepts(ip) && address.port() >= 1024 && !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        let urls = addresses.iter().map(|a| format!("https://{a}")).collect();
        self.results = Some(Results {
            network,
            addresses,
            at,
        });
        Ok(Discovery { batch, urls })
    }
    fn take(
        &mut self,
        batch: u32,
        index: usize,
        available: &[Network],
        now: Instant,
    ) -> Result<String> {
        if self.batch != batch {
            return Err(STALE);
        }
        let latest = self.results.take().ok_or(STALE)?;
        let net = latest.network;
        let address = latest.addresses.get(index).ok_or(STALE)?;
        if !now
            .checked_duration_since(latest.at)
            .is_some_and(|age| age < LIFETIME)
            || !net.unambiguous(*address.ip(), available)
        {
            return Err(STALE);
        }
        Ok(format!("https://{address}"))
    }
}

impl PeerPicker {
    pub async fn scan(&self, ip: Ipv4Addr) -> Result<Discovery> {
        let batch = self.0.lock().map_err(|_| STALE)?.start()?;
        let (network, urls) = nearby::scan(ip).await?;
        self.0
            .lock()
            .map_err(|_| STALE)?
            .finish(batch, network, urls, Instant::now())
    }
    pub fn select(&self, batch: u32, index: usize) -> Result<String> {
        let available = networks().unwrap_or_default();
        self.0
            .lock()
            .map_err(|_| STALE)?
            .take(batch, index, &available, Instant::now())
    }
    pub fn discard(&self, batch: u32) {
        if let Ok(mut list) = self.0.lock() {
            if batch == list.batch {
                list.results = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn network() -> Network {
        Network {
            ip: Ipv4Addr::new(192, 168, 2, 3),
            mask: Ipv4Addr::new(255, 255, 255, 0),
            name: "Wi-Fi".into(),
            interface: Some(4),
        }
    }
    fn results(list: &mut List, now: Instant) -> Discovery {
        let batch = list.start().unwrap();
        list.finish(
            batch,
            network(),
            vec![
                "https://192.168.2.5:4500".into(),
                "https://192.168.2.7:8400".into(),
            ],
            now,
        )
        .unwrap()
    }
    #[test]
    fn numeric_origin_only_and_single_use() {
        let mut list = List::default();
        let batch = list.start().unwrap();
        let now = Instant::now();
        let input = [
            "https://192.168.2.5:4500",
            "https://192.168.2.5:4500",
            "https://192.168.2.3:1234",
            "https://192.168.2.8:4500/#123456",
            "https://192.168.2.7:80",
            "https://example.org:3000",
            "http://192.168.2.7:4500",
            "https://192.168.1.7:4500",
            "https://127.0.0.1:3100",
            "https://192.168.2.7:8400",
        ];
        let found = list
            .finish(batch, network(), input.map(str::to_owned).into(), now)
            .unwrap();
        assert_eq!(
            found.urls,
            ["https://192.168.2.5:4500", "https://192.168.2.7:8400"]
        );
        assert_eq!(
            list.take(batch, 1, &[network()], now).unwrap(),
            found.urls[1]
        );
        assert_eq!(list.take(batch, 0, &[network()], now), Err(STALE));
    }
    #[test]
    fn reject_expired_changed_or_missing_interface_and_bad_index() {
        let mut list = List::default();
        let now = Instant::now();
        let mut n = network();
        n.name = "Ethernet".into();
        let mut m = network();
        m.mask = Ipv4Addr::new(255, 255, 0, 0);
        let mut another = network();
        another.ip = Ipv4Addr::new(192, 168, 2, 4);
        for available in [vec![], vec![n], vec![m], vec![another]] {
            let batch = results(&mut list, now).batch;
            assert_eq!(list.take(batch, 0, &available, now), Err(STALE));
        }
        let batch = results(&mut list, now).batch;
        assert_eq!(
            list.take(batch, 0, &[network()], now + LIFETIME),
            Err(STALE)
        );
        let batch = results(&mut list, now).batch;
        assert_eq!(list.take(batch, 2, &[network()], now), Err(STALE));
    }
    #[test]
    fn one_bounded_batch_only() {
        let mut list = List::default();
        let batch = list.start().unwrap();
        let at = Instant::now();
        let many = (1..=64)
            .map(|i| format!("https://192.168.2.5:{}", 5000 + i))
            .collect();
        let found = list.finish(batch, network(), many, at).unwrap();
        assert_eq!(found.urls.len(), 32);
        assert_eq!(
            list.take(batch, 31, &[network()], at).unwrap(),
            found.urls[31]
        );
    }
    #[test]
    fn reject_reordered_scans_and_late_cleanup() {
        let picker = PeerPicker::default();
        let mut list = picker.0.lock().unwrap();
        let now = Instant::now();
        let old = list.start().unwrap();
        let fresh = results(&mut list, now).batch;
        assert!(list.finish(old, network(), vec![], now).is_err());
        assert_eq!(list.take(old, 0, &[network()], now), Err(STALE));
        drop(list);
        picker.discard(old);
        let mut list = picker.0.lock().unwrap();
        assert!(list.take(fresh, 0, &[network()], now).is_ok());
        let batch = results(&mut list, now).batch;
        drop(list);
        picker.discard(batch);
        assert_eq!(
            picker.0.lock().unwrap().take(batch, 0, &[network()], now),
            Err(STALE)
        );
    }
    #[test]
    fn unusable_addresses_never_reach_the_picker() {
        let mut list = List::default();
        let batch = list.start().unwrap();
        let rows = [
            "192.168.2.0:2050",
            "192.168.2.255:2060",
            "192.168.2.5:0",
            "192.168.2.5:65536",
            "192.168.2.6:5533/",
            "192.168.2.6:5533?pin=sample",
            "192.168.2.6:5533#sample",
            "user@192.168.2.6:5533",
            "[::1]:5533",
            "192.168.2.7:5533\n",
            "192.168.2.6:5533\0",
            "192.168.2.6:5533 --extra",
            "192.168.2.9:65535",
        ];
        let found = list
            .finish(
                batch,
                network(),
                rows.into_iter().map(|x| format!("https://{x}")).collect(),
                Instant::now(),
            )
            .unwrap();
        assert_eq!(
            serde_json::to_value(&found).unwrap(),
            serde_json::json!({"batch":1,"urls":["https://192.168.2.9:65535"]})
        );
    }
    #[test]
    fn renewed_indices_local_aliases_and_multiple_routes_require_rescanning() {
        let mut list = List::default();
        let now = Instant::now();
        let mut n = network();
        n.interface = Some(5);
        let mut down = network();
        down.interface = None;
        let mut alias = network();
        alias.ip = Ipv4Addr::new(192, 168, 2, 5);
        let mut other = n.clone();
        other.ip = Ipv4Addr::new(192, 168, 2, 11);
        for available in [
            vec![n],
            vec![down],
            vec![network(), alias],
            vec![network(), other],
        ] {
            let id = results(&mut list, now).batch;
            assert_eq!(list.take(id, 0, &available, now), Err(STALE));
            assert_eq!(list.take(id, 0, &[network()], now), Err(STALE));
        }
    }
    #[test]
    fn exact_deadline_and_batch_exhaustion() {
        let mut list = List::default();
        let now = Instant::now();
        let batch = results(&mut list, now).batch;
        assert!(list
            .take(
                batch,
                0,
                &[network()],
                now + LIFETIME - Duration::from_millis(1)
            )
            .is_ok());
        let batch = results(&mut list, now).batch;
        assert_eq!(
            list.take(batch, 0, &[network()], now + LIFETIME),
            Err(STALE)
        );
        let batch = results(&mut list, now + Duration::from_millis(1)).batch;
        assert_eq!(list.take(batch, 0, &[network()], now), Err(STALE));
        list.batch = u32::MAX;
        assert_eq!(list.start(), Err(STALE));
        assert!(list.results.is_none());
    }
}
