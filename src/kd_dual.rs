use std::net::Ipv4Addr;

const PRIMARY: &str = "rustdesk.itmali.ir";

pub fn secondary(primary: &str) -> Option<String> {
    parse(
        primary,
        option_env!("KD_SECONDARY_IPV4").unwrap_or_default(),
    )
}

fn parse(primary: &str, value: &str) -> Option<String> {
    if primary != PRIMARY && primary != format!("{PRIMARY}:21116") {
        return None;
    }
    let ip = value.parse::<Ipv4Addr>().ok()?;
    if ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_link_local()
        || value == "5.160.152.174"
    {
        return None;
    }
    Some(format!("{ip}:21116"))
}

pub fn retry(error: &str) -> bool {
    matches!(
        error,
        "Remote desktop is offline"
            | "ID does not exist"
            | "Failed to connect via rendezvous server"
            | "Failed to make direct connection to remote desktop"
    ) || error.starts_with("Failed to connect via relay server:")
}

pub async fn race<T, E, F, Fut>(
    first: String,
    second: String,
    connect: F,
) -> Result<(String, T, String), E>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
{
    let candidates = [first.clone(), second.clone()];
    let attempts = candidates.into_iter().map(|host| {
        let future = connect(host.clone());
        Box::pin(async move { future.await.map(|socket| (host, socket)) })
    });
    let ((winner, socket), _) = hbb_common::futures::future::select_ok(attempts).await?;
    let alternate = if winner == first { second } else { first };
    Ok((winner, socket, alternate))
}

// The same device identity is registered at each site. Keep the payload builder
// independent of global config so a protocol test can use synthetic credentials.
pub fn registration(
    id: String,
    uuid: Vec<u8>,
    pk: Vec<u8>,
    no_register_device: bool,
) -> hbb_common::rendezvous_proto::RendezvousMessage {
    use hbb_common::rendezvous_proto::{RegisterPk, RendezvousMessage};
    let mut msg = RendezvousMessage::new();
    msg.set_register_pk(RegisterPk {
        id,
        uuid: uuid.into(),
        pk: pk.into(),
        no_register_device,
        ..Default::default()
    });
    msg
}

// A timeout or disconnect on one site must not restart the other site.
pub async fn maintain<Run, Attempt, Tick, Pause>(
    stop: &std::sync::atomic::AtomicBool,
    mut run: Run,
    tick: Tick,
) where
    Run: FnMut() -> Attempt,
    Attempt: std::future::Future<Output = ()>,
    Tick: Fn() -> Pause,
    Pause: std::future::Future<Output = ()>,
{
    use std::sync::atomic::Ordering;
    let mut delay = 1;
    while !stop.load(Ordering::SeqCst) {
        let started = std::time::Instant::now();
        run().await;
        if started.elapsed().as_secs() >= 30 {
            delay = 1;
        }
        for _ in 0..delay {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            tick().await;
        }
        delay = (delay * 2).min(15);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_by_default() {
        assert_eq!(parse(PRIMARY, ""), None);
    }
    #[test]
    fn scoped_to_kowsar() {
        assert_eq!(parse("elsewhere.test", "192.0.2.1"), None);
        assert_eq!(
            parse("rustdesk.itmali.ir:21116", "192.0.2.1").unwrap(),
            "192.0.2.1:21116"
        );
    }
    #[test]
    fn reject_invalid() {
        for v in [
            "127.0.0.1",
            "5.160.152.174",
            "0.0.0.0",
            "224.0.0.1",
            "bad:21116",
            "169.254.1.1",
        ] {
            assert!(parse(PRIMARY, v).is_none());
        }
    }
    #[test]
    fn retry_only_route_failures() {
        for e in [
            "Remote desktop is offline",
            "ID does not exist",
            "Failed to connect via relay server: timeout",
        ] {
            assert!(retry(e));
        }
        for e in [
            "Key mismatch",
            "Key overuse",
            "Failed to secure tcp: bad key",
            "Denied",
        ] {
            assert!(!retry(e));
        }
    }

    #[test]
    fn fastest_success_and_fallback() {
        for (a, b, expected) in [
            (0, 0, Some("a")),
            (1, 0, Some("b")),
            (0, 1, Some("a")),
            (2, 0, Some("b")),
            (0, 2, Some("a")),
            (2, 2, None),
        ] {
            let r = hbb_common::futures::executor::block_on(race(
                "a".into(),
                "b".into(),
                |host| async move {
                    match if host == "a" { a } else { b } {
                        1 => std::future::pending().await,
                        2 => Err(()),
                        _ => Ok(host),
                    }
                },
            ));
            assert_eq!(r.as_ref().ok().map(|x| x.0.as_str()), expected);
            if let Ok((winner, socket, other)) = r {
                assert_eq!(winner, socket);
                assert_ne!(winner, other);
            }
        }
    }

    #[test]
    fn loopback_routes_survive_either_listener_stopping() {
        use hbb_common::futures::{channel::oneshot, executor::block_on};
        use std::{
            io::{Read, Write},
            net::{TcpListener, TcpStream},
        };
        for reverse in [false, true] {
            let live = TcpListener::bind("127.0.0.1:0").unwrap();
            let closed = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = live.local_addr().unwrap().to_string();
            let dead = closed.local_addr().unwrap().to_string();
            drop(closed);
            let (a, b) = if reverse {
                (addr.clone(), dead.clone())
            } else {
                (dead.clone(), addr.clone())
            };
            let (winner, mut stream, alternate) = block_on(race(a, b, |target| async move {
                let (tx, rx) = oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(TcpStream::connect(target));
                });
                rx.await.unwrap()
            }))
            .unwrap();
            assert_eq!(winner, addr);
            assert_eq!(alternate, dead);
            stream.write_all(b"test").unwrap();
            let mut buf = [0; 4];
            live.accept().unwrap().0.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"test");
        }
    }
}
