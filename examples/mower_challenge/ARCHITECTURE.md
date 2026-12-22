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
