# Stage 1 plan - Claude's access

**Architecture:** one binary speaking MCP over stdio. Installed as a Claude desktop extension (.mcpb), which stores the
Bungie keys. All reads come from memory; disk holds a compact cache.

## Constraints
- Writes to the game only through plan_change -> apply_change. Plans expire, run once, and re-check the gear first.
- A write whose result is unknown is never retried.
- Tokens encrypted with Windows DPAPI. Keys and tokens never appear in output or logs.
- Sign-in listener binds 127.0.0.1 only and checks a random state value.
- Network: bungie.net and raw.githubusercontent.com only.

## Tasks (each: tests, then commit)
1. defs: stream manifest tables into a compact index. 2. community: god rolls, popularity, Clarity.
3. profile: join live data into items. 4. judge + weapon_info. 5. auth. 6. actions. 7. memory. 8. MCP tools. 9. bundle.

## Review focus
- Item changed or moved between plan and apply -> refuse. - Full slot -> make room visibly, never silently.
- Two exotics -> refuse with the reason. - Bungie maintenance -> clear message, cached data still usable.
- Interrupted download -> retry, never cache a partial file.
