// An opt-in beacon only. Never probe addresses, return arbitrary URLs, or infer trust.
use super::*;
use std::collections::BTreeSet;
use tokio::net::UdpSocket;

const PORT: u16 = 46739;
const MAGIC: &[u8] = b"LanBridge/1 ";
// Reject multicast, aliases, subnet IDs, broadcast and overly broad or invalid
// masks. A URL is a potential peer, never proof of ownership of that address.
impl Network {
    fn private_host(&self, ip: Ipv4Addr) -> bool {
        let mask = u32::from(self.mask);
        let prefix = mask.leading_ones();
        let minimum = match self.ip.octets()[0] {
            10 => 8,
            172 => 12,
            192 => 16,
            _ => return false,
        };
        let host = u32::from(ip) & !mask;
        self.interface.is_some_and(|i| i != 0)
            && self.ip.is_private()
            && (minimum..=30).contains(&prefix)
            && mask.count_ones() == prefix
            && self.contains(ip)
            && ip.is_private()
            && host != 0
            && host != !mask
    }
    pub(super) fn accepts(&self, ip: Ipv4Addr) -> bool {
        ip != self.ip && self.private_host(self.ip) && self.private_host(ip)
    }
    pub(super) fn unambiguous(&self, ip: Ipv4Addr, available: &[Network]) -> bool {
        self.accepts(ip)
            && available.contains(self)
            && !available.iter().any(|other| {
                other.ip == ip
                    || (other.interface.is_some()
                        && other.interface != self.interface
                        && other.contains(ip))
            })
    }
}

// Configure the receiving interface before binding the discovery port.
// No fallback to a listener accepting datagrams on every interface.
fn receiver(index: std::num::NonZeroU32) -> std::io::Result<socket2::Socket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{
            setsockopt, IPPROTO_IP, IP_ADD_IFLIST, IP_IFLIST, SOCKET_ERROR,
        };
        // IP_ADD_IFLIST takes an interface index in host byte order.
        for (key, value) in [(IP_IFLIST, 1u32), (IP_ADD_IFLIST, index.get())] {
            // SAFETY: socket is live and value is a DWORD valid for this synchronous call.
            let rc = unsafe {
                setsockopt(
                    socket.as_raw_socket() as usize,
                    IPPROTO_IP,
                    key,
                    std::ptr::from_ref(&value).cast(),
                    std::mem::size_of::<u32>() as i32,
                )
            };
            if rc == SOCKET_ERROR {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    socket.bind_device_by_index_v4(Some(index))?;
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    return Err(std::io::ErrorKind::Unsupported.into());
    Ok(socket)
}

fn listener(net: &Network) -> Result<UdpSocket> {
    let index = net
        .interface
        .and_then(std::num::NonZeroU32::new)
        .ok_or("noNetwork")?;
    let socket = receiver(index).map_err(|_| "discoveryFailed")?;
    let addr = std::net::SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT);
    socket
        .set_nonblocking(true)
        .map_err(|_| "discoveryFailed")?;
    socket.bind(&addr.into()).map_err(|_| "discoveryFailed")?;
    UdpSocket::from_std(socket.into()).map_err(|_| "discoveryFailed")
}

fn decode(data: &[u8], source: SocketAddr, net: &Network) -> Option<String> {
    let SocketAddr::V4(addr) = source else {
        return None;
    };
    let ip = *addr.ip();
    if !net.accepts(ip) {
        return None;
    }
    let port = u16::from_be_bytes(data.strip_prefix(MAGIC)?.try_into().ok()?);
    (port >= 1024).then(|| format!("https://{ip}:{port}"))
}

pub async fn discover(ip: Ipv4Addr) -> Result<Vec<String>> {
    scan(ip).await.map(|(_, urls)| urls)
}

pub(super) async fn scan(ip: Ipv4Addr) -> Result<(Network, Vec<String>)> {
    let available = networks()?;
    let net = available
        .iter()
        .find(|n| n.ip == ip && n.private_host(ip))
        .cloned()
        .ok_or("noNetwork")?;
    let sock = listener(&net)?;
    let mut buf = [0; 64];
    let mut urls = BTreeSet::new();
    let end = tokio::time::Instant::now() + Duration::from_secs(3);
    while urls.len() < 32 && tokio::time::Instant::now() < end {
        let Ok(received) = tokio::time::timeout_at(end, sock.recv_from(&mut buf)).await else {
            break;
        };
        let (n, addr) = received.map_err(|_| "discoveryFailed")?;
        if let Some(url) = decode(&buf[..n], addr, &net) {
            let SocketAddr::V4(source) = addr else {
                continue;
            };
            if !net.unambiguous(*source.ip(), &available) {
                continue;
            }
            urls.insert(url);
        }
    }
    if !networks()?.contains(&net) {
        return Err("peerExpired");
    }
    Ok((net, urls.into_iter().collect()))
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
            interface: Some(4),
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
    #[test]
    fn private_subnet_hosts_only() {
        let mut n = Network {
            ip: "172.16.1.2".parse().unwrap(),
            mask: "255.255.254.0".parse().unwrap(),
            name: "lab".into(),
            interface: Some(4),
        };
        for ip in [
            "172.16.0.0",
            "172.16.1.255",
            "172.16.1.2",
            "172.16.2.1",
            "172.15.1.2",
            "127.0.0.1",
            "224.0.0.1",
            "0.0.0.0",
        ] {
            assert!(!n.accepts(ip.parse().unwrap()), "{ip}");
        }
        assert!(n.accepts("172.16.0.255".parse().unwrap()));
        assert!(n.accepts("172.16.1.0".parse().unwrap()));
        for mask in [
            "0.0.0.0",
            "255.0.0.0",
            "255.0.255.0",
            "255.255.255.254",
            "255.255.255.255",
        ] {
            n.mask = mask.parse().unwrap();
            assert!(!n.accepts("172.16.1.3".parse().unwrap()), "{mask}");
        }
    }
    #[test]
    fn duplicate_adapter_addresses_are_ineligible() {
        let a = Network {
            ip: "10.1.2.3".parse().unwrap(),
            mask: "255.255.255.0".parse().unwrap(),
            name: "lab".into(),
            interface: Some(4),
        };
        let mut b = a.clone();
        b.interface = Some(5);
        let mut rows = vec![a.clone(), b, a];
        unique_addresses(&mut rows);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].accepts("10.1.2.4".parse().unwrap()));
    }
    #[test]
    fn no_metadata_or_untrusted_target_in_beacons() {
        let net = Network {
            ip: "10.1.2.3".parse().unwrap(),
            mask: "255.255.255.0".parse().unwrap(),
            name: "lab".into(),
            interface: Some(4),
        };
        let from = "10.1.2.5:4567".parse().unwrap();
        for port in [0u16, 80, 443, 1023, 1024, 65535] {
            let mut data = [MAGIC, &port.to_be_bytes()].concat();
            let expected = (port >= 1024).then(|| format!("https://10.1.2.5:{port}"));
            assert_eq!(decode(&data, from, &net), expected);
            data.extend(b"#private");
            assert!(decode(&data, from, &net).is_none());
        }
        let data = [MAGIC, &8080u16.to_be_bytes()].concat();
        assert!(decode(&data, "[::1]:44321".parse().unwrap(), &net).is_none());
        for len in 0..data.len() {
            assert!(decode(&data[..len], from, &net).is_none());
        }
        assert!(decode(b"LanBridge/2 xx", from, &net).is_none());
    }
    #[test]
    #[ignore = "Local UDP only. Requires an operational loopback interface."]
    fn loopback_adapter_socket() {
        use std::net::{SocketAddrV4, UdpSocket as StdUdp};
        let local = Ipv4Addr::LOCALHOST;
        let nic = if_addrs::get_if_addrs()
            .unwrap()
            .into_iter()
            .find(|n| n.ip() == local && n.is_oper_up())
            .unwrap();
        let idx = std::num::NonZeroU32::new(nic.index.unwrap()).unwrap();
        let sock = receiver(idx).unwrap();
        sock.bind(&SocketAddrV4::new(local, 0).into()).unwrap();
        let listener: StdUdp = sock.into();
        listener
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let target = listener.local_addr().unwrap();
        assert_eq!(target.ip(), local);
        let source = StdUdp::bind((local, 0)).unwrap();
        source.send_to(b"fixture", target).unwrap();
        let mut out = [0; 32];
        let (len, peer) = listener.recv_from(&mut out).unwrap();
        assert_eq!(peer.ip(), local);
        assert_eq!(&out[..len], b"fixture");
    }
}
