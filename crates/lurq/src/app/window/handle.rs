use super::{traits::WindowTraitChange, *};

#[derive(Clone)]
pub struct WindowHandle {
  pub(super) info: WindowInfo,
  pub(super) window: Window,
}

impl WindowHandle {
  #[cfg(feature = "mcp")]
  pub(crate) fn dialog_window(&self) -> DialogWindow {
    DialogWindow(Arc::downgrade(&self.window.inner))
  }
  /// The file dialog broker of the window's tree, while it lives.
  #[cfg(feature = "mcp")]
  pub(crate) fn file_dialog_broker(&self) -> Option<crate::mcp::FileDialogBroker> {
    self.window.file_dialog_broker()
  }

  /// Whether a person sees the window: see [`Window::on_screen`](super::Window::on_screen).
  pub(crate) fn on_screen(&self) -> bool {
    self.window.on_screen()
  }

  /// The window this is a handle of.
  pub(crate) fn window(&self) -> &super::Window {
    &self.window
  }

  /// The system's handles of the window, where the shell recorded them: the parent of a dialog of the system.
  pub(crate) fn parent(&self) -> Option<super::parent::ParentWindow> {
    self.window.parent()
  }

  pub fn info(&self) -> WindowInfo {
    self.info
  }

  /// Runs `callback` once in each frame this window draws, in step with its display, for as long as it returns
  /// `true`, as [`Ctx::on_frame`](crate::app::ctx::Ctx::on_frame) does for a component: for code that is not a
  /// component's, such as a game loop the app keeps beside its tree. The window keeps it until it stops (it returns
  /// `false`, or is cancelled); [`FrameCallback::start`](crate::app::ctx::FrameCallback::start) gives it back to the
  /// window. Window callbacks run before the components' in each frame.
  pub fn on_frame(
    &self,
    callback: impl FnMut(crate::app::ctx::Frame) -> bool + Send + 'static,
  ) -> crate::app::ctx::FrameCallback {
    let callback = self
      .window
      .frames()
      .add(Box::new(callback), Some(self.window.loop_waker()));
    // A callback added from outside a turn of the loop is run from its next one.
    (self.window.loop_waker())();
    callback
  }

  /// Replace this window's OS/app close handler. Runs on the event-loop thread.
  pub fn on_close_requested(&self, handler: impl Fn(CloseRequest) + Send + Sync + 'static) {
    self.window.inner.write().unwrap().close_handler = Some(Arc::new(handler));
  }

  /// Replace this window's handler of what the system says of the app: that it came to the front or left it,
  /// that it was opened with a link or a shortcut. Runs on the event-loop thread. What the app was started
  /// with is told once a handler is there, so register it in the root component's `create`.
  pub fn on_app_event(&self, handler: impl Fn(&crate::app::window::AppEvent) + Send + Sync + 'static) {
    self.window.set_app_event_handler(Some(Arc::new(handler)));
  }

  pub fn clear_close_requested_handler(&self) {
    self.window.inner.write().unwrap().close_handler = None;
  }

  /// Queue a vetoable request; unlike `close`, this invokes the handler.
  /// Plays a tap of the device's haptic engine, where there is one.
  pub fn haptic(&self, haptic: crate::app::window::Haptic) {
    self.window.push_command(WindowCommand::Haptic(haptic));
  }

  /// Shows the system's share sheet for `share` over this window: the apps and people the system offers an
  /// address to, as an iPhone's Share button does. What a handler calls, which holds the window
  /// (`ctx.window()`) and has no `Ctx`; see [`Share`](crate::app::Share) for what is shared and
  /// [the module](crate::app::share) for what each platform shows.
  ///
  /// `Ok` once the sheet is asked for: it is shown by the window's shell as the handler that asked returns (a
  /// browser's within the press itself), and what the person does in it is not told. An error is why nothing
  /// was asked: [`ShareError::Unsupported`](crate::app::ShareError::Unsupported) where there is no sheet (Linux,
  /// a browser without `navigator.share`), which an app answers by copying the address;
  /// [`ShareError::NotAnAddress`](crate::app::ShareError::NotAnAddress) for what is not an address with a
  /// scheme. Where the system refuses a sheet it was asked for, the log says so (`lurq::share`, at warn).
  ///
  /// ```no_run
  /// # use lurq::{app::{Share, ShareError, ctx::Ctx}, ui::Button};
  /// fn share_button(ctx: &mut Ctx, address: &'static str) -> Button {
  ///   let window = ctx.window();
  ///   Button::new("Share").on_click(move |_| {
  ///     if window.share(Share::url(address).title("The docs")) == Err(ShareError::Unsupported) {
  ///       window.copy_to_clipboard(address);
  ///     }
  ///   })
  /// }
  /// ```
  pub fn share(&self, share: crate::app::Share) -> Result<(), crate::app::ShareError> {
    match crate::app::share::ask(share)? {
      crate::app::share::Asked::Done => {}
      crate::app::share::Asked::Shell(share) => self.window.push_command(WindowCommand::Share(share)),
    }
    Ok(())
  }

  pub fn request_close(&self) {
    self
      .window
      .push_command(WindowCommand::RequestClose(CloseRequestSource::App));
  }

  /// Close unconditionally, without invoking the close handler.
  pub fn close(&self) {
    self.window.push_command(WindowCommand::Close);
  }

  pub fn set_minimized(&self, minimized: bool) {
    self.window.push_command(WindowCommand::SetMinimized(minimized));
  }

  pub fn set_maximized(&self, maximized: bool) {
    self.window.push_command(WindowCommand::SetMaximized(maximized));
  }

  pub fn set_full_screen(&self, full_screen: bool) {
    self.window.push_command(WindowCommand::SetFullScreen(full_screen));
  }

  pub fn set_decorated(&self, decorated: bool) {
    self.window.push_command(WindowCommand::SetDecorated(decorated));
  }

  pub fn set_decorations(&self, decorations: bool) {
    self.set_decorated(decorations);
  }

  /// Shows the window, or hides it: a hidden window has no button on the taskbar and draws on no screen, and
  /// its tree goes on as it did. A window shown again comes back where it was, and with
  /// [`set_no_activate`](Self::set_no_activate) without taking the focus. See `WinitWindow::with_visible` for a
  /// window that starts hidden.
  pub fn set_visible(&self, visible: bool) {
    self.set_trait(WindowTraitChange::Visible(visible));
  }

  /// Keeps the window over the other windows of the desktop, those of other apps among them, whether or not it
  /// has the focus: a picture in picture, a palette, a badge over what the person works in. Where the platform
  /// has no such level (a phone, a browser) this does nothing.
  pub fn set_always_on_top(&self, always_on_top: bool) {
    self.set_trait(WindowTraitChange::AlwaysOnTop(always_on_top));
  }

  /// Takes the window off the taskbar and out of the windows Alt+Tab goes through, as a tool window or an
  /// overlay is. On Windows only; elsewhere this does nothing.
  pub fn set_skip_taskbar(&self, skip_taskbar: bool) {
    self.set_trait(WindowTraitChange::SkipTaskbar(skip_taskbar));
  }

  /// Makes the window one that never takes the focus: shown or pressed, it leaves the window the person works
  /// in active, and its keys go there. An overlay, an on-screen keyboard. On Windows only; elsewhere this does
  /// nothing. A window made never activated (`with_no_activate`, `WindowOptions::no_activate`) is shown without
  /// being activated after this turns it back: a press activates it again.
  pub fn set_no_activate(&self, no_activate: bool) {
    self.set_trait(WindowTraitChange::NoActivate(no_activate));
  }

  /// Lets the mouse through the window to what is under it: its presses, moves and wheel go to the window
  /// below, and the window gets none of them. On Windows, macOS and Linux; elsewhere this does nothing.
  pub fn set_click_through(&self, click_through: bool) {
    self.set_trait(WindowTraitChange::ClickThrough(click_through));
  }

  fn set_trait(&self, change: WindowTraitChange) {
    self.window.push_command(WindowCommand::SetTrait(change));
  }

  /// The system's handle of the window: a Win32 `HWND`, an `NSView` on macOS, a `UIView` on iOS, an X11 or a
  /// Wayland surface, a canvas in a browser. For what lurq does not wrap: a style of the window's, an
  /// attribute of the compositor's, a native control in it.
  ///
  /// `None` until the shell has made the window (it is made as the loop starts, a secondary window at the turn
  /// after it was opened), and again once it is closed. The handle names the window only while it is open: what is
  /// done with it after the window closes is done to nothing, or to another window. Use it on the thread the loop
  /// runs on, in a handler or a component; a Win32 `HWND` may be used from any thread.
  ///
  /// On Windows winit sets the window's whole extended style from what it knows each time something of its own
  /// changes (the window is shown or hidden, kept on top, let the mouse through, maximized): a style it does not
  /// know, set through the handle, is gone then, and is set again after. What lurq wraps (`set_skip_taskbar`,
  /// `set_no_activate`, `set_click_through`) stays.
  ///
  /// ```no_run
  /// # use lurq::app::window::WindowHandle;
  /// # fn f(window: WindowHandle) {
  /// if let Some(lurq::raw_window_handle::RawWindowHandle::Win32(handle)) = window.raw_window_handle() {
  ///   let hwnd = handle.hwnd.get();
  ///   // SetWindowDisplayAffinity(hwnd, ...), DwmSetWindowAttribute(hwnd, ...)
  /// #  let _ = hwnd;
  /// }
  /// # }
  /// ```
  pub fn raw_window_handle(&self) -> Option<crate::raw_window_handle::RawWindowHandle> {
    self.window.parent().map(|parent| parent.raw().0)
  }

  /// The system's handle of the display the window is on, as [`raw_window_handle`](Self::raw_window_handle)
  /// gives the window's, and for as long.
  pub fn raw_display_handle(&self) -> Option<crate::raw_window_handle::RawDisplayHandle> {
    self.window.parent().map(|parent| parent.raw().1)
  }

  /// The window's title as last requested: by `set_title`, or the title the
  /// window was created with (`WinitWindow::with_title`, `open_window`) once
  /// the shell has created it. `None` before then, and in headless trees that
  /// never set one. Reading it does not subscribe the component.
  pub fn title(&self) -> Option<String> {
    self.window.inner.read().unwrap().title.clone()
  }

  /// Sets the OS window title: the title bar text, and the taskbar button and
  /// Alt+Tab on Windows, or the Window menu and Mission Control on macOS. Like
  /// the other commands it is applied by the shell on the event-loop thread.
  /// Setting the title the window already has queues nothing, so calling this
  /// from `render` with an unchanged title does no work.
  pub fn set_title(&self, title: impl Into<String>) {
    let title = title.into();
    {
      let mut inner = self.window.inner.write().unwrap();
      if inner.title.as_deref() == Some(title.as_str()) {
        return;
      }
      inner.title = Some(title.clone());
    }
    self.window.push_command(WindowCommand::SetTitle(title));
  }

  pub fn set_title_bar_color(&self, color: impl Into<Option<Color>>) {
    self.window.push_command(WindowCommand::SetTitleBarColor(color.into()));
  }

  pub fn clear_title_bar_color(&self) {
    self.set_title_bar_color(None);
  }

  /// How much of the window's top the app draws its own title bar over: the height of the title bar of a
  /// [`WindowChrome`](crate::components::WindowChrome), and `0.0` with no chrome or one that is off. The
  /// window's content is laid out under the bar, and so is a modal over the whole window
  /// (`Modal::target(ModalTarget::Root)`): it covers the window from the bar down.
  pub fn title_bar_inset(&self) -> f32 {
    self.window.inner.read().unwrap().title_bar_inset
  }

  /// Says how much of the window's top the app's own title bar is drawn over, so that a modal over the whole
  /// window starts under it. A `WindowChrome` says it for its title bar; an app that draws a title bar
  /// another way says it itself.
  pub fn set_title_bar_inset(&self, inset: f32) {
    self.window.set_title_bar_inset(inset.max(0.0));
  }

  /// The compositor border last applied by the shell.
  pub fn border_color(&self) -> WindowBorderColor {
    self.window.inner.read().unwrap().border_color
  }

  /// Sets the compositor border drawn around the window. Supported on Windows 11 (build 22000+).
  pub fn set_border_color(&self, color: WindowBorderColor) {
    self.window.push_command(WindowCommand::SetBorderColor(color));
  }

  /// Sets the window's icon, or clears it with `None`. On Windows it is both
  /// the small icon (title bar) and the big one (taskbar button, Alt+Tab). On
  /// macOS this does nothing: the Dock and the app switcher show the
  /// application bundle's icon.
  ///
  /// A title bar the app draws itself shows it too: `ui::WindowChrome` draws it as its icon unless told another.
  pub fn set_icon(&self, icon: impl Into<Option<WindowIcon>>) {
    let icon = icon.into();
    self.window.set_icon(icon.clone());
    self.window.push_command(WindowCommand::SetIcon(icon));
  }

  /// Puts `text` on the clipboard, as a copy shortcut puts the selected text there: what a copy button does. It is
  /// written once the handler that asked returns (or at the next pass, asked from elsewhere), where Ctrl+C writes:
  /// the OS clipboard with the `clipboard` feature, or what a test installs with
  /// [`Tree::set_clipboard_writer`](crate::app::Tree::set_clipboard_writer).
  pub fn copy_to_clipboard(&self, text: impl Into<String>) {
    self.window.request_copy(text.into());
  }

  /// Runs a command of editing on what has the focus, as its key does
  /// ([`EditCommand`](crate::app::events::EditCommand)): what an Edit menu's item runs, a native one's too, whose
  /// handler has no `Ctx` (on macOS a native item's key equivalent, Cmd+Z, takes the key before the window sees it).
  /// It is run once the handler that asked returns (or at the next pass, asked from elsewhere); see
  /// [`Ctx::edit`](crate::app::ctx::Ctx::edit), which is the same from a component.
  pub fn edit(&self, command: crate::app::events::EditCommand) {
    self.window.request_edit(command);
  }

  /// Goes back, as Alt+← and the mouse's back button do: on the focused element and out from it
  /// (`on_history_back`), then the router ([`NavigationCommand`](crate::app::events::NavigationCommand)). What a
  /// native menu's item runs, whose handler has no `Ctx`. It is run once the handler that asked returns (or at the
  /// next pass, asked from elsewhere); see [`Ctx::history_back`](crate::app::ctx::Ctx::history_back), which is the
  /// same from a component.
  pub fn history_back(&self) {
    self.run_navigation(crate::app::events::NavigationCommand::Back);
  }

  /// Goes forward, as Alt+→ and the mouse's forward button do; see [`history_back`](Self::history_back).
  pub fn history_forward(&self) {
    self.run_navigation(crate::app::events::NavigationCommand::Forward);
  }

  /// Goes back or forward by `command`; see [`history_back`](Self::history_back).
  pub fn run_navigation(&self, command: crate::app::events::NavigationCommand) {
    self.window.request_navigation(crate::app::window::NavigationRequest {
      command,
      source: crate::app::events::NavigationSource::App,
      origin: crate::app::window::NavigationOrigin::Focus,
      done: None,
    });
  }

  /// The window's state this handle reads and writes.
  pub(crate) fn state(&self) -> Window {
    self.window.clone()
  }

  /// The window's icon, as the app set it (`set_icon`, or the shell's `with_icon`), or `None`. Reading it in a
  /// render renders again as it changes.
  pub fn icon(&self) -> Option<WindowIcon> {
    self.window.track_access();
    self.window.icon()
  }

  pub fn clear_icon(&self) {
    self.set_icon(None);
  }

  pub fn set_corner_radius(&self, radius: WindowCornerRadius) {
    self.window.push_command(WindowCommand::SetCornerRadius(radius));
  }

  pub fn set_rounded_corners(&self, rounded: bool) {
    self.set_corner_radius(if rounded {
      WindowCornerRadius::Rounded
    } else {
      WindowCornerRadius::None
    });
  }

  pub fn reset_corner_radius(&self) {
    self.set_corner_radius(WindowCornerRadius::Default);
  }

  pub fn r#move(&self, x: i32, y: i32) {
    self.window.push_command(WindowCommand::Move { x, y });
  }

  pub fn move_to(&self, x: i32, y: i32) {
    self.r#move(x, y);
  }

  /// Request a client size in physical pixels. A minimized window is restored first, since Windows does not resize a
  /// minimized window. A maximized or full-screen window stays in its mode: the resize does not take the user out of
  /// it. The size takes effect asynchronously; read it back from `ctx.window()`.
  pub fn resize(&self, width: u32, height: u32) {
    self
      .window
      .push_command(WindowCommand::Resize(super::resize::ResizeRequest {
        width,
        height,
        restore: super::resize::ResizeRestore::Minimized,
        report: None,
      }));
  }

  pub fn start_drag(&self) {
    self.window.push_command(WindowCommand::StartDrag);
  }

  pub fn start_resize(&self, direction: WindowResizeDirection) {
    self.window.push_command(WindowCommand::StartResize(direction));
  }

  pub fn stop_drag(&self) {
    self.window.push_command(WindowCommand::StopDrag);
  }

  /// Shows the system's menu of the window where the pointer is: Restore, Move, Size, Minimize, Maximize and
  /// Close, as a right press on a title bar the system draws does. For a title bar of the app's own. Only Windows
  /// has such a menu; on macOS and Linux this does nothing.
  pub fn show_system_menu(&self) {
    self.window.push_command(WindowCommand::ShowSystemMenu);
  }

  /// Queue one synthetic input event, delivered inside the shell's event loop
  /// exactly where the matching OS event would have been.
  ///
  /// Positions are physical pixels in the window's coordinate space — the same
  /// units a captured frame is measured in.
  pub fn inject_input(&self, input: crate::app::synthetic_input::SyntheticInput) {
    self.window.push_command(WindowCommand::InjectInput(input));
  }

  /// Queue several synthetic events in order; see [`Self::inject_input`].
  pub fn inject_inputs(&self, inputs: impl IntoIterator<Item = crate::app::synthetic_input::SyntheticInput>) {
    for input in inputs {
      self.inject_input(input);
    }
  }

  /// Pastes the OS clipboard into the focused text input, as Ctrl+V does:
  /// the input's `on_paste` handlers see the content first. For an app's own
  /// Paste menu item or context menu. The clipboard is read inside the
  /// shell's event loop, as OS input. A request made while lurq delivers
  /// synthetic input (an MCP client's click on the menu item,
  /// [`is_synthetic_input`](crate::app::events::is_synthetic_input)) is
  /// refused: the person's clipboard is theirs, and a synthetic paste
  /// carries its own content ([`SyntheticInput::paste`](crate::app::synthetic_input::SyntheticInput::paste)).
  #[cfg(feature = "clipboard")]
  pub fn paste_from_clipboard(&self) {
    self.window.push_command(WindowCommand::PasteFromClipboard {
      synthetic: crate::app::events::is_synthetic_input(),
    });
  }

  /// Captures the next rendered window frame to a PNG file.
  #[cfg(feature = "screenshot")]
  pub fn screenshot(&self, output_path: impl Into<std::path::PathBuf>) {
    self
      .window
      .push_command(WindowCommand::Screenshot(output_path.into(), None));
  }

  /// Captures the next rendered frame cropped to a logical-pixel window
  /// region. The region is converted to physical pixels and clamped to the
  /// viewport at capture time; a region with no visible area is skipped with
  /// a warning.
  #[cfg(feature = "screenshot")]
  pub fn screenshot_region(&self, output_path: impl Into<std::path::PathBuf>, region: ScreenshotRegion) {
    self
      .window
      .push_command(WindowCommand::Screenshot(output_path.into(), Some(region)));
  }

  /// Captures the next rendered frame cropped to one element's bounds, as
  /// attached with `ref_element`. The bounds are read now, from the last
  /// completed layout pass — capture after the element has painted.
  #[cfg(feature = "screenshot")]
  pub fn screenshot_node(&self, output_path: impl Into<std::path::PathBuf>, node: &crate::core::ElementRef) {
    let bounds = node.bounds();
    self.screenshot_region(
      output_path,
      ScreenshotRegion {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
      },
    );
  }

  pub fn open_devtools(&self) {
    self.window.push_command(WindowCommand::OpenDevtools);
  }

  pub fn close_devtools(&self) {
    self.window.push_command(WindowCommand::CloseDevtools);
  }

  pub fn toggle_devtools(&self) {
    self.window.push_command(WindowCommand::ToggleDevtools);
  }
}

/// A weak, immutable window identity; a same-name replacement never matches.
#[cfg(feature = "mcp")]
#[derive(Clone)]
pub(crate) struct DialogWindow(Weak<RwLock<WindowInner>>);

#[cfg(feature = "mcp")]
impl DialogWindow {
  pub(crate) fn matches(&self, window: &Window) -> bool {
    self.0.ptr_eq(&Arc::downgrade(&window.inner))
  }

  pub(crate) fn closing(&self) -> bool {
    self
      .0
      .upgrade()
      .is_none_or(|window| window.read().unwrap().accepted_close)
  }
}

impl Deref for WindowHandle {
  type Target = WindowInfo;

  fn deref(&self) -> &Self::Target {
    &self.info
  }
}
