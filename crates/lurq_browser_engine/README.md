# lurq_browser_engine

The browser under [lurq_browser](https://crates.io/crates/lurq_browser): pages of the engine Windows has (WebView2), drawn
into Direct3D textures that another renderer draws from, with no window and no copy of a frame.

It knows nothing of [lurq](https://github.com/ivanzaida/lurq). An app on lurq takes `lurq_browser`, which shows the
pages, draws what they open and has the tools for an agent. This crate is for a renderer of another kind: implement
`FrameSink`, start an `Engine`, open a `Page`.

- A page is asked and driven by its handle from any thread. What comes later is a `Pending`: a future of no runtime's,
  that can be waited for too.
- What a page wants (a window, a file, a dialog, a permission) is a `Request` the app answers.
- Cookies and storage are the profile's (`Engine::data`), with no page open.

Windows only: elsewhere the crate is empty.
