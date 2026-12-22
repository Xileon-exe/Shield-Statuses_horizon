//! Shield Statuses for Horizon: a native port of Shield Statuses 4.2.2 by Walksy.
//!
//! The mod tints shields by state: enabled, disabled (cooldown), rising and active. The local
//! player's state comes from the client host (held stacks, item use, cooldown). Another player's
//! held items and use state come from the humanoid arm-pose snapshot the game asks for once a
//! tick; their cooldown comes from the shield-disable entity event (status 30). Rendering goes
//! through native mixins on the item renderer; this crate holds the settings, the keybind and
//! the state shared with those mixins.
//!
//! Host reads happen only on the client tick and the arm-pose/entity-event hooks, which the
//! dispatcher contains when the game is outside its World phase. The render hooks
//! (`render_player_pre`, `render_gui_pre`, `render_hand`) are not contained and read only the
//! cached settings and trackers below, so a missing server update, a player without the mod or
//! an out-of-phase frame draws untinted instead of panicking.

mod logic;

use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use mod_api::{
    self, ArmPose, ClientHost, ClientTickPostEvent, EntityEventReceivedEvent, Flow, GetArmPoseEvent,
    Hand, Hooks, ItemResource, KeyRegistration, Registrar, RenderGuiPreEvent, RenderHandEvent,
    RenderPlayerPreEvent, RenderWornEquipmentEvent, SettingSpec, Text,
};

use logic::{Color, Config, RemoteSnapshot, RemoteTracker, ShieldState, ShownPlayers, MOD_ID};

const SHIELD_ITEM_ID: &str = "minecraft:shield";
const WHITE_RGB: u32 = 0x00FF_FFFF;
const NO_PLAYER: u64 = u64::MAX;

/// Tint for the local player's shield (first-person hands), as `0xRRGGBB`.
static LOCAL_TINT: AtomicU32 = AtomicU32::new(WHITE_RGB);
/// Tint for the player entity whose equipment is being drawn, as `0xRRGGBB`.
static ENTITY_TINT: AtomicU32 = AtomicU32::new(WHITE_RGB);
/// Network id of the player most recently announced by `render_player_pre`.
static CURRENT_PLAYER_ID: AtomicU64 = AtomicU64::new(NO_PLAYER);
/// Tint computed for that player, as `0xRRGGBB`.
static CURRENT_PLAYER_TINT: AtomicU32 = AtomicU32::new(WHITE_RGB);
/// Where the item submission currently being rendered starts in the game's vertex buffer.
static RENDER_START: AtomicUsize = AtomicUsize::new(0);

/// Entity event 30 (`SHIELD_DISABLE_STATUS`): a shield was disabled by an axe.
const SHIELD_DISABLE_EVENT: u8 = 30;

/// Settings read on the last tick that saw the mod on; `None` while the mod is off or before
/// the first tick. The render hooks read only this copy.
static CACHED_CONFIG: LazyLock<Mutex<Option<Config>>> = LazyLock::new(|| Mutex::new(None));
/// Remote players' arm-pose snapshots and shield cooldowns, ticked with the client.
static REMOTE: Mutex<RemoteTracker> = Mutex::new(RemoteTracker::new());

// --- Mixin entry points (called from src/mixins/*.rs) ---------------------------------------

/// Remembers the vertex count before a resolved item is submitted.
pub fn native_render_begin(len: usize) {
    RENDER_START.store(len, Relaxed);
}

/// The vertex index recorded before the current item submission.
pub fn native_render_start() -> usize {
    RENDER_START.load(Relaxed)
}

/// The `0xRRGGBB` tint for an item display context: 1 = local player (first person), 2 = player
/// entity (third person), anything else stays white.
pub fn native_tint_for_class(class: u8) -> u32 {
    match class {
        1 => LOCAL_TINT.load(Relaxed),
        2 => ENTITY_TINT.load(Relaxed),
        _ => WHITE_RGB,
    }
}

// --- Settings -------------------------------------------------------------------------------

fn read_config(host: &dyn ClientHost) -> Config {
    let defaults = Config::default();
    Config {
        mod_enabled: host.setting_bool("mod_enabled").unwrap_or(defaults.mod_enabled),
        shown_players: host
            .setting_choice("shown_players")
            .map(ShownPlayers::from_index)
            .unwrap_or(defaults.shown_players),
        color_interpolation: host
            .setting_bool("color_interpolation")
            .unwrap_or(defaults.color_interpolation),
        grayscale_texture: defaults.grayscale_texture,
        custom_enabled_shield_color: host
            .setting_bool("enabled_tint")
            .unwrap_or(defaults.custom_enabled_shield_color),
        enabled_color: host
            .setting_color("enabled_color")
            .map(Color::from_rgb)
            .unwrap_or(defaults.enabled_color),
        custom_disabled_shield_color: host
            .setting_bool("disabled_tint")
            .unwrap_or(defaults.custom_disabled_shield_color),
        disabled_color: host
            .setting_color("disabled_color")
            .map(Color::from_rgb)
            .unwrap_or(defaults.disabled_color),
        custom_using_shield_color: host
            .setting_bool("active_tint")
            .unwrap_or(defaults.custom_using_shield_color),
        using_color: host
            .setting_color("active_color")
            .map(Color::from_rgb)
            .unwrap_or(defaults.using_color),
        custom_rising_shield_color: host
            .setting_bool("rising_tint")
            .unwrap_or(defaults.custom_rising_shield_color),
        rising_color: host
            .setting_color("rising_color")
            .map(Color::from_rgb)
            .unwrap_or(defaults.rising_color),
    }
}

// --- Local player state ---------------------------------------------------------------------

fn is_shield(host: &dyn ClientHost, stack: &mod_api::ItemStack) -> bool {
    stack.item().id(host) == SHIELD_ITEM_ID
}

/// The fraction of the shield cooldown remaining for the local player. Cooldown is per item, so
/// it is read from whichever held hand holds a shield; an empty or non-shield hand reports 0.
fn shield_cooldown_percent(
    host: &dyn ClientHost,
    main_shield: bool,
    off_shield: bool,
) -> f32 {
    let mut percent = 0.0_f32;
    if main_shield {
        percent = host.local_held_cooldown_percent(Hand::Main).unwrap_or(0.0);
    }
    if off_shield {
        let off = host.local_held_cooldown_percent(Hand::Off).unwrap_or(0.0);
        if off > percent {
            percent = off;
        }
    }
    percent
}

fn local_state(host: &dyn ClientHost) -> ShieldState {
    let main_stack = host.local_held_stack(Hand::Main);
    let off_stack = host.local_held_stack(Hand::Off);
    let main_shield = main_stack
        .as_ref()
        .is_some_and(|stack| is_shield(host, stack));
    let off_shield = off_stack
        .as_ref()
        .is_some_and(|stack| is_shield(host, stack));

    // `isHoldingUsableShield`: main hand holds a shield, or off hand holds a shield whose use is
    // not blocked by a usable item in the main hand.
    let main_use_duration = main_stack
        .as_ref()
        .map(|stack| ItemResource::of(stack).use_duration(host).unwrap_or(0))
        .unwrap_or(0);
    let holding_usable_shield = main_shield || (off_shield && main_use_duration == 0);

    let item_use = host.local_item_use();
    let using_item = item_use.is_some();
    let using_shield_stack = host
        .local_item_in_use()
        .is_some_and(|stack| is_shield(host, &stack));
    let using_shield_item = using_item && (using_shield_stack || holding_usable_shield);
    let use_ticks = if using_shield_item {
        item_use.map(|usage| usage.ticks_used).unwrap_or(0)
    } else {
        0
    };

    let cooldown_percent = if main_shield || off_shield {
        shield_cooldown_percent(host, main_shield, off_shield)
    } else {
        0.0
    };

    logic::derive_state(
        using_item,
        using_shield_stack,
        holding_usable_shield,
        use_ticks,
        cooldown_percent,
    )
}

/// The local player's current shield tint from the host. Used on the client tick; the render
/// hooks read the `LOCAL_TINT` it stores instead.
fn local_tint(host: &dyn ClientHost, config: Option<&Config>) -> Color {
    let Some(config) = config.filter(|config| config.mod_enabled) else {
        return Color::WHITE;
    };
    if host.local_player().is_none() {
        return Color::WHITE;
    }
    logic::get_color(config, true, false, local_state(host))
}

/// The tint for another player: the cached settings and the tracked remote state only, with no
/// host call. `None` settings (mod off or not read yet) draw untinted.
fn other_tint(entity_id: u32) -> Color {
    let config = *CACHED_CONFIG
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match config {
        Some(config) if config.mod_enabled => REMOTE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .tint_for(&config, entity_id),
        _ => Color::WHITE,
    }
}

// --- Hooks ----------------------------------------------------------------------------------

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &mod_api::RegistrationContext) {
        let settings: [(SettingSpec, &str); 11] = [
            (
                SettingSpec::toggle("mod_enabled", "shieldstatus.setting.mod_enabled", true),
                "shieldstatus.category.general",
            ),
            (
                SettingSpec::choice(
                    "shown_players",
                    "shieldstatus.setting.shown_players",
                    [
                        "shieldstatus.option.all",
                        "shieldstatus.option.self_only",
                        "shieldstatus.option.other_players_only",
                    ],
                    0,
                )
                .tooltip("shieldstatus.setting.shown_players.tooltip"),
                "shieldstatus.category.general",
            ),
            (
                SettingSpec::toggle(
                    "color_interpolation",
                    "shieldstatus.setting.color_interpolation",
                    false,
                )
                .tooltip("shieldstatus.setting.color_interpolation.tooltip"),
                "shieldstatus.category.appearance",
            ),
            (
                SettingSpec::toggle("enabled_tint", "shieldstatus.setting.enabled_tint", true)
                    .tooltip("shieldstatus.setting.enabled_tint.tooltip"),
                "shieldstatus.category.enabled_disabled",
            ),
            (
                SettingSpec::color(
                    "enabled_color",
                    "shieldstatus.setting.enabled_color",
                    logic::DEFAULT_ENABLED_COLOR,
                ),
                "shieldstatus.category.enabled_disabled",
            ),
            (
                SettingSpec::toggle("disabled_tint", "shieldstatus.setting.disabled_tint", true)
                    .tooltip("shieldstatus.setting.disabled_tint.tooltip"),
                "shieldstatus.category.enabled_disabled",
            ),
            (
                SettingSpec::color(
                    "disabled_color",
                    "shieldstatus.setting.disabled_color",
                    logic::DEFAULT_DISABLED_COLOR,
                ),
                "shieldstatus.category.enabled_disabled",
            ),
            (
                SettingSpec::toggle("rising_tint", "shieldstatus.setting.rising_tint", false)
                    .tooltip("shieldstatus.setting.rising_tint.tooltip"),
                "shieldstatus.category.rising_active",
            ),
            (
                SettingSpec::color(
                    "rising_color",
                    "shieldstatus.setting.rising_color",
                    logic::DEFAULT_RISING_COLOR,
                ),
                "shieldstatus.category.rising_active",
            ),
            (
                SettingSpec::toggle("active_tint", "shieldstatus.setting.active_tint", false)
                    .tooltip("shieldstatus.setting.active_tint.tooltip"),
                "shieldstatus.category.rising_active",
            ),
            (
                SettingSpec::color(
                    "active_color",
                    "shieldstatus.setting.active_color",
                    logic::DEFAULT_ACTIVE_COLOR,
                ),
                "shieldstatus.category.rising_active",
            ),
        ];

        for (spec, category) in settings {
            let key = spec.key.clone();
            if registrar.register_setting(spec).is_ok() {
                let _ = registrar.categorize_setting(&key, category);
            }
        }

        registrar.register_key_mapping(
            KeyRegistration::new("cycle_shown_players", "key.keyboard.unknown")
                .label("key.shieldstatus.cycle_shown_players")
                .category("key.category.shieldstatus")
                .context(mod_api::KeyConflictContext::InGame),
        );
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        if host.playing() && host.consume_click(MOD_ID, "cycle_shown_players") {
            let next = read_config(host).shown_players.next();
            host.set_setting(MOD_ID, "shown_players", &next.index().to_string());
            if host.on(MOD_ID) {
                let _ = host.show_action_bar(Text::literal(format!(
                    "Shown Players: {}",
                    next.pretty()
                )));
            }
        }
        let config = host.on(MOD_ID).then(|| read_config(host));
        *CACHED_CONFIG
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = config;
        let tint = local_tint(host, config.as_ref());
        LOCAL_TINT.store(tint.rgb(), Relaxed);
        REMOTE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .tick();
    }

    /// Called once a tick for each humanoid model that holds an item. The snapshot carries both
    /// hands, the hand in use and the use duration, which is enough to track remote players.
    fn get_arm_pose(
        &self,
        host: &dyn ClientHost,
        event: &mut GetArmPoseEvent<'_>,
    ) -> Option<ArmPose> {
        if !host.on(MOD_ID) {
            return None;
        }
        let humanoid = event.humanoid;
        let main_shield = humanoid
            .main_hand
            .is_some_and(|stack| is_shield(host, stack));
        let off_shield = humanoid
            .off_hand
            .is_some_and(|stack| is_shield(host, stack));
        let main_use_duration = humanoid
            .main_hand
            .map(|stack| ItemResource::of(stack).use_duration(host).unwrap_or(0))
            .unwrap_or(0);
        let holding_usable_shield = main_shield || (off_shield && main_use_duration == 0);
        let using_item = humanoid.use_hand.is_some();
        let using_shield_stack = match humanoid.use_hand {
            Some(Hand::Main) => main_shield,
            Some(Hand::Off) => off_shield,
            None => false,
        };
        REMOTE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .observe(
                event.entity_id,
                RemoteSnapshot {
                    using_item,
                    using_shield_stack,
                    holding_usable_shield,
                    use_ticks: humanoid.ticks_using_item.max(0),
                    ..RemoteSnapshot::default()
                },
            );
        None
    }

    /// A shield-disable status (30) starts a 100-tick cooldown for that remote player, the same
    /// rule WalksyLib uses in `handleEntityStatus`.
    fn entity_event_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut EntityEventReceivedEvent,
    ) {
        if event.event != SHIELD_DISABLE_EVENT {
            return;
        }
        let id = event.entity.id();
        if host
            .local_player()
            .is_some_and(|player| player.entity().id() == id)
        {
            return;
        }
        REMOTE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .disable(id);
    }

    /// Reads only the tint cached by `client_tick_post` and the remote tracker: no host call
    /// runs in this uncontained render hook.
    fn render_player_pre(
        &self,
        _host: &dyn ClientHost,
        event: &mut RenderPlayerPreEvent<'_>,
    ) -> Flow {
        let tint = if event.who.local {
            Color::from_rgb(LOCAL_TINT.load(Relaxed) & 0x00FF_FFFF)
        } else {
            other_tint(event.player.id)
        };
        CURRENT_PLAYER_ID.store(u64::from(event.player.id), Relaxed);
        CURRENT_PLAYER_TINT.store(tint.rgb(), Relaxed);
        Flow::Continue
    }

    fn render_worn_equipment(
        &self,
        _host: &dyn ClientHost,
        event: &mut RenderWornEquipmentEvent<'_>,
    ) {
        let is_current = CURRENT_PLAYER_ID.load(Relaxed) == u64::from(event.entity.id);
        let tint = if is_current {
            CURRENT_PLAYER_TINT.load(Relaxed)
        } else {
            WHITE_RGB
        };
        ENTITY_TINT.store(tint, Relaxed);
    }

    /// The local tint is refreshed by `client_tick_post`; this render hook only reads it.
    fn render_gui_pre(&self, _host: &dyn ClientHost, _event: &mut RenderGuiPreEvent) -> Flow {
        Flow::Continue
    }

    /// The local tint is refreshed by `client_tick_post`; this render hook only reads it.
    fn render_hand(&self, _host: &dyn ClientHost, _event: &mut RenderHandEvent<'_, '_>) -> Flow {
        Flow::Continue
    }
}
