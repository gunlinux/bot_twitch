use rand::seq::SliceRandom;
use rand::Rng;

use crate::events::RetwitchEvent;

pub fn auf(event: &RetwitchEvent) -> String {
    const SYMBOLS: [&str; 3] = ["AWOO", "AUF", "gunlinAuf"];
    let mut rng = rand::thread_rng();
    let len = rng.gen_range(6..=12);
    let out: Vec<&str> = (0..len)
        .map(|_| *SYMBOLS.choose(&mut rng).unwrap_or(&"AUF"))
        .collect();
    format!("@{} Воистину {}", event.user_name, out.join(" "))
}
