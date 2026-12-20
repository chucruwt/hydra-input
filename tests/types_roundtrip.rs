//! Critério de aceite: round-trip TOML de `ConfigProfile`
//! (serializar → desserializar → igual).

use hydra_input::core::profile::{ConfigProfile, GameId};

#[test]
fn profile_roundtrips_through_toml() {
    let profile = ConfigProfile {
        schema_version: ConfigProfile::CURRENT_SCHEMA_VERSION,
        game: GameId("Elden Ring".to_owned()),
    };

    let serialized = toml::to_string(&profile).expect("serialização");
    let deserialized: ConfigProfile = toml::from_str(&serialized).expect("desserialização");

    assert_eq!(profile, deserialized);
}

#[test]
fn serialized_profile_is_human_readable() {
    let profile = ConfigProfile {
        schema_version: 1,
        game: GameId("Test".to_owned()),
    };

    let text = toml::to_string(&profile).expect("serialização");
    assert!(text.contains("schema_version"), "campo ausente: {text}");
    assert!(text.contains("game"), "campo ausente: {text}");
    assert!(text.contains("Test"), "valor ausente: {text}");
}
