use std::path::PathBuf;

use lurq::{
  app::{component::Component, ctx::Ctx},
  components::Row,
  files::{FileDialog, FileKind},
  node::Element,
};
use lurq_browser_engine::Reply;

use super::{Once, question::Open};

/// The system's own dialog, as in the rest of the app.
pub(super) struct Files {
  /// As the page writes them: `.png`, `image/*`.
  pub accepts: Vec<String>,
  pub many: bool,
  pub folder: bool,
  pub reply: Once<Reply<Vec<PathBuf>>>,
}

pub(super) struct OpenFiles;

impl Component for OpenFiles {
  type Props = Open;

  fn create(ctx: &mut Ctx) -> Self {
    let (open, window) = (ctx.props::<Open>().clone(), ctx.window());
    let choose = ctx.future_action(move |()| {
      let (close, files) = (open.closer(), open.files());
      let wanted = files.and_then(|files| Some((files.reply.take()?, files.folder)));
      let mut dialog = FileDialog::new();
      if let Some(files) = files {
        dialog = dialog.multiple(files.many);
        if let Some(kinds) = extensions(&files.accepts) {
          let name = files.accepts.join(", ");
          dialog = dialog.filter(&name, &kinds.iter().map(String::as_str).collect::<Vec<_>>());
        }
      }
      let window = window.clone();
      async move {
        if let Some((reply, folder)) = wanted {
          let chosen: Vec<PathBuf> = match folder {
            true => dialog.pick_folder(&window).await.into_iter().collect(),
            false => {
              let files = dialog.pick(&window).await;
              files.iter().filter_map(|file| Some(file.path()?.to_owned())).collect()
            }
          };
          match chosen.is_empty() {
            true => reply.refuse(),
            false => reply.give(chosen),
          }
        }
        close();
        Ok::<_, ()>(())
      }
    });
    choose.run(());
    Self
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Row::new()
  }
}

/// `None` where any of them says no extension: a filter would then hide what the page takes.
fn extensions(accepts: &[String]) -> Option<Vec<String>> {
  let mut all = Vec::new();
  for kind in accepts {
    match (kind.strip_prefix('.'), kind.split_once('/')) {
      (Some(extension), _) => all.push(extension.to_lowercase()),
      (None, Some((kind, "*"))) => {
        let known = FileKind::named(kind)?.extensions();
        all.extend(known.iter().map(|extension| (*extension).to_owned()));
      }
      (None, Some(("application", "pdf"))) => all.push("pdf".into()),
      (None, Some(("application", "json"))) => all.push("json".into()),
      (None, Some(("application", "zip"))) => all.push("zip".into()),
      (None, Some(("text", "plain"))) => all.push("txt".into()),
      (None, Some(("text", "csv"))) => all.push("csv".into()),
      (None, Some(("text", "html"))) => all.extend(["html".into(), "htm".into()]),
      (None, Some(("image", "jpeg"))) => all.extend(["jpg".into(), "jpeg".into()]),
      (None, Some(("image", "svg+xml"))) => all.push("svg".into()),
      (None, Some(("image" | "video", of))) if of.bytes().all(|byte| byte.is_ascii_alphanumeric()) => {
        all.push(of.to_owned());
      }
      _ => return None,
    }
  }
  (!all.is_empty()).then_some(all)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_filter_never_hides_what_the_page_takes() {
    let of = |accepts: &[&str]| extensions(&accepts.iter().map(|kind| (*kind).to_owned()).collect::<Vec<_>>());
    assert_eq!(
      of(&[".PNG", "image/jpeg"]),
      Some(vec!["png".into(), "jpg".into(), "jpeg".into()])
    );
    assert!(of(&["image/*"]).unwrap().contains(&"png".to_owned()));
    assert_eq!(of(&[".png", "application/vnd.ms-excel"]), None);
    assert_eq!(of(&[]), None);
  }
}
