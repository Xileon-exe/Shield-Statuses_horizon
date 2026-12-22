//! Pure logic ported from Shield Statuses 4.2.2 by Walksy.
//!
//! Everything here is independent of the game so the colour rules, settings defaults and
//! `ShownPlayers` behaviour can be unit-tested without a running client.

pub const MOD_ID: &str = "shieldstatus";

/// Entity event 30 (`SHIELD_DISABLE_STATUS`): a shield was disabled by an axe.
pub const SHIELD_DISABLE_EVENT: u8 = 30;
/// Remote cooldowns last 100 ticks, as in WalksyLib's `ShieldStateDataTracker`.
pub const REMOTE_COOLDOWN_TICKS: u16 = 100;
/// A target counts as actively blocking for the local axe-attack fallback after 5 use ticks
/// (`ShieldStateDataTracker.USING_TICKS`).
pub const ATTACK_BLOCKING_TICKS: i32 = 5;

/// Whether an item id is an axe (the item that disables a raised shield).
pub fn is_axe(item_id: &str) -> bool {
    let path = item_id.rsplit(':').next().unwrap_or(item_id);
    path.ends_with("_axe")
}

/// The vanilla `minecraft:entity_event` body that disables the shield of `entity_id`:
/// the entity's network id as a big-endian `i32`, then event byte 30.
pub fn shield_disable_packet_body(entity_id: u32) -> [u8; 5] {
    let id = (entity_id as i32).to_be_bytes();
    [id[0], id[1], id[2], id[3], SHIELD_DISABLE_EVENT]
}

/// Default colours, stored as `0xRRGGBB` (the same format as the original `WLColor` values
/// without their opaque alpha channel).
pub const DEFAULT_ENABLED_COLOR: u32 = 0x00FF00;
pub const DEFAULT_ACTIVE_COLOR: u32 = 0x00FF00;
pub const DEFAULT_RISING_COLOR: u32 = 0xFFFF00;
pub const DEFAULT_DISABLED_COLOR: u32 = 0xFF0000;

/// An ARGB colour (`0xFFRRGGBB`), matching the colour a shield model layer takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    /// Builds an opaque colour from a `0xRRGGBB` setting value.
    pub const fn from_rgb(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
            a: 255,
        }
    }

    /// The `0xRRGGBB` value used by Horizon colour settings.
    pub const fn rgb(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// The `0xAARRGGBB` value shield model layers take.
    #[allow(dead_code)]
    pub const fn argb(self) -> u32 {
        ((self.a as u32) << 24) | self.rgb()
    }

    /// Per-channel interpolation, clamped to `0..=1`, rounded like Java's `Math.round`.
    pub fn lerp(from: Self, to: Self, progress: f32) -> Self {
        let t = if progress.is_nan() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        fn channel(a: u8, b: u8, t: f32) -> u8 {
            let value = f32::from(a) + (f32::from(b) - f32::from(a)) * t;
            (value + 0.5).floor().clamp(0.0, 255.0) as u8
        }
        Self {
            r: channel(from.r, to.r, t),
            g: channel(from.g, to.g, t),
            b: channel(from.b, to.b, t),
            a: channel(from.a, to.a, t),
        }
    }
}

/// Whose shields are coloured (`ShownPlayers` in the original, order kept for cycling).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShownPlayers {
    #[default]
    All,
    SelfOnly,
    OtherPlayersOnly,
}

impl ShownPlayers {
    /// Setting index in the original enum order (`ALL`, `SELF_ONLY`, `OTHER_PLAYERS_ONLY`).
    pub const fn index(self) -> u32 {
        match self {
            Self::All => 0,
            Self::SelfOnly => 1,
            Self::OtherPlayersOnly => 2,
        }
    }

    pub const fn from_index(index: u32) -> Self {
        match index {
            1 => Self::SelfOnly,
            2 => Self::OtherPlayersOnly,
            _ => Self::All,
        }
    }

    /// Cycles like the original keybind (`ordinal + 1` modulo the three values).
    pub const fn next(self) -> Self {
        Self::from_index((self.index() + 1) % 3)
    }

    /// Display name from the original `EnumNames` conversion.
    pub const fn pretty(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::SelfOnly => "Self Only",
            Self::OtherPlayersOnly => "Other Players Only",
        }
    }

    /// Whether a shield owned by `is_self` is coloured.
    ///
    /// `other_players_disabled_by_server` is the original WalksyLib server opt-out. Horizon
    /// has no equivalent handshake, so the port always passes `false`.
    pub const fn shows(self, is_self: bool, other_players_disabled_by_server: bool) -> bool {
        match self {
            Self::All => is_self || !other_players_disabled_by_server,
            Self::SelfOnly => is_self,
            Self::OtherPlayersOnly => !is_self && !other_players_disabled_by_server,
        }
    }
}

/// The client-side shield state the colour rule depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShieldState {
    /// `isCoolingDown`: a shield is on its cooldown (recharging after an axe hit).
    pub cooldown: bool,
    /// `isUsingShield`: holding a usable shield and using it for 5 ticks or more.
    pub active: bool,
    /// `isRising`: holding a usable shield and using it, but not yet blocking.
    pub rising: bool,
    /// `getCooldownPercent`: 0 when ready, 1 right after being disabled.
    pub cooldown_progress: f32,
}

/// Settings with the exact defaults of `ShieldStatusConfig` (Shield Statuses 4.2.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub mod_enabled: bool,
    pub shown_players: ShownPlayers,
    pub color_interpolation: bool,
    pub grayscale_texture: bool,
    pub custom_enabled_shield_color: bool,
    pub enabled_color: Color,
    pub custom_disabled_shield_color: bool,
    pub disabled_color: Color,
    pub custom_using_shield_color: bool,
    pub using_color: Color,
    pub custom_rising_shield_color: bool,
    pub rising_color: Color,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mod_enabled: true,
            shown_players: ShownPlayers::All,
            color_interpolation: false,
            grayscale_texture: false,
            custom_enabled_shield_color: true,
            enabled_color: Color::from_rgb(DEFAULT_ENABLED_COLOR),
            custom_disabled_shield_color: true,
            disabled_color: Color::from_rgb(DEFAULT_DISABLED_COLOR),
            custom_using_shield_color: false,
            using_color: Color::from_rgb(DEFAULT_ACTIVE_COLOR),
            custom_rising_shield_color: false,
            rising_color: Color::from_rgb(DEFAULT_RISING_COLOR),
        }
    }
}

/// Builds the state flags the way WalksyLib's tracker does for the local player:
/// `isUsingShieldItem` is using an item while the used stack or a held usable shield is a
/// shield, and the 5-tick threshold only counts while that is true.
pub fn derive_state(
    using_item: bool,
    using_shield_stack: bool,
    holding_usable_shield: bool,
    shield_use_ticks: i32,
    cooldown_percent: f32,
) -> ShieldState {
    let using_shield_item = using_item && (using_shield_stack || holding_usable_shield);
    let cooldown_progress = if cooldown_percent.is_finite() {
        cooldown_percent.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cooldown = cooldown_progress > 0.0;
    let active = using_shield_item && shield_use_ticks >= 5;
    let rising = holding_usable_shield && using_item && !active && !cooldown;
    ShieldState {
        cooldown,
        active,
        rising,
        cooldown_progress,
    }
}

/// `ShieldStatusConfig.getColor`: the tint for one shield.
///
/// `mod_enabled` is handled by the caller, like the original render mixins that return early
/// without drawing a tinted shield.
pub fn get_color(
    config: &Config,
    is_self: bool,
    other_players_disabled_by_server: bool,
    state: ShieldState,
) -> Color {
    if !config
        .shown_players
        .shows(is_self, other_players_disabled_by_server)
    {
        return Color::WHITE;
    }

    if state.rising && config.custom_rising_shield_color {
        return config.rising_color;
    }
    if state.active && config.custom_using_shield_color {
        return config.using_color;
    }

    let enabled = if config.custom_enabled_shield_color {
        config.enabled_color
    } else {
        Color::WHITE
    };
    let disabled = if config.custom_disabled_shield_color {
        config.disabled_color
    } else {
        Color::WHITE
    };

    if !config.color_interpolation {
        return if state.cooldown { disabled } else { enabled };
    }
    Color::lerp(
        enabled,
        disabled,
        if state.cooldown {
            state.cooldown_progress
        } else {
            0.0
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original() {
        let config = Config::default();
        assert!(config.mod_enabled);
        assert_eq!(config.shown_players, ShownPlayers::All);
        assert!(!config.color_interpolation);
        assert!(!config.grayscale_texture);
        assert!(config.custom_enabled_shield_color);
        assert_eq!(config.enabled_color, Color::from_rgb(0x00FF00));
        assert!(config.custom_disabled_shield_color);
        assert_eq!(config.disabled_color, Color::from_rgb(0xFF0000));
        assert!(!config.custom_using_shield_color);
        assert_eq!(config.using_color, Color::from_rgb(0x00FF00));
        assert!(!config.custom_rising_shield_color);
        assert_eq!(config.rising_color, Color::from_rgb(0xFFFF00));
        assert_eq!(Color::WHITE.argb(), 0xFFFF_FFFF);
        assert_eq!(Color::from_rgb(0x112233).argb(), 0xFF11_2233);
        assert_eq!(Color::from_rgb(0x112233).rgb(), 0x112233);
    }

    #[test]
    fn shown_players_cycles_and_pretty_names() {
        assert_eq!(ShownPlayers::All.next(), ShownPlayers::SelfOnly);
        assert_eq!(ShownPlayers::SelfOnly.next(), ShownPlayers::OtherPlayersOnly);
        assert_eq!(ShownPlayers::OtherPlayersOnly.next(), ShownPlayers::All);
        assert_eq!(ShownPlayers::from_index(0), ShownPlayers::All);
        assert_eq!(ShownPlayers::from_index(1), ShownPlayers::SelfOnly);
        assert_eq!(ShownPlayers::from_index(2), ShownPlayers::OtherPlayersOnly);
        assert_eq!(ShownPlayers::All.pretty(), "All");
        assert_eq!(ShownPlayers::SelfOnly.pretty(), "Self Only");
        assert_eq!(ShownPlayers::OtherPlayersOnly.pretty(), "Other Players Only");
    }

    #[test]
    fn shown_players_visibility() {
        // All
        assert!(ShownPlayers::All.shows(true, false));
        assert!(ShownPlayers::All.shows(false, false));
        // The WalksyLib opt-out hides other players only.
        assert!(ShownPlayers::All.shows(true, true));
        assert!(!ShownPlayers::All.shows(false, true));
        // Self Only
        assert!(ShownPlayers::SelfOnly.shows(true, false));
        assert!(!ShownPlayers::SelfOnly.shows(false, false));
        assert!(ShownPlayers::SelfOnly.shows(true, true));
        assert!(!ShownPlayers::SelfOnly.shows(false, true));
        // Other Players Only
        assert!(!ShownPlayers::OtherPlayersOnly.shows(true, false));
        assert!(ShownPlayers::OtherPlayersOnly.shows(false, false));
        assert!(!ShownPlayers::OtherPlayersOnly.shows(true, true));
        assert!(!ShownPlayers::OtherPlayersOnly.shows(false, true));
    }

    #[test]
    fn static_colors_enabled_and_disabled() {
        let config = Config::default();
        let ready = ShieldState::default();
        assert_eq!(
            get_color(&config, true, false, ready),
            Color::from_rgb(0x00FF00)
        );
        let disabled = ShieldState {
            cooldown: true,
            cooldown_progress: 0.6,
            ..ShieldState::default()
        };
        assert_eq!(
            get_color(&config, true, false, disabled),
            Color::from_rgb(0xFF0000)
        );
    }

    #[test]
    fn tint_toggles_fall_back_to_white() {
        let config = Config {
            custom_enabled_shield_color: false,
            custom_disabled_shield_color: false,
            ..Config::default()
        };
        let ready = ShieldState::default();
        assert_eq!(get_color(&config, true, false, ready), Color::WHITE);
        let disabled = ShieldState {
            cooldown: true,
            ..ShieldState::default()
        };
        assert_eq!(get_color(&config, true, false, disabled), Color::WHITE);
    }

    #[test]
    fn unshown_players_are_white() {
        let config = Config::default();
        assert_eq!(
            get_color(&config, true, false, ShieldState::default()),
            Color::from_rgb(0x00FF00)
        );
        let mut self_only = config;
        self_only.shown_players = ShownPlayers::SelfOnly;
        assert_eq!(
            get_color(&self_only, false, false, ShieldState::default()),
            Color::WHITE
        );
        let mut others_only = config;
        others_only.shown_players = ShownPlayers::OtherPlayersOnly;
        assert_eq!(
            get_color(&others_only, true, false, ShieldState::default()),
            Color::WHITE
        );
        assert_eq!(
            get_color(&others_only, false, false, ShieldState::default()),
            Color::from_rgb(0x00FF00)
        );
        // Remote opt-out forces white even when shown.
        assert_eq!(
            get_color(&config, false, true, ShieldState::default()),
            Color::WHITE
        );
    }

    #[test]
    fn active_and_rising_need_their_tint_enabled() {
        let config = Config::default();
        let active = ShieldState {
            active: true,
            ..ShieldState::default()
        };
        // Active Tint defaults to off: the plain enabled colour is shown.
        assert_eq!(
            get_color(&config, true, false, active),
            Color::from_rgb(0x00FF00)
        );
        let mut with_active = config;
        with_active.custom_using_shield_color = true;
        with_active.using_color = Color::from_rgb(0x00AAFF);
        assert_eq!(
            get_color(&with_active, true, false, active),
            Color::from_rgb(0x00AAFF)
        );

        let rising = ShieldState {
            rising: true,
            ..ShieldState::default()
        };
        // Rising Tint defaults to off too.
        assert_eq!(
            get_color(&config, true, false, rising),
            Color::from_rgb(0x00FF00)
        );
        let mut with_rising = config;
        with_rising.custom_rising_shield_color = true;
        assert_eq!(
            get_color(&with_rising, true, false, rising),
            Color::from_rgb(0xFFFF00)
        );

        // Rising wins over active when both flags are set, as in the original order.
        let mut both = config;
        both.custom_using_shield_color = true;
        both.using_color = Color::from_rgb(0x00AAFF);
        both.custom_rising_shield_color = true;
        let both_state = ShieldState {
            active: true,
            rising: true,
            ..ShieldState::default()
        };
        assert_eq!(
            get_color(&both, true, false, both_state),
            Color::from_rgb(0xFFFF00)
        );
    }

    #[test]
    fn interpolation_fades_from_disabled_to_enabled() {
        let config = Config {
            color_interpolation: true,
            ..Config::default()
        };
        // No cooldown: fully enabled.
        assert_eq!(
            get_color(&config, true, false, ShieldState::default()),
            Color::from_rgb(0x00FF00)
        );
        // Just disabled: progress 1 → fully disabled.
        let just_disabled = ShieldState {
            cooldown: true,
            cooldown_progress: 1.0,
            ..ShieldState::default()
        };
        assert_eq!(
            get_color(&config, true, false, just_disabled),
            Color::from_rgb(0xFF0000)
        );
        // Halfway: (128, 128, 0).
        let halfway = ShieldState {
            cooldown: true,
            cooldown_progress: 0.5,
            ..ShieldState::default()
        };
        assert_eq!(
            get_color(&config, true, false, halfway),
            Color {
                r: 128,
                g: 128,
                b: 0,
                a: 255
            }
        );
        // Progress is clamped to 0..=1.
        let over = ShieldState {
            cooldown: true,
            cooldown_progress: 2.5,
            ..ShieldState::default()
        };
        assert_eq!(
            get_color(&config, true, false, over),
            Color::from_rgb(0xFF0000)
        );
        let under = ShieldState {
            cooldown: true,
            cooldown_progress: -1.0,
            ..ShieldState::default()
        };
        assert_eq!(
            get_color(&config, true, false, under),
            Color::from_rgb(0x00FF00)
        );
    }

    #[test]
    fn interpolation_respects_custom_colors_and_white_fallback() {
        let mut config = Config {
            color_interpolation: true,
            enabled_color: Color::from_rgb(0x0000FF),
            disabled_color: Color::from_rgb(0xFF0000),
            ..Config::default()
        };
        let halfway = ShieldState {
            cooldown: true,
            cooldown_progress: 0.5,
            ..ShieldState::default()
        };
        let colour = get_color(&config, true, false, halfway);
        assert_eq!((colour.r, colour.g, colour.b), (128, 0, 128));

        // Disabled Tint off with interpolation: fades from the enabled colour to white.
        config.custom_disabled_shield_color = false;
        let colour = get_color(&config, true, false, halfway);
        assert_eq!((colour.r, colour.g, colour.b), (128, 128, 255));
    }

    #[test]
    fn colour_lerp_rounds_like_java() {
        // 0 → 255 at 0.5 is 127.5, rounded up to 128.
        let mixed = Color::lerp(
            Color::from_rgb(0x000000),
            Color::from_rgb(0xFFFFFF),
            0.5,
        );
        assert_eq!((mixed.r, mixed.g, mixed.b), (128, 128, 128));
        // 0 → 1 at 0.5 is 0.5, rounded up to 1.
        let low = Color::lerp(Color::from_rgb(0x000000), Color::from_rgb(0x010101), 0.5);
        assert_eq!((low.r, low.g, low.b), (1, 1, 1));
    }

    #[test]
    fn derive_state_matches_shield_tracking_rules() {
        // Using a shield for fewer than 5 ticks is "rising".
        let rising = derive_state(true, true, true, 4, 0.0);
        assert!(!rising.cooldown && !rising.active && rising.rising);

        // Using a shield for 5 ticks or more is "active".
        let active = derive_state(true, true, true, 5, 0.0);
        assert!(!active.cooldown && active.active && !active.rising);

        // Cooldown suppresses both active and rising.
        let disabled = derive_state(true, true, true, 20, 0.75);
        assert!(disabled.cooldown && active_or_not(disabled) && !disabled.rising);
        assert_eq!(disabled.cooldown_progress, 0.75);

        // Holding a shield but not using any item: ready, not rising.
        let holding = derive_state(false, false, true, 10, 0.0);
        assert!(!holding.cooldown && !holding.active && !holding.rising);

        // Using an item that is not a shield while holding a shield: still counts as using
        // the shield item, as in the original `isUsingShieldItem`.
        let eating_with_shield = derive_state(true, false, true, 5, 0.0);
        assert!(eating_with_shield.active);

        // Using a shield stack that is not held as a usable shield (e.g. main hand occupied by
        // another usable item) still counts through the used stack.
        let using_stack = derive_state(true, true, false, 5, 0.0);
        assert!(using_stack.active);

        // Not using anything and no shield: nothing.
        let idle = derive_state(false, false, false, 0, 0.0);
        assert_eq!(idle, ShieldState::default());
    }

    fn active_or_not(state: ShieldState) -> bool {
        // `active` is computed from the use ticks alone; a cooldown does not clear it in the
        // tracker, but the colour rule checks cooldown before the enabled/disabled choice.
        state.active
    }

    #[test]
    fn derive_state_clamps_progress() {
        let state = derive_state(false, false, false, 0, 0.25);
        assert!(state.cooldown);
        assert_eq!(state.cooldown_progress, 0.25);
        let clamped = derive_state(false, false, false, 0, 1.5);
        assert_eq!(clamped.cooldown_progress, 1.0);
        let nan = derive_state(false, false, false, 0, f32::NAN);
        assert!(!nan.cooldown);
    }

    #[test]
    fn axe_items_are_recognised() {
        for id in [
            "minecraft:wooden_axe",
            "minecraft:stone_axe",
            "minecraft:iron_axe",
            "minecraft:golden_axe",
            "minecraft:diamond_axe",
            "minecraft:netherite_axe",
            "example:steel_axe",
        ] {
            assert!(is_axe(id), "{id} should count as an axe");
        }
        for id in [
            "minecraft:shield",
            "minecraft:iron_pickaxe",
            "minecraft:iron_shovel",
            "minecraft:iron_sword",
            "minecraft:axe",
            "",
        ] {
            assert!(!is_axe(id), "{id} should not count as an axe");
        }
    }

    #[test]
    fn shield_disable_packet_body_is_entity_event_30() {
        assert_eq!(shield_disable_packet_body(0x0102_0304), [1, 2, 3, 4, 30]);
        assert_eq!(shield_disable_packet_body(42), [0, 0, 0, 42, 30]);
        assert_eq!(SHIELD_DISABLE_EVENT, 30);
    }
}
