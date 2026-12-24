//! What a tool of the app's answers with, as an MCP client is given it.
#![cfg(feature = "mcp")]

mod mcp_client;

use lurq::{
  app::{App, Tree},
  components::Column,
  mcp::{McpConfig, McpTool, McpToolOutput, Scope},
};
use mcp_client::Client;
use serde_json::json;

#[test]
fn a_tool_answers_with_json_with_a_picture_or_with_why_not() {
  let (mut app, mut tree) = (App::new(), Tree::new());
  tree.set_root(Column::new());
  tree.pass_headless(&mut app);
  let tool = |name: &str| McpTool::new(name).scope(Scope::custom("test"));
  let handle = tree.enable_mcp(
    McpConfig::new()
      .scope(Scope::custom("test"))
      .tool(tool("doubled").async_handler(|args| async move { Ok(json!({ "is": args["n"].as_u64().unwrap() * 2 })) }))
      .tool(tool("drawn").async_output(|_| async {
        Ok(McpToolOutput::Image {
          data: vec![1, 2, 3],
          mime: "image/png",
        })
      }))
      .tool(tool("undrawn").async_output(|_| async { Err("nothing to draw".to_owned()) })),
  );
  let mut client = Client::new(handle.port(), handle.token().to_owned());
  client.initialize();
  assert_eq!(client.tool_json("doubled", json!({ "n": 21 })), json!({ "is": 42 }));
  let drawn = client.request("tools/call", json!({ "name": "drawn", "arguments": {} }));
  let picture = &drawn["content"][0];
  assert_eq!(
    (&picture["type"], &picture["mimeType"], &picture["data"]),
    (&json!("image"), &json!("image/png"), &json!("AQID"))
  );
  let undrawn = client.request("tools/call", json!({ "name": "undrawn", "arguments": {} }));
  assert_eq!(undrawn["isError"], true);
  assert_eq!(undrawn["content"][0]["text"], "nothing to draw");
}
