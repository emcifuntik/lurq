//! An image of a window's whose frames are in a decoder's buffers: its newest frame is read into a texture when there
//! is one, before the window's own passes, and the texture is what they draw.

use std::sync::Arc;

use super::{
  super::leases::Leases,
  card::{Card, Converter, Import, Pass, Target},
  device::takes_hardware_buffers,
  kept::{Kept, Part, visible},
};
use crate::images::{
  CardFramesWay, HardwareBufferFrame, HardwareBufferFrames, ImageCmd, NativeImageBackend, YuvColors,
};

/// How many conversions are kept that no opened buffer uses, when a buffer is opened: a stream that comes back after
/// another finds its own, whose pipeline takes the driver long to make.
pub(super) const MAX_CONVERTERS_UNUSED: usize = 4;

/// The frames of `image`, where it is one of a decoder's buffers.
pub(in super::super) fn of(image: &ImageCmd) -> Option<HardwareBufferFrames> {
  let native = image.native.as_ref()?;
  (native.backend() == NativeImageBackend::HardwareBufferFrames)
    .then(|| native.payload::<HardwareBufferFrames>().cloned())
    .flatten()
}

/// What the renderer reads buffers with: the device, and the conversions made so far.
pub(in super::super) struct Reader {
  card: Arc<Card>,
  pass: Arc<Pass>,
  converters: Vec<Arc<Converter>>,
}

impl Reader {
  /// `None` where `device` does not take the buffers, or its driver made not even the pass.
  pub(in super::super) fn new(device: &wgpu::Device) -> Option<Self> {
    let card = takes_hardware_buffers(device).then(|| Card::of(device)).flatten()?;
    let pass = Pass::new(&card)
      .inspect_err(|error| eprintln!("lurq: hardware buffers are not drawn: {error}"))
      .ok()?;
    Some(Self {
      card,
      pass: Arc::new(pass),
      converters: Vec::new(),
    })
  }

  /// `buffer` of `frame` opened, with a conversion of its format that is there already or one that is made now.
  fn open(&mut self, frame: &HardwareBufferFrame) -> Result<Import, String> {
    let said = self.card.look_at(&frame.buffer)?;
    let conversion = said.conversion(frame.colors);
    let found = self.converters.iter().position(|made| *made.conversion() == conversion);
    let converter = match found {
      // The one used last is the last of the list.
      Some(at) => self.converters.remove(at),
      None => Arc::new(Converter::new(&self.card, &self.pass, conversion)?),
    };
    self.converters.push(Arc::clone(&converter));
    self.let_go_of_unused();
    Import::new(&self.card, &converter, &frame.buffer, &said)
  }

  /// Lets go of the conversions nothing uses that were used longest ago. One of which there is no other holder is
  /// used by no work of the card's: what is given to the card holds its import, and that its conversion.
  fn let_go_of_unused(&mut self) {
    let unused = |converters: &[Arc<Converter>]| converters.iter().filter(|one| Arc::strong_count(one) == 1).count();
    while unused(&self.converters) > MAX_CONVERTERS_UNUSED {
      let Some(oldest) = self.converters.iter().position(|one| Arc::strong_count(one) == 1) else {
        return;
      };
      self.converters.remove(oldest);
    }
  }

  #[cfg(test)]
  pub(super) fn converters(&self) -> usize {
    self.converters.len()
  }

  /// How many objects of the card's there are, for each holds the card, and the reader itself.
  #[cfg(test)]
  pub(super) fn holders(&self) -> usize {
    Arc::strong_count(&self.card)
  }
}

/// What the buffers of one decoder have in common: their size, their format, and the colors of what is in them.
type Shape = ((u32, u32), u32, YuvColors);

/// The texture an image is read into, bound for the renderer's passes.
struct Shown {
  target: Arc<Target>,
  bind_group: wgpu::BindGroup,
}

/// An image whose frames are in a decoder's buffers.
pub(in super::super) struct Picture {
  frames: HardwareBufferFrames,
  /// The size of the image, which is the picture's where a frame does not say its part of the buffer.
  size: (u32, u32),
  /// The newest frame that was looked at, whether it could be read or not.
  seen: Option<u64>,
  buffers: Kept<Shape, Arc<Import>>,
  shown: Option<Shown>,
  leases: Leases,
}

impl Drop for Picture {
  fn drop(&mut self) {
    // The card may still be reading a buffer, and drawing the texture.
    self.let_go();
  }
}

impl Picture {
  pub(in super::super) fn new(frames: &HardwareBufferFrames, size: (u32, u32), leases: &Leases) -> Self {
    Self {
      frames: frames.clone(),
      size,
      seen: None,
      buffers: Kept::default(),
      shown: None,
      leases: leases.clone(),
    }
  }

  /// Whether this is an image of `frames`, of this size.
  pub(in super::super) fn is_of(&self, frames: &HardwareBufferFrames, size: (u32, u32)) -> bool {
    self.frames.same(frames) && self.size == size
  }

  /// Reads the newest frame into the image's texture, where there is one that was not read: what the card is to do
  /// goes into `encoder`, which holds nothing but such work and is to be submitted before what draws the image.
  /// Whether the texture is another one than before, so that what was bound of it is to be bound again.
  ///
  /// A frame whose buffer cannot be read leaves nothing to draw, and the frames are told
  /// ([`HardwareBufferFrames::way`]); the next one is tried again.
  pub(in super::super) fn read(
    &mut self,
    reader: Option<&mut Reader>,
    encoder: &mut Option<wgpu::CommandEncoder>,
    bind: impl Fn(&wgpu::TextureView) -> wgpu::BindGroup,
  ) -> bool {
    let Some((count, mut frame)) = self.frames.latest() else {
      return false;
    };
    if self.seen == Some(count) {
      return false;
    }
    self.seen = Some(count);
    let read = match reader {
      Some(reader) => self.read_frame(reader, &frame, encoder, bind),
      None => Err("the device does not take hardware buffers".to_owned()),
    };
    // What is read is the texture from here on: the buffer is the decoder's again once the card has read it.
    self.leases.keep(frame.lease.take());
    match read {
      Ok(anew) => {
        self.frames.found(CardFramesWay::Card);
        anew
      }
      Err(error) => {
        if self.frames.way() != Some(CardFramesWay::Nowhere) {
          eprintln!("lurq: a video's hardware buffer is not drawn: {error}");
        }
        self.frames.found(CardFramesWay::Nowhere);
        self.let_go();
        true
      }
    }
  }

  fn read_frame(
    &mut self,
    reader: &mut Reader,
    frame: &HardwareBufferFrame,
    encoder: &mut Option<wgpu::CommandEncoder>,
    bind: impl Fn(&wgpu::TextureView) -> wgpu::BindGroup,
  ) -> Result<bool, String> {
    let size = frame.buffer.size();
    let crop = visible(frame.crop, self.size, size)
      .ok_or_else(|| format!("its picture {:?} is not a part of its buffer of {size:?}", frame.crop))?;
    let key = frame.buffer.as_ptr() as usize;
    for left in self.buffers.turn_to(key, (size, frame.buffer.format(), frame.colors)) {
      self.leases.keep(Some(left));
    }
    let import = match self.buffers.of(key) {
      Some(import) => Arc::clone(import),
      None => {
        let import = Arc::new(reader.open(frame)?);
        self.buffers.keep(key, Arc::clone(&import));
        import
      }
    };
    let visible = (crop.width, crop.height);
    let anew = self.shown.as_ref().is_none_or(|shown| shown.target.size() != visible);
    if anew {
      let target = Arc::new(Target::new(&reader.card, &reader.pass, visible)?);
      let bind_group = bind(target.view());
      if let Some(before) = self.shown.replace(Shown { target, bind_group }) {
        self.leases.keep(Some(before.target));
      }
    }
    if let Some(shown) = &self.shown {
      let part = Part::of(crop, size, import.is_filtered());
      let encoder = encoder.get_or_insert_with(|| reader.card.encoder());
      import.read_into(&shown.target, &part, encoder)?;
    }
    Ok(anew)
  }

  /// Everything of the card's that is kept for the image goes to be let go of.
  fn let_go(&mut self) {
    for import in self.buffers.take_all() {
      self.leases.keep(Some(import));
    }
    if let Some(shown) = self.shown.take() {
      self.leases.keep(Some(shown.target));
    }
  }

  /// The texture that holds the frame, where one was read.
  pub(in super::super) fn drawn(&self) -> Option<(&wgpu::BindGroup, &wgpu::TextureView)> {
    self
      .shown
      .as_ref()
      .map(|shown| (&shown.bind_group, shown.target.view()))
  }
}
