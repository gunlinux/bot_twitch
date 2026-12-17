use std::path::PathBuf;

#[test]
fn docker_entrypoint_and_systemd_units_agree() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let dockerfile = std::fs::read_to_string(root.join("rust/Dockerfile")).unwrap();
    let has_entrypoint = dockerfile.contains("ENTRYPOINT [\"bot_twitch\"]");
    for (unit, sub) in [
        ("bot@twitch_getter.service", "getter"),
        ("bot@twitch_sender.service", "sender"),
        ("bot@twitch_worker.service", "worker"),
    ] {
        let text = std::fs::read_to_string(root.join("services").join(unit)).unwrap();
        let last_line = text
            .lines()
            .rev()
            .find(|l| l.trim() == sub || l.contains("retwitch_") || l.contains("bot_twitch"))
            .unwrap_or("");
        let line = last_line.trim();
        if has_entrypoint {
            assert_eq!(line, sub, "{unit} must pass only the subcommand");
        } else {
            assert!(
                line.contains(&format!("bot_twitch {sub}")),
                "{unit} line: {line}"
            );
        }
    }
}
