"""Regression test for partial monitor_window events."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class ThroughputTests(unittest.TestCase):
    def test_incomplete_windows_do_not_modify_group(self):
        prefix = ('event="monitor_window" frames=10 elapsed_s=1 model_input_side=320 '
                  'preview_enabled=false target_interval_ms=0 inference_avg_ms=12')
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "fixture.log"
            log.write_text("\n".join(prefix + suffix for suffix in (
                " pipeline_avg_ms=20", "", " pipeline_avg_ms=nan", " pipeline_avg_ms=inf"
            )), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, Path(__file__).with_name("throughput-report.py"), log],
                check=True, capture_output=True, text=True,
            )
        self.assertIn("Skipped 3", result.stderr)
        self.assertEqual(result.stdout.splitlines()[1].split(),
                         ["320", "false", "0", "10", "1", "10.00", "12.0", "20.0"])


if __name__ == "__main__":
    unittest.main()
