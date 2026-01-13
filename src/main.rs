use anyhow::Result;
use rmcp::schemars::JsonSchema;
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, tool::Parameters},
    model::*,
    tool, tool_handler, tool_router,
};
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
pub struct HelloWorldParams {}

#[derive(Deserialize, JsonSchema)]
pub struct EchoParams {
    message: String,
}

pub struct Greeter {
    tool_router: ToolRouter<Greeter>,
}

#[tool_router]
impl Greeter {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "Returns a friendly greeting.")]
    async fn hello_world(&self, _params: Parameters<HelloWorldParams>) -> String {
        "Bigauuuuuu!".to_string()
    }

    #[tool(description = "Echo back a message sent by the AI.")]
    async fn echo(&self, params: Parameters<EchoParams>) -> String {
        format!("You said: {}", params.0.message)
    }
}

#[tool_handler]
impl ServerHandler for Greeter {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let transport = (tokio::io::stdin(), tokio::io::stdout());
    let service = Greeter::new().serve(transport).await?;
    service.waiting().await?;
    Ok(())
}
