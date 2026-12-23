//! Android's clipboard, in the shape of `arboard`, which has no Android. The system gives it to Java only, and nothing
//! here asks Java for it yet: it never opens, so nothing is copied and nothing is read.

use std::{borrow::Cow, path::PathBuf};

pub(super) struct ImageData<'a> {
  pub width: usize,
  pub height: usize,
  pub bytes: Cow<'a, [u8]>,
}

pub(super) enum Clipboard {}

impl Clipboard {
  pub(super) fn new() -> Result<Self, ()> {
    Err(())
  }
  pub(super) fn set_text(&mut self, _: String) -> Result<(), ()> {
    match *self {}
  }
  pub(super) fn get_text(&mut self) -> Result<String, ()> {
    match *self {}
  }
  pub(super) fn get_image(&mut self) -> Result<ImageData<'static>, ()> {
    match *self {}
  }
  pub(super) fn set_image(&mut self, _: ImageData<'_>) -> Result<(), ()> {
    match *self {}
  }
  pub(super) fn get(&mut self) -> &mut Self {
    self
  }
  pub(super) fn set(&mut self) -> Files<'_> {
    Files(self)
  }
  pub(super) fn file_list(&mut self) -> Result<Vec<PathBuf>, ()> {
    match *self {}
  }
}

pub(super) struct Files<'a>(&'a mut Clipboard);

impl Files<'_> {
  pub(super) fn file_list(self, _: &[PathBuf]) -> Result<(), ()> {
    match *self.0 {}
  }
}
