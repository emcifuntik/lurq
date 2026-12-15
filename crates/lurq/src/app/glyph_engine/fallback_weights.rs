//! The platform's fallback families at every weight (issue #382).
//!
//! cosmic-text (checked through 0.19) takes a face of a script's or the common fallback family only where its
//! weight equals the one asked for, or where it is a variable face whose `wght` axis covers it. Segoe UI has no
//! Medium face, so text at 500 in a family with no glyphs for a script (Cyrillic in a Latin-only font) passed every
//! fallback family by and was drawn in whatever face came next among all the others: a variable monospace font the
//! app loaded, which matches any weight, so every letter stood in a cell of its own.
//!
//! The faces of a fallback family are given at every weight from 100 to 900 they lack, each the face CSS font
//! matching picks for that weight: an entry of the font database at that weight over the same font data. cosmic-text
//! then finds the family at the weight asked for, and draws its nearest face, as [`super::face_weight`] does for the
//! family asked for. A family with a variable face covers its weights already and is left as it is.

use std::{collections::HashSet, sync::OnceLock};

use cosmic_text::{
  Fallback, Family,
  fontdb::{Database, Query, Stretch, Style, Weight},
};
use unicode_script::{Script, UnicodeScript};

use super::face_weight::weight_axis;

/// The weights every fallback family is given.
const WEIGHTS: [u16; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];

/// The locales cosmic-text's lists name other families for, Han by them.
const LOCALES: [&str; 5] = ["en", "ja", "ko", "zh-HK", "zh-TW"];

/// Every family the platform's fallback lists name: the common ones and those of every script.
fn fallback_families(fallback: &dyn Fallback) -> Vec<&'static str> {
  static SCRIPTS: OnceLock<Vec<Script>> = OnceLock::new();
  // The scripts of the characters, read every 16: a script's letters start a block of the standard, which starts at
  // a multiple of 16.
  let scripts = SCRIPTS.get_or_init(|| {
    let mut seen = HashSet::new();
    (0..=0x10FFFF_u32)
      .step_by(16)
      .filter_map(char::from_u32)
      .map(|letter| letter.script())
      .filter(|script| seen.insert(*script))
      .collect()
  });
  let mut families: Vec<&'static str> = fallback.common_fallback().to_vec();
  for script in scripts {
    for locale in LOCALES {
      families.extend_from_slice(fallback.script_fallback(*script, locale));
    }
  }
  let mut seen = HashSet::new();
  families.retain(|family| seen.insert(*family));
  families
}

/// Gives each family of the platform's fallback lists that `db` holds, in each style it has, the weights it lacks.
pub(super) fn fill_fallback_weights(db: &mut Database, fallback: &dyn Fallback) {
  for family in fallback_families(fallback) {
    fill_family(db, family);
  }
}

/// Gives `family` in `db` the weights it lacks, each as the face CSS matching picks for it.
fn fill_family(db: &mut Database, family: &str) {
  let faces: Vec<_> = db
    .faces()
    .filter(|face| face.families.iter().any(|(name, _)| name == family))
    .map(|face| (face.id, face.style, face.weight))
    .collect();
  if faces.is_empty() || faces.iter().any(|(id, ..)| weight_axis(db, *id).is_some()) {
    return;
  }
  let styles: HashSet<Style> = faces.iter().map(|(_, style, _)| *style).collect();
  let mut added = Vec::new();
  for style in styles {
    for weight in WEIGHTS {
      if faces
        .iter()
        .any(|(_, face_style, face_weight)| *face_style == style && face_weight.0 == weight)
      {
        continue;
      }
      let nearest = db.query(&Query {
        families: &[Family::Name(family)],
        weight: Weight(weight),
        stretch: Stretch::Normal,
        style,
      });
      let Some(mut info) = nearest.and_then(|id| db.face(id)).cloned() else {
        continue;
      };
      // Only a face of its own style: a regular face does not stand for an italic one.
      if info.style != style {
        continue;
      }
      info.weight = Weight(weight);
      added.push(info);
    }
  }
  for info in added {
    db.push_face_info(info);
  }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
  use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, PlatformFallback, Shaping};

  use super::*;

  /// Segoe UI with no Medium face, as Windows ships it, a variable monospace font that has Cyrillic (Cascadia Mono)
  /// whose default instance is Medium, and a family of Latin letters only (lurq's weight probe), in one database.
  fn fonts() -> Option<Database> {
    let mut db = Database::new();
    for file in [
      "segoeui.ttf",
      "segoeuib.ttf",
      "segoeuil.ttf",
      "segoeuisl.ttf",
      "seguisb.ttf",
      "CascadiaMono.ttf",
    ] {
      db.load_font_file(format!("C:\\Windows\\Fonts\\{file}")).ok()?;
    }
    let probe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/weight_probe");
    for face in ["Regular", "Medium", "SemiBold", "Bold"] {
      db.load_font_file(probe.join(format!("LurqWeightProbe-{face}.ttf")))
        .ok()?;
    }
    // A variable face says the weight of its default instance; that of Geist Mono, the issue's, is nearer 500 than
    // Cascadia Mono's 400, and it comes first among all the faces at Medium.
    let mono = db.faces().find(|face| face.families[0].0 == "Cascadia Mono")?.clone();
    db.remove_face(mono.id);
    db.push_face_info(cosmic_text::fontdb::FaceInfo {
      weight: Weight(500),
      ..mono
    });
    Some(db)
  }

  /// The families of the faces that draw `text` in the probe's family at `weight`.
  fn drawn_in(fonts: &mut FontSystem, text: &str, weight: u16) -> Vec<String> {
    let mut buffer = Buffer::new(fonts, Metrics::new(14.0, 20.0));
    let attrs = Attrs::new()
      .family(Family::Name("Lurq Weight Probe"))
      .weight(Weight(weight));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let mut families: Vec<String> = buffer
      .layout_runs()
      .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.font_id).collect::<Vec<_>>())
      .filter_map(|id| fonts.db().face(id).map(|face| face.families[0].0.clone()))
      .collect();
    families.dedup();
    families
  }

  // Issue #382: Cyrillic in a Latin-only family falls back to Segoe UI at every weight, Medium too, and not to a
  // variable monospace font that matches any weight.
  #[test]
  fn a_script_the_family_lacks_falls_back_to_the_platforms_family_at_every_weight() {
    let Some(db) = fonts() else {
      return;
    };
    let mut before = FontSystem::new_with_locale_and_db("en-US".into(), db.clone());
    assert_eq!(
      drawn_in(&mut before, "Бекенд", 500),
      ["Cascadia Mono"],
      "cosmic-text by itself passes Segoe UI by at Medium"
    );
    let mut db = db;
    fill_fallback_weights(&mut db, &PlatformFallback);
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    for weight in [300, 400, 500, 600, 700, 800] {
      assert_eq!(drawn_in(&mut fonts, "Бекенд", weight), ["Segoe UI"], "at {weight}");
    }
    let mixed = drawn_in(&mut fonts, "aБa", 500);
    assert!(
      mixed.contains(&"Lurq Weight Probe".to_owned()) && mixed.contains(&"Segoe UI".to_owned()),
      "{mixed:?}"
    );
  }

  #[test]
  fn a_filled_weight_is_the_face_css_matching_picks() {
    let Some(mut db) = fonts() else {
      return;
    };
    fill_family(&mut db, "Segoe UI");
    let at = |db: &Database, weight: u16| {
      db.faces()
        .find(|face| face.families[0].0 == "Segoe UI" && face.weight.0 == weight && face.style == Style::Normal)
        .map(|face| face.post_script_name.clone())
    };
    // 500 is the regular face, as CSS takes the lighter side up to 500; 800 the bold, 100 the light.
    assert_eq!(at(&db, 500), at(&db, 400));
    assert_eq!(at(&db, 800), at(&db, 700));
    assert_eq!(at(&db, 100), at(&db, 300));
    // Cascadia Mono is variable: it covers its weights itself.
    assert_eq!(
      db.faces().filter(|face| face.families[0].0 == "Cascadia Mono").count(),
      1
    );
  }
}
