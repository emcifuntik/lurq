//! A page among what reads the screen finds in the app's window, by a client of UI Automation as Narrator is. Needs the
//! machine's WebView2; its windows are past every monitor.
#![cfg(windows)]

#[path = "../../lurq_browser_engine/tests/common/mod.rs"]
mod common;
mod stage;

use std::{
  sync::mpsc,
  time::{Duration, Instant},
};

use common::{Folder, site_with};
use lurq::{
  app::{
    App, Tree,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
  },
  components::Row,
  core::Signal,
  node::Element,
};
use lurq_browser::{Browser, EngineOptions, PageOptions, WebPage, WebView};
use stage::Stage;
use windows::{
  Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::{
      Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, SAFEARRAY},
      Ole::{SafeArrayCreateVector, SafeArrayPutElement},
      Variant::{VARIANT, VT_I4},
    },
    UI::{
      Accessibility::*,
      HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
      WindowsAndMessaging::{
        DefWindowProcW, DispatchMessageW, GWLP_WNDPROC, MSG, PM_REMOVE, PeekMessageW, SWP_NOACTIVATE, SWP_NOSIZE,
        SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_GETOBJECT,
      },
    },
  },
  core::{BSTR, IUnknown, Interface, Ref, Result, implement},
};

static PAGES: [(&str, &str); 2] = [
  (
    "/",
    "<!doctype html><title>Shop</title><style>body{margin:0}</style><h1>Hats</h1>
    <button style=width:200px;height:60px onclick=\"said.textContent = 'bought'\">Buy</button>
    <input aria-label=Search style=display:block;width:200px;height:60px><p id=said>nothing</p>",
  ),
  ("/other", "<title>Other</title><h1>Elsewhere</h1>"),
];

#[derive(Clone)]
struct Shown(Signal<Option<WebPage>>);

impl PartialEq for Shown {
  fn eq(&self, other: &Self) -> bool {
    self.0.id() == other.0.id()
  }
}

impl DevtoolsInspectable for Shown {}

struct Root;

impl Component for Root {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let page = ctx.props::<Shown>().0.get();
    let page = page.map(|page| Element::from(WebView::new(&page)));
    Row::new()
      .size(1280.0, 760.0)
      .padding(40.0)
      .child(Row::new().size(800.0, 600.0).with_children(page))
  }
}

fn stage_with(page: &WebPage) -> (Stage, Signal<Option<WebPage>>) {
  let shown = Signal::new(Some(page.clone()));
  let (mut app, mut tree) = (App::new(), Tree::new());
  tree.mount_root::<Root>(&mut app, Shown(shown.clone()));
  (Stage::new(app, tree), shown)
}

fn browser(name: &str) -> (Folder, Browser) {
  // As an app on lurq is, or Windows tells each side of other pixels.
  let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
  let folder = Folder::new(name);
  let browser = Browser::start(EngineOptions {
    folder: folder.0.clone(),
    ..Default::default()
  });
  (folder, browser.unwrap())
}

/// What a client finds, asked on a thread of its own while the window's goes on, as those of another program are.
#[track_caller]
fn read<T: Send + 'static>(stage: &mut Stage, ask: impl FnOnce(&Reader) -> Result<T> + Send + 'static) -> Option<T> {
  let (told, says) = mpsc::channel();
  let window = stage.window.0.0 as isize;
  std::thread::spawn(move || {
    let said = Reader::new(window).and_then(|reader| ask(&reader));
    let _ = told.send(said.ok());
  });
  let from = Instant::now();
  loop {
    pump(stage);
    if let Ok(said) = says.try_recv() {
      return said;
    }
    assert!(from.elapsed() < Duration::from_secs(20), "the window does not answer");
    std::thread::sleep(Duration::from_millis(5));
  }
}

fn pump(stage: &mut Stage) {
  let mut message = MSG::default();
  while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
    unsafe { DispatchMessageW(&message) };
  }
  stage.pass();
}

/// The browser tells a page a while after it was first asked.
#[track_caller]
fn until<T: Send + 'static>(
  stage: &mut Stage,
  what: &str,
  ask: impl Fn(&Reader) -> Result<T> + Clone + Send + 'static,
) -> T {
  let from = Instant::now();
  loop {
    if let Some(said) = read(stage, ask.clone()) {
      return said;
    }
    assert!(from.elapsed() < Duration::from_secs(15), "not so in time: {what}");
    std::thread::sleep(Duration::from_millis(50));
  }
}

/// Any window of the machine may be asked, and one that hangs is waited for 20 seconds unless told: those of the other
/// tests hang while they wait for their pages.
fn client() -> Result<IUIAutomation> {
  unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let client: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
    client.SetConnectionTimeout(500)?;
    client.SetTransactionTimeout(2000)?;
    client.cast()
  }
}

struct Reader {
  automation: IUIAutomation,
  window: IUIAutomationElement,
}

impl Reader {
  fn new(window: isize) -> Result<Self> {
    unsafe {
      let automation = client()?;
      let window = automation.ElementFromHandle(HWND(window as _))?;
      Ok(Self { automation, window })
    }
  }

  fn named(&self, name: &str) -> Result<IUIAutomationElement> {
    unsafe {
      let is = self
        .automation
        .CreatePropertyCondition(UIA_NamePropertyId, &BSTR::from(name).into())?;
      self.window.FindFirst(TreeScope_Descendants, &is)
    }
  }

  fn place(&self, name: &str) -> Result<RECT> {
    unsafe { self.named(name)?.CurrentBoundingRectangle() }
  }

  /// The classes of what it is in, up to the desktop.
  fn way_up(&self, name: &str) -> Result<Vec<String>> {
    let (mut at, mut up) = (self.named(name)?, Vec::new());
    let walker = unsafe { self.automation.RawViewWalker() }?;
    while let Ok(parent) = unsafe { walker.GetParentElement(&at) } {
      up.push(unsafe { parent.CurrentClassName() }?.to_string());
      at = parent;
    }
    Ok(up)
  }

  /// Whether a window of a browser with that name is on the desktop by itself.
  fn is_on_the_desktop(&self, name: &str) -> Result<bool> {
    let is = |what, text: &str| unsafe { self.automation.CreatePropertyCondition(what, &BSTR::from(text).into()) };
    unsafe {
      let of = is(UIA_ClassNamePropertyId, "Chrome_WidgetWin_1")?;
      let both = self
        .automation
        .CreateAndCondition(&of, &is(UIA_NamePropertyId, name)?)?;
      let found = self.automation.GetRootElement()?.FindFirst(TreeScope_Children, &both);
      Ok(found.is_ok())
    }
  }

  fn how_many(&self) -> Result<i32> {
    unsafe {
      let all = self.automation.CreateTrueCondition()?;
      self.window.FindAll(TreeScope_Descendants, &all)?.Length()
    }
  }
}

#[test]
fn a_page_is_found_in_the_window_that_shows_it() {
  let (_folder, browser) = browser("spoken-found");
  let page = browser.open(&site_with(&PAGES), PageOptions::default());
  let (mut stage, _shown) = stage_with(&page);
  let at = until(&mut stage, "the button is found", |reader| reader.place("Buy"));
  let scale = page.eval("devicePixelRatio").wait().unwrap().as_f64().unwrap();
  let box_of = page.eval("(box => [box.x, box.y])(document.querySelector('button').getBoundingClientRect())");
  let of = box_of.wait().unwrap();
  let expected = |side: usize| 30000 + ((40.0 + of[side].as_f64().unwrap()) * scale).round() as i32;
  let is_near = |a: i32, b: i32| (a - b).abs() <= 2;
  assert!(
    is_near(at.left, expected(0)) && is_near(at.top, expected(1)),
    "{at:?}, {of}"
  );
  assert!(is_near(at.right - at.left, (200.0 * scale) as i32), "{at:?}");

  let up = until(&mut stage, "the way up", |reader| reader.way_up("Buy"));
  assert!(
    up.iter().any(|class| class == "Static"),
    "it does not lead to the window: {up:?}"
  );
  let many = until(&mut stage, "all of it", Reader::how_many);
  assert!((8..80).contains(&many), "{many} elements");

  // Where the window goes, it goes.
  let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
  unsafe { SetWindowPos(stage.window.0, None, 30100, 30050, 0, 0, flags) }.unwrap();
  let before = (at.left, at.top);
  until(&mut stage, "it moved with the window", move |reader| {
    let now = reader.place("Buy")?;
    let is_there = is_near(now.left, before.0 + 100) && is_near(now.top, before.1 + 50);
    is_there.then_some(()).ok_or_else(windows::core::Error::empty)
  });
}

#[test]
fn what_reads_a_page_can_use_it() {
  let (folder, browser) = browser("spoken-used");
  let page = browser.open(&site_with(&PAGES), PageOptions::default());
  let (mut stage, _shown) = stage_with(&page);
  let said = |script: &str| page.eval(script).wait().unwrap();
  // What is asked of a page as it begins may be lost, as a press is.
  let pressed = || {
    let press = read(&mut stage, |reader| unsafe {
      let press: IUIAutomationInvokePattern = reader.named("Buy")?.GetCurrentPatternAs(UIA_InvokePatternId)?;
      press.Invoke()
    });
    press.is_some() && common::within(500, || said("said.textContent") == "bought")
  };
  assert!(
    std::iter::repeat_with(pressed).take(60).any(|is| is),
    "nothing came of a press"
  );
  let written = || {
    let write = read(&mut stage, |reader| unsafe {
      let field: IUIAutomationValuePattern = reader.named("Search")?.GetCurrentPatternAs(UIA_ValuePatternId)?;
      field.SetValue(&BSTR::from("hat"))
    });
    write.is_some() && common::within(500, || said("document.querySelector('input').value") == "hat")
  };
  assert!(
    std::iter::repeat_with(written).take(20).any(|is| is),
    "nothing was written"
  );
  // Another browser in place of one that fell is found where that was.
  common::kill_browser(&folder);
  let from = Instant::now();
  while page
    .eval("document.querySelector('input')?.value")
    .wait_for(Duration::from_millis(100))
    != Ok("".into())
  {
    pump(&mut stage);
    assert!(
      from.elapsed() < Duration::from_secs(30),
      "it did not come back: {:?}",
      page.life()
    );
  }
  until(&mut stage, "it is found again", |reader| reader.place("Hats"));
}

#[test]
fn a_page_is_found_only_where_it_is_shown() {
  let (_folder, browser) = browser("spoken-moves");
  let site = site_with(&PAGES);
  let open = |path: &str| browser.open(&format!("{site}{path}"), PageOptions::default());
  let (page, other) = (open(""), open("other"));
  let (mut stage, shown) = stage_with(&page);
  until(&mut stage, "the first is found", |reader| reader.place("Hats"));
  shown.set(Some(other.clone()));
  until(&mut stage, "the other is found", |reader| reader.place("Elsewhere"));
  assert!(read(&mut stage, |reader| reader.place("Hats")).is_none());
  // Not one nobody sees, nor one that is in a window.
  for title in ["Shop", "Other"] {
    assert_eq!(
      read(&mut stage, move |reader| reader.is_on_the_desktop(title)),
      Some(false),
      "{title}"
    );
  }

  // Another window shows it, and the first ends.
  let (mut second, shown) = stage_with(&other);
  until(&mut second, "it is found in another window", |reader| {
    reader.place("Elsewhere")
  });
  drop(stage);
  until(&mut second, "it is there still", |reader| reader.place("Elsewhere"));
  shown.set(None);
  pump(&mut second);
  assert!(read(&mut second, |reader| reader.place("Elsewhere")).is_none());

  // A window that ended took no page with it.
  let window = second.window.0;
  shown.set(Some(page.clone()));
  until(&mut second, "the first is found again", |reader| reader.place("Hats"));
  drop(second);
  assert!(!unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(window)) }.as_bool());
  assert_eq!(page.eval("document.title").wait().unwrap(), "Shop");
  let (mut third, _shown) = stage_with(&page);
  until(&mut third, "and in a third", |reader| reader.place("Hats"));
}

#[implement(IUIAutomationFocusChangedEventHandler)]
struct Hears(mpsc::Sender<String>);

impl IUIAutomationFocusChangedEventHandler_Impl for Hears_Impl {
  fn HandleFocusChangedEvent(&self, at: Ref<'_, IUIAutomationElement>) -> Result<()> {
    let name = unsafe { at.ok()?.CurrentName() }?;
    let _ = self.0.send(name.to_string());
    Ok(())
  }
}

#[test]
fn the_focus_in_a_page_is_told() {
  let (_folder, browser) = browser("spoken-focus");
  let page = browser.open(&site_with(&PAGES), PageOptions::default());
  let (mut stage, _shown) = stage_with(&page);
  until(&mut stage, "the field is found", |reader| reader.place("Search"));
  let (told, heard) = mpsc::channel();
  let (done, ends) = mpsc::channel::<()>();
  let (ready, is_ready) = mpsc::channel();
  let hears = std::thread::spawn(move || unsafe {
    let automation = client().unwrap();
    let hears: IUIAutomationFocusChangedEventHandler = Hears(told).into();
    automation.AddFocusChangedEventHandler(None, &hears).unwrap();
    ready.send(()).unwrap();
    let _ = ends.recv();
    automation.RemoveFocusChangedEventHandler(&hears).unwrap();
  });
  let from = Instant::now();
  while is_ready.try_recv().is_err() {
    pump(&mut stage);
    std::thread::sleep(Duration::from_millis(5));
    assert!(from.elapsed() < Duration::from_secs(60), "it does not listen");
  }
  // The machine's own focus may move meanwhile: only the page's names count.
  let at = page.eval("(box => [box.x + 9, box.y + 9])(document.querySelector('input').getBoundingClientRect())");
  let at = at.wait().unwrap();
  let side = |side: usize| 40.0 + at[side].as_f64().unwrap() as f32;
  stage.press(side(0), side(1), lurq::app::events::MouseButton::Left);
  stage.until("the field's focus is told", |stage| {
    pump(stage);
    heard.try_iter().any(|name| name == "Search").then_some(())
  });
  done.send(()).unwrap();
  stage.until("it is over", |stage| {
    pump(stage);
    hears.is_finished().then_some(())
  });
}

/// What a window tells of itself, as lurq's own accessibility will: a root with a button in it.
#[implement(
  IRawElementProviderSimple,
  IRawElementProviderFragment,
  IRawElementProviderFragmentRoot
)]
struct Own {
  window: isize,
  is_root: bool,
}

impl Own {
  fn part(&self, is_root: bool) -> Own {
    let window = self.window;
    Own { window, is_root }
  }
}

fn nothing() -> windows::core::Error {
  windows::core::Error::empty()
}

#[allow(non_upper_case_globals, reason = "the names of UI Automation")]
impl IRawElementProviderSimple_Impl for Own_Impl {
  fn ProviderOptions(&self) -> Result<ProviderOptions> {
    Ok(ProviderOptions_ServerSideProvider)
  }
  fn GetPatternProvider(&self, _pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
    Err(nothing())
  }
  fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
    let name = if self.is_root { "The app" } else { "The app's button" };
    Ok(match property {
      UIA_NamePropertyId => BSTR::from(name).into(),
      _ => VARIANT::default(),
    })
  }
  fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
    match self.is_root {
      true => unsafe { UiaHostProviderFromHwnd(HWND(self.window as _)) },
      false => Err(nothing()),
    }
  }
}

#[allow(non_upper_case_globals, reason = "the names of UI Automation")]
impl IRawElementProviderFragment_Impl for Own_Impl {
  fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
    match direction {
      NavigateDirection_FirstChild | NavigateDirection_LastChild if self.is_root => Ok(self.part(false).into()),
      NavigateDirection_Parent if !self.is_root => Ok(self.part(true).into()),
      _ => Err(nothing()),
    }
  }
  fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
    if self.is_root {
      return Ok(std::ptr::null_mut());
    }
    unsafe {
      let id = SafeArrayCreateVector(VT_I4, 0, 2);
      for (at, part) in [UiaAppendRuntimeId as i32, 7].iter().enumerate() {
        SafeArrayPutElement(id, &(at as i32), std::ptr::from_ref(part).cast())?;
      }
      Ok(id)
    }
  }
  fn BoundingRectangle(&self) -> Result<UiaRect> {
    Ok(UiaRect::default())
  }
  fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
    Ok(std::ptr::null_mut())
  }
  fn SetFocus(&self) -> Result<()> {
    Ok(())
  }
  fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
    Ok(self.part(true).into())
  }
}

impl IRawElementProviderFragmentRoot_Impl for Own_Impl {
  fn ElementProviderFromPoint(&self, _x: f64, _y: f64) -> Result<IRawElementProviderFragment> {
    Err(nothing())
  }
  fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
    Err(nothing())
  }
}

unsafe extern "system" fn tells(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
  if message == WM_GETOBJECT && l.0 as i32 == UiaRootObjectId {
    let own: IRawElementProviderSimple = Own {
      window: window.0 as isize,
      is_root: true,
    }
    .into();
    return unsafe { UiaReturnRawElementProvider(window, w, l, &own) };
  }
  unsafe { DefWindowProcW(window, message, w, l) }
}

#[test]
fn a_page_stands_beside_what_the_window_tells_of_itself() {
  let (_folder, browser) = browser("spoken-beside");
  let page = browser.open(&site_with(&PAGES), PageOptions::default());
  let (mut stage, _shown) = stage_with(&page);
  unsafe { SetWindowLongPtrW(stage.window.0, GWLP_WNDPROC, tells as *const () as isize) };
  until(&mut stage, "the page is found", |reader| reader.place("Hats"));
  until(&mut stage, "and the app's own", |reader| {
    reader.named("The app's button").map(drop)
  });
  let up = until(&mut stage, "the way up", |reader| reader.way_up("Hats"));
  assert!(up.iter().any(|class| class == "Static"), "{up:?}");
}
