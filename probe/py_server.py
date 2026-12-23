try:
    from mcp.server.fastmcp import FastMCP as S
except ImportError:
    from mcp.server import MCPServer as S
S("s").run()
