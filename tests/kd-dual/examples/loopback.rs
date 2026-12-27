// Smoke driver for isolated, disposable loopback registries only.
use kd_dual_check::{
    kd_dual,
    rendezvous::{register_pk_response::Result as Ack, RendezvousMessage, RequestRelay},
};
use protobuf::Message;
use std::{
    env,
    net::{TcpStream, UdpSocket},
    time::Duration,
};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let port = |i: usize| args[i].parse::<u16>().unwrap();
    let address = |i: usize| format!("127.0.0.1:{}", port(i));
    match args[0].as_str() {
        "race" => {
            let (winner, _, _) = futures::executor::block_on(kd_dual::race(
                address(1),
                address(2),
                |addr| async move {
                    let (tx, rx) = futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(TcpStream::connect_timeout(
                            &addr.parse().unwrap(),
                            Duration::from_secs(2),
                        ));
                    });
                    rx.await.unwrap()
                },
            ))
            .unwrap();
            assert_eq!(winner, address(3));
        }
        "register" | "conflict" => {
            let reject = args[0] == "conflict";
            let msg = kd_dual::registration(
                "123456789".into(),
                vec![if reject { 3 } else { 1 }; 16],
                vec![2; 32],
                false,
            );
            let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            sock.connect(address(1)).unwrap();
            sock.send(&msg.write_to_bytes().unwrap()).unwrap();
            let mut buf = [0; 4096];
            let n = sock.recv(&mut buf).unwrap();
            let answer = RendezvousMessage::parse_from_bytes(&buf[..n]).unwrap();
            assert!(answer.has_register_pk_response());
            assert_eq!(
                answer.register_pk_response().result.enum_value(),
                Ok(if reject { Ack::UUID_MISMATCH } else { Ack::OK })
            );
        }
        "relay" => {
            let mut msg = RendezvousMessage::new();
            msg.set_request_relay(RequestRelay {
                uuid: args[1].clone(),
                licence_key: std::fs::read_to_string("id_ed25519.pub")
                    .unwrap()
                    .trim()
                    .to_owned(),
                ..Default::default()
            });
            std::fs::write("request.bin", msg.write_to_bytes().unwrap()).unwrap();
        }
        _ => panic!("expected register, conflict, race or relay"),
    }
}
