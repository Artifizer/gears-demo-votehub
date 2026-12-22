use super::*;

fn bind_addr(config: &AppConfig) -> Option<&str> {
    config.gears.get("api-gateway")?["config"]["bind_addr"].as_str()
}

#[test]
fn port_override_keeps_the_host() {
    let mut config = AppConfig::default();
    config.gears.insert(
        "api-gateway".to_owned(),
        serde_json::json!({ "config": { "bind_addr": "0.0.0.0:8077" } }),
    );
    apply_port_override(&mut config, 9000).unwrap();
    assert_eq!(bind_addr(&config), Some("0.0.0.0:9000"));
}

#[test]
fn port_override_defaults_to_loopback() {
    let mut config = AppConfig::default();
    apply_port_override(&mut config, 9001).unwrap();
    assert_eq!(bind_addr(&config), Some("127.0.0.1:9001"));
}

#[test]
fn port_override_rejects_an_empty_host() {
    let mut config = AppConfig::default();
    config.gears.insert(
        "api-gateway".to_owned(),
        serde_json::json!({ "config": { "bind_addr": ":8077" } }),
    );
    assert!(apply_port_override(&mut config, 9002).is_err());
}

#[test]
fn every_shipped_config_parses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config");
    for env in ["dev", "e2e", "demo", "docker"] {
        let path = root.join(format!("{env}.yaml"));
        let config = AppConfig::load_or_default(Some(&path))
            .unwrap_or_else(|e| panic!("{}: {e:#}", path.display()));
        assert!(
            config.gears.contains_key("api-gateway"),
            "{env}.yaml configures no api-gateway"
        );
    }
}

fn cli(args: &[&str]) -> Cli {
    let config = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/e2e.yaml");
    Cli::try_parse_from(["votehub-server", "--config", config].iter().chain(args)).unwrap()
}

#[test]
fn list_gears_prints_the_configured_gears() {
    let Action::Print(text) = plan(cli(&["--list-gears"])).unwrap() else {
        panic!("--list-gears must print");
    };
    let gears: Vec<&str> = text.lines().collect();
    assert!(gears.contains(&"api-gateway"), "{gears:?}");
    assert!(gears.contains(&"types-registry"), "{gears:?}");
    assert!(gears.contains(&"event-broker"), "{gears:?}");
    assert!(gears.contains(&"account-management"), "{gears:?}");
}

#[test]
fn print_config_applies_the_port_override() {
    let Action::Print(text) = plan(cli(&["--port", "9100", "--print-config"])).unwrap() else {
        panic!("--print-config must print");
    };
    assert!(text.contains("127.0.0.1:9100"), "{text}");
}

#[test]
fn commands_map_to_actions() {
    assert!(matches!(plan(cli(&["check"])).unwrap(), Action::Exit));
    assert!(matches!(plan(cli(&[])).unwrap(), Action::Serve(_)));
    assert!(matches!(plan(cli(&["run"])).unwrap(), Action::Serve(_)));
    assert!(matches!(
        plan(cli(&["migrate"])).unwrap(),
        Action::Migrate(_)
    ));
}

#[test]
fn a_missing_config_file_is_an_error() {
    let parsed =
        Cli::try_parse_from(["votehub-server", "--config", "/nonexistent/votehub.yaml"]).unwrap();
    assert!(plan(parsed).is_err());
}
