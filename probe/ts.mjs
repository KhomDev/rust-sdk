import { Server } from "@modelcontextprotocol/sdk/server/index.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
await new Server({ name: "s", version: "0" }, { capabilities: {} }).connect(new StdioServerTransport());
