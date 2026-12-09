pub(super) struct Tile<'a> {
    pub(super) origin: (usize, usize),
    pub(super) rows: Vec<&'a mut [f32]>,
}

impl Tile<'_> {
    pub(super) fn size(&self) -> (usize, usize) {
        (self.rows[0].len() / 3, self.rows.len())
    }
}

pub(super) fn tiles(out: &mut [f32], w: usize, tile: usize) -> Vec<Tile<'_>> {
    let across = w.div_ceil(tile);
    let mut tiles: Vec<Tile<'_>> = Vec::new();
    for (y, row) in out.chunks_mut(w * 3).enumerate() {
        for (col, segment) in row.chunks_mut(tile * 3).enumerate() {
            let k = (y / tile) * across + col;
            if k == tiles.len() {
                tiles.push(Tile {
                    origin: (col * tile, y - y % tile),
                    rows: Vec::with_capacity(tile),
                });
            }
            tiles[k].rows.push(segment);
        }
    }
    tiles
}
