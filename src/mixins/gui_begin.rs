fn render_begin(batch: &mut HudBatch) {
    mod_shieldstatus::native_render_begin(batch.vertices.len());
}
