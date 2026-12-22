//! Shield Statuses for Horizon: a native port of Shield Statuses 4.2.2 by Walksy.
//!
//! The mod tints shields by state: enabled, disabled (cooldown), rising and active. The local
//! player's state comes from the client host (held stacks, item use, cooldown). Another player's
//! held items and use state come from the humanoid arm-pose snapshot the game asks for once a
//! tick; their cooldown comes from the shield-disable entity event (status 30). Rendering goes
//! through native mixins on the item renderer; this crate holds the settings, the keybind and
//! the state shared with those mixins.

mod logic;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use mod_api::{
    self, ArmPose, ClientAttackTargetEvent, ClientHost, ClientTickPostEvent, ClientboundPlayPacket,
    EntityEventReceivedEvent, Flow, GetArmPoseEvent, Hand, Hooks, Identifier, ItemResource,
    KeyRegistration, PlayerShieldDisableEvent, Registrar, RenderGuiPreEvent, RenderHandEvent,
    RenderPlayerPreEvent, RenderWornEquipmentEvent, ServerHost, SettingSpec, Text,
};

use logic::{
    ATTACK_BLOCKING_TICKS, Color, Config, MOD_ID, REMOTE_COOLDOWN_TICKS, SHIELD_DISABLE_EVENT,
    ShieldState, ShownPlayers, is_axe, shield_disable_packet_body,
};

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

/// Count of client ticks, used to age the per-entity remote snapshots.
static CLIENT_TICK: AtomicU64 = AtomicU64::new(0);

/// A snapshot older than this many ticks is ignored (the entity stopped holding an item or left).
const SNAPSHOT_MAX_AGE: u64 = 4;

/// One remote humanoid's equipment and item-use state, taken from the arm-pose snapshot.
#[derive(Clone, Copy)]
struct RemoteSnapshot {
    tick: u64,
    using_item: bool,
    using_shield_stack: bool,
    holding_usable_shield: bool,
    use_ticks: i32,
}

/// Latest snapshot for each remote entity id.
static REMOTE_SNAPSHOTS: Mutex<Vec<(u32, RemoteSnapshot)>> = Mutex::new(Vec::new());
/// Ticks left of each remote player's shield cooldown, keyed by entity id.
static REMOTE_COOLDOWNS: Mutex<Vec<(u32, u16)>> = Mutex::new(Vec::new());

fn set_remote_cooldown(entity_id: u32) {
    let mut cooldowns = REMOTE_COOLDOWNS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, ticks)) = cooldowns
        .iter_mut()
        .find(|(entity, _)| *entity == entity_id)
    {
        *ticks = REMOTE_COOLDOWN_TICKS;
    } else {
        cooldowns.push((entity_id, REMOTE_COOLDOWN_TICKS));
    }
}

fn remote_snapshot(entity_id: u32) -> Option<RemoteSnapshot> {
    let tick = CLIENT_TICK.load(Relaxed);
    let snapshots = REMOTE_SNAPSHOTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let snapshot = snapshots
        .iter()
        .find(|(id, _)| *id == entity_id)
        .map(|(_, snapshot)| *snapshot)?;
    (tick.saturating_sub(snapshot.tick) <= SNAPSHOT_MAX_AGE).then_some(snapshot)
}

// --- Mixin entry points (called from src/mixins/*.rs) ---------------------------------------

/// Remembers the vertex count before a resolved item is submitted.
pub fn native_render_begin(len: usize) {
    RENDER_START.store(len, Relaxed);
}

/// The vertex index recorded before the current item submission.
pub fn native_render_start() -> usize {
    RENDER_START.load(Relaxed)
}

/// Server-side shield disable broadcast. The `player_shield_disable` hook covers guests; a
/// mixin calls this for the local host, whose disable Horizon does not report through the hook.
/// Watchers get the vanilla shield-disable entity event (30), and an integrated host also
/// records the cooldown in its own client state.
pub fn native_server_shield_disable(host: &mut dyn ServerHost, entity: mod_api::EntityRef) {
    let id = entity.id();
    set_remote_cooldown(id);
    let Ok(packet_id) = Identifier::parse("minecraft:entity_event") else {
        return;
    };
    let body = shield_disable_packet_body(id).to_vec();
    if let Some(viewers) = entity.trackers(&*host) {
        for viewer in viewers {
            let packet = ClientboundPlayPacket::new(packet_id.clone(), body.clone());
            let _ = host.player_send_packet(viewer, packet);
        }
    }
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

/// The local player's current shield tint. White when the mod is off, no world is open, or the
/// settings hide the local player.
fn local_tint(host: &dyn ClientHost) -> Color {
    if !host.on(MOD_ID) || host.local_player().is_none() {
        return Color::WHITE;
    }
    let config = read_config(host);
    if !config.mod_enabled {
        return Color::WHITE;
    }
    logic::get_color(&config, true, false, local_state(host))
}

/// The state of another player, from the last arm-pose snapshot and the remote cooldown
/// tracked from shield-disable entity events. `None` when no fresh snapshot exists (the caller
/// then uses the enabled colour).
fn remote_state_for(entity_id: u32) -> Option<ShieldState> {
    let snapshot = remote_snapshot(entity_id)?;
    let remaining = {
        let cooldowns = REMOTE_COOLDOWNS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cooldowns
            .iter()
            .find(|(id, _)| *id == entity_id)
            .map_or(0, |(_, ticks)| *ticks)
    };
    let cooldown_percent = f32::from(remaining) / f32::from(REMOTE_COOLDOWN_TICKS);
    Some(logic::derive_state(
        snapshot.using_item,
        snapshot.using_shield_stack,
        snapshot.holding_usable_shield,
        snapshot.use_ticks,
        cooldown_percent,
    ))
}

/// The tint for any other player: the same colour rules as the local player, using the state
/// tracked for that entity. With no fresh remote state the enabled colour is used.
fn other_tint(host: &dyn ClientHost, entity_id: u32) -> Color {
    if !host.on(MOD_ID) {
        return Color::WHITE;
    }
    let config = read_config(host);
    if !config.mod_enabled {
        return Color::WHITE;
    }
    logic::get_color(
        &config,
        false,
        false,
        remote_state_for(entity_id).unwrap_or_default(),
    )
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
        let tint = local_tint(host);
        LOCAL_TINT.store(tint.rgb(), Relaxed);

        let tick = CLIENT_TICK.fetch_add(1, Relaxed) + 1;
        {
            let mut cooldowns = REMOTE_COOLDOWNS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cooldowns.retain_mut(|(_, ticks)| {
                *ticks = ticks.saturating_sub(1);
                *ticks > 0
            });
        }
        {
            let mut snapshots = REMOTE_SNAPSHOTS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            snapshots.retain(|(_, snapshot)| {
                tick.saturating_sub(snapshot.tick) <= SNAPSHOT_MAX_AGE
            });
        }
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
        let snapshot = RemoteSnapshot {
            tick: CLIENT_TICK.load(Relaxed),
            using_item,
            using_shield_stack,
            holding_usable_shield,
            use_ticks: humanoid.ticks_using_item.max(0),
        };
        let mut snapshots = REMOTE_SNAPSHOTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((_, entry)) = snapshots
            .iter_mut()
            .find(|(id, _)| *id == event.entity_id)
        {
            *entry = snapshot;
        } else {
            snapshots.push((event.entity_id, snapshot));
        }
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
        set_remote_cooldown(id);
    }

    /// Server side: a guest's shield was disabled by an axe. Send entity event 30 to every
    /// guest tracking that player; the integrated host also sees it through the shared state.
    fn player_shield_disable(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerShieldDisableEvent<'_>,
    ) {
        let Some(player) = host.player(event.player) else {
            return;
        };
        native_server_shield_disable(host, player.entity());
    }

    /// Client fallback for servers that do not send entity event 30. Like the original's
    /// `handlePlayerAttack` fallback, a local axe hit on a player who has been blocking with a
    /// shield starts the 100-tick remote cooldown at once.
    fn client_attack_target(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientAttackTargetEvent<'_>,
    ) -> Flow {
        if !host.on(MOD_ID) || !read_config(host).mod_enabled {
            return Flow::Continue;
        }
        let Some(main) = host.local_held_stack(Hand::Main) else {
            return Flow::Continue;
        };
        if !is_axe(&main.item().id(host)) {
            return Flow::Continue;
        }
        for target in event.targets.iter() {
            let id = target.id();
            if host
                .local_player()
                .is_some_and(|player| player.entity().id() == id)
            {
                continue;
            }
            let blocking = remote_snapshot(id).is_some_and(|snapshot| {
                snapshot.using_item
                    && snapshot.using_shield_stack
                    && snapshot.use_ticks >= ATTACK_BLOCKING_TICKS
            });
            if blocking {
                set_remote_cooldown(id);
            }
        }
        Flow::Continue
    }

    fn render_player_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderPlayerPreEvent<'_>,
    ) -> Flow {
        let tint = if event.who.local {
            local_tint(host)
        } else {
            other_tint(host, event.player.id)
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

    fn render_gui_pre(&self, host: &dyn ClientHost, _event: &mut RenderGuiPreEvent) -> Flow {
        let tint = local_tint(host);
        LOCAL_TINT.store(tint.rgb(), Relaxed);
        Flow::Continue
    }

    fn render_hand(&self, host: &dyn ClientHost, _event: &mut RenderHandEvent<'_, '_>) -> Flow {
        let tint = local_tint(host);
        LOCAL_TINT.store(tint.rgb(), Relaxed);
        Flow::Continue
    }
}
