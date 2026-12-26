# How session time is counted

The native Rust clock assigns each elapsed millisecond to one category. The first interval is unknown. A valid observation can cover at most the next 2000 ms. Longer gaps are unknown and reset the temporal filter. Use 1 or 4 samples per second for normal sessions. Very slow manual sampling cannot establish continuity.

1. Multiple faces suspend attribution to a single user. Missing camera evidence is unknown.
2. With one valid face, sustained nearby phone detections take precedence over sustained speech. See [model limitations](../models/EXPERIMENTAL.md). Voice activity must persist for 1.5 s. It can come from other people, recordings or a call.
3. A confirmed single face and input within 900 ms suggest active work. A short pause can retain Working until idle reaches 5 s. The optional reading mode uses three seconds of approximately frontal facial landmarks. It can supersede input inactivity. The system cannot determine what a person is reading.
4. Sixty seconds of idle input with a visible face can suggest Idling. Eight seconds without a face can suggest Away. A brief face miss has a 750 ms grace period. Poor lighting and occlusion can cause false absence.
5. The remaining intervals are Unknown. No Unknown time is silently assigned to productive work.

## Charts and storage

The desktop UI samples the numerical snapshot, retaining up to an hour and 10,000 points in memory. A new session clears the timeline. The graph shows 60 bins in a selectable time window. Adjacent UI samples contribute at most 1500 ms and gaps remain blank. Totals come from the Rust clock and can differ from these sampled bins. CSV exports use Unix milliseconds. The session timeline and optional retained summaries have separate exports.

Local history is disabled by default. When enabled it retains up to 100 summaries, expires records older than 30 days on startup, and supports deleting individual summaries or disabling and clearing history. Camera frames and microphone samples are not included. Session state alone does not establish productivity.

## Test with us

Test at least one transition per enabled signal. Compare measured time against a manual stopwatch. Check one person, two people, a brief occlusion, a long absence, a phone on the desk versus in hand, speech and media playback. Test Stop during startup, after disconnection and while switching panels. Send aggregate observations, version and operating system. Keep private media and device-specific logs off public issues.
