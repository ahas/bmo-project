// The dev relay: /proxy/<service>/<path...> forwarded to the project service on its loopback port with the
// development credential and a fixed reader, the headers the console would set on every call. The company's members,
// which a console answers itself under `people`, stand here as the environment names them (`BMO_DEV_MEMBERS`, a JSON
// list of `user` and `name`), or none. Nothing of a deployment's tokens stands here; the values come from the
// environment the host runs with.

const ADDRESS = process.env.BMO_DEV_PROJECT_ADDRESS ?? "http://127.0.0.1:13136";
const TOKEN = process.env.BMO_DEV_PROJECT_TOKEN ?? "";

export default defineEventHandler(async (event) => {
  if (/^\/proxy\/people\/members(\?|$)/.test(event.path)) return { members: JSON.parse(process.env.BMO_DEV_MEMBERS ?? "[]") as unknown[] };

  const rest = event.path.replace(/^\/proxy\/[^/]+/, "");

  const response = await fetch(`${ADDRESS}${rest}`, {
    method: event.method,
    headers: {
      authorization: `Bearer ${TOKEN}`,
      "owner-key": process.env.BMO_DEV_OWNER_KEY ?? "1",
      "owner-role": process.env.BMO_DEV_OWNER_ROLE ?? "member",
      ...(event.headers.get("content-type") ? { "content-type": String(event.headers.get("content-type")) } : {})
    },
    // The body rides through as the bytes the caller sent, as the console's relay does; reparsing it
    // here would rewrite what the service is asked to read.
    body: event.method === "GET" || event.method === "HEAD" ? undefined : (await readRawBody(event, false)) ?? undefined
  });

  const type = response.headers.get("content-type") ?? "application/json";

  // The event stream rides through open, as the console relays it.
  if (type.includes("text/event-stream")) return new Response(response.body, { status: response.status, headers: { "content-type": type } });

  // A status that carries no body is handed on with none, as a response of that status may hold nothing.
  const bytes = response.status === 204 || response.status === 304 ? null : await response.arrayBuffer();

  return new Response(bytes, { status: response.status, headers: { "content-type": type } });
});
