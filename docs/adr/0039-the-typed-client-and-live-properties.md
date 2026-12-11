# ADR-0039: The typed client and live properties

- Status: Accepted
- Date: 2026-12-10
- Phase: P4.03a: the types, the client and actions, decisions 1 to 7; P4.03a′: the media routes, the Things' descriptions and the client given to the features, decisions 8 to 10; P4.03b: the sockets and the connection, decisions 11 and 12; P4.03b′: the Things' stores, decision 13

## Context

- **The server describes its API itself.** teta-wot makes an OpenAPI 3.1 document from the Things it serves, at `/openapi.json`: 185 paths, 256 operations and 225 schemas for Tetera's twenty Things. It doesn't depend on the request, so it can be made without serving.
- **The app calls the server only from `api/`** ([ADR-0035](0035-the-web-app.md)). A call written by hand, an address and a cast, would break silently, at run time, when the server's API changed.
- **The routes merged beside the Things' aren't in the document:** a dataset's files and thumbnail, deep-zoom tiles, volumes, log files, the preview's stream (P4.03a′, P4.05a).
- **The server fails in four shapes:**
  - `{"detail": "…"}`, for what isn't there, or can't be done now: 404, 405, 503;
  - a 422's list, `{"detail": [{"loc", "msg", "type", …}]}`, from the checks of a body, and from a device that refuses a value, which Tetera words as the checks do, its place the whole body ([ADR-0017](0017-control-plane-and-media-plane.md));
  - problem details, `{"type", "title", "status", "detail", "instance"}`, from a property's fault, and in an invocation that ended in `error`, its detail led by the instrument's kind of error, as `busy: the camera is streaming already`;
  - plain text, from the routes beside the Things'.

  A call can also have no answer.
- **An action is posted, and answered 201 with its invocation,** which ends `completed`, `error` or `cancelled`. It is cancelled by `DELETE /action_invocations/{id}`, which the action sees at its next check; one that has ended answers 503.
- **Each Thing has a WebSocket,** `/{thing}/ws`, from teta-wot v0.2.0 (P4.03b). A client asks with `addPropertyObservation` and `addEventSubscription`, the names as a message's keys; the server tells `propertyStatus`, `event`, with its time, and an error `response` for a name that isn't there or can't be observed, and skips the rest of that message. It has no unsubscribe, and sends no first value. It closes each socket with 1001 when it shuts down. Of the 58 properties, 18 can be observed; four Things have events. Its broker keeps five messages for a client, and drops the newest when they wait.
- **The `status` Thing sets its status each second,** and its socket tells each one: the server's only heartbeat, as there is no health route and no ping (Q79).
- **teta-wot's broker drops the newest message, and keeps the socket,** when five wait for a client: the client isn't told (P4.03b′).
- **OScope's ADR-0044,** read under ADR-0002 (P4.03b′): a store per Thing, a write shown at once and rolled back; its W2.2 lost a write made 18 ms after a socket opened, as the server sends no first value; its W4.1 read a Thing again after each event, throttled.
- **OScope's ADR-0043,** read under ADR-0002: the types generated and committed, with a stale check; a wrapper with a time limit and one error model; actions followed by polling with a growing wait.

## Decision

**1. The document is made without serving.** `tetera-server --openapi` prints it and exits. Its Things are the virtual instrument's, on the CPU with the small sensor and the shipped objectives; its data root is a folder of its own, removed after. The configuration isn't read: the document is the same on every computer, and no extension installed on one adds its Things. `Service::openapi` makes it from the Things as built, with the title and version the server serves; a test holds it to `/openapi.json`'s.

**2. The types are generated, and committed.** `npm run api:generate` runs the debug server's `--openapi` (or `TETERA_SERVER`'s) and writes, with openapi-typescript:
- `src/api/schema.d.ts`, the paths, operations and schemas;
- `src/api/version.ts`, `API_VERSION`, the document's `info.version`, for the connection's check (P4.03b).

They are committed, so the app builds without a server and a pull request shows the API's change as a diff; they are left out of lint, formatting and the sizes. openapi-typescript is a development tool, its TypeScript peer, `^5`, overridden to the app's 6.0.

**3. A stale type fails the gate.** `npm run api:check` makes both files again in memory and compares them with what is committed, line endings aside, naming each file's first line that differs. It is G1's and G2's `web api` step, after `web server`, which builds the debug server the specs run too, whenever a change reaches the app: a change to the server reaches every spec, so the API's types too.

**4. The calls are made by openapi-fetch,** in the app, wrapped by `Api` (`src/api/client.ts`):
- **each call has a time limit,** 10 s unless told, made one signal with the caller's abort; its timer is cleared when the call ends;
- **properties are read and written by their paths,** `read('/camera/exposure')` and `write('/camera/exposure', 20)`, the value's type the path's own. A path that isn't a property's, or a value of the wrong type, fails the type check.

**5. One error, `ApiError`** (`src/api/errors.ts`), whatever the shape:
- its `kind`: `network`, `timeout` or `aborted` for no answer; `refused` for a 4xx, `invalid` for a 422, `server` for a 5xx; `failed` and `cancelled` for an action that ended so, not by its caller;
- its `message`, the server's: a field's place before its words, and a device's refusal without the checks' "Value error, ";
- its `status`; the `fields` a 422 named, each with its place in the body, empty for the whole value; the instrument's `reason` when the message leads with one of its kinds of error (`busy`, `hardware`, …); and the `body` as the server gave it.

**6. Actions are followed by looking** (`src/api/actions.ts`):
- **`start`** posts the input; the invocation is the answer;
- **`follow`** looks at `action_invocations/{id}` until it ends: first after 50 ms, each wait half as long again, rounded to the millisecond, up to 1 s. Its output is the answer; `error` and `cancelled` are `ApiError`s;
- **`cancel`** deletes it; one that has ended or is gone is left as it is;
- **`act`** does all three, typed by the action's path: its input, and its output.

A caller that aborts while an invocation is followed has its cancel sent to the server, then an `ApiError` of kind `aborted`. The action stops at its next check, and its invocation ends `cancelled` a moment later: a move's, once the stage is still.

**7. What the unit tests are given is the server's, and kept so.** The answers of each kind (the shapes above, an invocation pending, running, completed, failed and cancelled) were recorded from a server into `test/answers.json`. A spec makes each call again on a real server and holds its answer to the recorded one's status, type and shape, so a change in the server's answers fails it before the unit tests can go stale.

**8. The routes the document leaves out are typed by hand** (P4.03a′, `src/api/media.ts`), after the server's own code: a dataset's thumbnail and files; deep zoom's DZI file, read for the picture's size and its tiles', and its tiles; a volume's metadata, and its slices and bricks, their 64-byte header read (`TVOL`, version 1, the samples' type, channels, level, size, place, scale and voxel), and their voxels a view of the answer's own bytes, as many as the header says; and the log's files. Each has its address, for an `<img>` or a link, and its call, through `Api.get`, within the same limits, its refusal read from the server's text. An answer that isn't what it says it is, a header not `TVOL`'s, voxels too few, JSON that isn't, is a `server` error. The voxels are read in the computer's order, little-endian, as on every computer a browser runs on.

**9. So are the Things' descriptions** (`src/api/things.ts`), which the document types as empty objects: after W3C's Thing Description 1.1, as far as the app reads them, each Thing's title, its properties, whether only read or only written, and its actions, and each one's forms. A Thing reached through its description is read, written and started at the path its form gives, the cast to the generated paths made there alone.

**10. The client is given to the features by `app/`,** under the key `API`, calling the server that served the page; a component takes it with `useApi()`, and a test gives its own.

**11. One socket for each Thing in use,** shared by all who follow it (`src/api/sockets.ts`):
- **it opens** with its first listener, and closes after its last, with 1000;
- **it asks for each name its listeners follow, once, each in a message of its own,** so that the server's refusal of one name skips no other; and again each time it opens, as the server forgets. A listener that leaves is no longer told; what only it followed is asked for no more once the socket opens again;
- **it tells each listener** the values and events it follows, as they come, an event with its time; a refusal of a name it follows; that the socket opened, once it has asked for what the listener follows, so that what it keeps is read again, as the server sends no first value; and that it closed;
- **closed by the server, or failing to open,** it opens again after 250 ms, then twice as long each time, up to 10 s; once it has stayed open 5 s, the next wait is 250 ms again;
- **its messages are read as they come,** so that five never wait on the server.

**12. The connection's state, from the `status` Thing's socket** (`src/api/connection.ts`), its status followed:
- **Waiting** before the first message;
- **Online** at each message;
- **Lost** after 3 s without one, or as soon as the socket closes; Online again at the next message, which comes only once the socket has asked again;
- **Mismatch** while the server's API version isn't the one the app's types were made from, `API_VERSION`. The version is read from the server's document each time the socket opens, as a server started again may be another; one that can't be read is no mismatch. Lost is said before Mismatch, as a server that isn't there can't mismatch.

`app/` gives the connection to the features under `CONNECTION`, and the first that takes it with `useConnection()` starts it. The specs' fixture passes over the browser's line for a socket that couldn't connect, as the page shows it as Lost, and tries again.

**13. Each Thing in use has a store, made from its description** (`src/api/live.ts`, P4.03b′): in `api/`, as every feature reads the Things, and one feature never imports another. The pinia store `useThings` reads the descriptions once, and again after a failure, and makes a Thing's `LiveThing` when it is first asked for; a component follows a property with `useProperty`, and a Thing's events with `useEvents`, for as long as it lasts:
- **a property its socket tells is kept by it:** read when it is followed, if the socket isn't open yet, and again each time the socket opens, as the server sends no first value; and 250 ms after a burst of its values ends, values less than 250 ms apart, as the broker may have dropped the last;
- **any other is read** at once, then at the quickest interval its followers asked for, 1 s unless told; and after each of its Thing's events, as an event may be its change: at once if the last such read was 250 ms before, else 250 ms after it, one read for a burst;
- **a read on its way is followed by one more,** not by one for each asked; what it brings is dropped if a value was told or written since it began, or a write is on its way;
- **a write shows at once,** and goes back, with the server's reason, if it is refused, unless another value was told or written meanwhile; once it is taken, a property no socket tells is read, for what the device made of it;
- **a value is stale** once the server hasn't confirmed it for 5 s: a read confirms it, and an open socket what it keeps;
- **while the connection is Lost, nothing is read,** as each read would fail; once it is back, what is polled is read at once, and what the sockets keep as they open.

The specs' fixture passes over the browser's line for a read that a server that is gone refused, `net::ERR_CONNECTION_REFUSED`, as the page marks the value stale; the restart spec counts them, at most one for each property, the reads in flight as the server went.

Decision 7 holds for these too: what the unit tests are given, `test/media.json` and `test/things.json`, was taken from a server, and `e2e/media.spec.ts` holds it to a real one. Its server keeps its log in files, and has the fixture extension `ext-fixture-artifacts` installed, as the Rust examples do, since only an extension makes a pyramid or a volume; the gate's `web server` step builds the extension with the server, and a change to it runs every spec, as a change to the server does.

## Consequences

- **Gains:**
  - A change to the server's API fails the type check wherever the app used the old shape, and the gate when the types weren't made again.
  - Every failure reads the same way, whichever shape the server gave it, a refused field named by its place.
  - No call waits forever; one its caller gives up doesn't leave an action running on the server.
- **Costs:**
  - A generated file of 16,000 lines in the repository, which changes with the API.
  - The generator's TypeScript peer is overridden, and its tree brings argparse, under Python-2.0, which the owner allowed for the tools on 2026-12-10, for what is never shipped.
  - The gate's `web api` step builds the debug server, at G1 when the change reaches only the app too.
  - Actions are followed by looking, not told: their end is seen up to 1 s late.
  - Paths that are themselves a type's parameter are beyond openapi-fetch's own types: `read`, `write` and `start` hold them by their own, and cast inside.
  - The media routes and the Things' descriptions are typed by hand: they are kept honest by a spec, not by the compiler, and a change on the server shows only when the spec runs.
  - A socket for each Thing in use, not one for the server, as teta-wot serves them; and each name in a message of its own.
  - A server that stops tells its sockets at once; one that hangs is Lost only after 3 s.
  - A property no socket tells is read each second while it is shown: the camera's page reads nine a second. A value another client sets there shows up to a second late.
  - A burst of told values costs a read once it ends: a move's positions, one.
  - The server's whole document, about 400 KB, is read at each opening of the status socket for its version.
- **To watch:**
  - **A health route, a ping, or the version in a header:** then the connection needs neither the status Thing's second nor the document.
  - **An unsubscribe in teta-wot:** then a listener that leaves would ask the server to stop telling it.
  - **A first value when a property is observed, or the broker telling a client what it dropped:** then the read when a socket opens, or after a burst, goes.
  - **More properties observable,** the camera's exposure among them: each is then told, not read each second.
  - **A media route, or the descriptions, given a schema in the server's document:** then its hand-written type goes.
  - **A browser on a big-endian computer:** a volume's 16-bit and float voxels would need reading byte by byte.
  - **A start given up before its answer:** the invocation is made on the server, but its id isn't known to cancel. The caller's abort stops the post; the action runs on.
  - **The stage's properties are read every 10 ms:** a property may show what an invocation did a moment after the invocation ended. The specs wait for it.
  - **TypeScript 7:** if openapi-typescript can't follow it, a generator of our own from the document's schemas is the way out.

## Alternatives considered

- **Types written by hand:** the drift this ADR is for.
- **Types made at each build, not committed:** the app's build would then need a server, and a pull request wouldn't show what changed in the API.
- **The document from a running server's `/openapi.json`:** a port, a data root and a configuration to make, and the computer's GPU and extensions in the document.
- **A fetch of our own, typed by hand, instead of openapi-fetch:** its path, parameter and body types are what openapi-fetch already is.
- **`AbortSignal.timeout` and `AbortSignal.any`:** their timers aren't the page's, so a test's clock can't turn them, and `any` keeps its signals until they are collected.
- **Following actions by their events:** P4.03b brings the Things' sockets. Looking at the invocation is what every action supports now.
- **A pinia store for each Thing, by its name:** pinia keeps each until the app ends, as the class in one store does; a class is typed once, and its tests need no app.
- **Every property read each second, socket or not:** simpler, but a told value would show up to a second late, and a move's positions be missed.
- **Reading again only when the connection is back:** a Thing's socket can close and open again while the status socket stays open.
