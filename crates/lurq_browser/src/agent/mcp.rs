use lurq::mcp::{McpTool, McpToolOutput, Scope};

use super::{Answer, Desk};

impl Desk {
  /// The desk's tools for lurq's MCP server, of the scopes [`SCOPE`](super::SCOPE) and [`FULL`](super::FULL).
  pub fn mcp_tools(&self) -> Vec<McpTool> {
    let tool = |spec: super::ToolSpec| {
      let (desk, name) = (self.clone(), spec.name.clone());
      let tool = McpTool::new(&*spec.name)
        .description(spec.says)
        .scope(Scope::custom(spec.tool.scope()))
        .input_schema(spec.takes)
        .async_output(move |args| {
          let (desk, name) = (desk.clone(), name.clone());
          async move {
            Ok(match desk.call(&name, args).await? {
              Answer::Json(value) => McpToolOutput::Json(value),
              Answer::Picture { data, mime } => McpToolOutput::Image { data, mime },
            })
          }
        });
      match spec.tool.is_reading() {
        true => tool.read_only(),
        false => tool,
      }
    };
    self.tools().into_iter().map(tool).collect()
  }
}
