use super::*;

use crate::test_support::Scratch;

#[test]
fn the_first_start_has_no_link_and_notifications_on() {
    let scratch = Scratch::new("settings");
    let settings = load(&scratch.0).unwrap();
    assert_eq!(settings, Settings::default());
    assert!(settings.link.is_none());
    assert!(settings.notifications);
    assert!(!settings.autostart);
    assert!(settings.start_minimized);
    assert_eq!(settings.panel, None);
    assert_eq!(settings.appearance.locale, "it");
}

#[test]
fn settings_are_kept_and_preferences_checked() {
    let scratch = Scratch::new("settings");
    let mut settings = Settings::default();
    settings
        .apply(Preferences {
            notifications: false,
            autostart: true,
            start_minimized: false,
            panel: true,
            max_send_kbps: 512,
            max_recv_kbps: 0,
        })
        .unwrap();
    save(&scratch.0, &settings).unwrap();
    assert_eq!(load(&scratch.0).unwrap(), settings);
    assert_eq!(settings.preferences().max_send_kbps, 512);
    assert!(!settings.start_minimized && settings.panel == Some(true));
    assert_eq!(
        settings.apply(Preferences {
            max_send_kbps: MAX_KBPS + 1,
            ..settings.preferences()
        }),
        Err(ClientError::InvalidSync)
    );
}

#[test]
fn settings_saved_before_the_new_options_take_their_defaults() {
    let scratch = Scratch::new("settings");
    std::fs::write(path(&scratch.0), r#"{"autostart":true,"panel":false}"#).unwrap();
    let settings = load(&scratch.0).unwrap();
    assert!(settings.autostart && settings.start_minimized);
    assert_eq!(settings.panel, None);
}

#[test]
fn the_icon_in_the_top_bar_stays_undecided_until_it_is_turned_on() {
    let mut settings = Settings::default();
    let mut choose = |panel| {
        let preferences = Preferences {
            panel,
            ..settings.preferences()
        };
        settings.apply(preferences).unwrap();
        settings.panel
    };
    assert_eq!(choose(false), None);
    assert_eq!(choose(true), Some(true));
    assert_eq!(choose(false), Some(false));
}

#[test]
fn only_the_known_languages_and_themes_are_valid() {
    assert!(Appearance::default().valid());
    for (locale, theme) in [("fr", "dark"), ("it", "blue")] {
        assert!(!Appearance {
            locale: locale.into(),
            theme: theme.into()
        }
        .valid());
    }
}
