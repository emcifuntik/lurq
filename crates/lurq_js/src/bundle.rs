//! The app's modules compiled at build time (design/js-bindings.md §3.7): QuickJS bytecode of each module, with the
//! line map its errors are put back at the source's lines by, and the pictures, videos and sounds it imports. Written
//! by [`build::modules`](crate::build::modules) in `build.rs`, loaded by [`Runtime::bundle`](crate::Runtime::bundle)
//! with no compiler in the binary.
//!
//! Bytecode is tied to the QuickJS that wrote it, and loading bytecode that is not what QuickJS wrote is undefined
//! behaviour: a bundle says which lurq_js, which QuickJS and which byte order wrote it, and is refused by any other.
//! A plugin is never loaded from bytecode.

use std::{collections::HashMap, sync::Arc};

use crate::errors::LineMap;

const MAGIC: &[u8; 8] = b"LURQJS\0\x01";

/// What one bundle is written for: lurq_js's version and QuickJS's.
fn stamp() -> String {
  // SAFETY: QuickJS's version is a static C string.
  let quickjs = unsafe { std::ffi::CStr::from_ptr(rquickjs::qjs::JS_GetVersion()) };
  format!(
    "lurq_js {} on QuickJS-ng {}",
    env!("CARGO_PKG_VERSION"),
    quickjs.to_string_lossy()
  )
}

/// A compiled module: its bytecode, and where each place of the JS it was compiled from was in its source.
pub(crate) struct Compiled {
  pub(crate) bytecode: Arc<[u8]>,
  pub(crate) map: Option<LineMap>,
}

/// The modules and the files of a bundle, by name.
#[derive(Default)]
pub(crate) struct Bundle {
  pub(crate) modules: HashMap<String, Compiled>,
  pub(crate) assets: HashMap<String, Arc<[u8]>>,
}

const MODULE: u8 = 0;
const ASSET: u8 = 1;

impl Bundle {
  /// Reads a bundle; refuses one another lurq_js, another QuickJS or another byte order wrote.
  pub(crate) fn read(bytes: &[u8]) -> Result<Self, String> {
    let mut reader = Reader { bytes };
    if reader.take(MAGIC.len())? != MAGIC {
      return Err("it is not a bundle of lurq_js::build::modules".into());
    }
    let written_by = reader.text()?;
    let big_endian = reader.byte()? == 1;
    if written_by != stamp() || big_endian != cfg!(target_endian = "big") {
      return Err(format!(
        "it was written by {written_by}{}, and this is {}: build it again",
        if big_endian { ", big-endian" } else { "" },
        stamp()
      ));
    }
    let mut bundle = Self::default();
    for _ in 0..reader.number()? {
      let kind = reader.byte()?;
      let name = reader.text()?;
      let data: Arc<[u8]> = reader.block()?.into();
      match kind {
        MODULE => {
          let count = reader.number()? as usize;
          let mut tokens = Vec::with_capacity(count);
          for _ in 0..count {
            tokens.push((reader.number()?, reader.number()?, reader.number()?, reader.number()?));
          }
          let map = (count > 0).then(|| LineMap::new(tokens));
          bundle.modules.insert(name, Compiled { bytecode: data, map });
        }
        ASSET => {
          bundle.assets.insert(name, data);
        }
        _ => return Err(format!("it holds a kind of entry ({kind}) this lurq_js does not know")),
      }
    }
    Ok(bundle)
  }
}

struct Reader<'a> {
  bytes: &'a [u8],
}

impl<'a> Reader<'a> {
  fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
    if self.bytes.len() < count {
      return Err("it ends too early".into());
    }
    let (taken, rest) = self.bytes.split_at(count);
    self.bytes = rest;
    Ok(taken)
  }

  fn byte(&mut self) -> Result<u8, String> {
    Ok(self.take(1)?[0])
  }

  fn number(&mut self) -> Result<u32, String> {
    Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
  }

  fn block(&mut self) -> Result<&'a [u8], String> {
    let count = self.number()? as usize;
    self.take(count)
  }

  fn text(&mut self) -> Result<String, String> {
    String::from_utf8(self.block()?.to_vec()).map_err(|_| "a name in it is not UTF-8".to_owned())
  }
}

/// Writes a bundle (`build::modules`).
#[cfg(feature = "compiler")]
pub(crate) struct Writer {
  bytes: Vec<u8>,
  count: u32,
}

#[cfg(feature = "compiler")]
impl Writer {
  pub(crate) fn new(big_endian: bool) -> Self {
    let mut writer = Self {
      bytes: MAGIC.to_vec(),
      count: 0,
    };
    writer.text(&stamp());
    writer.bytes.push(u8::from(big_endian));
    // Where the count goes, once it is known.
    writer.bytes.extend_from_slice(&[0; 4]);
    writer
  }

  fn number(&mut self, number: u32) {
    self.bytes.extend_from_slice(&number.to_le_bytes());
  }

  fn block(&mut self, block: &[u8]) {
    self.number(u32::try_from(block.len()).expect("an entry under 4 GiB"));
    self.bytes.extend_from_slice(block);
  }

  fn text(&mut self, text: &str) {
    self.block(text.as_bytes());
  }

  pub(crate) fn module(&mut self, name: &str, bytecode: &[u8], map: &[(u32, u32, u32, u32)]) {
    self.count += 1;
    self.bytes.push(MODULE);
    self.text(name);
    self.block(bytecode);
    self.number(u32::try_from(map.len()).expect("a map under 4 G places"));
    for &(line, column, source_line, source_column) in map {
      for number in [line, column, source_line, source_column] {
        self.number(number);
      }
    }
  }

  pub(crate) fn asset(&mut self, name: &str, bytes: &[u8]) {
    self.count += 1;
    self.bytes.push(ASSET);
    self.text(name);
    self.block(bytes);
  }

  pub(crate) fn finish(mut self) -> Vec<u8> {
    let at = MAGIC.len() + 4 + stamp().len() + 1;
    self.bytes[at..at + 4].copy_from_slice(&self.count.to_le_bytes());
    self.bytes
  }
}
