# Stillwave 3.1.5 memory measurements

The whole application did not meet 20 MB. The Windows host alone measured about 5 MB of private resident memory. The UI needs WebView2 processes in addition to the host. A hard 20 MB process limit would risk crashes and playback loss.

## Matched Windows x64 release tests

| Scenario, in order | 3.1.4 MB | 3.1.5 MB |
| --- | ---: | ---: |
| Synthetic Home | 115.0 | 113.9 |
| 2,000 liked songs | 227.4 | 131.2 |
| Same list minimized with controls | 252.4 | 109.6 |
| Local WAV playing minimized after the list test | 384.4 | 161.9 |

The table shows one run per version. Median of five samples per state, 250 ms apart after 3 seconds, summed process-tree unique resident memory (psutil USS) in decimal MB. This excludes shared pages and GPU memory. It is not a peak, limit, or prediction for all laptops. Same isolated shared WebView2 profile configuration per run. Uses a synthetic cached catalog, a 2,000-row list and silent local audio. Provider helper disabled in this test. Streaming, art, live parties and helper processes can raise RAM use. Debugging instrumentation also affects measurements. Do not compare this table with a single process or Task Manager's total commit.

## Reproduce

Close Stillwave. Install Python with psutil and playwright, and use WebView2 on Windows. From stillwave-rust run the following separately on both release binaries.

    python memory_probe.py "C:\path\to\Stillwave.exe"

The probe uses a temporary test profile, checks reaching the final song, restoring after minimize and the playback clock during minimization. One 2,000-item list went from 2,000 mounted rows to 21 at the tested viewport. Investigate performance on smaller devices and with screen readers as a follow-up. Virtualized offscreen songs are mounted when scrolled into view. Search through the app's list filter.

## Changes

- Window large lists around the viewport. Keep indexes into the full list and preserve short-list rendering.
- Use lazy, asynchronous cover decoding. Favor compact JS heaps without lowering the hard heap limit.
- Request WebView2's low memory target when minimized and normal on restore. Do not suspend playback or party timers.
- Bound speculative opening buffers to six 192 KiB entries, separate from metadata. Release the idle helper sooner, after eight seconds. Evicted tracks and first play after idle may need more setup time.
- The GUI, lyrics, player, local library, friends and party functionality remain in the build. Live provider and multi-device behavior were not exhaustively tested.
