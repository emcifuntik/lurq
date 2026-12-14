//! `fetch`, as a JS writer knows it: each request on a thread of its own, its promise settled on the UI thread
//! (design/js-bindings.md §3.6). A body is text or bytes, each way, read whole: no streams, no `AbortController`.

use rquickjs::{Array, ArrayBuffer, Ctx, Exception, Function, Object, Value};

use crate::{handles::Handle, runtime};

/// The `Response` and `fetch` JS sees, over the native request.
const FETCH: &str = r#"
(request, decode) => {
  class Headers {
    constructor(entries) { this.entries_ = entries.map(([name, value]) => [name.toLowerCase(), value]) }
    get(name) {
      const found = this.entries_.filter(([key]) => key === String(name).toLowerCase())
      return found.length ? found.map(([, value]) => value).join(", ") : null
    }
    has(name) { return this.get(name) !== null }
    forEach(f) { for (const [name, value] of this.entries_) f(value, name, this) }
    *entries() { yield* this.entries_ }
    [Symbol.iterator]() { return this.entries() }
  }
  class Response {
    constructor(raw) {
      this.status = raw.status
      this.statusText = raw.statusText
      this.ok = raw.status >= 200 && raw.status < 300
      this.url = raw.url
      this.headers = new Headers(raw.headers)
      this.body_ = raw.body
      this.bodyUsed = false
    }
    consume_() {
      if (this.bodyUsed) return Promise.reject(new TypeError("the body of this response was read already"))
      this.bodyUsed = true
      return Promise.resolve(this.body_)
    }
    arrayBuffer() { return this.consume_() }
    bytes() { return this.consume_().then((buffer) => new Uint8Array(buffer)) }
    text() { return this.consume_().then((buffer) => decode(buffer)) }
    json() { return this.text().then((text) => JSON.parse(text)) }
  }
  const headerList = (headers) => {
    if (!headers) return []
    if (typeof headers.entries === "function" && !(headers instanceof Array)) return [...headers.entries()]
    if (Array.isArray(headers)) return headers.map(([name, value]) => [String(name), String(value)])
    return Object.entries(headers).map(([name, value]) => [name, String(value)])
  }
  // Bytes as they are; anything else as its text, in UTF-8, said so unless the headers say otherwise.
  const bodyOf = (body, headers) => {
    if (body === undefined || body === null) return null
    if (body instanceof ArrayBuffer) return body
    if (ArrayBuffer.isView(body)) return body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength)
    if (!headers.some(([name]) => name.toLowerCase() === "content-type")) {
      headers.push(["Content-Type", "text/plain;charset=UTF-8"])
    }
    return String(body)
  }
  return function fetch(input, init = {}) {
    try {
      const url = typeof input === "string" ? input : String(input?.url ?? input)
      const method = String(init.method ?? "GET").toUpperCase()
      const headers = headerList(init.headers)
      const body = bodyOf(init.body, headers)
      return request(url, method, headers, body).then((raw) => new Response(raw))
    } catch (error) {
      return Promise.reject(error)
    }
  }
}
"#;

struct Answer {
  url: String,
  status: u16,
  status_text: String,
  headers: Vec<(String, String)>,
  body: Vec<u8>,
}

fn send(url: &str, method: &str, headers: &[(String, String)], body: Option<Vec<u8>>) -> Result<Answer, String> {
  let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
  let mut request = ureq::http::Request::builder().method(method).uri(url);
  for (name, value) in headers {
    request = request.header(name, value);
  }
  let request = request
    .body(body.unwrap_or_default())
    .map_err(|error| error.to_string())?;
  let mut response = agent.run(request).map_err(|error| error.to_string())?;
  let status = response.status();
  let headers = response
    .headers()
    .iter()
    .map(|(name, value)| (name.to_string(), String::from_utf8_lossy(value.as_bytes()).into_owned()))
    .collect();
  let bytes = response
    .body_mut()
    .with_config()
    .limit(64 * 1024 * 1024)
    .read_to_vec()
    .map_err(|error| error.to_string())?;
  Ok(Answer {
    url: url.to_owned(),
    status: status.as_u16(),
    status_text: status.canonical_reason().unwrap_or_default().to_owned(),
    headers,
    body: bytes,
  })
}

fn answer_to_js<'js>(ctx: &Ctx<'js>, answer: Answer) -> rquickjs::Result<Value<'js>> {
  let raw = Object::new(ctx.clone())?;
  raw.set("url", answer.url)?;
  raw.set("status", answer.status)?;
  raw.set("statusText", answer.status_text)?;
  let headers = Array::new(ctx.clone())?;
  for (index, (name, value)) in answer.headers.into_iter().enumerate() {
    let pair = Array::new(ctx.clone())?;
    pair.set(0, name)?;
    pair.set(1, value)?;
    headers.set(index, pair)?;
  }
  raw.set("headers", headers)?;
  raw.set("body", ArrayBuffer::new(ctx.clone(), answer.body)?)?;
  Ok(raw.into_value())
}

fn settle(resolve: Handle, reject: Handle, outcome: Result<Answer, String>) {
  let settled = runtime::with_handle(&resolve, |engine, ctx| {
    let result = match outcome {
      Ok(answer) => answer_to_js(&ctx, answer).and_then(|raw| {
        let resolve: Function = engine.handles.get(&ctx, &resolve).get()?;
        resolve.call::<_, ()>((raw,))
      }),
      Err(why) => (|| {
        let reject: Function = engine.handles.get(&ctx, &reject).get()?;
        let error = Exception::from_message(ctx.clone(), &format!("fetch failed: {why}"))?;
        reject.call::<_, ()>((error,))
      })(),
    };
    if let Err(error) = result {
      tracing::error!(target: "lurq_js", "fetch: {}", crate::errors::describe(&ctx, error));
    }
  });
  if let Err(unavailable) = settled {
    tracing::warn!(target: "lurq_js", "a fetch was not settled: {unavailable}");
  }
}

/// The bytes of a request's body: the text in UTF-8, or the buffer's bytes.
fn body_bytes(js: &Ctx<'_>, body: &Value<'_>) -> rquickjs::Result<Option<Vec<u8>>> {
  if body.is_null() || body.is_undefined() {
    return Ok(None);
  }
  if let Some(text) = body.as_string() {
    return Ok(Some(text.to_string()?.into_bytes()));
  }
  match ArrayBuffer::from_value(body.clone()) {
    // Safety: the bytes are copied out before any JS runs.
    Some(buffer) => unsafe { buffer.as_bytes() }
      .map(|bytes| Some(bytes.to_vec()))
      .ok_or_else(|| Exception::throw_type(js, "fetch: the body's buffer is detached")),
    None => Err(Exception::throw_type(js, "fetch: a body is a string or bytes")),
  }
}

/// The host of an address: `api.acme.com` of `https://api.acme.com:8443/a`.
fn host_of(url: &str) -> Option<&str> {
  let rest = url.split_once("://")?.1;
  let authority = rest.split(['/', '?', '#']).next()?;
  let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
  Some(authority.split(':').next().unwrap_or(authority))
}

/// `fetch`, to every host, or to `hosts` alone (a plugin's).
pub(crate) fn install<'js>(ctx: &Ctx<'js>, hosts: Option<Vec<String>>) -> rquickjs::Result<()> {
  let request = Function::new(
    ctx.clone(),
    move |js: Ctx<'js>, url: String, method: String, headers: Vec<Vec<String>>, body: Value<'js>| {
      if let Some(hosts) = &hosts
        && !host_of(&url).is_some_and(|host| hosts.iter().any(|allowed| allowed.eq_ignore_ascii_case(host)))
      {
        return Err(Exception::throw_type(
          &js,
          &format!(
            "fetch: {url} is not on a host this plugin may fetch from ({})",
            hosts.join(", ")
          ),
        ));
      }
      let body = body_bytes(&js, &body)?;
      let engine = runtime::running().ok_or_else(|| Exception::throw_internal(&js, "lurq_js is not running"))?;
      let (promise, resolve, reject) = js.promise()?;
      let resolve = engine.handles.save(resolve.into_value());
      let reject = engine.handles.save(reject.into_value());
      let headers: Vec<(String, String)> = headers
        .into_iter()
        .filter_map(|pair| {
          let mut pair = pair.into_iter();
          Some((pair.next()?, pair.next()?))
        })
        .collect();
      let inbox = engine.scheduler.inbox.clone();
      std::thread::Builder::new()
        .name("lurq_js fetch".into())
        .spawn(move || {
          let outcome = send(&url, &method, &headers, body);
          inbox.post(Box::new(move || settle(resolve, reject, outcome)));
        })
        .map_err(|error| Exception::throw_internal(&js, &format!("fetch could not start a thread: {error}")))?;
      Ok::<_, rquickjs::Error>(promise.into_value())
    },
  )?;
  // What `text()` reads bytes as: UTF-8, a byte that is not one a replacement character, as a browser does.
  let decode = Function::new(ctx.clone(), |buffer: ArrayBuffer<'js>| -> String {
    // Safety: the bytes are copied out before any JS runs.
    let bytes = unsafe { buffer.as_bytes() }.unwrap_or_default();
    String::from_utf8_lossy(bytes).into_owned()
  })?;
  let make: Function = ctx.eval(FETCH)?;
  let fetch: Value = make.call((request, decode))?;
  ctx.globals().set("fetch", fetch)
}
