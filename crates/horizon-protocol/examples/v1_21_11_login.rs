//! Join an offline 1.21.11 server on protocol 774 and print the first play packet.
//! `v1_21_11_login.exe <host> <port> [name]`
fn main() {
    let mut args = std::env::args().skip(1);
    let host = args.next().unwrap_or_else(|| "127.0.0.1".into());
    let port = args
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(25566);
    let name = args.next().unwrap_or_else(|| "Horizon".into());
    match horizon_protocol::v1_21_11::join_offline(&host, port, &name) {
        Ok(line) => println!("{line}"),
        Err(err) => {
            eprintln!("login failed: {err}");
            std::process::exit(1);
        }
    }
}
