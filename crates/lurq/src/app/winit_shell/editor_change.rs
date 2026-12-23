//! What changed between two texts of an input, and places in a text as Java counts them.
//!
//! Android's editor tells the whole text after each change; see `android_text`.

use std::ops::Range;

/// The part of `before` that is not in `after`, and what `after` has in its place.
pub(super) fn change<'a>(before: &str, after: &'a str) -> (Range<usize>, &'a str) {
  let start: usize = before
    .chars()
    .zip(after.chars())
    .take_while(|(one, other)| one == other)
    .map(|(one, _)| one.len_utf8())
    .sum();
  let end: usize = before[start..]
    .chars()
    .rev()
    .zip(after[start..].chars().rev())
    .take_while(|(one, other)| one == other)
    .map(|(one, _)| one.len_utf8())
    .sum();
  (start..before.len() - end, &after[start..after.len() - end])
}

/// How many UTF-16 units come before `byte`.
pub(super) fn utf16_of(text: &str, byte: usize) -> usize {
  text
    .char_indices()
    .take_while(|(at, _)| *at < byte)
    .map(|(_, letter)| letter.len_utf16())
    .sum()
}

/// The byte a place in UTF-16 units is at; one in the middle of a character, or past the end, is the next there is.
pub(super) fn byte_of(text: &str, utf16: usize) -> usize {
  let mut units = 0;
  for (at, letter) in text.char_indices() {
    if units >= utf16 {
      return at;
    }
    units += letter.len_utf16();
  }
  text.len()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_change_is_the_part_that_differs() {
    for (before, after, range, text) in [
      ("", "п", 0..0, "п"),
      ("превет мир", "привет мир", 4..6, "и"),
      ("aaa", "aaaa", 3..3, "a"),
      ("aaaa", "aaa", 3..4, ""),
      ("a👍b", "a👎b", 1..5, "👎"),
      ("abab", "ab", 2..4, ""),
      ("same", "same", 4..4, ""),
    ] {
      let (found, put) = change(before, after);
      assert_eq!((found.clone(), put), (range, text), "{before:?} to {after:?}");
      let mut made = before.to_owned();
      made.replace_range(found, put);
      assert_eq!(made, after);
    }
  }

  #[test]
  fn places_are_counted_in_utf16_units_and_in_bytes() {
    let text = "é😀я";
    for (byte, utf16) in [(0, 0), (2, 1), (6, 3), (8, 4)] {
      assert_eq!(utf16_of(text, byte), utf16);
      assert_eq!(byte_of(text, utf16), byte);
    }
    assert_eq!(byte_of(text, 2), 6, "in the middle of the emoji: the next place");
    assert_eq!(byte_of(text, 99), text.len());
  }
}
