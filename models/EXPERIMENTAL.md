# Model provenance and validation

The desktop and Android build workflows fetch two optional weights using [the checksum-pinned script](../scripts/release-models.py). Models are local at runtime. The fixed YuNet graph is already tracked in the repository.

| Component | Source | SHA-256 |
| --- | --- | --- |
| YuNet fixed 640 | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` |
| YuNet dynamic 160/320/640 | [OpenCV Zoo, 2026may](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) | `ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0` |
| NanoDet-Plus-m 320 | [RangiLyu v1.0.0-alpha-1](https://github.com/RangiLyu/nanodet/releases/tag/v1.0.0-alpha-1) | `4f12723cce3d48e47ca92cb925ba74d97a965c069208edca660bbb9f7ce2c610` |

See [YuNet](../LICENSES/third-party/YuNet.txt) and [NanoDet](../LICENSES/third-party/NanoDet.txt) licenses. Voice activity uses the local [WebRTC VAD](https://github.com/dpirch/libfvad) implementation. The older optional Silero download in the research script is not used by the app.

NanoDet uses normalized BGR at 320 pixels, strides 8, 16, 32, 64 and 8-bin distance distributions. The strongest nearby cell phone candidate is used once per observation. Duplicate proposals cannot accumulate votes. A phone score of 0.42 requires at least 1.2 s of sustained evidence, while 0.30 requires at least 2 s. These are engineering thresholds, not probabilities of phone use.

A small diagnostic run over [COCO128](https://github.com/ultralytics/assets/releases/download/v0.0.0/coco128.zip) used a broad synthetic face region, not the actual face tracker. Only one of five images annotated with a phone produced a score above 0.30 (0.337). The largest score on the other images was 0.276. This check informed the thresholds and is not an independent accuracy estimate. Distant and small objects are particularly unreliable. A phone on a desk may be visible without being used.

For reproducible smoke tests, run `bash scripts/test-recognition.sh` after fetching the models. The script downloads the pinned NASA astronaut fixture from [scikit-image](https://scikit-image.org/docs/stable/api/skimage.data.html#skimage.data.astronaut). It checks single and paired detections, blank input, padding and a dimmed image. It also executes NanoDet on a blank frame. No private images are needed.
