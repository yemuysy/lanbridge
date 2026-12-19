// Local-only browser test fixture. No LAN address is accepted.
use std::{net::Ipv4Addr, time::Duration};
#[tokio::main]
async fn main() {
    let (room, entry) = lanbridge::Session::begin(Ipv4Addr::LOCALHOST)
        .await
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("welcome.bin");
    std::fs::write(&p, vec![42u8; 2 * 1024 * 1024 + 13]).unwrap();
    println!("{}/#{}", entry.url, entry.pin);
    println!("{}", entry.fingerprint);
    let target = dir.path().join("received.bin");
    for _ in 0..900 {
        let Ok(v) = room.view() else { break };
        if let Some(code) = v.pending {
            room.approve(&code).unwrap();
        }
        if v.connected && v.items.is_empty() {
            room.send_text("Hello, 世界".into()).unwrap();
            room.send_file(&p).unwrap();
        }
        if let Some(offer) = v.offer {
            if offer.waiting && offer.name == "large.bin" && offer.size == 9 * 1024 * 1024 + 7 {
                room.receive_to(&offer.key, &target).unwrap();
            }
        }
        if v.items.iter().filter(|e| e.guest).count() == 3 {
            for e in v.items.iter().filter(|e| e.guest) {
                if e.saved {
                    assert_eq!(e.name, "large.bin");
                    let data = std::fs::read(&target).unwrap();
                    assert_eq!(data.len(), 9 * 1024 * 1024 + 7);
                    assert!(data.iter().all(|n| *n == 91));
                    continue;
                }
                let (_, data) = room.read(e.id).unwrap();
                if e.file {
                    assert_eq!(&data[..], vec![77u8; 2 * 1024 * 1024 + 51].as_slice());
                } else {
                    assert_eq!(&data[..], "你好 from browser".as_bytes());
                }
            }
            assert!(target.is_file());
            println!("Verified three uploads / 三种上传均已验证");
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    room.end();
}
