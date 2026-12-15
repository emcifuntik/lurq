//! Pictures, videos and sounds, built by name: `lurq::ui`'s `Picture`, `VideoPlayer` (and `Video`, the player
//! without its controls) and `AudioPlayer`. What they show is read from a source ([`DynType::Source`]) by the app's
//! loader, as for a Rust app; a video or a sound is played with the feature `media`.
//!
//! Whether one plays is a value with a handler of its changes (`playing` and `on_playing_change`), or a signal of a
//! boolean it is bound to, as a control's value is.

use super::{Bound, DynCallback, DynError, DynProps, DynType, DynValue, EventKind, Property, ValueKind};
use crate::{
  core::{MediaError, MediaInfo, PictureError},
  node::Element,
  ui::{self, PictureFit, PictureShape},
};

macro_rules! property {
  ($name:literal, $ty:expr, $doc:literal) => {
    Property {
      name: $name,
      ty: $ty,
      doc: $doc,
    }
  };
}

/// The words of a kind of failure, in snake case: `NotFound` is `not_found`, `Server(404)` is `server`.
fn kind_of(debug: String) -> String {
  let name = debug.split('(').next().unwrap_or_default();
  let mut kind = String::new();
  for (index, letter) in name.chars().enumerate() {
    if letter.is_uppercase() && index > 0 {
      kind.push('_');
    }
    kind.extend(letter.to_lowercase());
  }
  kind
}

fn failure(kind: String, message: String, status: Option<u16>) -> DynValue {
  DynValue::map([
    ("kind", DynValue::string(kind)),
    ("message", DynValue::string(message)),
    (
      "status",
      status.map_or(DynValue::Null, |status| DynValue::Number(status.into())),
    ),
  ])
}

fn picture_failure(why: &PictureError) -> DynValue {
  let status = match why {
    PictureError::Server(status) => Some(*status),
    _ => None,
  };
  failure(kind_of(format!("{why:?}")), why.to_string(), status)
}

fn media_failure(why: &MediaError) -> DynValue {
  let status = match why {
    MediaError::Server(status) => Some(*status),
    _ => None,
  };
  failure(kind_of(format!("{why:?}")), why.to_string(), status)
}

fn media_info(info: &MediaInfo) -> DynValue {
  let side = |side: Option<u32>| side.map_or(DynValue::Null, |side| DynValue::Number(side.into()));
  DynValue::map([
    ("duration", info.duration.map_or(DynValue::Null, DynValue::Number)),
    ("width", side(info.size.map(|(width, _)| width))),
    ("height", side(info.size.map(|(_, height)| height))),
    ("sound", DynValue::Bool(info.sound)),
  ])
}

fn told<T: ?Sized + 'static>(callback: DynCallback, value: fn(&T) -> DynValue) -> impl Fn(&T) + Send + Sync + 'static {
  move |told: &T| {
    callback.call(value(told));
  }
}

fn void(callback: DynCallback) -> impl Fn() + Send + Sync + 'static {
  move || {
    callback.call(DynValue::Null);
  }
}

fn handler(props: &mut DynProps, name: &'static str) -> Result<Option<DynCallback>, DynError> {
  props.take(name).map(|arg| arg.callback()).transpose()
}

fn text(props: &mut DynProps, name: &'static str) -> Result<Option<std::sync::Arc<str>>, DynError> {
  props.take(name).map(|arg| arg.string()).transpose()
}

fn flag(props: &mut DynProps, name: &'static str) -> Result<Option<bool>, DynError> {
  props.take(name).map(|arg| arg.bool()).transpose()
}

fn number(props: &mut DynProps, name: &'static str) -> Result<Option<f64>, DynError> {
  props.take(name).map(|arg| arg.number()).transpose()
}

const FITS: [(&str, PictureFit); 4] = [
  ("cover", PictureFit::Cover),
  ("contain", PictureFit::Contain),
  ("fill", PictureFit::Fill),
  ("none", PictureFit::None),
];
const SHAPES: [(&str, PictureShape); 2] = [("rounded", PictureShape::Rounded), ("circle", PictureShape::Circle)];
const FIT_NAMES: [&str; 4] = super::names(&FITS);
const SHAPE_NAMES: [&str; 2] = super::names(&SHAPES);

pub(super) const PICTURE_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the picture itself: what is found and pressed."
  ),
  property!(
    "src",
    DynType::Source,
    "What it shows: an address, a path, bytes. With none it is its box, a glyph and its label."
  ),
  property!(
    "label",
    DynType::String,
    "What it is, to a person who does not see it, and in its box while it is not there."
  ),
  property!(
    "decorative",
    DynType::Bool,
    "Nothing a person must know: what reads the screen skips it."
  ),
  property!(
    "width",
    DynType::Number,
    "Its width; its height follows the picture's ratio unless said."
  ),
  property!("height", DynType::Number, "Its height."),
  property!(
    "aspect_ratio",
    DynType::Number,
    "The box's width over its height, before the pixels are there."
  ),
  property!("fit", DynType::Enum(&FIT_NAMES), "How the pixels fill the box."),
  property!("shape", DynType::Enum(&SHAPE_NAMES), "The box's shape."),
  property!(
    "bare",
    DynType::Bool,
    "No corners, no surface behind it: the pixels alone."
  ),
  property!(
    "caption",
    DynType::String,
    "What is said under it: it is then a figure."
  ),
  property!("lightbox", DynType::Bool, "A press opens it on the whole screen."),
  property!(
    "on_load",
    DynType::Handler(EventKind::Void),
    "Called once its pixels are there."
  ),
  property!(
    "on_error",
    DynType::Handler(EventKind::Failure),
    "Called once it did not load, with why."
  ),
];

pub(super) fn picture(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  Ok(picture_of(props)?.into())
}

fn picture_props() -> &'static [Property] {
  PICTURE_PROPS
}

/// A picture a component takes (`Avatar`'s, `Lightbox`'s): a map of `<Picture>`'s props, or its source alone.
impl super::FromDyn for ui::Picture {
  const TY: DynType = DynType::Props(super::PropsOf {
    name: "Picture",
    props: picture_props,
  });

  fn from_dyn(arg: super::Arg) -> Result<Self, DynError> {
    let (name, mut props) = DynProps::of(arg, "a picture's props or its source", Some("src"))?;
    let picture = picture_of(&mut props)?;
    props.done(&name)?;
    Ok(picture)
  }
}

fn picture_of(props: &mut DynProps) -> Result<ui::Picture, DynError> {
  let mut picture = match props.take("src") {
    Some(source) => ui::Picture::from_source(source.source()?),
    None => ui::Picture::empty(),
  };
  if let Some(id) = text(props, "id")? {
    picture = picture.id(&*id);
  }
  if let Some(label) = text(props, "label")? {
    picture = picture.label(&label);
  }
  if let Some(decorative) = flag(props, "decorative")? {
    picture = picture.decorative(decorative);
  }
  if let Some(width) = number(props, "width")? {
    picture = picture.width(width as f32);
  }
  if let Some(height) = number(props, "height")? {
    picture = picture.height(height as f32);
  }
  if let Some(ratio) = number(props, "aspect_ratio")? {
    picture = picture.aspect_ratio(ratio as f32);
  }
  if let Some(fit) = props.take("fit") {
    picture = picture.fit(fit.one_of(&FITS)?);
  }
  if let Some(shape) = props.take("shape") {
    picture = picture.shape(shape.one_of(&SHAPES)?);
  }
  if let Some(bare) = flag(props, "bare")? {
    picture = picture.bare(bare);
  }
  if let Some(caption) = text(props, "caption")? {
    picture = picture.caption(&caption);
  }
  if let Some(lightbox) = flag(props, "lightbox")? {
    picture = picture.lightbox(lightbox);
  }
  if let Some(callback) = handler(props, "on_load")? {
    picture = picture.on_load(void(callback));
  }
  if let Some(callback) = handler(props, "on_error")? {
    picture = picture.on_error(told(callback, picture_failure));
  }
  Ok(picture)
}

macro_rules! player_props {
  ($($extra:expr),* $(,)?) => {
    &[
      property!("id", DynType::String, "The id of the player itself: what is found and pressed."),
      property!(
        "src",
        DynType::Source,
        "What it plays: an address, a path, bytes. Played with the feature `media`."
      ),
      property!(
        "playing",
        DynType::Value(ValueKind::Flag),
        "Whether it plays: a boolean the app holds (with `on_playing_change`), or a signal of one it sets."
      ),
      property!("muted", DynType::Value(ValueKind::Flag), "Whether it is silent, as `playing` is held."),
      property!("looped", DynType::Bool, "It goes on from its start at its end."),
      property!("title", DynType::String, "What it is called."),
      property!("description", DynType::String, "What is said under its title."),
      property!(
        "on_playing_change",
        DynType::Handler(EventKind::Value(ValueKind::Flag)),
        "Called with whether a person makes it play."
      ),
      property!("on_muted_change", DynType::Handler(EventKind::Value(ValueKind::Flag)), "Called with whether a person mutes it."),
      property!("on_load", DynType::Handler(EventKind::Media), "Called once it opened and is ready to play."),
      property!("on_started", DynType::Handler(EventKind::Void), "Called each time it starts moving."),
      property!("on_ended", DynType::Handler(EventKind::Void), "Called each time it played to its end."),
      property!("on_error", DynType::Handler(EventKind::Failure), "Called once it cannot play, with why."),
      $($extra),*
    ]
  };
}

pub(super) const VIDEO_PROPS: &[Property] = player_props!(
  property!(
    "controls",
    DynType::Bool,
    "Whether its bar and its middle button are drawn."
  ),
  property!(
    "aspect",
    DynType::Number,
    "Its picture's width over its height: 16 by 9 unless said."
  ),
);

pub(super) const AUDIO_PROPS: &[Property] = player_props!(property!(
  "variant",
  DynType::String,
  "Its form: full, compact, voice, mini."
),);

/// What a player is given, the same for a video's and a sound's: what each does with its builder.
trait Player: Sized {
  fn source(self, source: crate::resources::Source) -> Result<Self, DynError>;
  fn playing(self, signal: crate::core::Signal<bool>) -> Self;
  fn playing_held(self, playing: bool, handler: impl Fn(bool) + Send + Sync + 'static) -> Self;
  fn on_playing_change(self, handler: DynCallback) -> Self;
  fn muted(self, signal: crate::core::Signal<bool>) -> Self;
  fn muted_held(self, muted: bool, handler: impl Fn(bool) + Send + Sync + 'static) -> Self;
  fn on_muted_change(self, handler: DynCallback) -> Self;
  fn looped(self, looped: bool) -> Self;
  fn title(self, title: &str) -> Self;
  fn description(self, description: &str) -> Self;
  fn on_load(self, handler: impl Fn(&MediaInfo) + Send + Sync + 'static) -> Self;
  fn on_started(self, handler: impl Fn() + Send + Sync + 'static) -> Self;
  fn on_ended(self, handler: impl Fn() + Send + Sync + 'static) -> Self;
  fn on_error(self, handler: impl Fn(&MediaError) + Send + Sync + 'static) -> Self;
}

#[cfg(not(feature = "media"))]
fn no_media(element: &str) -> DynError {
  DynError::Value {
    modifier: "src".into(),
    expected: format!("nothing: {element} plays a source in a build with the feature `media`"),
    got: "a source".into(),
  }
}

macro_rules! player {
  ($type:ty, $name:literal) => {
    impl Player for $type {
      fn source(self, source: crate::resources::Source) -> Result<Self, DynError> {
        #[cfg(feature = "media")]
        return Ok(<$type>::source(self, &source));
        #[cfg(not(feature = "media"))]
        {
          let _ = (self, source);
          Err(no_media($name))
        }
      }
      fn playing(self, signal: crate::core::Signal<bool>) -> Self {
        <$type>::playing(self, signal)
      }
      fn playing_held(self, playing: bool, handler: impl Fn(bool) + Send + Sync + 'static) -> Self {
        <$type>::playing_controlled(self, playing, handler)
      }
      fn on_playing_change(self, handler: DynCallback) -> Self {
        <$type>::on_playing_change(self, super::events::on_flag(handler))
      }
      fn muted(self, signal: crate::core::Signal<bool>) -> Self {
        <$type>::muted(self, signal)
      }
      fn muted_held(self, muted: bool, handler: impl Fn(bool) + Send + Sync + 'static) -> Self {
        <$type>::muted_controlled(self, muted, handler)
      }
      fn on_muted_change(self, handler: DynCallback) -> Self {
        <$type>::on_muted_change(self, super::events::on_flag(handler))
      }
      fn looped(self, looped: bool) -> Self {
        <$type>::looped(self, looped)
      }
      fn title(self, title: &str) -> Self {
        <$type>::title(self, title)
      }
      fn description(self, description: &str) -> Self {
        <$type>::description(self, description)
      }
      fn on_load(self, handler: impl Fn(&MediaInfo) + Send + Sync + 'static) -> Self {
        <$type>::on_load(self, handler)
      }
      fn on_started(self, handler: impl Fn() + Send + Sync + 'static) -> Self {
        <$type>::on_started(self, handler)
      }
      fn on_ended(self, handler: impl Fn() + Send + Sync + 'static) -> Self {
        <$type>::on_ended(self, handler)
      }
      fn on_error(self, handler: impl Fn(&MediaError) + Send + Sync + 'static) -> Self {
        <$type>::on_error(self, handler)
      }
    }
  };
}

player!(ui::VideoPlayer, "VideoPlayer");
player!(ui::AudioPlayer, "AudioPlayer");

/// What a held value tells: the handler, if the app gave one.
fn tell(callback: Option<DynCallback>) -> impl Fn(bool) + Send + Sync + 'static {
  move |next| {
    if let Some(callback) = &callback {
      callback.call(DynValue::Bool(next));
    }
  }
}

/// The player with `callback` as a handler of `on`, if there is one.
fn also<P>(player: P, callback: Option<DynCallback>, on: fn(P, DynCallback) -> P) -> P {
  match callback {
    Some(callback) => on(player, callback),
    None => player,
  }
}

/// What every player takes: its source, whether it plays and is muted, its words and its events.
fn player<P: Player>(mut player: P, props: &mut DynProps) -> Result<P, DynError> {
  if let Some(source) = props.take("src") {
    player = player.source(source.source()?)?;
  }
  let on_playing = handler(props, "on_playing_change")?;
  player = match props.take("playing").map(|arg| arg.flag_value()).transpose()? {
    Some(Bound::Value(playing)) => player.playing_held(playing, tell(on_playing)),
    Some(Bound::Signal(signal)) => also(player.playing(signal), on_playing, P::on_playing_change),
    None => also(player, on_playing, P::on_playing_change),
  };
  let on_muted = handler(props, "on_muted_change")?;
  player = match props.take("muted").map(|arg| arg.flag_value()).transpose()? {
    Some(Bound::Value(muted)) => player.muted_held(muted, tell(on_muted)),
    Some(Bound::Signal(signal)) => also(player.muted(signal), on_muted, P::on_muted_change),
    None => also(player, on_muted, P::on_muted_change),
  };
  if let Some(looped) = flag(props, "looped")? {
    player = player.looped(looped);
  }
  if let Some(title) = text(props, "title")? {
    player = player.title(&title);
  }
  if let Some(description) = text(props, "description")? {
    player = player.description(&description);
  }
  if let Some(callback) = handler(props, "on_load")? {
    player = player.on_load(told(callback, media_info));
  }
  if let Some(callback) = handler(props, "on_started")? {
    player = player.on_started(void(callback));
  }
  if let Some(callback) = handler(props, "on_ended")? {
    player = player.on_ended(void(callback));
  }
  if let Some(callback) = handler(props, "on_error")? {
    player = player.on_error(told(callback, media_failure));
  }
  Ok(player)
}

fn video_with(props: &mut DynProps, controls: bool) -> Result<Element, DynError> {
  let mut video = player(ui::VideoPlayer::new(), props)?;
  if let Some(id) = text(props, "id")? {
    video = video.id(&*id);
  }
  video = video.controls(flag(props, "controls")?.unwrap_or(controls));
  if let Some(aspect) = number(props, "aspect")? {
    video = video.aspect(aspect as f32);
  }
  Ok(video.into())
}

pub(super) fn video_player(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  video_with(props, true)
}

pub(super) fn video(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  video_with(props, false)
}

pub(super) fn audio_player(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let mut audio = player(ui::AudioPlayer::new(crate::core::Signal::new(0.0), 0.0), props)?;
  if let Some(id) = text(props, "id")? {
    audio = audio.id(&*id);
  }
  if let Some(variant) = text(props, "variant")? {
    audio = audio.variant(&*variant);
  }
  Ok(audio.into())
}
