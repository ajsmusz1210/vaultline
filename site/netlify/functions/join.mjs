// Gives an invited copy of Vaultline the two values it needs to ask Bungie for a sign-in. Neither is the secret.
import { invited, refused, reply, settings, unfinished } from "../../lib/shared.mjs";

export default async (req) => {
  if (!invited(req)) return refused();
  const s = settings();
  if (!s.key || !s.id || !s.secret) return unfinished();
  return reply(200, { api_key: s.key, client_id: s.id });
};
export const config = { path: "/api/join", method: "GET", rateLimit: { windowLimit: 20, windowSize: 60, aggregateBy: ["ip", "domain"] } };
