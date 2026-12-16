fn render_tint(
    value: (),
    sink: &mut WorldSink<'_>,
    state: &ItemRenderState,
    game: &Game<'_>,
) -> () {
    let _ = value;
    let class = match state.display {
        DisplayContext::FirstPersonLeftHand | DisplayContext::FirstPersonRightHand => 1u8,
        DisplayContext::ThirdPersonLeftHand | DisplayContext::ThirdPersonRightHand => 2u8,
        _ => 0u8,
    };
    if class == 0 {
        return;
    }
    let tint = mod_shieldstatus::native_tint_for_class(class) & 0x00FF_FFFF;
    if tint == 0x00FF_FFFF {
        return;
    }
    let start = mod_shieldstatus::native_render_start();
    if start >= sink.out.len() {
        return;
    }
    let sprites = &game.gui.atlas.sprites;
    let with_patterns = sprites.get("entity/shield/shield_base");
    let without_patterns = sprites.get("entity/shield/shield_base_nopattern");
    if with_patterns.is_none() && without_patterns.is_none() {
        return;
    }
    let tr = (tint >> 16) & 0xFF;
    let tg = (tint >> 8) & 0xFF;
    let tb = tint & 0xFF;
    for vertex in &mut sink.out[start..] {
        let [u, v] = vertex.uv;
        let inside = |rect: &Rect| u >= rect.u0 && u <= rect.u1 && v >= rect.v0 && v <= rect.v1;
        let is_base =
            with_patterns.is_some_and(inside) || without_patterns.is_some_and(inside);
        if is_base {
            let color = vertex.color;
            let r = color & 0xFF;
            let g = (color >> 8) & 0xFF;
            let b = (color >> 16) & 0xFF;
            let a = color & 0xFF00_0000;
            vertex.color =
                a | (((b * tb) / 255) << 16) | (((g * tg) / 255) << 8) | ((r * tr) / 255);
        }
    }
}
