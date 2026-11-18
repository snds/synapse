//! Links this computer's hub to a home relay, as the desktop's Settings will (L5.11, D270). For
//! trying a real server (X15d) before that screen exists.
//!
//! ```text
//! cargo run -p sy-relay --example link-home                 # find it on this network
//! cargo run -p sy-relay --example link-home -- ABCD-EFGH-…  # with the link code
//! cargo run -p sy-relay --example link-home -- http://192.168.1.20:18787#code=ABCD-…
//! ```
//!
//! It uses this computer's hub folder (`SY_HUB_DIR` to use another) and its device key.

use sy_hub::lease;
use sy_hub::registry::Store;
use sy_hub::stream::InterimKey;
use sy_relay::client::Client;
use sy_relay::link;

fn main() {
    let dir = std::env::var_os("SY_HUB_DIR")
        .map(std::path::PathBuf::from)
        .or_else(Store::default_dir)
        .expect("no hub folder");
    let store = Store::at(&dir);
    let id = store.device().expect("this device's id");
    let (_, public) = lease::device_key(&store).expect("this device's key");
    let connect = |url: &str| -> Result<Client, String> {
        Client::new(url, &id, &public, Box::new(InterimKey::load(&store)?))
    };

    let pasted = link::parse_pasted(&std::env::args().nth(1).unwrap_or_default());
    let mut candidates: Vec<String> = pasted.url.into_iter().collect();
    if let Some(me) = link::local_ipv4() {
        eprintln!("looking on {me}/24, port {}", link::PORT);
        candidates.extend(link::lan_sweep(me, link::PORT));
    }
    let state = link::connect_home(&dir, &candidates, pasted.code.as_deref(), &connect);
    println!(
        "{}",
        serde_json::to_string_pretty(&state).unwrap_or_default()
    );
    if let Ok(Some(rec)) = link::load(&dir) {
        println!("saved: {}", serde_json::to_string(&rec).unwrap_or_default());
    }
}
