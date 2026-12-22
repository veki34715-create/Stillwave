import os
from pathlib import Path
import hashlib, re, subprocess, threading
import numpy as np
import requests
import onnxruntime as ort

cache = Path(os.getenv("STILLWAVE_CACHE", ".cache"))
cache.mkdir(exist_ok=True)
lock = threading.Lock()
model = None
vocab = {c: i for i, c in enumerate("____|ETAONISHRDLUMWCFGYPBVK'XJQZ")}


def load_model():
    global model
    if model is None:
        file = cache / "model.onnx"
        if not file.exists():
            r = requests.get(
                "https://huggingface.co/Xenova/wav2vec2-base-960h/resolve/main/onnx/model_quantized.onnx",
                timeout=90,
            )
            r.raise_for_status()
            if (
                hashlib.sha256(r.content).hexdigest()
                != "cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3"
            ):
                raise ValueError("Unexpected model checksum")
            file.write_bytes(r.content)
        opt = ort.SessionOptions()
        opt.intra_op_num_threads = 4
        model = ort.InferenceSession(str(file), opt, providers=["CPUExecutionProvider"])
    return model


def match(scores, words, spans=False):
    # Viterbi path through alternating blanks and text tokens. Repeated
    # characters require a blank between them under CTC decoding.
    labels = [0]
    starts = []
    for word in words:
        if starts:
            labels.extend([4, 0])
        starts.append(len(labels))
        for c in word:
            labels.extend([vocab[c], 0])
    labels = np.array(labels)
    skip = (labels != 0) & (labels != np.roll(labels, 2))
    skip[:2] = False
    state = np.full(len(labels), -np.inf)
    state[0] = 0
    history = []
    for frame in scores:
        moves = np.stack([state, np.roll(state, 1), np.roll(state, 2)])
        moves[1, 0] = -np.inf
        moves[2, ~skip] = -np.inf
        history.append(moves.argmax(axis=0))
        state = moves.max(axis=0) + frame[labels]
    j = len(labels) - 2 + state[-2:].argmax()
    if not np.isfinite(state[j]):
        return []
    path = []
    for moves in reversed(history):
        path.append(j)
        j -= moves[j]
    onsets = np.searchsorted(path[::-1], starts).tolist()
    if not spans:
        return onsets
    ends = np.searchsorted(
        path[::-1], [start + 2 * len(w) - 1 for start, w in zip(starts, words)]
    ).tolist()
    return list(zip(onsets, ends))


def align(file, lines, progress=None):
    with lock:
        if os.getenv("STILLWAVE_KEY"):
            import av

            with av.open(str(file)) as source:
                resampler = av.AudioResampler(format="flt", layout="mono", rate=16000)
                frames = [
                    chunk.to_ndarray().ravel()
                    for frame in source.decode(audio=0)
                    for chunk in resampler.resample(frame)
                ]
                frames.extend(
                    chunk.to_ndarray().ravel() for chunk in resampler.resample(None)
                )
                audio = np.concatenate(frames)
        else:
            raw = subprocess.check_output(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-i",
                    str(file),
                    "-ac",
                    "1",
                    "-ar",
                    "16000",
                    "-f",
                    "f32le",
                    "-",
                ],
                timeout=60,
            )
            audio = np.frombuffer(raw, dtype="<f4")
        net = load_model()
        for i, line in enumerate(lines):
            parts = line["text"].split()
            words = [re.sub("[^A-Z']", "", p.upper().replace("’", "'")) for p in parts]
            if not words or not all(words):
                continue
            start = line["at"]
            end = min(
                start + 12,
                lines[i + 1]["at"] if i + 1 < len(lines) else len(audio) / 16000,
            )
            if end - start < 0.4:
                continue
            clip = audio[int(start * 16000) : int(end * 16000)]
            if len(clip) < 6400:
                continue
            x = (clip - clip.mean()) / (clip.std() + 1e-6)
            scores = net.run(None, {"input_values": x[None, :]})[0][0]
            times = match(scores, words, spans=True)
            if times:
                line["words"] = [
                    dict(
                        text=p,
                        at=round(start + t * 0.02, 3),
                        end=round(min(end, start + max(t + 5, last + 3) * 0.02), 3),
                    )
                    for p, (t, last) in zip(parts, times)
                ]
            if progress and i % 6 == 0:
                progress(lines.copy())
    return lines
