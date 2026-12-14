//! The page of the select: its playground, a select bound to a signal, its
//! states and sizes, options that are disabled or have a detail, a long list
//! that is searched, a select beside an input in a form, and a list that fades
//! in and out.

use std::sync::Arc;

use lurq::{
  app::{
    component::Component,
    ctx::Ctx,
    theme::{IconSize, MotionDuration, MotionEasing, PaletteColor},
  },
  components::{Column, Row, SelectOption},
  core::Signal,
  layout::{Alignment, layout_kind::Justify},
  node::Element,
  ui::{
    FADE_IN, FADE_OUT, Field, FontFamily, Icon, Input, Interaction, Orientation, PartAnimation, Select, SelectPart,
    SelectSize, SelectState, icons,
  },
};

use crate::{
  doc::{Frame, Header, Section},
  kit::{FILL, props_table, quiet, segmented_fill},
  playground::{Playground, Shown, Spec, divider, field, flag, prop},
};

/// The themes the selects of the page choose from: the value, and its label.
const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];

/// The branches of the select that is searched: the group each is in, its name, and who pushed to it last.
const BRANCHES: [(&str, &str, &str); 12] = [
  ("Local", "main", "Ivan Zaida · 2 hours ago"),
  ("Local", "develop", "Marta Kovalenko · yesterday"),
  ("Local", "feat/design-system", "Ivan Zaida · 3 days ago"),
  ("Local", "feat/gallery-web", "Oleh Bondar · last week"),
  ("Local", "fix/select-search", "Marta Kovalenko · 5 minutes ago"),
  ("Local", "fix/table-hidden-title", "Oleh Bondar · 2 weeks ago"),
  ("Remote", "origin/main", "Ivan Zaida · 2 hours ago"),
  ("Remote", "origin/develop", "Marta Kovalenko · yesterday"),
  ("Remote", "origin/release/0.81", "Ivan Zaida · last week"),
  ("Remote", "origin/release/0.80", "Ivan Zaida · last month"),
  ("Remote", "origin/hotfix/crash-on-resize", "Oleh Bondar · 3 weeks ago"),
  ("Remote", "origin/chore/ignore-caches", "Marta Kovalenko · last month"),
];

/// What the playground's value can be: no option's, which shows the placeholder, or one of the themes.
const VALUES: [(&str, &str); 4] = [("none", ""), ("system", "system"), ("light", "light"), ("dark", "dark")];

/// The sizes, as the board names them, and how the code names them.
const SIZES: [(SelectSize, &str, &str, f32); 3] = [
  (SelectSize::Sm, "sm", "SelectSize::Sm", 32.0),
  (SelectSize::Md, "md", "SelectSize::Md", 36.0),
  (SelectSize::Lg, "lg", "SelectSize::Lg", 40.0),
];

fn themes() -> Vec<(String, &'static str)> {
  THEMES
    .iter()
    .map(|(value, label)| ((*value).to_owned(), *label))
    .collect()
}

/// A select of the themes that holds `value`, bound to a signal of its own: for a stage that shows a state.
fn showing(value: &str) -> Select<String> {
  Select::new(Signal::new(value.to_owned()), themes())
}

/// Something on a stage with what it is under it.
fn item(shown: impl Into<Element>, caption: &str) -> Column {
  Column::new()
    .max_width(FILL)
    .spacing(9.0)
    .child(Row::new().max_width(FILL).child(shown))
    .child(quiet(caption, 12.0))
}

/// What is on a stage, side by side; what does not fit goes on to the next line.
fn items() -> Row {
  Row::new()
    .width(FILL)
    .spacing(28.0)
    .wrap()
    .align_items(Alignment::Start)
}

pub struct SelectPage {
  frame: Frame,
  playground: Playground,
  value: Signal<String>,
  placeholder: Signal<String>,
  size: Signal<usize>,
  invalid: Signal<bool>,
  warning: Signal<bool>,
  valid: Signal<bool>,
  disabled: Signal<bool>,
  read_only: Signal<bool>,
  full_width: Signal<bool>,
  value_tooltip_when_cut: Signal<bool>,
  searchable: Signal<bool>,
  theme: Signal<String>,
  zone: Signal<String>,
  platform: Signal<String>,
  name: Signal<String>,
  channel: Signal<String>,
  status: Signal<String>,
  flow: Signal<String>,
  branch: Signal<String>,
}

impl SelectPage {
  /// The playground: the select as the panel's props make it, bound to the page's signal.
  fn play(&self, ctx: &mut Ctx) -> Element {
    let placeholder = self.placeholder.get();
    let (size, size_name, size_code, height) = SIZES[self.size.get().min(SIZES.len() - 1)];
    let flags = [
      ("invalid", self.invalid.get()),
      ("warning", self.warning.get()),
      ("valid", self.valid.get()),
      ("read_only", self.read_only.get()),
      ("disabled", self.disabled.get()),
      ("full_width", self.full_width.get()),
      ("value_tooltip_when_cut", self.value_tooltip_when_cut.get()),
      ("searchable", self.searchable.get()),
    ];
    let on = |name: &str| flags.iter().any(|(flag, set)| *flag == name && *set);
    let make = {
      let (placeholder, value) = (placeholder.clone(), self.value.clone());
      let set: Vec<bool> = flags.iter().map(|(_, set)| *set).collect();
      move || {
        Select::new(value.clone(), themes())
          .placeholder(&placeholder)
          .size(size)
          .invalid(set[0])
          .warning(set[1])
          .valid(set[2])
          .read_only(set[3])
          .disabled(set[4])
          .full_width(set[5])
          .value_tooltip_when_cut(set[6])
          .searchable(set[7])
      }
    };
    let record = self.playground.recorder();
    let shown = make()
      .on_change(move |value: &String| record(format!("on_change({value:?})")))
      .force(self.playground.forced());

    let mut code = vec![
      "// theme: Signal<String>".to_owned(),
      "Select::new(theme.clone(), [".to_owned(),
    ];
    for (value, label) in THEMES {
      code.push(format!("    ({value:?}.to_owned(), {label:?}),"));
    }
    code.push("])".to_owned());
    code.push(format!("    .placeholder({placeholder:?})"));
    if size != SelectSize::Md {
      code.push(format!("    .size({size_code})"));
    }
    for (name, set) in flags {
      if set {
        code.push(format!("    .{name}(true)"));
      }
    }

    let value = self.value.get();
    let label = THEMES.iter().find(|(held, _)| *held == value).map(|(_, label)| *label);
    let shows = match label {
      Some(label) => format!("value {label:?}"),
      None => format!("placeholder {placeholder:?}"),
    };
    let tree = vec![
      format!("trigger      {}", self.playground.measured()),
      format!("├─ value     {height} px high   {shows}"),
      "└─ chevron   16 × 16 px".to_owned(),
      "panel        4 under it   items of 32, the chosen one checked".to_owned(),
    ];

    let sizes: Vec<(&str, usize)> = SIZES.iter().enumerate().map(|(index, size)| (size.1, index)).collect();
    let (to_size, to_value) = (self.size.clone(), self.value.clone());
    let reset = {
      let (value, placeholder, size) = (self.value.clone(), self.placeholder.clone(), self.size.clone());
      let flags = [
        self.invalid.clone(),
        self.warning.clone(),
        self.valid.clone(),
        self.disabled.clone(),
        self.read_only.clone(),
        self.full_width.clone(),
        self.value_tooltip_when_cut.clone(),
        self.searchable.clone(),
      ];
      move || {
        value.set(String::new());
        placeholder.set("Select theme".to_owned());
        size.set(1);
        for flag in &flags {
          flag.set(false);
        }
      }
    };
    let changed = flags.iter().filter(|(_, set)| *set).count()
      + usize::from(size != SelectSize::Md)
      + usize::from(label.is_some())
      + usize::from(placeholder != "Select theme");
    self.playground.card(
      ctx,
      Spec {
        title: "Select",
        make: Arc::new(move || make().into()),
        shown: Shown::of(self.playground.styled(shown)),
        fill: on("full_width"),
        forceable: true,
        facts: format!("{size_name} · radius 6"),
        event: "on_change",
        code,
        tree,
        controls: vec![
          prop(
            "value",
            "Signal<T>",
            self.playground.select(
              0,
              &VALUES.map(|(name, value)| (name, value.to_owned())),
              &value,
              move |value| to_value.set(value),
            ),
          ),
          prop("placeholder", "&str", field(&self.placeholder)),
          prop(
            "size",
            "SelectSize",
            segmented_fill(&sizes, &self.size.get(), move |index| to_size.set(index)),
          ),
          divider(),
          flag("invalid", &self.invalid),
          flag("warning", &self.warning),
          flag("valid", &self.valid),
          flag("read_only", &self.read_only),
          flag("disabled", &self.disabled),
          flag("full_width", &self.full_width),
          flag("value_tooltip_when_cut", &self.value_tooltip_when_cut),
          flag("searchable", &self.searchable),
        ],
        changed,
        reset: Arc::new(reset),
      },
    )
  }
}

impl Component for SelectPage {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    let playground = Playground::new(ctx, 1);
    let value = ctx.signal(String::new());
    Self {
      frame: Frame::new(ctx),
      playground,
      value,
      placeholder: ctx.signal("Select theme".to_owned()),
      size: ctx.signal(1),
      invalid: ctx.signal(false),
      warning: ctx.signal(false),
      valid: ctx.signal(false),
      disabled: ctx.signal(false),
      read_only: ctx.signal(false),
      full_width: ctx.signal(false),
      value_tooltip_when_cut: ctx.signal(false),
      searchable: ctx.signal(false),
      theme: ctx.signal("system".to_owned()),
      zone: ctx.signal(String::new()),
      platform: ctx.signal("windows".to_owned()),
      name: ctx.signal("Ivan Zaida".to_owned()),
      channel: ctx.signal("stable".to_owned()),
      status: ctx.signal("progress".to_owned()),
      flow: ctx.signal("release".to_owned()),
      branch: ctx.signal("main".to_owned()),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let says = |value: &Signal<String>| format!("the signal has: {:?}", value.get());
    let live = items().child(item(Select::new(self.theme.clone(), themes()), &says(&self.theme)));
    let states = items()
      .child(item(showing("").placeholder("Select theme"), "default"))
      .child(item(showing("light"), "filled"))
      .child(item(showing("light").force(Some(Interaction::Hovered)), "hover"))
      .child(item(showing("light").force(Some(Interaction::FocusVisible)), "focus"))
      .child(item(showing("light").state(SelectState::Open, true), "open"))
      .child(item(showing("").placeholder("Select theme").invalid(true), "invalid"))
      .child(item(showing("dark").warning(true), "warning"))
      .child(item(showing("light").valid(true), "valid"))
      .child(item(showing("").placeholder("Select theme").disabled(true), "disabled"));
    let mut sizes = items();
    for (size, name, _, height) in SIZES {
      sizes = sizes.child(item(showing("light").size(size), &format!("{name} · {height}")));
    }
    let fading = items().child(item(
      Select::new(self.theme.clone(), themes()).style(SelectPart::Panel, |s| {
        s.enter(PartAnimation::new(FADE_IN, MotionDuration::Fast, MotionEasing::Enter))
          .exit(PartAnimation::new(FADE_OUT, MotionDuration::Fast, MotionEasing::Exit))
      }),
      &says(&self.theme),
    ));
    let zones = items().child(item(
      Select::new(
        self.zone.clone(),
        [
          SelectOption::new("Europe/Kyiv".to_owned(), "Kyiv").detail("UTC+2"),
          SelectOption::new("Europe/Lisbon".to_owned(), "Lisbon").detail("UTC+0"),
          SelectOption::new("America/New_York".to_owned(), "New York").detail("UTC−5"),
          SelectOption::new("Asia/Tokyo".to_owned(), "Tokyo")
            .detail("Not in your plan")
            .disabled(true),
        ],
      )
      .placeholder("Select a time zone")
      .invalid(self.zone.get().is_empty()),
      &says(&self.zone),
    ));
    let platforms = items().child(item(
      Select::new(
        self.platform.clone(),
        [
          SelectOption::new("windows".to_owned(), "Windows").group("Desktop"),
          SelectOption::new("macos".to_owned(), "macOS"),
          SelectOption::new("linux".to_owned(), "Linux"),
          SelectOption::new("ios".to_owned(), "iOS").group("Mobile").hint("beta"),
          SelectOption::new("android".to_owned(), "Android")
            .hint("soon")
            .disabled(true),
        ],
      )
      .style(SelectPart::Trigger, |s| s.width(280.0)),
      &says(&self.platform),
    ));
    // An option with an element before its label and one after it. The icon is built for the state it is drawn
    // in, so it has the color of the label on every row and on the closed field; the dot keeps its own.
    let status = |value: &str, label: &str, icon: &'static str, color: PaletteColor| {
      SelectOption::new(value.to_owned(), label)
        .leading_with(move |state| {
          let mark = Icon::new(icon).size(IconSize::Sm);
          match &state.text_color {
            Some(color) => mark.color(color.clone()),
            None => mark,
          }
        })
        .trailing(Row::new().size(8.0, 8.0).rounded(4.0).background(color))
    };
    let statuses = items().child(item(
      Select::new(
        self.status.clone(),
        [
          status("backlog", "Backlog", icons::CIRCLE, PaletteColor::MutedForeground),
          status("progress", "In progress", icons::TIMER, PaletteColor::Warning),
          status("done", "Done", icons::CHECK_CIRCLE, PaletteColor::Success),
          status("cancelled", "Cancelled", icons::BAN, PaletteColor::Destructive).disabled(true),
        ],
      )
      .style(SelectPart::Trigger, |s| s.width(240.0)),
      &says(&self.status),
    ));
    // Options of two lines with an icon by its name and a suffix, in a recipe that says how they look: the rows 2
    // apart, the lines 2 apart, the icons 14 in the muted foreground and in the middle of the row.
    let flow = |value: &str, label: &str, steps: &str, path: &str| {
      SelectOption::new(value.to_owned(), label)
        .icon(icons::BRANCH)
        .suffix(steps)
        .detail(path)
        .tooltip(format!("{label} {steps}"))
    };
    let flows = items().child(item(
      Select::new(
        self.flow.clone(),
        [
          flow(
            "release",
            "Change the release branch of the desktop app",
            "· 5 steps",
            "flows/release.toml",
          ),
          flow("hotfix", "Hotfix", "· 2 steps", "flows/hotfix.toml"),
          SelectOption::new("file".to_owned(), "Choose a file…")
            .icon(icons::FOLDER_OPEN)
            .detail("Opens the system's dialog")
            .detail_font_family(FontFamily::Sans),
        ],
      )
      .value_tooltip_when_cut(true)
      .style(SelectPart::Trigger, |s| s.width(260.0))
      .style(SelectPart::List, |s| s.gap(2.0))
      .style(SelectPart::Item, |s| s.height(44.0))
      .style(SelectPart::Detail, |s| s.gap(2.0).font_family(FontFamily::Mono))
      .style(SelectPart::Suffix, |s| s.foreground(PaletteColor::MutedForeground))
      .style(SelectPart::Icon, |s| {
        s.width(14.0)
          .foreground(PaletteColor::MutedForeground)
          .justify(Justify::Center)
      }),
      &says(&self.flow),
    ));
    // A list too long to walk: the search row at its top filters it by a branch's name and by who pushed to it.
    let mut group = "";
    let branches = BRANCHES.map(|(of, name, pushed)| {
      let option = SelectOption::new(name.to_owned(), name).detail(pushed);
      let starts = std::mem::replace(&mut group, of) != of;
      if starts { option.group(of) } else { option }
    });
    let searched = items().child(item(
      Select::new(self.branch.clone(), branches)
        .search_placeholder("Find a branch")
        .empty_text("No such branch")
        .id("select-branches")
        .style(SelectPart::Trigger, |s| s.width(280.0))
        .style(SelectPart::Item, |s| s.height(44.0))
        .style(SelectPart::Detail, |s| s.gap(2.0)),
      &says(&self.branch),
    ));
    let form = Column::new()
      .width(420.0)
      .max_width(FILL)
      .spacing(16.0)
      .child(
        Field::new("Display name", Input::new(self.name.clone()).full_width(true)).orientation(Orientation::Horizontal),
      )
      .child(
        Field::new(
          "Update channel",
          Select::new(
            self.channel.clone(),
            [
              ("stable".to_owned(), "Stable"),
              ("beta".to_owned(), "Beta"),
              ("nightly".to_owned(), "Nightly"),
            ],
          )
          .full_width(true),
        )
        .orientation(Orientation::Horizontal),
      );

    let rows = [
      (
        "value",
        "Signal<T>",
        "",
        "What the select is bound to: the option with its value is chosen, and choosing another sets it. \
         Select::optional binds a Signal<Option<T>>, whose None is no option's.",
      ),
      (
        "controlled",
        "(T, options, Fn(&T))",
        "",
        "Select::controlled: the app holds the value. A choice is told, and the trigger shows what the app answers \
         with.",
      ),
      (
        "on_change",
        "Fn(&T)",
        "",
        "Called with the new value when a person chooses: not when the app sets it, and not for the option chosen \
         already.",
      ),
      (
        "options",
        "impl IntoIterator<Item = impl Into<SelectOption<T>>>",
        "",
        "(value, label) pairs, or SelectOptions with a detail, a hint, an element beside the label, an icon by its \
         name, a suffix that follows the label, a group they start, or disabled.",
      ),
      (
        "placeholder",
        "&str",
        "",
        "What it says while no option is chosen, in the muted foreground.",
      ),
      (
        "size",
        "SelectSize",
        "Md",
        "Sm 32, Md 36, Lg 40 high; text of 13, 14, 15, as an input's.",
      ),
      (
        "invalid",
        "bool",
        "false",
        "Its edge is in the destructive color, and so is its ring.",
      ),
      (
        "disabled",
        "bool",
        "false",
        "Half the opacity on the muted fill; it does not open, and Tab passes it by.",
      ),
      (
        "focusable",
        "bool",
        "true",
        "False: nothing of it takes the focus, by a press, Tab, the arrows or a request, and a press still \
         does what it did and leaves the focus where it was.",
      ),
      (
        "read_only",
        "bool",
        "false",
        "What is chosen is read and not changed: the list does not open. The muted fill in the border's color.",
      ),
      (
        "full_width",
        "bool",
        "false",
        "As wide as what holds it, in place of 260.",
      ),
      (
        "value_tooltip_when_cut",
        "bool",
        "false",
        "The chosen option said whole in a tooltip while the field cuts its label with an ellipsis: the option's \
         own tooltip words where it has them, else its label.",
      ),
      (
        "searchable",
        "bool",
        "false",
        "A search row at the top of the open list, which has the focus while the list is open: what is typed \
         leaves the options whose label or second line contains it. The arrows, Enter and Escape work on those left.",
      ),
      (
        "search_placeholder",
        "&str",
        "\"Search\"",
        "What the search row says while nothing is typed, in place of the locale's word. A select given it is \
         searchable.",
      ),
      (
        "empty_text",
        "&str",
        "\"No results\"",
        "What the list says while what is typed leaves no option.",
      ),
      (
        "value_ref",
        "ElementRef",
        "",
        "Refers to the text of the chosen label: whether it is cut, for a tooltip of the app's own (`Tooltip::when_cut`).",
      ),
      (
        "warning / valid",
        "bool",
        "false",
        "Its edge is in the warning or the success color. Invalid is shown over them, warning over valid.",
      ),
      (
        "label",
        "&str",
        "",
        "What it is called, to tooling that reads the tree.",
      ),
      (
        "name",
        "impl Into<Arc<str>>",
        "",
        "The name of its value in the form it is in: the chosen option's label.",
      ),
    ];
    let playground = self.play(ctx);
    self.frame.page(
      ctx,
      Header {
        breadcrumb: &["Components", "Inputs", "Select"],
        title: "Select",
        description: "One value chosen from a list that opens under a trigger shaped like an input: a theme, a time \
                      zone, a page size.",
        import: Some("use lurq::ui::Select;"),
        status: Some("Stable"),
        since: Some("0.62"),
        source: file!(),
      },
      vec![
        Section::new(
          "Playground",
          "Every prop of Select is a control on the right. The select on the stage is live: what is chosen in it goes \
           into the value on the right, and the other way.",
          playground,
        ),
        Section::new(
          "Select",
          "The page holds the value, in a signal. A press opens the list; so do Tab and then Enter, Space or an \
           arrow. The arrows and the first letters move through it, and Enter or a press chooses.",
          self.frame.demo(
            0,
            live,
            "Select::new(theme.clone(), [(\"system\".to_owned(), \"System\"), ..])",
            &[
              "// theme: Signal<String>",
              "Select::new(theme.clone(), [",
              "    (\"system\".to_owned(), \"System\"),",
              "    (\"light\".to_owned(), \"Light\"),",
              "    (\"dark\".to_owned(), \"Dark\"),",
              "])",
            ],
          ),
        ),
        Section::new(
          "States",
          "The edge says the state, as an input's does: the ring's color under the pointer, a line of 2 inside it \
           in the focus and while the list is open; the destructive, warning and success colors for what is chosen.",
          self.frame.demo(
            1,
            states,
            ".invalid(true)",
            &[
              "Select::new(theme, themes).placeholder(\"Select theme\")",
              "Select::new(theme, themes)",
              "",
              "// Drawn as it is under the pointer, focused or open, with nothing pointing at it: for a gallery, a test.",
              "Select::new(theme, themes).force(Some(Interaction::Hovered))",
              "Select::new(theme, themes).force(Some(Interaction::FocusVisible))",
              "Select::new(theme, themes).state(SelectState::Open, true)",
              "",
              "Select::new(theme, themes).placeholder(\"Select theme\").invalid(true)",
              "Select::new(theme, themes).warning(true)",
              "Select::new(theme, themes).valid(true)",
              "Select::new(theme, themes).placeholder(\"Select theme\").disabled(true)",
            ],
          ),
        ),
        Section::new(
          "Sizes",
          "The heights of the theme's controls with the text a step smaller or larger, as an input has them.",
          self.frame.demo(
            2,
            sizes,
            ".size(SelectSize::Sm)",
            &[
              "Select::new(theme, themes).size(SelectSize::Sm)",
              "Select::new(theme, themes)",
              "Select::new(theme, themes).size(SelectSize::Lg)",
            ],
          ),
        ),
        Section::new(
          "Options",
          "An option can have a second line under its label, and one that cannot be chosen is dimmed and passed by. \
           Nothing is chosen until the signal has an option's value; here that is invalid.",
          self.frame.demo(
            3,
            zones,
            "SelectOption::new(value, \"Kyiv\").detail(\"UTC+2\")",
            &[
              "// zone: Signal<String>",
              "Select::new(zone.clone(), [",
              "    SelectOption::new(\"Europe/Kyiv\".to_owned(), \"Kyiv\").detail(\"UTC+2\"),",
              "    SelectOption::new(\"Europe/Lisbon\".to_owned(), \"Lisbon\").detail(\"UTC+0\"),",
              "    SelectOption::new(\"America/New_York\".to_owned(), \"New York\").detail(\"UTC−5\"),",
              "    SelectOption::new(\"Asia/Tokyo\".to_owned(), \"Tokyo\")",
              "        .detail(\"Not in your plan\")",
              "        .disabled(true),",
              "])",
              ".placeholder(\"Select a time zone\")",
              ".invalid(zone.get().is_empty())",
            ],
          ),
        ),
        Section::new(
          "Groups",
          "An option can start a group: a line above it, past the first, and the group's label over it. A hint is a short note at the end of an option.",
          self.frame.demo(
            5,
            platforms,
            "SelectOption::new(value, \"Windows\").group(\"Desktop\")",
            &[
              "// platform: Signal<String>",
              "Select::new(platform.clone(), [",
              "    SelectOption::new(\"windows\".to_owned(), \"Windows\").group(\"Desktop\"),",
              "    SelectOption::new(\"macos\".to_owned(), \"macOS\"),",
              "    SelectOption::new(\"linux\".to_owned(), \"Linux\"),",
              "    SelectOption::new(\"ios\".to_owned(), \"iOS\").group(\"Mobile\").hint(\"beta\"),",
              "    SelectOption::new(\"android\".to_owned(), \"Android\")",
              "        .hint(\"soon\")",
              "        .disabled(true),",
              "])",
              ".style(SelectPart::Trigger, |s| s.width(280.0))",
            ],
          ),
        ),
        Section::new(
          "Leading and trailing elements",
          "An option can have an element before its label and one after it: an icon, a mark, a dot of a status. The \
           closed select shows those of the chosen option. One built for its state takes the color of the label on \
           each row.",
          self.frame.demo(
            6,
            statuses,
            "SelectOption::new(value, \"Done\").leading(icon).trailing(dot)",
            &[
              "// status: Signal<String>",
              "let option = |value: &str, label: &str, icon: &'static str, color: PaletteColor| {",
              "    SelectOption::new(value.to_owned(), label)",
              "        // Built for the row or the field it is drawn in: it takes the label's color there.",
              "        .leading_with(move |state| {",
              "            let mark = Icon::new(icon).size(IconSize::Sm);",
              "            match &state.text_color {",
              "                Some(color) => mark.color(color.clone()),",
              "                None => mark,",
              "            }",
              "        })",
              "        // The same element in every state.",
              "        .trailing(Row::new().size(8.0, 8.0).rounded(4.0).background(color))",
              "};",
              "Select::new(status.clone(), [",
              "    option(\"backlog\", \"Backlog\", icons::CIRCLE, PaletteColor::MutedForeground),",
              "    option(\"progress\", \"In progress\", icons::TIMER, PaletteColor::Warning),",
              "    option(\"done\", \"Done\", icons::CHECK_CIRCLE, PaletteColor::Success),",
              "    option(\"cancelled\", \"Cancelled\", icons::BAN, PaletteColor::Destructive).disabled(true),",
              "])",
            ],
          ),
        ),
        Section::new(
          "An icon, a suffix and a second line",
          "An option names a glyph, and the recipe says how every option's icon looks: its side, its color, whether \
           it stands in the middle of a row of two lines, and whether the field shows one. A suffix follows the label \
           and stays whole while the label is cut. The list's gap is the room between two options, the detail's the \
           room between an option's two lines, and one option's detail can be in a family of its own.",
          self.frame.demo(
            8,
            flows,
            "SelectOption::new(value, \"Hotfix\").icon(icons::BRANCH).suffix(\"· 2 steps\")",
            &[
              "// flow: Signal<String>",
              "let option = |value: &str, label: &str, steps: &str, path: &str| {",
              "    SelectOption::new(value.to_owned(), label)",
              "        .icon(icons::BRANCH)",
              "        // Follows the label and stays whole while the label is cut.",
              "        .suffix(steps)",
              "        .detail(path)",
              "        // What the list says of it, and the field while it cuts the label.",
              "        .tooltip(format!(\"{label} {steps}\"))",
              "};",
              "Select::new(flow.clone(), [",
              "    option(\"release\", \"Change the release branch of the desktop app\", \"· 5 steps\", \"flows/release.toml\"),",
              "    option(\"hotfix\", \"Hotfix\", \"· 2 steps\", \"flows/hotfix.toml\"),",
              "    SelectOption::new(\"file\".to_owned(), \"Choose a file…\")",
              "        .icon(icons::FOLDER_OPEN)",
              "        .detail(\"Opens the system's dialog\")",
              "        // Words among paths in the mono family.",
              "        .detail_font_family(FontFamily::Sans),",
              "])",
              ".value_tooltip_when_cut(true)",
              "// The rows 2 apart, 44 high; the two lines 2 apart, the second in the mono family.",
              ".style(SelectPart::List, |s| s.gap(2.0))",
              ".style(SelectPart::Item, |s| s.height(44.0))",
              ".style(SelectPart::Detail, |s| s.gap(2.0).font_family(FontFamily::Mono))",
              ".style(SelectPart::Suffix, |s| s.foreground(PaletteColor::MutedForeground))",
              "// Every option's icon: 14, muted, in the middle of the row. `ValueIcon` is the field's; a width of 0 shows none.",
              ".style(SelectPart::Icon, |s| s.width(14.0).foreground(PaletteColor::MutedForeground).justify(Justify::Center))",
            ],
          ),
        ),
        Section::new(
          "A list that is searched",
          "A long list has a search row at its top. It has the focus while the list is open and stays in place while \
           the options scroll under it. What is typed leaves the options whose name or second line contains it; a \
           group keeps its label while one of its options is left, and the list says when none is. Down and Up move \
           through those left, Enter chooses, Escape closes, and what was typed goes as the list closes.",
          self.frame.demo(
            9,
            searched,
            "Select::new(branch, branches).searchable(true)",
            &[
              "// branch: Signal<String>",
              "Select::new(branch.clone(), [",
              "    SelectOption::new(\"main\".to_owned(), \"main\").detail(\"Ivan Zaida · 2 hours ago\").group(\"Local\"),",
              "    SelectOption::new(\"develop\".to_owned(), \"develop\").detail(\"Marta Kovalenko · yesterday\"),",
              "    // ...",
              "    SelectOption::new(\"origin/main\".to_owned(), \"origin/main\").detail(\"Ivan Zaida · 2 hours ago\").group(\"Remote\"),",
              "])",
              "// A search row that says this while nothing is typed: `.searchable(true)` says the locale's \"Search\".",
              ".search_placeholder(\"Find a branch\")",
              ".empty_text(\"No such branch\")",
              "// The row and what is typed in it are parts: SelectPart::Search, SearchIcon, SearchInput,",
              "// SearchPlaceholder, and Status for what says that nothing matches.",
              ".style(SelectPart::Item, |s| s.height(44.0))",
            ],
          ),
        ),
        Section::new(
          "In a form",
          "A select stands beside an input: the same box, the same height, the same ring.",
          self.frame.demo(
            4,
            form,
            "Field::new(\"Update channel\", select).orientation(Orientation::Horizontal)",
            &[
              "// name, channel: Signal<String>",
              "Column::new()",
              "    .width(420.0)",
              "    .spacing(16.0)",
              "    .child(Field::new(\"Display name\", Input::new(name.clone()).full_width(true)).orientation(Orientation::Horizontal))",
              "    .child(",
              "        Field::new(",
              "            \"Update channel\",",
              "            Select::new(channel.clone(), [",
              "                (\"stable\".to_owned(), \"Stable\"),",
              "                (\"beta\".to_owned(), \"Beta\"),",
              "                (\"nightly\".to_owned(), \"Nightly\"),",
              "            ])",
              "            .full_width(true),",
              "        )",
              "        .orientation(Orientation::Horizontal),",
              "    )",
            ],
          ),
        ),
        Section::new(
          "A list that fades in",
          "The design's list is there at once. A theme or a select gives its panel an enter and an exit, as a \
           menu's: it plays the enter as it opens and the exit as it closes, and stays until the exit ends. The \
           side of the trigger it opened on is a state, bottom or top, for an enter that moves away from it.",
          self.frame.demo(
            7,
            fading,
            ".style(SelectPart::Panel, |s| s.enter(..).exit(..))",
            &[
              "// theme: Signal<String>",
              "Select::new(theme.clone(), themes).style(SelectPart::Panel, |s| {",
              "    s.enter(PartAnimation::new(FADE_IN, MotionDuration::Fast, MotionEasing::Enter))",
              "        .exit(PartAnimation::new(FADE_OUT, MotionDuration::Fast, MotionEasing::Exit))",
              "})",
              "// Away from the trigger, by the side it opened on:",
              "// Recipe::new().state(TooltipSide::Bottom, SelectPart::Panel, |s| s.enter(..))",
            ],
          ),
        ),
        Section::new(
          "Props",
          "What a select is given.",
          props_table(&rows, &["value", "options"], self.frame.room()),
        ),
      ],
    )
  }
}
