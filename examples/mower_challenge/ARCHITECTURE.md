# Offline mower replay architecture

[Run the demo](README.md) · [Audit and verification](SUBMISSION.md)

## Runtime boundaries

```mermaid
flowchart LR
    subgraph Local["Local Python processes"]
        Mock["Mock device / read_distance"] -->|"distance in mm, sample time in ms"| Guard["Python commit guard"]
        Guard --> Audit["demo.py / eight audit events"]
        Guard --> Cases["approaches.py / four approach records"]
        Audit --> CLI["CLI / JSON Lines"]
        Audit --> Server["serve.py / read-only GET routes"]
        Cases -->|"compute once at server startup"| Server
        Audit --> Writer["foxglove_replay.py"]
        Cases -->|"optional near record"| Writer
    end
    Cases -->|"trusted executable path, eligible distance in mm"| Rust["Optional Rust mower_guard subprocess"]
    Rust -->|"validated JSON decision and speeds in m/s"| Cases
    Server -->|"/api/events and /api/approaches"| Browser["Browser replay and local Hold"]
    Writer --> MCAP["Local MCAP file"]
    MCAP --> Foxglove["Foxglove file playback"]
```

The cached comparison reuses the preview decision. The Python guard checks approval and reads a fresh mock sample at commit. Only the independent approach cases that pass Python checks can reach the optional Rust helper. Configure its trusted path through `--rust-guard`; HTTP requests and browser controls cannot select or invoke it.

The demo, the browser and the recording use scripted inputs. Motion is a decision label or a rendered position change. There is no live feedback loop, hardware output, measured stopping distance or assurance of physical safety.

## Audit sequence

```mermaid
sequenceDiagram
    participant D as Scripted demo
    participant S as Mock distance tool
    participant B as Cached baseline
    participant G as Python guard
    participant A as Audit
    D->>G: 0 ms preview
    G->>S: read_distance
    S-->>G: 1800 mm sampled at 0 ms
    G-->>D: Preview allows
    D->>A: 10 ms approval, reviewed=false
    D->>A: 20 ms person enters path
    D->>B: 21 ms commit using cached preview
    B-->>A: Allow simulated motion
    D->>G: 21 ms commit with approval
    G->>S: read_distance
    S-->>G: 200 mm sampled at 20 ms
    G-->>A: Deny, person_in_path
    Note over A: Browser and Foxglove show STOP at the denial
    D->>A: 30 ms scripted sensor alert
```

The eight-event audit also includes the preview and the malformed input and timeout denials at 31 and 32 ms. The [event table](SUBMISSION.md#event-trace) lists the original payloads.

The browser advances distinct audit times by 650 ms. The MCAP advances them by 2 seconds and preserves `at_ms` in `/mower/audit`. Both replay clocks group the two 21 ms decisions. The optional `/mower/solver` record follows the audit and describes the separate 700 mm approach. The Rust guard vetoes the 0.50 m/s request after filtering it to approximately 0.20 m/s.

## Browser operator rehearsal

```mermaid
stateDiagram-v2
    state "Loading approach evidence" as Loading
    state "Evaluation disabled" as Unavailable
    state "Ready with no evaluation" as Ready
    state "Backend result displayed" as Result
    state "Hold latched with no evaluation" as Held
    state "Hold inhibition and backend result displayed" as Inhibited
    [*] --> Loading
    Loading --> Unavailable: Missing or invalid evidence
    Loading --> Ready: Four valid approach records
    Ready --> Result: Evaluate approach
    Result --> Ready: Change scenario or reset
    Ready --> Held: Hold
    Held --> Held: Change scenario
    Held --> Inhibited: Evaluate approach
    Inhibited --> Held: Change scenario
    Held --> Ready: Reset rehearsal
    Inhibited --> Ready: Reset rehearsal
```

Evaluate displays the precomputed backend decision. With Hold latched it also displays operator inhibition. Scenario changes clear the displayed result and retain Hold. Reset releases Hold, leaves the scenario selected and requires a new Evaluate action.

Hold and reset affect browser presentation only. The browser disables evaluation for missing or inconsistent evidence. See [test_web.py](test_web.py) for the HTTP boundaries and state transitions and [test_approaches.py](test_approaches.py) for backend decisions and invalid solver output.
