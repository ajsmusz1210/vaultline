// Shared by both functions. Nothing here is ever written to a log: requests carry sign-ins.
import { createHash, timingSafeEqual } from "node:crypto";

export const reply = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", "cache-control": "no-store", "x-content-type-options": "nosniff" } });

const env = (k) => (process.env[k] ?? "").trim();
export const settings = () => ({ key: env("BUNGIE_API_KEY"), id: env("BUNGIE_CLIENT_ID"), secret: env("BUNGIE_CLIENT_SECRET") });

const digest = (s) => createHash("sha256").update(s).digest();
/** INVITE_CODES holds one or more codes with commas between them. Taking one out stops it working. */
/** OPEN_TO_EVERYONE=1 also lets in the public code "everyone", which the app uses when no invite link is pasted. */
export const PUBLIC_CODE = "everyone";
export function invited(req) {
  const given = digest(req.headers.get("x-invite") ?? "");
  let ok = false;
  const codes = env("INVITE_CODES").split(",").map((s) => s.trim()).filter((s) => s.length >= 8);
  if (env("OPEN_TO_EVERYONE") === "1") codes.push(PUBLIC_CODE);
  for (const c of codes) {
    if (timingSafeEqual(given, digest(c))) ok = true;
  }
  return ok;
}
export const refused = () => reply(401, { error: "this invite code doesn't work. Ask your friend for a new link" });
export const unfinished = () => reply(503, { error: "the invite website isn't finished being set up" });
