//! Synchronous request/reply over a paired TLS WebSocket. DNS-SD only
//! supplies addresses. The office build pins the host certificate before sending a password.
use aws_lc_rs::pbkdf2;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned,
    pki_types::{CertificateDer, PrivatePkcs8KeyDer},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
    path::Path,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, protocol::WebSocketConfig};
use uuid::Uuid;

const SERVICE: &str = "_matchduck._tcp.local.";
const TIME: Duration = Duration::from_secs(8);
const MAX: usize = 4 * 1024 * 1024;
type Handler = Arc<dyn Fn(String, Value) -> Value + Send + Sync>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn limits() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX))
        .max_frame_size(Some(MAX))
}
fn configure(stream: &TcpStream) -> Result<(), String> {
    stream.set_read_timeout(Some(TIME)).map_err(err)?;
    stream.set_write_timeout(Some(TIME)).map_err(err)?;
    stream.set_nodelay(true).map_err(err)
}
fn credentials(path: &Path) -> Result<Value, String> {
    if path.try_exists().map_err(err)? {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if path.metadata().map_err(err)?.permissions().mode() & 0o077 != 0 {
                return Err("Restrict team credentials to the owner's account (chmod 600)".into());
            }
        }
        return serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err);
    }
    let generated =
        rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).map_err(err)?;
    let v = json!({"certificate":B64.encode(generated.cert.der()),"key":B64.encode(generated.signing_key.serialize_der()),"secret":Uuid::new_v4().simple().to_string()});
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(path).map_err(err)?;
    out.write_all(v.to_string().as_bytes()).map_err(err)?;
    out.sync_all().map_err(err)?;
    Ok(v)
}
fn announce(addr: SocketAddr) -> Result<ServiceDaemon, String> {
    let name = format!("matchduck-{}", &Uuid::new_v4().simple().to_string()[..10]);
    let ip = if addr.ip().is_unspecified() {
        String::new()
    } else {
        addr.ip().to_string()
    };
    let mut info = ServiceInfo::new(
        SERVICE,
        &name,
        &format!("{name}.local."),
        ip.as_str(),
        addr.port(),
        None,
    )
    .map_err(err)?;
    if ip.is_empty() {
        info = info.enable_addr_auto();
    }
    let daemon = ServiceDaemon::new().map_err(err)?;
    daemon.register(info).map_err(err)?;
    Ok(daemon)
}
pub fn discover() -> Result<Vec<String>, String> {
    let daemon = ServiceDaemon::new().map_err(err)?;
    let events = daemon.browse(SERVICE).map_err(err)?;
    let end = Instant::now() + Duration::from_secs(2);
    let mut addresses = vec![];
    while Instant::now() < end {
        let Ok(event) = events.recv_timeout(end.saturating_duration_since(Instant::now())) else {
            break;
        };
        if let ServiceEvent::ServiceResolved(info) = event {
            for ip in info.get_addresses_v4() {
                addresses.push(format!("{ip}:{}", info.get_port()));
            }
        }
    }
    let _ = daemon.shutdown();
    addresses.sort();
    addresses.dedup();
    Ok(addresses)
}

struct Password {
    salt: [u8; 16],
    hash: [u8; 32],
}

impl Password {
    fn parse(value: &Value) -> Result<Self, String> {
        fn bytes<const N: usize>(v: &Value) -> Result<[u8; N], String> {
            B64.decode(v.as_str().ok_or("Malformed password configuration")?)
                .map_err(err)?
                .try_into()
                .map_err(|_| "Invalid password field size".to_owned())
        }
        Ok(Self {
            salt: bytes(&value["salt"])?,
            hash: bytes(&value["hash"])?,
        })
    }
    fn matches(&self, password: &str) -> bool {
        password.len() <= 512
            && pbkdf2::verify(
                pbkdf2::PBKDF2_HMAC_SHA256,
                600_000.try_into().unwrap(),
                &self.salt,
                password.as_bytes(),
                &self.hash,
            )
            .is_ok()
    }
}

pub fn serve(bind: SocketAddr, path: &Path, handler: Handler) -> Result<(), String> {
    let (address, pairing) = start(bind, path, handler)?;
    println!("Matchduck team listener {address}");
    if !pairing.is_empty() {
        println!("Private pairing code (share only with teammates): {pairing}");
    }
    Ok(())
}
fn start(bind: SocketAddr, path: &Path, handler: Handler) -> Result<(SocketAddr, String), String> {
    let v = credentials(path)?;
    let field = |k: &str| v[k].as_str().ok_or("Malformed team credentials");
    let secret = field("secret")?.to_owned();
    if secret.len() != 32 {
        return Err("Malformed team secret".into());
    }
    let cert = field("certificate")?;
    let password = v
        .get("password")
        .map(Password::parse)
        .transpose()?
        .map(Arc::new);
    let pairing = if password.is_some() {
        String::new()
    } else {
        format!("md1.{cert}.{secret}")
    };
    let cfg = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(err)?
    .with_no_client_auth()
    .with_single_cert(
        vec![CertificateDer::from(B64.decode(cert).map_err(err)?)],
        PrivatePkcs8KeyDer::from(B64.decode(field("key")?).map_err(err)?).into(),
    )
    .map_err(err)?;
    let cfg = Arc::new(cfg);
    let listener = TcpListener::bind(bind).map_err(err)?;
    let addr = listener.local_addr().map_err(err)?;
    let ad = if addr.ip().is_loopback() {
        None
    } else {
        announce(addr)
            .map_err(|e| eprintln!("Discovery unavailable, use manual address: {e}"))
            .ok()
    };
    thread::Builder::new()
        .name("team-listener".into())
        .spawn(move || {
            let _ad = ad;
            for stream in listener.incoming().flatten() {
                if Arc::strong_count(&cfg) > 64 {
                    continue;
                }
                let password = password.clone();
                let (cfg, handler, secret) = (cfg.clone(), handler.clone(), secret.clone());
                let _ = thread::Builder::new()
                    .name("team-connection".into())
                    .spawn(move || {
                        if configure(&stream).is_err() {
                            return;
                        }
                        let Ok(tls) = ServerConnection::new(cfg) else {
                            return;
                        };
                        let Ok(mut ws) = tungstenite::accept_with_config(
                            StreamOwned::new(tls, stream),
                            Some(limits()),
                        ) else {
                            return;
                        };
                        let Ok(Message::Text(token)) = ws.read() else {
                            return;
                        };
                        let ok = match password {
                            Some(p) => token
                                .strip_prefix("password:")
                                .is_some_and(|s| p.matches(s)),
                            None => token.as_str() == secret,
                        };
                        if !ok {
                            thread::sleep(Duration::from_secs(1));
                            let _ = ws.send(Message::text("denied"));
                            return;
                        }
                        if ws.send(Message::text("paired")).is_err() {
                            return;
                        }
                        let id = Uuid::new_v4().to_string();
                        while let Ok(Message::Text(msg)) = ws.read() {
                            let Ok(cmd) = serde_json::from_str::<Value>(&msg) else {
                                break;
                            };
                            if cmd["type"] == "disconnect" {
                                break;
                            }
                            let response = handler(id.clone(), cmd).to_string();
                            if response.len() > MAX || ws.send(Message::text(response)).is_err() {
                                break;
                            }
                        }
                        handler(id, json!({"type":"disconnect"}));
                    });
            }
        })
        .map_err(err)?;
    Ok((addr, pairing))
}

pub struct Client(WebSocket<StreamOwned<ClientConnection, TcpStream>>);
impl Client {
    pub fn connect(address: &str, pairing: &str) -> Result<Self, String> {
        let (certificate, secret) = pairing
            .trim()
            .strip_prefix("md1.")
            .and_then(|s| s.split_once('.'))
            .ok_or("Invalid pairing code")?;
        Self::authenticate(address, certificate, secret)
    }
    pub fn connect_password(
        address: &str,
        certificate: &str,
        password: &str,
    ) -> Result<Self, String> {
        if certificate.is_empty() {
            return Err("This build needs the office certificate or a pairing code".into());
        }
        if password.is_empty() || password.len() > 512 {
            return Err("Invalid team password".into());
        }
        Self::authenticate(address, certificate, &format!("password:{password}"))
    }
    fn authenticate(address: &str, certificate: &str, secret: &str) -> Result<Self, String> {
        let cert = CertificateDer::from(B64.decode(certificate).map_err(err)?);
        let mut roots = RootCertStore::empty();
        roots.add(cert.clone()).map_err(err)?;
        let cfg = ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(err)?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let tls = ClientConnection::new(Arc::new(cfg), "localhost".try_into().map_err(err)?)
            .map_err(err)?;
        let stream = address
            .trim()
            .to_socket_addrs()
            .map_err(err)?
            .take(4)
            .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).ok())
            .ok_or("Team server unreachable")?;
        configure(&stream)?;
        let (mut ws, _) = tungstenite::client::client_with_config(
            "wss://localhost/team",
            StreamOwned::new(tls, stream),
            Some(limits()),
        )
        .map_err(err)?;
        if ws
            .get_ref()
            .conn
            .peer_certificates()
            .and_then(|c| c.first())
            != Some(&cert)
        {
            return Err("Server certificate changed".into());
        }
        ws.send(Message::text(secret.to_owned())).map_err(err)?;
        match ws.read() {
            Ok(Message::Text(s)) if s == "paired" => Ok(Self(ws)),
            _ => Err("Check your team password or pairing code".into()),
        }
    }
    pub fn request(&mut self, command: &Value) -> Result<Value, String> {
        let text = command.to_string();
        if text.len() > MAX {
            return Err("Team request too large".into());
        }
        self.0.send(Message::text(text)).map_err(err)?;
        match self.0.read().map_err(err)? {
            Message::Text(s) => serde_json::from_str(&s).map_err(err),
            _ => Err("Unexpected server response".into()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn password_login_pins_the_server_and_disables_old_codes() -> Result<(), String> {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let mut credentials = credentials(&path)?;
        let cert = credentials["certificate"].as_str().unwrap().to_owned();
        let old = format!("md1.{cert}.{}", credentials["secret"].as_str().unwrap());
        // Test vector generated by the host configuration helper with a fixed test salt.
        credentials["password"] = json!({"salt":B64.encode([0u8;16]),"hash":"ZkaU0tszLUIZJlqxFof-_osDX6lAvVtJSbvI66S5EOU"});
        fs::write(&path, credentials.to_string()).map_err(err)?;
        let (addr, printed) = start("127.0.0.1:0".parse().unwrap(), &path, Arc::new(|_, v| v))?;
        fs::remove_file(path).map_err(err)?;
        assert!(printed.is_empty());
        let address = addr.to_string();
        assert!(Client::connect(&address, &old).is_err());
        assert!(Client::connect_password(&address, &cert, "wrong password").is_err());
        // A build without an embedded certificate uses the existing pairing
        // input to supply the public pin and the same password login frame.
        let prefix = format!("md1.{cert}.password:");
        let mut generic = Client::connect(&address, &format!("{prefix}test password 123"))?;
        assert_eq!(generic.request(&json!({"type":"poll"}))?["type"], "poll");
        drop(generic);
        let mut client = Client::connect_password(&address, &cert, "test password 123")?;
        assert_eq!(client.request(&json!({"type":"poll"}))?["type"], "poll");
        Ok(())
    }

    #[test]
    fn paired_clients() -> Result<(), String> {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let (tx, rx) = std::sync::mpsc::channel();
        let (addr, pairing) = start(
            "127.0.0.1:0".parse().unwrap(),
            &path,
            Arc::new(move |id, v| {
                if v["type"] == "disconnect" {
                    let _ = tx.send(id.clone());
                }
                json!({"id":id,"data":v})
            }),
        )?;
        fs::remove_file(path).map_err(err)?;
        let address = addr.to_string();
        assert!(Client::connect(&address, &format!("{pairing}x")).is_err());
        let mut a = Client::connect(&address, &pairing)?;
        let mut b = Client::connect(&address, &pairing)?;
        let msg = json!({"type":"heartbeat"});
        let first = a.request(&msg)?;
        assert_eq!(first["data"], msg);
        assert_ne!(first["id"], b.request(&msg)?["id"]);
        drop(a);
        assert_eq!(first["id"], rx.recv_timeout(TIME).map_err(err)?);
        assert_eq!(b.request(&msg)?["data"], msg);
        Ok(())
    }
}
