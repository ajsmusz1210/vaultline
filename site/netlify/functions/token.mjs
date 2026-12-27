// Adds the secret to a sign-in and passes it to Bungie. The answer goes straight back; nothing is kept.
import { invited, refused, reply, settings, unfinished } from "../../lib/shared.mjs";

const BUNGIE = process.env.VAULTLINE_TEST_BUNGIE || "https://www.bungie.net";
const KINDS = { authorization_code: "code", refresh_token: "refresh_token" };
const KEEP = ["access_token", "expires_in", "refresh_token", "refresh_expires_in"];

export default async (req) => {
  if (!invited(req)) return refused();
  const s = settings();
  if (!s.key || !s.id || !s.secret) return unfinished();
  let b;
  try {
    const t = await req.text();
    b = t.length <= 8192 ? JSON.parse(t) : null;
  } catch {
    b = null;
  }
  const grant = b?.grant_type;
  const field = Object.hasOwn(KINDS, grant ?? "") ? KINDS[grant] : null;
  const value = field && b[field];
  if (typeof value !== "string" || !value || value.length > 6000) return reply(400, { error: "that sign-in request couldn't be read" });
  let r, v;
  try {
    r = await fetch(`${BUNGIE}/Platform/App/OAuth/Token/`, {
      method: "POST",
      headers: { "X-API-Key": s.key },
      body: new URLSearchParams({ grant_type: grant, [field]: value, client_id: s.id, client_secret: s.secret }),
      signal: AbortSignal.timeout(20000),
    });
    v = await r.json();
  } catch {
    return reply(502, { error: "Bungie didn't answer. Try again in a minute" });
  }
  if (r.status === 200 && typeof v?.access_token === "string") return reply(200, Object.fromEntries(KEEP.filter((k) => k in v).map((k) => [k, v[k]])));
  if (r.status >= 500) return reply(502, { error: "Bungie's sign-in is having trouble. Try again in a minute" });
  const why = v?.error_description ?? v?.error ?? v?.Message;
  return reply(400, { error: `Bungie didn't accept the sign-in${typeof why === "string" ? ` (${why.slice(0, 120)})` : ""}` });
};
export const config = { path: "/api/token", method: "POST", rateLimit: { windowLimit: 30, windowSize: 60, aggregateBy: ["ip", "domain"] } };
