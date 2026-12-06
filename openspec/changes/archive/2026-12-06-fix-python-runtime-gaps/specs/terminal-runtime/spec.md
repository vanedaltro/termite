## MODIFIED Requirements

### Requirement: Asynchronous event stream
A session SHALL offer an executor-agnostic future and stream of events that yields routed input, posted messages, runtime events, wakes and due frames without blocking the thread, rotates between sources so that none starves the others, and ends when the session closes. An optional Tokio integration SHALL spawn tasks that receive a waker for posting results back. Neither feature SHALL enter the default, alloc-only or WebAssembly dependency profiles. The Tokio dashboard example SHALL fetch its samples over real TCP from an HTTP/1.1 server it starts on the loopback interface, or from a plain `http://` URL the user provides, and SHALL refuse `https://` URLs because it has no TLS.

#### Scenario: Tasks post to the stream
- GIVEN a Tokio runtime with sixteen tasks that each sleep and post fifty messages
- WHEN the session's event stream is consumed
- THEN it SHALL yield all 800 messages with each task's messages in order

#### Scenario: Input is not starved
- GIVEN 100 posted messages and one injected input
- WHEN events are read
- THEN the input SHALL be delivered within the first three events

#### Scenario: Async dashboard in a terminal
- GIVEN the Tokio dashboard example in a pseudoterminal
- WHEN its fetch tasks post responses from the loopback HTTP server and `q` is typed
- THEN the status line SHALL repaint for the posted responses and the example SHALL exit promptly with terminal modes restored

#### Scenario: Loopback HTTP server and client
- GIVEN the example's server bound to an ephemeral port on 127.0.0.1
- WHEN the client requests `/service/search?request=7`, eight concurrent requests and an unknown path
- THEN the first reply is status 200 with the service, request and latency as JSON after at least that latency, the concurrent requests all succeed and the unknown path is status 404

#### Scenario: A refused external URL
- GIVEN `--url` naming a loopback port where nothing listens
- WHEN the headless dashboard runs for three samples
- THEN the hint names the URL and the status line reports the connection error

#### Scenario: Plain HTTP only
- GIVEN the URL `https://example.com`
- WHEN the example parses it
- THEN it refuses the URL with a message that there is no TLS and exits with status 2
