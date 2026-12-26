import Attentracker

/// Use one instance per session. Timestamps are monotonic milliseconds since start.
public final class Session {
    private let id = at_create()
    deinit { at_destroy(id) }

    public func observe(ms: Int64, faces: Int32?, confidence: Float,
                        idleMs: Int64? = nil, nearbyPhone: Float? = nil,
                        speech: Bool? = nil, reading: Bool = false) -> Int32 {
        at_observe(id, ms, faces ?? -1, confidence, idleMs ?? -1, nearbyPhone ?? -1,
                   speech.map { $0 ? Int32(1) : Int32(0) } ?? -1, reading ? 1 : 0)
    }

    public func durationMs(state: Int32, at ms: Int64) -> Int64 {
        at_duration_ms(id, ms, state)
    }
}
