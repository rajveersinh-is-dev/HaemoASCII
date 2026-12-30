pub mod catalog;
pub mod font;
pub mod games;
pub mod grid;
pub mod pets;
pub mod scenes;
pub mod tiles;

pub use catalog::{
    find_wallpaper, id_hash, wallpapers_in_category, Category, SceneKind, WallpaperMeta,
    ALL_WALLPAPERS,
};
pub use font::{
    big_text_width, draw_big_text, glyph_5x7, GlyphAtlas, ATLAS_COLS, ATLAS_ROWS, BIG_TEXT_HEIGHT,
    FIRST_ASCII, GLYPH_COUNT, GLYPH_H, GLYPH_W, LAST_ASCII,
};
pub use games::{GameInput, GamesState};
pub use grid::{unicode_to_ascii, CellGrid};
pub use pets::PetOverlay;
pub use scenes::{PhotoBuffer, SceneEngine};
pub use tiles::{render_bg, render_layout, render_tiles_overlay, TileBox};

#[cfg(test)]
mod tests {
    use super::*;
    use haemocore::{LayoutDoc, LiveData, MouseState, PetKind, TileSpec, TileType};
    use std::collections::HashSet;

    #[test]
    fn catalog_has_118_unique_wallpapers_across_13_categories() {
        assert_eq!(
            ALL_WALLPAPERS.len(),
            118,
            "Expected exact count of 118 wallpapers"
        );
        let mut ids = HashSet::new();
        let mut cats = HashSet::new();
        for wp in ALL_WALLPAPERS {
            assert!(ids.insert(wp.id), "Duplicate wallpaper ID: {}", wp.id);
            cats.insert(wp.category);
        }
        assert_eq!(cats.len(), 13, "Expected all 13 categories to be populated");
    }

    #[test]
    fn all_118_wallpapers_render_non_empty_frames() {
        let mut grid = CellGrid::new(80, 28);
        let mut engine = SceneEngine::new("matrix");
        let live = LiveData::default();
        let mouse = MouseState {
            x: 0.5,
            y: 0.5,
            inside: true,
            down: false,
            click_pulse: 0.0,
        };

        for wp in ALL_WALLPAPERS {
            engine.set_wallpaper(wp.id);
            engine.time = 1.25;
            engine.render(&mut grid, &live, &mouse);
            assert!(
                grid.non_empty_count() > 0,
                "Wallpaper '{}' ({:?}) rendered an empty frame",
                wp.id,
                wp.scene_kind
            );
        }
    }

    #[test]
    fn tile_layout_renders_all_13_tile_types_with_valid_boxes() {
        let mut doc = LayoutDoc::default_layout();
        doc.tiles.clear();
        for (idx, &tt) in TileType::ALL.iter().enumerate() {
            let x = 0.2 + (idx % 3) as f32 * 0.3;
            let y = 0.15 + (idx / 3) as f32 * 0.18;
            doc.tiles.push(TileSpec::new(format!("t_{idx}"), tt, x, y));
        }

        let mut grid = CellGrid::new(100, 40);
        let live = LiveData::default();
        let mouse = MouseState::default();
        for bg_style in [
            "sterne", "verlauf", "punkte", "regen", "wellen", "matrix", "leer",
        ] {
            doc.bg.style = bg_style.into();
            let boxes = render_layout(&mut grid, &doc, 2.0, &live, &mouse);
            assert_eq!(boxes.len(), 13);
            for b in &boxes {
                assert!(
                    b.x0 >= 0.0 && b.x1 <= 1.0 && b.x0 < b.x1,
                    "Invalid X box bounds: {b:?}"
                );
                assert!(
                    b.y0 >= 0.0 && b.y1 <= 1.0 && b.y0 < b.y1,
                    "Invalid Y box bounds: {b:?}"
                );
            }
        }
        assert!(grid.non_empty_count() > 50);
    }

    #[test]
    fn glyph_atlas_dimensions_and_ascii_coverage() {
        let atlas = GlyphAtlas::new();
        assert_eq!(atlas.width, ATLAS_COLS * GLYPH_W);
        assert_eq!(atlas.height, ATLAS_ROWS * GLYPH_H);
        assert_eq!(atlas.atlas_pixels.len(), atlas.width * atlas.height);
        assert_eq!(GLYPH_COUNT, 95);

        for ch in (FIRST_ASCII + 1)..=LAST_ASCII {
            let mut sum = 0.0f32;
            for py in 0..GLYPH_H {
                for px in 0..GLYPH_W {
                    sum += atlas.sample_glyph(ch, px, py);
                }
            }
            assert!(
                sum > 0.0,
                "Glyph '{}' (code {ch}) is completely empty",
                ch as char
            );
        }
    }

    #[test]
    fn pet_overlay_renders_cat_and_goldfish() {
        let mut grid = CellGrid::new(60, 24);
        let mouse = MouseState {
            x: 0.4,
            y: 0.6,
            inside: true,
            down: false,
            click_pulse: 0.5,
        };

        for kind in [PetKind::Cat, PetKind::Goldfish] {
            grid.clear(haemocore::Rgb::BLACK);
            let mut pet = PetOverlay::new(kind);
            pet.update(0.05, &mouse, false);
            pet.render(&mut grid, 1.0);
            assert!(grid.non_empty_count() > 0, "Pet {kind:?} rendered empty");
        }
    }
}
