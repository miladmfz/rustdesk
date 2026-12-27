// Exercise the native routing code with the real wire schema but no GUI, codecs or secrets.
extern crate self as hbb_common;
pub use futures;
include!(concat!(env!("OUT_DIR"), "/protos/mod.rs"));
pub use rendezvous as rendezvous_proto;
#[path = "../../src/kd_dual.rs"]
pub mod kd_dual;

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use protobuf::Message;
    use rendezvous::{register_pk_response::Result as Ack, RegisterPkResponse, RendezvousMessage};
    use std::{
        net::UdpSocket,
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };

    #[test]
    fn bounded_retry_and_immediate_stop() {
        use std::cell::Cell;
        let ticks = Cell::new(0);
        let mut times = Vec::new();
        let stop = AtomicBool::new(false);
        block_on(kd_dual::maintain(
            &stop,
            || {
                times.push(ticks.get());
                if times.len() == 7 {
                    stop.store(true, Ordering::SeqCst);
                }
                std::future::ready(())
            },
            || {
                ticks.set(ticks.get() + 1);
                std::future::ready(())
            },
        ));
        assert_eq!(times, [0, 1, 3, 7, 15, 30, 45]);
        assert_eq!(ticks.get(), 45);
    }

    #[test]
    fn udp_registration_recovery() {
        for failed in [0, 1] {
            let sites = [
                UdpSocket::bind("127.0.0.1:0").unwrap(),
                UdpSocket::bind("127.0.0.1:0").unwrap(),
            ];
            let stop = AtomicBool::new(false);
            std::thread::scope(|scope| {
                let mut tasks = Vec::new();
                for (i, s) in sites.iter().enumerate() {
                    let addr = s.local_addr().unwrap();
                    let stop = &stop;
                    tasks.push(scope.spawn(move || {
                        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
                        socket.connect(addr).unwrap();
                        socket
                            .set_read_timeout(Some(Duration::from_millis(250)))
                            .unwrap();
                        let accepted = std::cell::Cell::new(0);
                        block_on(kd_dual::maintain(
                            stop,
                            || async {
                                let msg = kd_dual::registration(
                                    "123456789".into(),
                                    vec![1; 16],
                                    vec![2; 32],
                                    false,
                                );
                                socket.send(&msg.write_to_bytes().unwrap()).unwrap();
                                let mut buf = [0; 512];
                                if let Ok(n) = socket.recv(&mut buf) {
                                    let r = RendezvousMessage::parse_from_bytes(&buf[..n]).unwrap();
                                    assert!(r.has_register_pk_response());
                                    if r.register_pk_response().result.enum_value() == Ok(Ack::OK) {
                                        accepted.set(accepted.get() + 1);
                                    }
                                }
                            },
                            || async { std::thread::sleep(Duration::from_millis(3)) },
                        ));
                        (i, accepted.get())
                    }));
                }
                let respond = |i: usize, ack: Option<Ack>| {
                    let site = &sites[i];
                    site.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                    let mut buf = [0; 512];
                    let (n, peer) = site.recv_from(&mut buf).unwrap();
                    let msg = RendezvousMessage::parse_from_bytes(&buf[..n]).unwrap();
                    assert!(msg.has_register_pk());
                    let reg = msg.register_pk();
                    assert_eq!(reg.id, "123456789");
                    assert_eq!(&reg.uuid[..], &[1; 16]);
                    assert_eq!(&reg.pk[..], &[2; 32]);
                    if let Some(result) = ack {
                        let mut reply = RendezvousMessage::new();
                        reply.set_register_pk_response(RegisterPkResponse {
                            result: result.into(),
                            ..Default::default()
                        });
                        site.send_to(&reply.write_to_bytes().unwrap(), peer)
                            .unwrap();
                    }
                };
                let _guard = Stop(&stop);
                for i in 0..2 {
                    respond(i, Some(Ack::OK));
                }
                respond(failed, None);
                for _ in 0..3 {
                    respond(1 - failed, Some(Ack::OK));
                }
                respond(failed, Some(Ack::UUID_MISMATCH));
                respond(failed, Some(Ack::OK));
                respond(failed, None);
                stop.store(true, Ordering::SeqCst);
                for task in tasks {
                    let (i, n) = task.join().unwrap();
                    assert_eq!(n, if i == failed { 2 } else { 4 });
                }
            });
        }
    }

    struct Stop<'a>(&'a AtomicBool);
    impl Drop for Stop<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
}
