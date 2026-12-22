fn shield_disable_broadcast(game: &mut Game<'_>) {
    if game.lan_acting_uuid.is_some() {
        return;
    }
    let Some(id) = game.player.as_ref().map(|player| player.entity_id as u32) else {
        return;
    };
    let Some(epoch) = game.native_lifecycle.epoch() else {
        return;
    };
    mod_shieldstatus::native_server_shield_disable(
        game,
        mod_api::EntityRef::new(epoch, id),
    );
}
