//! The rules of what is kept of a decoder's buffers and of which part of one is read. Nothing here knows the card.

use crate::images::CardCrop;

/// How many buffers of one decoder are kept opened at most: as many as the queue of a surface of the system's has
/// places (`BufferQueueDefs::NUM_BUFFER_SLOTS`), so that no decoder has a buffer opened again and again for want of
/// room. One has a handful.
pub(super) const MAX_BUFFERS_KEPT: usize = 64;

/// A buffer that held none of this many frames is let go of: the decoder no longer writes it. More than the places
/// of a queue, each of which comes round within that many.
pub(super) const FRAMES_UNTIL_LEFT: u64 = 2 * MAX_BUFFERS_KEPT as u64;

/// One of the buffers that are kept.
struct Entry<T> {
  /// Which buffer: its address, which is no other's for as long as the buffer is held.
  buffer: usize,
  /// The frame it held last, counted.
  frame: u64,
  opened: T,
}

/// The buffers of a decoder that were opened, all of one shape `S`: what a buffer has to share with the others to be
/// of the same decoder (its size, its format, its colors).
pub(super) struct Kept<S, T> {
  shape: Option<S>,
  entries: Vec<Entry<T>>,
  frame: u64,
}

impl<S, T> Default for Kept<S, T> {
  fn default() -> Self {
    Self {
      shape: None,
      entries: Vec::new(),
      frame: 0,
    }
  }
}

impl<S: PartialEq, T> Kept<S, T> {
  /// Another frame is to be read, from `buffer` of `shape`. Gives what is to be let go of: every buffer of another
  /// shape, for its decoder is gone, those no frame came in for [`FRAMES_UNTIL_LEFT`], and the ones longest unread
  /// where a new buffer has no room.
  #[must_use]
  pub(super) fn turn_to(&mut self, buffer: usize, shape: S) -> Vec<T> {
    self.frame += 1;
    let now = self.frame;
    if self.shape.as_ref() != Some(&shape) {
      self.shape = Some(shape);
      return self.take_all();
    }
    if let Some(entry) = self.entries.iter_mut().find(|entry| entry.buffer == buffer) {
      entry.frame = now;
    }
    let mut left: Vec<T> = self
      .entries
      .extract_if(.., |entry| now - entry.frame >= FRAMES_UNTIL_LEFT)
      .map(|entry| entry.opened)
      .collect();
    while self.entries.len() >= MAX_BUFFERS_KEPT && self.of(buffer).is_none() {
      let oldest = (0..self.entries.len()).min_by_key(|index| self.entries[*index].frame);
      left.extend(oldest.map(|index| self.entries.swap_remove(index).opened));
    }
    left
  }

  /// What was opened of `buffer`, where it is kept.
  pub(super) fn of(&self, buffer: usize) -> Option<&T> {
    self
      .entries
      .iter()
      .find(|entry| entry.buffer == buffer)
      .map(|entry| &entry.opened)
  }

  /// Keeps what was opened of `buffer`, the one turned to last.
  pub(super) fn keep(&mut self, buffer: usize, opened: T) {
    debug_assert!(self.of(buffer).is_none() && self.entries.len() < MAX_BUFFERS_KEPT);
    self.entries.push(Entry {
      buffer,
      frame: self.frame,
      opened,
    });
  }

  /// Everything that is kept, which is kept no more.
  #[must_use]
  pub(super) fn take_all(&mut self) -> Vec<T> {
    self.entries.drain(..).map(|entry| entry.opened).collect()
  }
}

/// The part of a buffer `wide` by `high` that is the picture: the part `crop` says, or without it the part at the
/// top left corner that is as large as `picture`. `None` where there is nothing of it, or not all of it is in the
/// buffer.
pub(super) fn visible(crop: Option<CardCrop>, picture: (u32, u32), (wide, high): (u32, u32)) -> Option<CardCrop> {
  let crop = crop.unwrap_or(CardCrop {
    left: 0,
    top: 0,
    width: picture.0.min(wide),
    height: picture.1.min(high),
  });
  let inside = |at: u32, length: u32, all: u32| length > 0 && at.checked_add(length).is_some_and(|end| end <= all);
  (inside(crop.left, crop.width, wide) && inside(crop.top, crop.height, high)).then_some(crop)
}

/// Where in a buffer the shader reads (`shaders/hardware_buffer.frag`), in parts of one.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Part {
  /// The picture's top left corner.
  offset: [f32; 2],
  /// Its size.
  scale: [f32; 2],
  /// The first and the last place that is read: what is past the picture in its buffer is no part of it.
  least: [f32; 2],
  most: [f32; 2],
}

impl Part {
  /// The part `crop` of a buffer `wide` by `high`. Where the card mixes neighbouring samples (`filtered`), a whole
  /// pixel is kept from an edge that lies inside the buffer, for a sample of color is two pixels wide.
  pub(super) fn of(crop: CardCrop, (wide, high): (u32, u32), filtered: bool) -> Self {
    let within = if filtered { 1.0 } else { 0.5 };
    let side = |at: u32, length: u32, all: u32| {
      let (start, end) = (at as f32, (at + length) as f32);
      let least = if at > 0 { start + within } else { 0.0 };
      let most = if at + length < all { end - within } else { end };
      // A picture of a pixel or two has no such place between its edges: its middle is read.
      let (least, most) = if least <= most {
        (least, most)
      } else {
        ((start + end) / 2.0, (start + end) / 2.0)
      };
      [start, length as f32, least, most].map(|place| place / all as f32)
    };
    let x = side(crop.left, crop.width, wide);
    let y = side(crop.top, crop.height, high);
    let both = |index: usize| [x[index], y[index]];
    Self {
      offset: both(0),
      scale: both(1),
      least: both(2),
      most: both(3),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A decoder's four buffers, round and round: each is opened once.
  #[test]
  fn a_decoders_buffers_are_opened_once_each() {
    let mut kept: Kept<u32, usize> = Kept::default();
    let mut opened = 0;
    for frame in 0..1000 {
      let buffer = 100 + frame % 4;
      assert!(kept.turn_to(buffer, 720).is_empty(), "nothing is left at frame {frame}");
      if kept.of(buffer).is_none() {
        kept.keep(buffer, buffer);
        opened += 1;
      }
      assert_eq!(kept.of(buffer), Some(&buffer));
    }
    assert_eq!(opened, 4);
  }

  /// The stream changes its size: the buffers of the decoder before are let go of with the first frame of the new
  /// one, though one of the new ones had the address of an old one.
  #[test]
  fn buffers_of_another_shape_are_let_go_of_at_once() {
    let mut kept: Kept<u32, &str> = Kept::default();
    for (buffer, opened) in [(1, "a"), (2, "b"), (3, "c")] {
      assert!(kept.turn_to(buffer, 720).is_empty());
      kept.keep(buffer, opened);
    }
    let mut left = kept.turn_to(2, 1080);
    left.sort_unstable();
    assert_eq!(left, ["a", "b", "c"]);
    assert_eq!(kept.of(2), None, "the buffer of that address is another one");
    kept.keep(2, "d");
    assert_eq!(kept.take_all(), ["d"]);
  }

  /// A decoder of the same size takes the place of another: the buffers of the one before are left, once no frame
  /// came in them for long enough and not sooner.
  #[test]
  fn buffers_no_frame_comes_in_are_let_go_of() {
    let mut kept: Kept<u32, usize> = Kept::default();
    for buffer in 1..=3 {
      assert!(kept.turn_to(buffer, 720).is_empty());
      kept.keep(buffer, buffer);
    }
    let mut left = Vec::new();
    for frame in 0..FRAMES_UNTIL_LEFT {
      let buffer = 10 + frame as usize % 2;
      left.extend(kept.turn_to(buffer, 720));
      if kept.of(buffer).is_none() {
        kept.keep(buffer, buffer);
      }
      assert_eq!(left.is_empty(), frame + 3 < FRAMES_UNTIL_LEFT, "frame {frame}");
    }
    assert_eq!(left, [1, 2, 3]);
  }

  /// A decoder that gives a new buffer with every frame does not have them all kept, and the one longest unread is
  /// the one that goes.
  #[test]
  fn no_more_buffers_are_kept_than_a_queue_has_places() {
    let mut kept: Kept<u32, usize> = Kept::default();
    for buffer in 0..5 * MAX_BUFFERS_KEPT {
      let left = kept.turn_to(buffer, 720);
      let expected: Vec<usize> = buffer.checked_sub(MAX_BUFFERS_KEPT).into_iter().collect();
      assert_eq!(left, expected);
      kept.keep(buffer, buffer);
      assert!(kept.entries.len() <= MAX_BUFFERS_KEPT);
    }
  }

  fn crop(left: u32, top: u32, width: u32, height: u32) -> CardCrop {
    CardCrop {
      left,
      top,
      width,
      height,
    }
  }

  #[test]
  fn a_picture_is_the_part_the_decoder_says_and_never_outside_its_buffer() {
    let buffer = (1920, 1088);
    let said = crop(0, 0, 1920, 1080);
    assert_eq!(visible(Some(said), (1920, 1080), buffer), Some(said));
    assert_eq!(visible(None, (1920, 1080), buffer), Some(said));
    assert_eq!(visible(None, (4000, 4000), buffer), Some(crop(0, 0, 1920, 1088)));
    for wrong in [
      crop(0, 0, 0, 1080),
      crop(0, 9, 1920, 1080),
      crop(1, 0, 1920, 1080),
      crop(u32::MAX, 0, 2, 2),
    ] {
      assert_eq!(visible(Some(wrong), (1920, 1080), buffer), None, "{wrong:?}");
    }
  }

  /// The middle of each of the picture's pixels is read where it is, and a mixed sample never reaches what the
  /// decoder left below the picture.
  #[test]
  fn what_is_past_the_picture_is_not_read() {
    let size = (1920_u32, 1088_u32);
    let all = Part::of(crop(0, 0, 1920, 1088), size, true);
    assert_eq!((all.least, all.most), ([0.0, 0.0], [1.0, 1.0]));

    let near = |value: f32, wanted: f32| (value - wanted).abs() < 1e-3;
    let filtered = Part::of(crop(0, 0, 1920, 1080), size, true);
    assert!(near(filtered.most[1] * 1088.0, 1079.0) && filtered.most[0] == 1.0);
    let nearest = Part::of(crop(16, 8, 640, 480), size, false);
    assert!(near(nearest.least[0] * 1920.0, 16.5) && near(nearest.most[0] * 1920.0, 655.5));
    assert!(near(nearest.least[1] * 1088.0, 8.5) && near(nearest.most[1] * 1088.0, 487.5));

    let one = Part::of(crop(4, 4, 1, 1), size, true);
    assert_eq!(one.least, one.most);
    assert!(near(one.least[0] * 1920.0, 4.5));
  }
}
