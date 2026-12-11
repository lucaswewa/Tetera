# `api/`

The typed client, the Things' sockets and the preview's (P4.03a–b, P4.05a). Imports only `api/`; the only layer that uses the network. See [the app's layers](../../README.md#its-layers) and [ADR-0039](../../../docs/adr/0039-the-typed-client-and-live-properties.md).

- **[`client.ts`](client.ts):** `Api`, openapi-fetch typed by the generated paths. `read(path)` and `write(path, value)` for properties; each call a time limit, 10 s unless told, merged with its caller's `signal`.
- **[`actions.ts`](actions.ts):** `act(api, path, input)` posts an action, follows its invocation to its end, and gives its output; `start`, `follow` and `cancel` alone. A caller's abort cancels the invocation on the server.
- **[`errors.ts`](errors.ts):** `ApiError`, however a call failed: its `kind`, `status`, the server's message, the `fields` a 422 named, the instrument's `reason`, and the `body`.
- **[`schema.d.ts`](schema.d.ts) and [`version.ts`](version.ts):** made by `npm run api:generate` from `tetera-server --openapi`; not to be edited.
