"""Cross-platform CI fetch with pinned model digests. Never run at app startup."""
from pathlib import Path
from urllib.request import urlopen
from hashlib import sha256
import time

root = Path(__file__).resolve().parents[1] / "models"
assets = {
    "yunet-dynamic.onnx": (
        "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2026may.onnx",
        "ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0",
    ),
    "experimental/nanodet-plus-m_320.onnx": (
        "https://github.com/RangiLyu/nanodet/releases/download/v1.0.0-alpha-1/nanodet-plus-m_320.onnx",
        "4f12723cce3d48e47ca92cb925ba74d97a965c069208edca660bbb9f7ce2c610",
    ),
}
for name, (url, digest) in assets.items():
    path = root / name
    if path.exists():
        if sha256(path.read_bytes()).hexdigest() != digest:
            raise RuntimeError(f"Existing model checksum mismatch: {path}")
        continue
    for attempt in range(3):
        try:
            with urlopen(url, timeout=90) as response:
                data = response.read(6_000_000)
            break
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2**attempt)
    if sha256(data).hexdigest() != digest:
        raise RuntimeError(f"Checksum mismatch: {name}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    print("Verified", name)
