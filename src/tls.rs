use super::*;
use axum::serve::Listener;
use rcgen::{CertificateParams, KeyPair};
use tokio::{net::TcpStream, task::JoinSet};
use tokio_rustls::{
    rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig},
    server::TlsStream,
    TlsAcceptor,
};

type Incoming = (TlsStream<TcpStream>, SocketAddr);

pub struct SecureListener {
    socket: TcpListener,
    tls: TlsAcceptor,
    handshakes: JoinSet<Option<Incoming>>,
    net: Network,
}

impl SecureListener {
    pub fn new(socket: TcpListener, net: Network) -> Result<(Self, Vec<u8>)> {
        let mut params = CertificateParams::new(vec![net.ip.to_string()]).map_err(|_| "tls")?;
        let now = time::OffsetDateTime::now_utc();
        params.not_before = now - time::Duration::minutes(5);
        params.not_after = now + time::Duration::hours(24);
        let key = KeyPair::generate().map_err(|_| "tls")?;
        let cert = params.self_signed(&key).map_err(|_| "tls")?.der().clone();
        let config = ServerConfig::builder_with_provider(
            tokio_rustls::rustls::crypto::ring::default_provider().into(),
        )
        .with_protocol_versions(&[&tokio_rustls::rustls::version::TLS13])
        .map_err(|_| "tls")?
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.clone()],
            PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
        )
        .map_err(|_| "tls")?;
        Ok((
            Self {
                socket,
                tls: TlsAcceptor::from(Arc::new(config)),
                handshakes: JoinSet::new(),
                net,
            },
            cert.to_vec(),
        ))
    }
}

impl Listener for SecureListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;
    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }
    async fn accept(&mut self) -> Incoming {
        loop {
            tokio::select! {
                Some(done)=self.handshakes.join_next(),if !self.handshakes.is_empty()=>{
                    if let Ok(Some(conn))=done{return conn}
                }
                accepted=self.socket.accept(),if self.handshakes.len()<16=>{
                    let Ok((stream,SocketAddr::V4(addr)))=accepted else{
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    };
                    if !self.net.contains(*addr.ip()){continue}
                    let tls=self.tls.clone();
                    self.handshakes.spawn(async move{
                        let conn=tokio::time::timeout(Duration::from_secs(5),tls.accept(stream)).await.ok()?.ok()?;
                        Some((conn,SocketAddr::V4(addr)))
                    });
                }
            }
        }
    }
}
