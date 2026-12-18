// An opt-in beacon only. Never probe addresses, return arbitrary URLs, or infer trust.
use super::*;
use std::collections::BTreeSet;
use tokio::net::UdpSocket;

const PORT: u16 = 46739;
const MAGIC: &[u8] = b"LanBridge/1 ";
fn decode(data: &[u8], source: SocketAddr, net: &Network) -> Option<String> {
    let SocketAddr::V4(addr) = source else {
        return None;
    };
    let ip = *addr.ip();
    if !ip.is_private() || ip == net.ip || !net.contains(ip) {
        return None;
    }
    let port = u16::from_be_bytes(data.strip_prefix(MAGIC)?.try_into().ok()?);
    (port >= 1024).then(|| format!("https://{ip}:{port}"))
}

pub async fn discover(ip: Ipv4Addr) -> Result<Vec<String>> {
    let net = networks()?
        .into_iter()
        .find(|n| n.ip == ip && ip.is_private())
        .ok_or("noNetwork")?;
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT))
        .await
        .map_err(|_| "discoveryFailed")?;
    let mut buf = [0; 64];
    let mut urls = BTreeSet::new();
    let end = tokio::time::Instant::now() + Duration::from_secs(3);
    while urls.len() < 32 && tokio::time::Instant::now() < end {
        let Ok(received) = tokio::time::timeout_at(end, sock.recv_from(&mut buf)).await else {
            break;
        };
        let (n, addr) = received.map_err(|_| "discoveryFailed")?;
        if let Some(url) = decode(&buf[..n], addr, &net) {
            urls.insert(url);
        }
    }
    Ok(urls.into_iter().collect())
}

impl Session {
    pub async fn advertise(&self) -> Result<()> {
        let ip = self.net.ip;
        if !ip.is_private() {
            return Err("noNetwork");
        }
        let broadcast = Ipv4Addr::from(u32::from(ip) | !u32::from(self.net.mask));
        if broadcast == ip || self.net.mask.to_bits().count_ones() >= 31 {
            return Err("noNetwork");
        }
        let port = self.host.parse::<SocketAddr>().map_err(|_| "bind")?.port();
        let socket = UdpSocket::bind((ip, 0))
            .await
            .map_err(|_| "discoveryFailed")?;
        socket.set_broadcast(true).map_err(|_| "discoveryFailed")?;
        let packet = [MAGIC, &port.to_be_bytes()].concat();
        socket
            .send_to(&packet, (broadcast, PORT))
            .await
            .map_err(|_| "discoveryFailed")?;
        let s = self.clone();
        let mut quit = s.stop.subscribe();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _=quit.changed()=>break,
                    _=tokio::time::sleep(Duration::from_secs(1))=>{}
                }
                // Stop advertising once a device enters its code. Never include credentials.
                if !s
                    .lock()
                    .is_ok_and(|r| r.peer.is_none() && r.pending.is_none())
                {
                    break;
                }
                if socket.send_to(&packet, (broadcast, PORT)).await.is_err() {
                    break;
                }
            }
        });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_same_subnet_beacons() {
        let net = Network {
            ip: "192.168.1.7".parse().unwrap(),
            mask: "255.255.255.0".parse().unwrap(),
            name: String::new(),
        };
        let data = [MAGIC, &44321u16.to_be_bytes()].concat();
        let src = "192.168.1.8:5000".parse().unwrap();
        assert_eq!(
            decode(&data, src, &net).unwrap(),
            "https://192.168.1.8:44321"
        );
        assert!(decode(&data, "192.168.2.8:5000".parse().unwrap(), &net).is_none());
        assert!(decode(b"LanBridge/1 https://invalid", src, &net).is_none());
        assert!(decode(&data, "192.168.1.7:5000".parse().unwrap(), &net).is_none());
    }
}
